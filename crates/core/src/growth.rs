//! What grew between scans. The only thing the app keeps between launches besides the
//! removal history: the size of each item at each scan, never file contents or names inside.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

/// How many scans are kept. Older ones are dropped as new ones are saved.
const KEPT_SCANS: usize = 12;
/// Items smaller than this aren't recorded: they can't explain a full disk.
pub const RECORDED_FROM_BYTES: u64 = 50_000_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanRecord {
    /// ISO-8601, supplied by the caller (the core stays clock-free).
    pub timestamp: String,
    /// Everything the scan counted.
    pub scanned_bytes: u64,
    /// Path and size of each item at least `RECORDED_FROM_BYTES` big.
    pub items: Vec<(String, u64)>,
    /// Whether the scan could read everything. Without Full Disk Access some folders
    /// count as 0, so they would seem to grow once access is given. Records from
    /// before this field existed read as `false`.
    #[serde(default)]
    pub full_disk_access: bool,
}

/// The scan records on disk: one JSON line per scan, newest last.
pub struct ScanStore {
    file_path: PathBuf,
}

impl ScanStore {
    pub fn new(file_path: impl Into<PathBuf>) -> Self {
        Self { file_path: file_path.into() }
    }

    /// Every well-formed record, oldest first. A torn line is skipped.
    pub fn load(&self) -> Vec<ScanRecord> {
        std::fs::read_to_string(&self.file_path)
            .map(|contents| contents.lines().filter_map(|line| serde_json::from_str(line).ok()).collect())
            .unwrap_or_default()
    }

    /// Adds a record, unless one was already made since `recent_from`: that one is kept
    /// and `record` is not saved. So a day of repeated scans leaves one record, the
    /// first, and it gets old enough to be a baseline even for someone who scans every
    /// few hours. Drops the oldest beyond `KEPT_SCANS`.
    /// Timestamps compare as text: they are all UTC in one format.
    pub fn save(&self, record: ScanRecord, recent_from: &str) -> std::io::Result<()> {
        let mut records = self.load();
        if records.iter().any(|earlier| earlier.timestamp.as_str() >= recent_from) {
            return Ok(());
        }
        records.push(record);
        let kept = records.split_off(records.len().saturating_sub(KEPT_SCANS));
        if let Some(parent) = self.file_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let lines: Vec<String> = kept.iter().filter_map(|record| serde_json::to_string(record).ok()).collect();
        std::fs::write(&self.file_path, lines.join("\n") + "\n")
    }
}

/// The scan to measure growth against: the newest one made before `older_than`.
pub fn baseline<'a>(records: &'a [ScanRecord], older_than: &str) -> Option<&'a ScanRecord> {
    records.iter().rev().find(|record| record.timestamp.as_str() < older_than)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grown {
    pub path: String,
    /// Size at the earlier scan; 0 if it wasn't there (or was too small to record).
    pub before: u64,
    pub now: u64,
}

impl Grown {
    pub fn by(&self) -> u64 {
        self.now - self.before
    }
}

