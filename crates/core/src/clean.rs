use crate::tier::Tier;
use serde::{Deserialize, Serialize};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

/// Why a deletion was refused by one of the Cleaner's guards.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CleanRejection {
    /// Path was not classified `Safe`.
    NotSafeTier,
    /// Path lies outside every allowed root.
    OutsideAllowedRoots,
    /// Path (or a symlink in it) resolves outside the allowed roots.
    SymlinkEscape,
    /// Path is owned by root / is a system file.
    SystemOwned,
}

/// Outcome of attempting to clean a single path.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum CleanOutcome {
    Deleted { bytes_freed: u64 },
    Rejected { reason: CleanRejection },
    Failed { message: String },
}

/// A path the caller proposes to clean, with the tier the Classifier gave it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CleanCandidate {
    pub path: String,
    pub tier: Tier,
}

/// One row of the confirm-preview: a guard-cleared path and the bytes it would free.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanPlanItem {
    pub path: String,
    pub estimated_bytes: u64,
}

/// Result of cleaning one path — recorded in the audit log.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanResult {
    pub path: String,
    pub outcome: CleanOutcome,
}

/// Deletes only `Safe` paths, behind four independent guards. The Cleaner is the
/// single chokepoint through which every deletion flows, so the "delete cache,
/// never data" guarantee lives entirely here.
pub struct Cleaner {
    allowed_roots: Vec<PathBuf>,
}

impl Cleaner {
    /// `allowed_roots`: directories deletions must stay within (e.g. the user's
    /// home). Stored fully canonicalized.
    pub fn new(allowed_roots: Vec<String>) -> Self {
        let allowed_roots = allowed_roots.iter().map(|root| canonical(root)).collect();
        Self { allowed_roots }
    }

    /// Runs every guard without touching the filesystem. `None` means cleared.
    pub fn rejection(&self, path: &str, tier: Tier) -> Option<CleanRejection> {
        // Guard 1 — tier gate: only ever delete an explicitly-safe path.
        if tier != Tier::Safe {
            return Some(CleanRejection::NotSafeTier);
        }

        // Guard 2 — containment: the resolved path must stay inside an allowed
        // root. If the parent is inside a root but the resolved path is not, a
        // symlink is escaping; otherwise the path is simply out of bounds.
        let resolved = canonical(path);
        if !self.is_under_allowed_root(&resolved) {
            let parent = Path::new(path)
                .parent()
                .map(|parent| canonical(&parent.to_string_lossy()))
                .unwrap_or_else(|| resolved.clone());
            return Some(if self.is_under_allowed_root(&parent) {
                CleanRejection::SymlinkEscape
            } else {
                CleanRejection::OutsideAllowedRoots
            });
        }

        // Guard 3 — ownership: never touch root/system-owned files, even inside
        // an allowed root, rather than relying on the OS permission error alone.
        if is_root_owned(path) {
            return Some(CleanRejection::SystemOwned);
        }

        None
    }

    /// Guard 4 — confirm-preview: a pure dry-run of only the guard-cleared candidates.
    pub fn plan(&self, candidates: &[CleanCandidate]) -> Vec<CleanPlanItem> {
        candidates
            .iter()
            .filter(|candidate| self.rejection(&candidate.path, candidate.tier).is_none())
            .map(|candidate| CleanPlanItem {
                path: candidate.path.clone(),
                estimated_bytes: logical_size(Path::new(&candidate.path)),
            })
            .collect()
    }

    pub fn clean(&self, path: &str, tier: Tier) -> CleanResult {
        if let Some(reason) = self.rejection(path, tier) {
            return CleanResult {
                path: path.to_string(),
                outcome: CleanOutcome::Rejected { reason },
            };
        }

        let bytes = logical_size(Path::new(path));
        let outcome = match remove_path(path) {
            Ok(()) => CleanOutcome::Deleted { bytes_freed: bytes },
            Err(error) => CleanOutcome::Failed {
                message: error.to_string(),
            },
        };
        CleanResult {
            path: path.to_string(),
            outcome,
        }
    }

    fn is_under_allowed_root(&self, path: &Path) -> bool {
        self.allowed_roots
            .iter()
            .any(|root| path == root || path.starts_with(root))
    }
}

fn is_root_owned(path: &str) -> bool {
    std::fs::metadata(path)
        .map(|metadata| metadata.uid() == 0)
        .unwrap_or(false)
}

fn remove_path(path: &str) -> std::io::Result<()> {
    let metadata = std::fs::symlink_metadata(path)?;
    if metadata.is_dir() {
        std::fs::remove_dir_all(path)
    } else {
        std::fs::remove_file(path)
    }
}

/// Fully resolves symlinks and `..`/`.`; falls back to the literal path if the
/// path does not exist (production candidates always exist, having just been scanned).
fn canonical(path: &str) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| PathBuf::from(path))
}

