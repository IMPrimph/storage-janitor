//! One-pass scan that builds the whole folder tree in memory, so every view
//! (breakdown, treemap drill-in, largest items) reads the tree instead of
//! re-walking the disk. Sizes are bytes on disk (allocated), with hard-linked
//! files counted once; folders that can't be listed are counted, not hidden.

use crate::fastwalk::{self, Entry};
use rayon::prelude::*;
use serde::Serialize;
use std::collections::HashSet;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;

/// Files at least this big get their own node; smaller ones roll into one
/// `SmallFiles` node per folder, keeping the tree to ~folders + big files.
pub const LEAF_THRESHOLD: u64 = 1 << 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum NodeKind {
    Folder,
    File,
    SmallFiles,
}

/// One folder, big file, or a folder's rolled-up small files. Kept compact
/// (boxed name and children) because a full disk has ~1M of these.
#[derive(Debug, Clone)]
pub struct Node {
    pub name: Box<str>,
    pub kind: NodeKind,
    /// Bytes on disk for the whole subtree (hard links once; clones once).
    pub size: u64,
    pub file_count: u64,
    /// Folders in this subtree that couldn't be listed (e.g. permission denied).
    pub unreadable: u64,
    /// Files: last modified, Unix seconds. Folders and small-file rollups: 0.
    pub modified: i64,
    /// Largest first.
    pub children: Box<[Node]>,
}

impl Node {
    fn leaf(name: impl Into<Box<str>>, kind: NodeKind, size: u64, file_count: u64) -> Self {
        Self {
            name: name.into(),
            kind,
            size,
            file_count,
            unreadable: 0,
            modified: 0,
            children: Box::default(),
        }
    }

    /// The descendant at `relative` ("a/b/c", relative to this node), if any.
    pub fn find(&self, relative: &str) -> Option<&Node> {
        relative
            .split('/')
            .filter(|part| !part.is_empty())
            .try_fold(self, |node, part| {
                node.children
                    .iter()
                    .find(|child| child.kind != NodeKind::SmallFiles && &*child.name == part)
            })
    }
}

/// Live counters the UI can poll while a scan runs; set `cancelled` to stop early.
#[derive(Default)]
pub struct ScanProgress {
    pub files: AtomicU64,
    pub bytes: AtomicU64,
    pub cancelled: AtomicBool,
    /// The area being read now (a top-level folder, or a folder in someone's home).
    pub current: Mutex<String>,
    /// Areas finished so far, with their size — shown while the scan continues.
    pub finished: Mutex<Vec<(String, u64)>>,
}

impl ScanProgress {
    fn entering(&self, area: &str) {
        if let Ok(mut current) = self.current.lock() {
            *current = area.to_string();
        }
    }

    fn finished_area(&self, area: &str, bytes: u64) {
        if let Ok(mut finished) = self.finished.lock() {
            finished.push((area.to_string(), bytes));
        }
    }
}

/// Folders worth announcing while scanning: top-level ones (`/Applications`) and
/// those directly inside a home folder (`/Users/you/Documents`). Depth 2 is a home itself.
fn is_area(path: &Path, depth: usize) -> bool {
    let in_a_home = || path.ancestors().nth(2).and_then(Path::file_name).is_some_and(|name| name == "Users");
    depth == 1 || (depth == 3 && in_a_home())
}

/// What a folder's rolled-up small files are called in a list: "1 small file", "9 small files".
pub fn small_files_name(file_count: u64) -> String {
    format!("{file_count} small file{}", if file_count == 1 { "" } else { "s" })
}

/// Inodes of multi-linked files already counted, sharded to keep lock contention low.
struct SeenLinks([Mutex<HashSet<u64>>; 64]);

impl SeenLinks {
    fn new() -> Self {
        Self(std::array::from_fn(|_| Mutex::default()))
    }

    fn first_sighting(&self, file_id: u64) -> bool {
        let shard = &self.0[(file_id >> 8) as usize % self.0.len()];
        shard.lock().map(|mut seen| seen.insert(file_id)).unwrap_or(true)
    }
}

/// Files already counted, so each byte is counted once: hard links by inode,
/// APFS clones by clone id.
struct Seen {
    links: SeenLinks,
    clones: SeenLinks,
}

/// Scans `root` into a tree. Does not follow symlinks or cross into other
/// mounted volumes. Cancelling returns a partial tree.
pub fn scan(root: &Path, progress: &ScanProgress) -> Node {
    let seen = Seen {
        links: SeenLinks::new(),
        clones: SeenLinks::new(),
    };
    scan_folder(root, root.to_string_lossy().into_owned(), 0, progress, &seen)
}

