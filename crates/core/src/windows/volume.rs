pub use crate::disk::{DiskBreakdown, VolumeUsage};
use crate::windows_os::system_root;
use std::path::{Path, PathBuf};
use windows::core::HSTRING;
use windows::Win32::Storage::FileSystem::{
    GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives, GetVolumeNameForVolumeMountPointW,
};

pub const DATA_MOUNT: &str = "/";
const DRIVE_REMOVABLE: u32 = 2;
const DRIVE_FIXED: u32 = 3;

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Drive {
    pub root: PathBuf,
    pub id: String,
    pub system: bool,
    pub removable: bool,
    pub capacity: u64,
    pub free: u64,
}

// Mount letters are reusable. Resolve the volume GUID before each mutation.
fn volume_id(root: &Path) -> Option<String> {
    let mut name = [0; 64];
    unsafe { GetVolumeNameForVolumeMountPointW(&HSTRING::from(root.as_os_str()), &mut name) }
        .ok()?;
    let guid = String::from_utf16_lossy(&name);
    let id = guid.split_once('{')?.1.split_once('}')?.0;
    (id.len() == 36 && id.bytes().all(|c| c.is_ascii_hexdigit() || c == b'-')).then(|| id.into())
}

impl Drive {
    fn read(root: PathBuf) -> Option<Self> {
        let path = HSTRING::from(root.as_os_str());
        let kind = unsafe { GetDriveTypeW(&path) };
        if !matches!(kind, DRIVE_FIXED | DRIVE_REMOVABLE) {
            return None;
        }
        let id = volume_id(&root)?;
        let (mut capacity, mut free) = (0, 0);
        unsafe { GetDiskFreeSpaceExW(&path, None, Some(&mut capacity), Some(&mut free)) }.ok()?;
        Some(Self {
            system: root == system_root(),
            root,
            id,
            removable: kind == DRIVE_REMOVABLE,
            capacity,
            free,
        })
    }

    pub fn resolve(id: Option<&str>) -> Result<Self, String> {
        let drive = match id {
            Some(id) => drives().into_iter().find(|drive| drive.id == id),
            None => Self::read(system_root()),
        };
        drive.ok_or_else(|| "Drive unavailable. Reconnect it or choose another drive.".into())
    }

    pub fn mounted(&self) -> bool {
        volume_id(&self.root).as_ref() == Some(&self.id)
    }

    pub fn profile(&self) -> Option<String> {
        let profile = PathBuf::from(std::env::var_os("USERPROFILE")?);
        let relative = profile.strip_prefix(&self.root).ok()?;
        Some(format!("/{}", relative.to_str()?.replace('\\', "/")))
    }

    pub fn breakdown(&self) -> Option<DiskBreakdown> {
        let drive = Self::read(self.root.clone()).filter(|drive| drive.id == self.id)?;
        Some(DiskBreakdown {
            container_bytes: drive.capacity,
            free_bytes: drive.free,
            purgeable_bytes: 0,
            volumes: vec![VolumeUsage {
                label: drive.root.display().to_string(),
                mount_point: DATA_MOUNT.into(),
                used_bytes: drive.capacity.saturating_sub(drive.free),
            }],
            other_volumes_bytes: 0,
            local_snapshots: Vec::new(),
        })
    }
}

pub fn drives() -> Vec<Drive> {
    let mask = unsafe { GetLogicalDrives() };
    let mut found: Vec<_> = (b'A'..=b'Z')
        .filter(|letter| mask & (1 << (letter - b'A')) != 0)
        .filter_map(|letter| Drive::read(PathBuf::from(format!("{}:\\", letter as char))))
        .collect();
    found.sort_by_key(|drive| !drive.system);
    let mut seen = std::collections::HashSet::new();
    found.retain(|drive| seen.insert(drive.id.clone()));
    found
}

pub fn disk_breakdown() -> Option<DiskBreakdown> {
    Drive::resolve(None).ok()?.breakdown()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn volumes_are_distinct_and_round_trip() {
        let drives = drives();
        assert!(drives[0].system);
        for drive in drives {
            assert_eq!(Drive::resolve(Some(&drive.id)).unwrap().root, drive.root);
            assert!(drive.mounted());
            assert!(drive.breakdown().unwrap().container_bytes > 0);
            let mut stale = drive;
            stale.id.clear();
            assert!(!stale.mounted());
        }
        assert!(Drive::resolve(Some("missing")).is_err());
    }
}