/// Sum of the logical sizes of all regular files at `path`, not following symlinks.
fn logical_size(path: &Path) -> u64 {
    let meta = match std::fs::symlink_metadata(path) {
        Ok(meta) => meta,
        Err(_) => return 0,
    };
    if meta.file_type().is_symlink() {
        return 0;
    }
    if meta.is_file() {
        return meta.len();
    }
    WalkDir::new(path)
        .follow_links(false)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_file())
        .filter_map(|entry| entry.metadata().ok())
        .map(|metadata| metadata.len())
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    fn write_file(path: &Path, byte_count: usize) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, vec![0u8; byte_count]).unwrap();
    }

    #[test]
    fn guard1_refuses_non_safe_tier() {
        let root = tempdir().unwrap();
        let cache = root.path().join("cache");
        write_file(&cache.join("a.bin"), 1024);

        let cleaner = Cleaner::new(vec![root.path().to_string_lossy().into()]);
        let result = cleaner.clean(cache.to_str().unwrap(), Tier::Review);

        assert_eq!(
            result.outcome,
            CleanOutcome::Rejected {
                reason: CleanRejection::NotSafeTier
            }
        );
        assert!(cache.exists(), "rejected path left intact");
    }

    #[test]
    fn deletes_safe_path_and_reports_bytes() {
        let root = tempdir().unwrap();
        let cache = root.path().join("Caches/Yarn");
        write_file(&cache.join("pkg1.bin"), 1000);
        write_file(&cache.join("sub/pkg2.bin"), 2000);

        let cleaner = Cleaner::new(vec![root.path().to_string_lossy().into()]);
        let result = cleaner.clean(cache.to_str().unwrap(), Tier::Safe);

        assert_eq!(
            result.outcome,
            CleanOutcome::Deleted { bytes_freed: 3000 }
        );
        assert!(!cache.exists(), "safe path actually removed");
    }

    #[test]
    fn guard2_refuses_outside_allowed_roots() {
        let root = tempdir().unwrap();
        let elsewhere = tempdir().unwrap();
        let target = elsewhere.path().join("precious");
        write_file(&target.join("data.bin"), 500);

        let cleaner = Cleaner::new(vec![root.path().to_string_lossy().into()]);
        let result = cleaner.clean(target.to_str().unwrap(), Tier::Safe);

        assert_eq!(
            result.outcome,
            CleanOutcome::Rejected {
                reason: CleanRejection::OutsideAllowedRoots
            }
        );
        assert!(target.exists(), "out-of-bounds path left intact");
    }

    #[test]
    fn guard2_refuses_symlink_escape() {
        let root = tempdir().unwrap();
        let outside = tempdir().unwrap();
        write_file(&outside.path().join("data.bin"), 500);
        let link = root.path().join("evil-cache");
        std::os::unix::fs::symlink(outside.path(), &link).unwrap();

        let cleaner = Cleaner::new(vec![root.path().to_string_lossy().into()]);
        let result = cleaner.clean(link.to_str().unwrap(), Tier::Safe);

        assert_eq!(
            result.outcome,
            CleanOutcome::Rejected {
                reason: CleanRejection::SymlinkEscape
            }
        );
        assert!(
            outside.path().join("data.bin").exists(),
            "symlink target left intact"
        );
    }

    #[test]
    fn guard3_refuses_root_owned_system_file() {
        let cleaner = Cleaner::new(vec!["/bin".into()]);
        let result = cleaner.clean("/bin/ls", Tier::Safe);

        assert_eq!(
            result.outcome,
            CleanOutcome::Rejected {
                reason: CleanRejection::SystemOwned
            }
        );
        assert!(Path::new("/bin/ls").exists(), "system file left intact");
    }

    #[test]
    fn guard4_plan_previews_only_deletable_items() {
        let root = tempdir().unwrap();
        let safe_dir = root.path().join("Caches/npm");
        write_file(&safe_dir.join("x.bin"), 1500);
        let review_dir = root.path().join("Documents");
        write_file(&review_dir.join("notes.txt"), 9999);

        let cleaner = Cleaner::new(vec![root.path().to_string_lossy().into()]);
        let plan = cleaner.plan(&[
            CleanCandidate {
                path: safe_dir.to_string_lossy().into(),
                tier: Tier::Safe,
            },
            CleanCandidate {
                path: review_dir.to_string_lossy().into(),
                tier: Tier::Review,
            },
            CleanCandidate {
                path: "/etc/hosts".into(),
                tier: Tier::Safe,
            },
        ]);

        assert_eq!(plan.len(), 1, "only the cleared safe item is previewed");
        assert_eq!(plan[0].path, safe_dir.to_string_lossy());
        assert_eq!(plan[0].estimated_bytes, 1500);
        assert!(safe_dir.exists() && review_dir.exists(), "planning deletes nothing");
    }
}