/// Bytes a file adds to the total: the first copy of any data counts in full; a hard
/// link or an APFS clone of data already counted adds nothing.
/// ponytail: a clone edited after copying has some private blocks we don't count; per-file
/// ATTR_CMNEXT_PRIVATESIZE would fix it but doubled scan time (+10 s on 4M files) for 0.03 GB here.
fn counted_size(entry: &Entry, seen: &Seen) -> u64 {
    let repeat_link = entry.link_count > 1 && !seen.links.first_sighting(entry.file_id);
    let repeat_clone = entry.may_share_blocks && entry.clone_id != 0 && !seen.clones.first_sighting(entry.clone_id);
    if repeat_link || repeat_clone {
        0
    } else {
        entry.alloc_size
    }
}

fn scan_folder(path: &Path, name: String, depth: usize, progress: &ScanProgress, seen: &Seen) -> Node {
    if is_area(path, depth) {
        progress.entering(&name);
    }
    let mut folder = Node::leaf(name, NodeKind::Folder, 0, 0);
    if progress.cancelled.load(Ordering::Relaxed) {
        return folder;
    }
    let Some(listing) = fastwalk::read_dir(path) else {
        folder.unreadable = 1;
        return folder;
    };
    // Reading stopped part-way: what was read still counts, and the folder is reported as not fully read.
    folder.unreadable = u64::from(!listing.complete);

    let mut subfolders: Vec<Entry> = Vec::new();
    let mut children: Vec<Node> = Vec::new();
    let mut small_bytes = 0u64;
    let mut small_count = 0u64;
    let mut direct_bytes = 0u64;
    let mut direct_count = 0u64;
    for entry in listing.entries {
        if entry.is_dir {
            if !entry.is_mount_point {
                subfolders.push(entry);
            }
            continue;
        }
        let size = counted_size(&entry, seen);
        direct_bytes += size;
        direct_count += 1;
        if size >= LEAF_THRESHOLD {
            let mut file = Node::leaf(entry.name, NodeKind::File, size, 1);
            file.modified = entry.modified;
            children.push(file);
        } else {
            small_bytes += size;
            small_count += 1;
        }
    }
    progress.files.fetch_add(direct_count, Ordering::Relaxed);
    progress.bytes.fetch_add(direct_bytes, Ordering::Relaxed);

    let scanned: Vec<Node> = subfolders
        .into_par_iter()
        .map(|entry| {
            let child_path = path.join(&entry.name);
            scan_folder(&child_path, entry.name, depth + 1, progress, seen)
        })
        .collect();
    children.extend(scanned);
    if small_count > 0 {
        children.push(Node::leaf("", NodeKind::SmallFiles, small_bytes, small_count));
    }

    for child in &children {
        folder.size += child.size;
        folder.file_count += child.file_count;
        folder.unreadable += child.unreadable;
    }
    children.sort_by_key(|child| std::cmp::Reverse(child.size));
    folder.children = children.into_boxed_slice();
    // "Users" and each home are containers, not areas: their insides are announced instead.
    if is_area(path, depth) && &*folder.name != "Users" {
        progress.finished_area(&folder.name, folder.size);
    }
    folder
}

