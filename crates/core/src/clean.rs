use crate::running::RunningApps;
use crate::tier::Tier;
#[cfg(windows)]
use crate::windows_os::{bytes_on_disk, is_protected as is_root_owned, recycle as move_to_trash};
use serde::{Deserialize, Serialize};
#[cfg(not(windows))]
use std::collections::HashSet;
#[cfg(not(windows))]
use std::os::unix::fs::MetadataExt;
use std::path::{Component, Path, PathBuf};
#[cfg(not(windows))]
use walkdir::WalkDir;

/// Why a removal was refused by one of the Cleaner's guards.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CleanRejection {
    /// Tier doesn't allow this: `Protected` never, `Review` only to the Trash.
    NotSafeTier,
    /// Path lies outside every allowed root.
    OutsideAllowedRoots,
    /// Path (or a symlink in it) resolves outside the allowed roots.
    SymlinkEscape,
    /// Path is owned by root / is a system file.
    SystemOwned,
    /// The app that owns it is running; removing it now could break that app.
    AppRunning,
    /// Asked to move to the Trash, but no Trash folder is configured.
    NoTrash,
}

/// How an item leaves the disk.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Disposal {
    /// Gone immediately. Only for `Safe` items (they rebuild themselves).
    Delete,
    /// Moved to the Trash: restorable until emptied, frees space only then.
    Trash,
}

/// Outcome of attempting to clean a single path.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum CleanOutcome {
    Deleted { bytes_freed: u64 },
    Trashed { bytes: u64 },
    Uninstalled,
    Rejected { reason: CleanRejection },
    /// Removal stopped part-way. `bytes_freed` is what was already gone by then
    /// (0 when nothing was): deleting a folder removes files as it goes.
    Failed { message: String, bytes_freed: u64 },
}

/// Result of cleaning one path — recorded in the audit log.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanResult {
    pub path: String,
    pub outcome: CleanOutcome,
}

/// The single chokepoint every removal goes through, behind five independent
/// guards: tier, containment, symlink escape, system ownership, and the owning
/// app not running. `Safe` items may be deleted; `Review` items may only be
/// moved to the Trash; `Protected` items are never touched.
pub struct Cleaner {
    allowed_roots: Vec<PathBuf>,
    trash: Option<PathBuf>,
    running: RunningApps,
    #[cfg(windows)]
    drive: Option<crate::volume::Drive>,
}

impl Cleaner {
    /// `allowed_roots`: directories removals must stay within (e.g. the user's
    /// home). Stored fully canonicalized; a root that can't be resolved allows nothing.
    pub fn new(allowed_roots: Vec<String>) -> Self {
        let allowed_roots = allowed_roots.iter().filter_map(|root| canonical(root)).collect();
        Self {
            allowed_roots,
            trash: None,
            running: RunningApps::default(),
            #[cfg(windows)]
            drive: None,
        }
    }

    #[cfg(windows)]
    pub fn on_drive(mut self, drive: crate::volume::Drive) -> Self {
        self.drive = Some(drive);
        self
    }

    #[cfg(windows)]
    fn resolve(&self, path: &str) -> Option<PathBuf> {
        match &self.drive {
            Some(drive) if drive.mounted() => crate::windows_os::native_on(&drive.root, path),
            Some(_) => None,
            None => crate::windows_os::native(path),
        }
    }

    /// Where `Disposal::Trash` moves things (the user's `~/.Trash`).
    pub fn with_trash(mut self, trash: impl Into<PathBuf>) -> Self {
        self.trash = Some(trash.into());
        self
    }

    /// Apps running now; their files are refused (guard 5).
    pub fn with_running_apps(mut self, running: RunningApps) -> Self {
        self.running = running;
        self
    }

    #[cfg(windows)]
    pub fn app_rejection(&self, app: &crate::apps::InstalledApp) -> Option<CleanRejection> {
        if app.needs_admin || !self.drive.as_ref().is_some_and(|drive| drive.mounted()) {
            return Some(CleanRejection::NotSafeTier);
        }
        let hints: Vec<_> = app.bundle_id.iter().cloned().collect();
        self.running.owner_of(&app.path, &hints).map(|_| CleanRejection::AppRunning)
    }

