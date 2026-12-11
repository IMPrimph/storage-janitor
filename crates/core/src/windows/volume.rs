pub use crate::disk::{DiskBreakdown, VolumeUsage};
use crate::windows_os::system_root;
use windows::core::HSTRING;
use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

// Internal identifier for the single scanned volume. Display and I/O use its actual drive.
pub const DATA_MOUNT: &str = "/";

pub fn disk_breakdown() -> Option<DiskBreakdown> {
    let root = system_root();
    let (mut capacity, mut free) = (0, 0);
    unsafe {
        GetDiskFreeSpaceExW(
            &HSTRING::from(root.as_os_str()),
            None,
            Some(&mut capacity),
            Some(&mut free),
        )
    }
    .ok()?;
    Some(DiskBreakdown {
        container_bytes: capacity,
        free_bytes: free,
        purgeable_bytes: 0,
        volumes: vec![VolumeUsage {
            label: root.display().to_string(),
            mount_point: DATA_MOUNT.into(),
            used_bytes: capacity.saturating_sub(free),
        }],
        other_volumes_bytes: 0,
        local_snapshots: Vec::new(),
    })
}