#[cfg(all(test, not(windows)))]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    use tempfile::tempdir;

    fn write_file(path: &Path, byte_count: usize) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, vec![1u8; byte_count]).unwrap();
    }

    fn scan_path(path: &Path) -> Node {
        scan(path, &ScanProgress::default())
    }

    /// Reference: bytes on disk via lstat, hard links counted once.
    fn reference_total(path: &Path, seen: &mut HashSet<u64>) -> u64 {
        let mut total = 0;
        for entry in fs::read_dir(path).unwrap().flatten() {
            let meta = entry.path().symlink_metadata().unwrap();
            if meta.is_file() && (meta.nlink() == 1 || seen.insert(meta.ino())) {
                total += meta.blocks() * 512;
            } else if meta.is_dir() {
                total += reference_total(&entry.path(), seen);
            }
        }
        total
    }

    #[test]
    fn total_matches_an_lstat_walk_of_bytes_on_disk() {
        let root = tempdir().unwrap();
        write_file(&root.path().join("a.bin"), 1234);
        write_file(&root.path().join("x/y/z.bin"), 3 << 20);
        write_file(&root.path().join(".hidden/h.bin"), 42);
        let tree = scan_path(root.path());
        assert_eq!(tree.size, reference_total(root.path(), &mut HashSet::new()));
        assert_eq!(tree.file_count, 3);
    }

    #[test]
    fn hard_linked_file_is_counted_once() {
        let root = tempdir().unwrap();
        write_file(&root.path().join("cache/blob.bin"), 2 << 20);
        fs::create_dir_all(root.path().join("project")).unwrap();
        fs::hard_link(
            root.path().join("cache/blob.bin"),
            root.path().join("project/blob.bin"),
        )
        .unwrap();
        let single = fs::metadata(root.path().join("cache/blob.bin")).unwrap().blocks() * 512;
        assert_eq!(scan_path(root.path()).size, single, "two links, one file's worth of bytes");
    }

    #[test]
    fn big_files_are_leaves_and_small_files_roll_up() {
        let root = tempdir().unwrap();
        write_file(&root.path().join("movie.mov"), 2 << 20);
        write_file(&root.path().join("note1.txt"), 10);
        write_file(&root.path().join("note2.txt"), 10);
        let tree = scan_path(root.path());
        assert_eq!(tree.children.len(), 2);
        assert_eq!(tree.children[0].kind, NodeKind::File);
        assert_eq!(&*tree.children[0].name, "movie.mov");
        assert_eq!(tree.children[1].kind, NodeKind::SmallFiles);
        assert_eq!(tree.children[1].file_count, 2);
    }

    #[test]
    fn children_are_sorted_largest_first_and_findable() {
        let root = tempdir().unwrap();
        write_file(&root.path().join("small/a.bin"), 100);
        write_file(&root.path().join("big/deep/b.bin"), 3 << 20);
        let tree = scan_path(root.path());
        assert_eq!(&*tree.children[0].name, "big");
        let deep = tree.find("big/deep").expect("nested folder found");
        assert_eq!(deep.file_count, 1);
        assert!(tree.find("big/missing").is_none());
    }

    #[test]
    fn unreadable_folder_is_counted_not_hidden() {
        let root = tempdir().unwrap();
        let locked = root.path().join("locked");
        write_file(&locked.join("secret.bin"), 100);
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
        let tree = scan_path(root.path());
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(tree.unreadable, 1);
        assert_eq!(tree.find("locked").unwrap().unreadable, 1);
    }

    #[test]
    fn a_readable_folder_lists_completely() {
        let root = tempdir().unwrap();
        for number in 0..3000 {
            write_file(&root.path().join(format!("file-{number}")), 1);
        }
        let listing = fastwalk::read_dir(root.path()).unwrap();
        assert!(listing.complete);
        assert_eq!(listing.entries.len(), 3000, "more than one read's worth of entries");
        assert_eq!(scan_path(root.path()).unreadable, 0);
    }

    #[test]
    fn symlinks_are_not_followed() {
        let root = tempdir().unwrap();
        let outside = tempdir().unwrap();
        write_file(&outside.path().join("big.bin"), 4 << 20);
        std::os::unix::fs::symlink(outside.path(), root.path().join("link")).unwrap();
        assert_eq!(scan_path(root.path()).size, 0);
    }

    #[test]
    fn apfs_clones_are_counted_once() {
        let root = tempdir().unwrap();
        write_file(&root.path().join("original.bin"), 4 << 20);
        let clone = std::process::Command::new("/bin/cp")
            .arg("-c")
            .arg(root.path().join("original.bin"))
            .arg(root.path().join("copy.bin"))
            .status()
            .unwrap();
        assert!(clone.success(), "cp -c makes an APFS clone");
        let one_file = fs::metadata(root.path().join("original.bin")).unwrap().blocks() * 512;
        let tree = scan_path(root.path());
        assert!(tree.size < one_file + (1 << 20), "clone shares its blocks: {} vs {one_file}", tree.size);
        assert_eq!(tree.file_count, 2);
    }

    #[test]
    fn big_files_carry_their_modified_time() {
        let root = tempdir().unwrap();
        write_file(&root.path().join("movie.mov"), 2 << 20);
        let tree = scan_path(root.path());
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64;
        assert!((now - tree.children[0].modified).abs() < 120, "modified time is read");
    }

    #[test]
    fn reports_areas_as_they_finish() {
        let root = tempdir().unwrap();
        write_file(&root.path().join("Applications/Big.app/binary"), 3 << 20);
        write_file(&root.path().join("Users/test/Documents/file.bin"), 2 << 20);
        let progress = ScanProgress::default();
        scan(root.path(), &progress);
        let finished: Vec<String> = progress.finished.lock().unwrap().iter().map(|(name, _)| name.clone()).collect();
        assert!(finished.contains(&"Applications".to_string()), "{finished:?}");
        assert!(finished.contains(&"Documents".to_string()), "{finished:?}");
        assert!(!finished.contains(&"Users".to_string()), "a container, not an area");
    }

    #[test]
    fn a_folder_three_levels_down_outside_a_home_is_not_an_area() {
        let root = tempdir().unwrap();
        write_file(&root.path().join("Applications/Big.app/Contents/binary"), 3 << 20);
        write_file(&root.path().join("Users/test/Documents/file.bin"), 2 << 20);
        let progress = ScanProgress::default();
        scan(root.path(), &progress);
        let finished: Vec<String> = progress.finished.lock().unwrap().iter().map(|(name, _)| name.clone()).collect();
        assert!(!finished.contains(&"Contents".to_string()), "the inside of an app is not an area: {finished:?}");
        assert!(finished.contains(&"Documents".to_string()), "{finished:?}");
    }

    #[test]
    fn cancelled_scan_stops_early() {
        let root = tempdir().unwrap();
        write_file(&root.path().join("a/b.bin"), 1000);
        let progress = ScanProgress::default();
        progress.cancelled.store(true, Ordering::Relaxed);
        assert_eq!(scan(root.path(), &progress).size, 0);
    }
}
