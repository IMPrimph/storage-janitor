//! Full Disk Access detection. macOS gives no API for it, so we try to list
//! folders it protects: permission denied means not granted.

use std::io::ErrorKind;
use std::path::Path;

/// Folders under `~` that only a Full Disk Access app can list.
const PROTECTED_PROBES: [&str; 4] = [
    "Library/Mail",
    "Library/Safari",
    "Library/Messages",
    "Library/Containers/com.apple.stocks",
];

/// `Some(true)` granted, `Some(false)` denied, `None` when no probe folder exists to tell.
pub fn full_disk_access(home: &Path) -> Option<bool> {
    for probe in PROTECTED_PROBES {
        match std::fs::read_dir(home.join(probe)) {
            Ok(_) => return Some(true),
            Err(error) if error.kind() == ErrorKind::PermissionDenied => return Some(false),
            Err(_) => continue, // not present on this Mac; try the next one
        }
    }
    None
}

#[cfg(all(test, not(windows)))]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use tempfile::tempdir;

    #[test]
    fn readable_probe_means_granted() {
        let home = tempdir().unwrap();
        fs::create_dir_all(home.path().join("Library/Mail")).unwrap();
        assert_eq!(full_disk_access(home.path()), Some(true));
    }

    #[test]
    fn denied_probe_means_not_granted() {
        let home = tempdir().unwrap();
        let mail = home.path().join("Library/Mail");
        fs::create_dir_all(&mail).unwrap();
        fs::set_permissions(&mail, fs::Permissions::from_mode(0o000)).unwrap();
        let access = full_disk_access(home.path());
        fs::set_permissions(&mail, fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(access, Some(false));
    }

    #[test]
    fn no_probe_folders_means_unknown() {
        let home = tempdir().unwrap();
        assert_eq!(full_disk_access(home.path()), None);
    }
}