/// Items in `now` that are at least `min_growth` bigger than in `earlier`, most-grown first.
pub fn grown_since(earlier: &ScanRecord, now: &[(String, u64)], min_growth: u64) -> Vec<Grown> {
    let before: HashMap<&str, u64> = earlier.items.iter().map(|(path, bytes)| (path.as_str(), *bytes)).collect();
    let mut grown: Vec<Grown> = now
        .iter()
        .map(|(path, bytes)| Grown { path: path.clone(), before: before.get(path.as_str()).copied().unwrap_or(0), now: *bytes })
        .filter(|item| item.now > item.before && item.by() >= min_growth)
        .collect();
    grown.sort_by_key(|item| std::cmp::Reverse(item.by()));
    grown
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(timestamp: &str, items: &[(&str, u64)]) -> ScanRecord {
        ScanRecord {
            timestamp: timestamp.into(),
            scanned_bytes: items.iter().map(|(_, bytes)| bytes).sum(),
            items: items.iter().map(|(path, bytes)| (path.to_string(), *bytes)).collect(),
            full_disk_access: true,
        }
    }

    #[test]
    fn growth_is_ranked_and_new_items_count_from_zero() {
        let earlier = record("t1", &[("/a", 1_000), ("/b", 5_000), ("/c", 9_000)]);
        let now = vec![("/a".to_string(), 4_000), ("/b".to_string(), 5_100), ("/c".to_string(), 2_000), ("/new".to_string(), 7_000)];
        let grown = grown_since(&earlier, &now, 500);
        let summary: Vec<(&str, u64)> = grown.iter().map(|item| (item.path.as_str(), item.by())).collect();
        assert_eq!(summary, vec![("/new", 7_000), ("/a", 3_000)], "shrunk and barely-changed items are left out");
    }

    #[test]
    fn only_the_latest_scans_are_kept() {
        let dir = tempfile::tempdir().unwrap();
        let store = ScanStore::new(dir.path().join("scans.jsonl"));
        for number in 0..KEPT_SCANS + 3 {
            // "z" sorts after every timestamp here: nothing counts as recent, so each scan is kept.
            store.save(record(&format!("t{number:02}"), &[("/a", number as u64)]), "z").unwrap();
        }
        let records = store.load();
        assert_eq!(records.len(), KEPT_SCANS);
        assert_eq!(records[0].timestamp, "t03", "the oldest were dropped");
        assert_eq!(records.last().unwrap().timestamp, format!("t{}", KEPT_SCANS + 2));
    }

    #[test]
    fn repeated_scans_in_a_day_keep_the_first_record_and_the_older_baseline() {
        let dir = tempfile::tempdir().unwrap();
        let store = ScanStore::new(dir.path().join("scans.jsonl"));
        store.save(record("2026-09-30T09:00:00Z", &[("/a", 1)]), "2026-09-29T13:00:00Z").unwrap();
        for minute in ["2026-10-01T10:00:00Z", "2026-10-01T10:05:00Z", "2026-10-01T10:09:00Z"] {
            store.save(record(minute, &[("/a", 2)]), "2026-09-30T14:00:00Z").unwrap();
        }
        let records = store.load();
        let stamps: Vec<&str> = records.iter().map(|record| record.timestamp.as_str()).collect();
        assert_eq!(stamps, vec!["2026-09-30T09:00:00Z", "2026-10-01T10:00:00Z"], "later scans in the same sitting are not saved");
        let found = baseline(&records, "2026-09-30T14:09:00Z").expect("yesterday's scan");
        assert_eq!(found.timestamp, "2026-09-30T09:00:00Z");
        assert_eq!(baseline(&records[1..], "2026-09-30T14:09:00Z"), None, "today's scan is never its own baseline");
    }

    #[test]
    fn scanning_every_few_hours_still_leaves_a_record_old_enough_to_compare_with() {
        let dir = tempfile::tempdir().unwrap();
        let store = ScanStore::new(dir.path().join("scans.jsonl"));
        // Each scan is 6 hours after the last; "recent" is the 20 hours before it.
        let scans = [
            ("2026-10-01T00:00:00Z", "2026-09-30T04:00:00Z"),
            ("2026-10-01T06:00:00Z", "2026-09-30T10:00:00Z"),
            ("2026-10-01T12:00:00Z", "2026-09-30T16:00:00Z"),
            ("2026-10-01T18:00:00Z", "2026-09-30T22:00:00Z"),
            ("2026-10-02T00:00:00Z", "2026-10-01T04:00:00Z"),
        ];
        for (timestamp, recent_from) in scans {
            store.save(record(timestamp, &[("/a", 1)]), recent_from).unwrap();
        }
        let records = store.load();
        let stamps: Vec<&str> = records.iter().map(|record| record.timestamp.as_str()).collect();
        assert_eq!(stamps, vec!["2026-10-01T00:00:00Z", "2026-10-02T00:00:00Z"]);
        assert!(baseline(&records, "2026-10-01T04:00:00Z").is_some(), "the first record aged into a baseline");
    }

    #[test]
    fn records_from_before_full_disk_access_was_noted_read_as_without_it() {
        let old_line = r#"{"timestamp":"t1","scannedBytes":5,"items":[["/a",5]]}"#;
        let record: ScanRecord = serde_json::from_str(old_line).unwrap();
        assert!(!record.full_disk_access);
    }

    #[test]
    fn a_torn_line_does_not_lose_the_rest() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("scans.jsonl");
        let store = ScanStore::new(&path);
        store.save(record("t1", &[("/a", 1)]), "z").unwrap();
        std::fs::write(&path, std::fs::read_to_string(&path).unwrap() + "{\"timestamp\":\"t2\",\"ite").unwrap();
        assert_eq!(store.load().len(), 1);
    }
}