    /// Runs every guard without touching the filesystem. `None` means cleared.
    /// `owner_hints` are bundle ids known to own `path` (from the knowledge base).
    pub fn rejection(&self, path: &str, tier: Tier, disposal: Disposal, owner_hints: &[String]) -> Option<CleanRejection> {
        // Guard 1 — tier gate: delete only what rebuilds itself; anything the user
        // might miss can only go to the Trash; protected things never move.
        let allowed = match (tier, disposal) {
            (Tier::Safe, _) | (Tier::Review, Disposal::Trash) => true,
            (Tier::Review, Disposal::Delete) | (Tier::Protected, _) => false,
        };
        if !allowed {
            return Some(CleanRejection::NotSafeTier);
        }
        if disposal == Disposal::Trash && self.trash.is_none() {
            return Some(CleanRejection::NoTrash);
        }

        // Guards 2 and 3 — containment and symlink escape: the resolved path must be strictly inside an
        // allowed root (never the root itself). If the parent is inside a root but
        // the resolved path is not, a symlink is escaping; otherwise the path is
        // simply out of bounds. A path that can't be resolved is out of bounds.
        #[cfg(windows)]
        let native = self.resolve(path);
        #[cfg(windows)]
        let Some(path) = native.as_ref().and_then(|p| p.to_str()) else {
            return Some(CleanRejection::OutsideAllowedRoots);
        };
        let Some(resolved) = canonical(path) else {
            return Some(CleanRejection::OutsideAllowedRoots);
        };
        if !self.is_inside_allowed_root(&resolved) {
            let parent_inside = Path::new(path)
                .parent()
                .and_then(|parent| canonical(&parent.to_string_lossy()))
                .is_some_and(|parent| self.allowed_roots.iter().any(|root| parent.starts_with(root)));
            return Some(if parent_inside {
                CleanRejection::SymlinkEscape
            } else {
                CleanRejection::OutsideAllowedRoots
            });
        }

        // Guard 4 — ownership: never touch root/system-owned files, even inside
        // an allowed root, rather than relying on the OS permission error alone.
        if is_root_owned(path) {
            return Some(CleanRejection::SystemOwned);
        }

        // Guard 5 — the owning app must not be running.
        if self.running.owner_of(path, owner_hints).is_some() {
            return Some(CleanRejection::AppRunning);
        }

        None
    }

    pub fn clean(&self, path: &str, tier: Tier, disposal: Disposal, owner_hints: &[String]) -> CleanResult {
        if let Some(reason) = self.rejection(path, tier, disposal, owner_hints) {
            return CleanResult {
                path: path.to_string(),
                outcome: CleanOutcome::Rejected { reason },
            };
        }

        let reported_path = path.to_string();
        #[cfg(windows)]
        let Some(native) = self.resolve(path) else {
            return CleanResult { path: reported_path, outcome: CleanOutcome::Rejected { reason: CleanRejection::OutsideAllowedRoots } };
        };
        #[cfg(windows)]
        let path = native.to_str().expect("validated by rejection");
        let bytes = bytes_on_disk(Path::new(path));
        let removed = match (disposal, &self.trash) {
            (Disposal::Trash, Some(trash)) => move_to_trash(Path::new(path), trash).map(|_| CleanOutcome::Trashed { bytes }),
            _ => remove_path(path).map(|_| CleanOutcome::Deleted { bytes_freed: bytes }),
        };
        CleanResult {
            path: reported_path,
            // A folder delete that fails half-way has already removed some files:
            // measure what is left so the record says what actually went.
            outcome: removed.unwrap_or_else(|removal_error| CleanOutcome::Failed {
                message: removal_error.to_string(),
                bytes_freed: bytes.saturating_sub(bytes_on_disk(Path::new(path))),
            }),
        }
    }

    fn is_inside_allowed_root(&self, path: &Path) -> bool {
        self.allowed_roots
            .iter()
            .any(|root| path != root && path.starts_with(root))
    }
}

