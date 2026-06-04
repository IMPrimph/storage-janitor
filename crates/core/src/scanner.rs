use crate::fastwalk;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// A regular file found during a scan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScannedFile {
    pub path: String,
    pub size: u64,
}

/// An immediate child of a directory (file or subdirectory) with its total size.
/// Powers the Explore treemap and its drill-in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChildEntry {
    pub name: String,
    pub path: String,
    pub size: u64,
    pub is_dir: bool,
}

/// Walks a directory tree via `getattrlistbulk` (see [`fastwalk`]), statting many
/// files per syscall and recursing in parallel. Symlinks are not followed, so a
/// link can't inflate or escape the walk. Hidden files are included (caches live
/// under dot-dirs). Sizes are logical (data-fork length).
#[derive(Default)]
pub struct FileScanner;

impl FileScanner {
    pub fn new() -> Self {
        Self
    }

    /// Every regular file under `root`, with its size.
    pub fn scan_files(&self, root: &str) -> Vec<ScannedFile> {
        fastwalk::collect_files(Path::new(root))
            .into_iter()
            .map(|(path, size)| ScannedFile {
                path: path.to_string_lossy().into_owned(),
                size,
            })
            .collect()
    }

    /// Sum of the logical sizes of all regular files under `root`.
    pub fn total_size(&self, root: &str) -> u64 {
        fastwalk::dir_total(Path::new(root))
    }

    /// Immediate children of `root` with their aggregated sizes, largest first.
    pub fn child_sizes(&self, root: &str) -> Vec<ChildEntry> {
        fastwalk::child_sizes(Path::new(root))
            .into_iter()
            .map(|child| ChildEntry {
                name: child.name,
                path: child.path.to_string_lossy().into_owned(),
                size: child.size,
                is_dir: child.is_dir,
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::Path;
    use tempfile::tempdir;

    fn write_file(path: &Path, byte_count: usize) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, vec![0u8; byte_count]).unwrap();
    }

    #[test]
    fn walks_the_whole_nested_tree() {
        let root = tempdir().unwrap();
        write_file(&root.path().join("a.bin"), 1000);
        write_file(&root.path().join("sub/b.bin"), 2000);
        write_file(&root.path().join("sub/deep/c.bin"), 3000);

        let scanner = FileScanner::new();
        assert_eq!(scanner.total_size(root.path().to_str().unwrap()), 6000);
        assert_eq!(scanner.scan_files(root.path().to_str().unwrap()).len(), 3);
    }

    #[test]
    fn child_sizes_buckets_by_immediate_child_largest_first() {
        let root = tempdir().unwrap();
        write_file(&root.path().join("a.bin"), 1000); // file directly in root
        write_file(&root.path().join("sub/b.bin"), 2000); // dir sub = 2500
        write_file(&root.path().join("sub/c.bin"), 500);
        write_file(&root.path().join("deep/e/f.bin"), 300); // dir deep = 300

        let children = FileScanner::new().child_sizes(root.path().to_str().unwrap());

        assert_eq!(children.len(), 3);
        assert_eq!(children[0].name, "sub");
        assert_eq!(children[0].size, 2500);
        assert!(children[0].is_dir);
        assert_eq!(children[1].name, "a.bin");
        assert_eq!(children[1].size, 1000);
        assert!(!children[1].is_dir);
        assert_eq!(children[2].name, "deep");
        assert_eq!(children[2].size, 300);
        assert!(children[2].is_dir);
    }

    // Reference walk via std::fs — must agree with the getattrlistbulk walker.
    fn reference_total(path: &Path) -> u64 {
        let mut total = 0;
        let Ok(entries) = fs::read_dir(path) else {
            return 0;
        };
        for entry in entries.flatten() {
            let Ok(meta) = entry.path().symlink_metadata() else {
                continue;
            };
            if meta.file_type().is_symlink() {
                continue;
            }
            if meta.is_file() {
                total += meta.len();
            } else if meta.is_dir() {
                total += reference_total(&entry.path());
            }
        }
        total
    }

    #[test]
    fn fastwalk_total_matches_a_plain_std_walk() {
        let root = tempdir().unwrap();
        write_file(&root.path().join("a.bin"), 1234);
        write_file(&root.path().join("x/y/z.bin"), 5678);
        write_file(&root.path().join("x/w.bin"), 90);
        write_file(&root.path().join(".hidden/h.bin"), 42);

        let scanner = FileScanner::new();
        assert_eq!(
            scanner.total_size(root.path().to_str().unwrap()),
            reference_total(root.path()),
            "getattrlistbulk total must equal a plain recursive std::fs walk"
        );
    }

    #[test]
    fn does_not_follow_symlinks() {
        let root = tempdir().unwrap();
        let outside = tempdir().unwrap();
        write_file(&root.path().join("real.bin"), 500);
        write_file(&outside.path().join("big.bin"), 999_999);
        std::os::unix::fs::symlink(outside.path(), root.path().join("link")).unwrap();

        let scanner = FileScanner::new();
        assert_eq!(
            scanner.total_size(root.path().to_str().unwrap()),
            500,
            "a symlink out of the tree does not pull in the target's bytes"
        );
    }
}
