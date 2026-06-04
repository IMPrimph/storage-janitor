use jwalk::WalkDirGeneric;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// A regular file found during a scan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScannedFile {
    pub path: String,
    pub size: u64,
}

/// Walks a directory tree with `jwalk`, statting files **in parallel** across a
/// thread pool — essential when a single cache (npm, Puppeteer) holds hundreds of
/// thousands of files. Symlinks are not followed, so a link can't inflate or
/// escape the walk. Hidden files are included (caches live under dot-dirs).
#[derive(Default)]
pub struct FileScanner;

impl FileScanner {
    pub fn new() -> Self {
        Self
    }

    /// Every regular file under `root`, with its size.
    pub fn scan_files(&self, root: &str) -> Vec<ScannedFile> {
        Self::walk_sizes(root)
            .map(|(path, size)| ScannedFile {
                path: path.to_string_lossy().into_owned(),
                size,
            })
            .collect()
    }

    /// Sum of the logical sizes of all regular files under `root`.
    pub fn total_size(&self, root: &str) -> u64 {
        Self::walk_sizes(root).map(|(_, size)| size).sum()
    }

    /// Parallel walk that stats each file inside `process_read_dir` (run on
    /// jwalk's thread pool), stashing the size in `client_state`.
    fn walk_sizes(root: &str) -> impl Iterator<Item = (PathBuf, u64)> {
        WalkDirGeneric::<((), u64)>::new(root)
            .skip_hidden(false)
            .process_read_dir(|_depth, _path, _read_state, children| {
                for child in children.iter_mut().flatten() {
                    if child.file_type.is_file() {
                        if let Ok(metadata) = child.metadata() {
                            child.client_state = metadata.len();
                        }
                    }
                }
            })
            .into_iter()
            .filter_map(Result::ok)
            .filter(|entry| entry.file_type.is_file())
            .map(|entry| (entry.path(), entry.client_state))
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