/// Moves `path` into `trash`, naming it like Finder does on a clash ("name 2.ext").
/// Uses an exclusive rename: without Full Disk Access we can't see inside the
/// Trash, so a clash is only discovered by the rename failing — never by
/// overwriting what's already there.
/// ponytail: a plain rename, so Finder's "Put Back" isn't available; switch to
/// NSFileManager.trashItem if users ask for it.
#[cfg(not(windows))]
fn move_to_trash(path: &Path, trash: &Path) -> std::io::Result<PathBuf> {
    use std::os::unix::ffi::OsStrExt;
    std::fs::create_dir_all(trash)?;
    let file_name = path
        .file_name()
        .ok_or_else(|| std::io::Error::other("nothing to move"))?;
    let original = Path::new(file_name);
    let stem = original.file_stem().unwrap_or(file_name).to_string_lossy();
    let extension = original
        .extension()
        .map(|extension| format!(".{}", extension.to_string_lossy()))
        .unwrap_or_default();
    let source = std::ffi::CString::new(path.as_os_str().as_bytes())?;
    for copy_number in 1..=999 {
        let destination = if copy_number == 1 {
            trash.join(file_name)
        } else {
            trash.join(format!("{stem} {copy_number}{extension}"))
        };
        let target = std::ffi::CString::new(destination.as_os_str().as_bytes())?;
        // SAFETY: both arguments are valid NUL-terminated paths for the duration of the call.
        let status = unsafe { libc::renamex_np(source.as_ptr(), target.as_ptr(), libc::RENAME_EXCL) };
        if status == 0 {
            return Ok(destination);
        }
        let rename_error = std::io::Error::last_os_error();
        if rename_error.kind() != std::io::ErrorKind::AlreadyExists {
            return Err(rename_error);
        }
    }
    Err(std::io::Error::other("too many items with this name in the Trash"))
}

#[cfg(not(windows))]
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

/// Fully resolves symlinks. Fails closed: a path with a `..` component is refused
/// outright, and one that can't be resolved (a dangling symlink, a missing file) is
/// placed by its resolved parent, so it can never pass containment on its spelling.
fn canonical(path: &str) -> Option<PathBuf> {
    let path = Path::new(path);
    if path.components().any(|component| component == Component::ParentDir) {
        return None;
    }
    std::fs::canonicalize(path)
        .ok()
        .or_else(|| Some(std::fs::canonicalize(path.parent()?).ok()?.join(path.file_name()?)))
}

/// Bytes on disk of everything at `path` (allocated blocks, as the scan counts them),
/// not following symlinks; a file with several hard links inside counts once.
/// 0 if nothing is there.
#[cfg(not(windows))]
fn bytes_on_disk(path: &Path) -> u64 {
    let mut counted_links: HashSet<(u64, u64)> = HashSet::new();
    WalkDir::new(path)
        .follow_links(false)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|entry| !entry.file_type().is_dir())
        .filter_map(|entry| entry.metadata().ok())
        .filter(|metadata| metadata.nlink() <= 1 || counted_links.insert((metadata.dev(), metadata.ino())))
        .map(|metadata| metadata.blocks() * 512)
        .sum()
}

