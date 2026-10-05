use serde::{Deserialize, Serialize};
use std::fs::OpenOptions;
use std::io::Write;
use std::os::unix::fs::FileExt;
use std::path::{Path, PathBuf};

/// Appends `line` and a newline to the JSON Lines file at `file_path`, creating the
/// file and its parent directory if needed. If the file doesn't end in a newline (a
/// crash tore the last write), one is written first so the torn line can't swallow
/// this one.
pub(crate) fn append_line(file_path: &Path, line: &str) -> std::io::Result<()> {
    if let Some(parent) = file_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut file = OpenOptions::new().create(true).read(true).append(true).open(file_path)?;
    let length = file.metadata()?.len();
    let mut last_byte = [b'\n'];
    if length > 0 {
        file.read_exact_at(&mut last_byte, length - 1)?;
    }
    let separator = if last_byte == [b'\n'] { "" } else { "\n" };
    file.write_all(format!("{separator}{line}\n").as_bytes())
}

/// One line in the audit log — a single path's outcome from a clean operation.
/// Recording per-item keeps the log crash-safe: each line is independently valid,
/// so a crash mid-clean still leaves a complete trail. `operation_id` groups the
/// items of one action. `timestamp` is an ISO-8601 string supplied by the caller
/// (the core stays clock-free and pure).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditEntry {
    pub operation_id: String,
    pub timestamp: String,
    pub trigger: String,
    pub app: Option<String>,
    pub path: String,
    pub bytes_freed: u64,
    pub status: String,
    pub regenerates: bool,
    /// Counts against the free allowance: removed without a licence. Entries written
    /// before the free version existed have no such field and so count for nothing.
    #[serde(default)]
    pub metered: bool,
}

/// Append-only JSON Lines audit log. Since deletions are permanent, this file is
/// the record of truth for what was removed, when, and how much was freed.
pub struct AuditLog {
    file_path: PathBuf,
}

impl AuditLog {
    pub fn new(file_path: impl Into<PathBuf>) -> Self {
        Self {
            file_path: file_path.into(),
        }
    }

    /// Appends one entry as a single JSON line (`{…}\n`), creating the file and
    /// parent directory if needed.
    pub fn append(&self, entry: &AuditEntry) -> std::io::Result<()> {
        append_line(&self.file_path, &serde_json::to_string(entry).map_err(std::io::Error::other)?)
    }

    /// Reads every well-formed entry, oldest first. A torn trailing line (e.g.
    /// from a crash mid-append) is skipped rather than failing the whole read.
    pub fn read_all(&self) -> std::io::Result<Vec<AuditEntry>> {
        if !self.file_path.exists() {
            return Ok(Vec::new());
        }
        let contents = std::fs::read_to_string(&self.file_path)?;
        Ok(contents
            .lines()
            .filter(|line| !line.trim().is_empty())
            .filter_map(|line| serde_json::from_str::<AuditEntry>(line).ok())
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::OpenOptions;
    use std::io::Write;
    use tempfile::tempdir;

    fn entry(path: &str, bytes: u64, status: &str) -> AuditEntry {
        AuditEntry {
            operation_id: "op-1".into(),
            timestamp: "2026-06-02T10:31:00Z".into(),
            trigger: "Clean all safe".into(),
            app: Some("npm".into()),
            path: path.into(),
            bytes_freed: bytes,
            status: status.into(),
            regenerates: true,
            metered: false,
        }
    }

    #[test]
    fn entries_from_before_the_free_version_are_not_metered() {
        let old_line = r#"{"operationId":"op","timestamp":"t","trigger":"Clean","app":null,"path":"/a","bytesFreed":5,"status":"deleted","regenerates":true}"#;
        let entry: AuditEntry = serde_json::from_str(old_line).unwrap();
        assert!(!entry.metered);
    }

    #[test]
    fn append_and_read_back() {
        let dir = tempdir().unwrap();
        let log = AuditLog::new(dir.path().join("history.jsonl"));

        log.append(&entry("/a/cache", 100, "deleted")).unwrap();
        log.append(&entry("/b/cache", 0, "failed:permission")).unwrap();
        let entries = log.read_all().unwrap();

        assert_eq!(entries.len(), 2, "reads back every appended entry");
        assert_eq!(entries[0].path, "/a/cache", "preserves append order");
        assert_eq!(entries[0].bytes_freed, 100, "round-trips bytes_freed");
        assert_eq!(
            entries[1].status, "failed:permission",
            "records failures, not just deletes"
        );
    }

    #[test]
    fn tolerates_torn_trailing_line() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("history.jsonl");
        let log = AuditLog::new(&path);

        log.append(&entry("/a/cache", 100, "deleted")).unwrap();
        // Simulate a crash mid-write: a partial, unparseable trailing line.
        let mut file = OpenOptions::new().append(true).open(&path).unwrap();
        file.write_all(b"{\"operationId\":\"op-2\",\"path\":\"/b").unwrap();

        let entries = log.read_all().unwrap();
        assert_eq!(entries.len(), 1, "skips the torn line");
        assert_eq!(entries[0].path, "/a/cache", "the complete entry survives");

        log.append(&entry("/after-crash", 5, "deleted")).unwrap();
        let paths: Vec<String> = log.read_all().unwrap().into_iter().map(|entry| entry.path).collect();
        assert_eq!(paths, vec!["/a/cache", "/after-crash"], "the torn line doesn't swallow the next entry");
    }
}