#[cfg(all(test, not(windows)))]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    fn write_file(path: &Path, byte_count: usize) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, vec![0u8; byte_count]).unwrap();
    }

    /// Bytes the file system allocated for one file.
    fn allocated(path: &Path) -> u64 {
        fs::symlink_metadata(path).unwrap().blocks() * 512
    }

    #[test]
    fn guard1_refuses_non_safe_tier() {
        let root = tempdir().unwrap();
        let cache = root.path().join("cache");
        write_file(&cache.join("a.bin"), 1024);

        let cleaner = Cleaner::new(vec![root.path().to_string_lossy().into()]);
        let result = cleaner.clean(cache.to_str().unwrap(), Tier::Review, Disposal::Delete, &[]);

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
        let on_disk = allocated(&cache.join("pkg1.bin")) + allocated(&cache.join("sub/pkg2.bin"));

        let cleaner = Cleaner::new(vec![root.path().to_string_lossy().into()]);
        let result = cleaner.clean(cache.to_str().unwrap(), Tier::Safe, Disposal::Delete, &[]);

        assert_eq!(result.outcome, CleanOutcome::Deleted { bytes_freed: on_disk });
        assert!(!cache.exists(), "safe path actually removed");
    }

    #[test]
    fn reports_bytes_on_disk_not_logical_size() {
        let root = tempdir().unwrap();
        let cache = root.path().join("Caches/Disk");
        write_file(&cache.join("data.bin"), 100_000);
        fs::hard_link(cache.join("data.bin"), cache.join("same-data.bin")).unwrap();
        let sparse = fs::File::create(cache.join("sparse.img")).unwrap();
        sparse.set_len(5_000_000_000).unwrap();
        let on_disk = allocated(&cache.join("data.bin")) + allocated(&cache.join("sparse.img"));
        assert!(on_disk < 1_000_000, "the sparse file takes almost nothing on disk");

        let cleaner = Cleaner::new(vec![root.path().to_string_lossy().into()]);
        let result = cleaner.clean(cache.to_str().unwrap(), Tier::Safe, Disposal::Delete, &[]);

        assert_eq!(result.outcome, CleanOutcome::Deleted { bytes_freed: on_disk }, "a hard-linked file counts once");
    }

    #[test]
    fn a_delete_that_fails_part_way_reports_what_went() {
        use std::os::unix::fs::PermissionsExt;
        let root = tempdir().unwrap();
        let cache = root.path().join("Caches/Half");
        for number in 0..8 {
            write_file(&cache.join(format!("free-{number}.bin")), 50_000);
        }
        let locked = cache.join("locked");
        write_file(&locked.join("stuck.bin"), 50_000);
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o555)).unwrap();
        let before = bytes_on_disk(&cache);

        let cleaner = Cleaner::new(vec![root.path().to_string_lossy().into()]);
        let result = cleaner.clean(cache.to_str().unwrap(), Tier::Safe, Disposal::Delete, &[]);
        let remaining = bytes_on_disk(&cache);
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();

        assert!(locked.join("stuck.bin").exists(), "the file in the read-only folder could not go");
        match result.outcome {
            // How many files went before the failure depends on directory order.
            CleanOutcome::Failed { bytes_freed, .. } => assert_eq!(bytes_freed, before - remaining),
            other => panic!("expected a failure, got {other:?}"),
        }
    }

    #[test]
    fn outcomes_serialise_with_camel_case_fields() {
        let failed = CleanOutcome::Failed { message: "busy".into(), bytes_freed: 7 };
        assert_eq!(serde_json::to_string(&failed).unwrap(), r#"{"status":"failed","message":"busy","bytesFreed":7}"#);
        let deleted = CleanOutcome::Deleted { bytes_freed: 7 };
        assert_eq!(serde_json::to_string(&deleted).unwrap(), r#"{"status":"deleted","bytesFreed":7}"#);
    }

    #[test]
    fn guard2_refuses_the_allowed_root_itself() {
        let root = tempdir().unwrap();
        write_file(&root.path().join("Documents/thesis.pdf"), 100);
        let cleaner = Cleaner::new(vec![root.path().to_string_lossy().into()]);
        let result = cleaner.clean(root.path().to_str().unwrap(), Tier::Safe, Disposal::Delete, &[]);
        assert_eq!(result.outcome, CleanOutcome::Rejected { reason: CleanRejection::OutsideAllowedRoots });
        assert!(root.path().join("Documents/thesis.pdf").exists(), "the root is left intact");
    }

    #[test]
    fn guard2_refuses_paths_with_parent_components_and_unresolvable_paths_outside() {
        let root = tempdir().unwrap();
        let outside = tempdir().unwrap();
        fs::create_dir_all(root.path().join("Caches")).unwrap();
        let dangling = outside.path().join("dangling");
        std::os::unix::fs::symlink(outside.path().join("missing"), &dangling).unwrap();
        let cleaner = Cleaner::new(vec![root.path().to_string_lossy().into()]);
        let outside_name = outside.path().file_name().unwrap().to_string_lossy().into_owned();

        // Spelled as if inside the root; `..` walks out of it to the dangling link.
        let through_parent = format!("{}/../{outside_name}/dangling", root.path().display());
        let inside_with_parent = format!("{}/Caches/../Caches", root.path().display());
        for path in [through_parent.as_str(), inside_with_parent.as_str(), dangling.to_str().unwrap()] {
            let result = cleaner.clean(path, Tier::Safe, Disposal::Delete, &[]);
            assert_eq!(result.outcome, CleanOutcome::Rejected { reason: CleanRejection::OutsideAllowedRoots }, "{path}");
        }
        assert!(dangling.symlink_metadata().is_ok(), "the link outside the root is left intact");
        assert!(root.path().join("Caches").exists());
    }

    #[test]
    fn guard2_refuses_outside_allowed_roots() {
        let root = tempdir().unwrap();
        let elsewhere = tempdir().unwrap();
        let target = elsewhere.path().join("precious");
        write_file(&target.join("data.bin"), 500);

        let cleaner = Cleaner::new(vec![root.path().to_string_lossy().into()]);
        let result = cleaner.clean(target.to_str().unwrap(), Tier::Safe, Disposal::Delete, &[]);

        assert_eq!(
            result.outcome,
            CleanOutcome::Rejected {
                reason: CleanRejection::OutsideAllowedRoots
            }
        );
        assert!(target.exists(), "out-of-bounds path left intact");
    }

    #[test]
    fn guard3_refuses_symlink_escape() {
        let root = tempdir().unwrap();
        let outside = tempdir().unwrap();
        write_file(&outside.path().join("data.bin"), 500);
        let link = root.path().join("evil-cache");
        std::os::unix::fs::symlink(outside.path(), &link).unwrap();

        let cleaner = Cleaner::new(vec![root.path().to_string_lossy().into()]);
        let result = cleaner.clean(link.to_str().unwrap(), Tier::Safe, Disposal::Delete, &[]);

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
    fn guard4_refuses_root_owned_system_file() {
        let cleaner = Cleaner::new(vec!["/bin".into()]);
        let result = cleaner.clean("/bin/ls", Tier::Safe, Disposal::Delete, &[]);

        assert_eq!(
            result.outcome,
            CleanOutcome::Rejected {
                reason: CleanRejection::SystemOwned
            }
        );
        assert!(Path::new("/bin/ls").exists(), "system file left intact");
    }

    #[test]
    fn review_items_can_only_go_to_the_trash() {
        let root = tempdir().unwrap();
        let backup = root.path().join("Backup/iPhone");
        write_file(&backup.join("Manifest.db"), 700);
        let trash = root.path().join(".Trash");
        let cleaner = Cleaner::new(vec![root.path().to_string_lossy().into()]).with_trash(&trash);

        let refused = cleaner.clean(backup.to_str().unwrap(), Tier::Review, Disposal::Delete, &[]);
        assert_eq!(refused.outcome, CleanOutcome::Rejected { reason: CleanRejection::NotSafeTier });
        assert!(backup.exists());

        let on_disk = allocated(&backup.join("Manifest.db"));
        let trashed = cleaner.clean(backup.to_str().unwrap(), Tier::Review, Disposal::Trash, &[]);
        assert_eq!(trashed.outcome, CleanOutcome::Trashed { bytes: on_disk });
        assert!(!backup.exists());
        assert!(trash.join("iPhone/Manifest.db").exists(), "restorable from the Trash");
    }

    #[test]
    fn protected_items_never_move() {
        let root = tempdir().unwrap();
        let data = root.path().join("Application Support/App");
        write_file(&data.join("db.sqlite"), 100);
        let cleaner = Cleaner::new(vec![root.path().to_string_lossy().into()]).with_trash(root.path().join(".Trash"));
        let result = cleaner.clean(data.to_str().unwrap(), Tier::Protected, Disposal::Trash, &[]);
        assert_eq!(result.outcome, CleanOutcome::Rejected { reason: CleanRejection::NotSafeTier });
        assert!(data.exists());
    }

    #[test]
    fn trash_name_clash_gets_a_number_like_finder() {
        let root = tempdir().unwrap();
        let trash = root.path().join(".Trash");
        write_file(&trash.join("setup.dmg"), 1);
        write_file(&root.path().join("Downloads/setup.dmg"), 10);
        let cleaner = Cleaner::new(vec![root.path().to_string_lossy().into()]).with_trash(&trash);
        let path = root.path().join("Downloads/setup.dmg");
        cleaner.clean(path.to_str().unwrap(), Tier::Review, Disposal::Trash, &[]);
        assert!(trash.join("setup 2.dmg").exists());
        assert!(trash.join("setup.dmg").exists(), "the earlier item is untouched");
    }

    #[test]
    fn guard5_refuses_while_the_owning_app_runs() {
        let root = tempdir().unwrap();
        let cache = root.path().join("Library/Caches/com.spotify.client");
        write_file(&cache.join("data"), 100);
        let running = RunningApps::from_lsappinfo(" 3) \"Spotify\" ASN:0x0-0x1:\n    bundleID=\"com.spotify.client\"\n");
        let cleaner = Cleaner::new(vec![root.path().to_string_lossy().into()]).with_running_apps(running);
        let result = cleaner.clean(cache.to_str().unwrap(), Tier::Safe, Disposal::Delete, &[]);
        assert_eq!(result.outcome, CleanOutcome::Rejected { reason: CleanRejection::AppRunning });
        assert!(cache.exists());
    }
}
