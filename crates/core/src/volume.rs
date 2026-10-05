//! Whole-disk accounting for the startup disk: every APFS volume in its container,
//! free and purgeable space, and local snapshots — so the app's totals add up to
//! what macOS reports instead of leaving an unexplained "other".

use serde::Serialize;
use std::ffi::{c_void, CStr};
use std::os::raw::{c_char, c_long, c_uchar};
use std::process::Command;

/// The Mac's writable Data volume — where every user file lives.
pub const DATA_MOUNT: &str = "/System/Volumes/Data";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VolumeUsage {
    /// Plain-English role, e.g. "macOS", "Your files", "Swap".
    pub label: String,
    pub mount_point: String,
    pub used_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskBreakdown {
    pub container_bytes: u64,
    /// Free right now (what `df` calls available).
    pub free_bytes: u64,
    /// Space macOS can reclaim on demand (caches, iCloud copies) on top of `free_bytes`.
    pub purgeable_bytes: u64,
    /// Mounted volumes in the startup container, largest first.
    pub volumes: Vec<VolumeUsage>,
    /// Container space used by volumes that aren't mounted (Recovery and similar).
    pub other_volumes_bytes: u64,
    /// Names of local Time Machine / backup snapshots (their sizes need root).
    pub local_snapshots: Vec<String>,
}

/// Measures the startup container. `None` if the Data volume can't be found.
pub fn disk_breakdown() -> Option<DiskBreakdown> {
    let mounts = mounted_volumes();
    let data = mounts.iter().find(|mount| mount.mount_point == DATA_MOUNT)?;
    let container = container_of(&data.device)?;

    let mut volumes: Vec<VolumeUsage> = mounts
        .iter()
        .filter(|mount| mount.fs_type == "apfs" && container_of(&mount.device) == Some(container))
        .map(|mount| VolumeUsage {
            label: volume_label(&mount.mount_point),
            mount_point: mount.mount_point.clone(),
            used_bytes: mount.used_bytes,
        })
        .collect();
    volumes.sort_by(|left, right| right.used_bytes.cmp(&left.used_bytes));

    let used_by_mounted: u64 = volumes.iter().map(|volume| volume.used_bytes).sum();
    let container_used = data.total_bytes.saturating_sub(data.free_bytes);
    let free_bytes = data.free_bytes;
    Some(DiskBreakdown {
        container_bytes: data.total_bytes,
        free_bytes,
        purgeable_bytes: important_usage_capacity("/")
            .map(|available| available.saturating_sub(free_bytes))
            .unwrap_or(0),
        volumes,
        other_volumes_bytes: container_used.saturating_sub(used_by_mounted),
        local_snapshots: local_snapshots(),
    })
}

struct Mount {
    mount_point: String,
    device: String,
    fs_type: String,
    total_bytes: u64,
    free_bytes: u64,
    used_bytes: u64,
}

fn mounted_volumes() -> Vec<Mount> {
    let mut stats: *mut libc::statfs = std::ptr::null_mut();
    // SAFETY: getmntinfo points `stats` at `count` statfs structs in a buffer it owns
    // for the life of the process (reused on the next call); we copy out immediately.
    let count = unsafe { libc::getmntinfo(&mut stats, libc::MNT_NOWAIT) };
    if count <= 0 || stats.is_null() {
        return Vec::new();
    }
    let stats = unsafe { std::slice::from_raw_parts(stats, count as usize) };
    stats
        .iter()
        .map(|stat| {
            let block = u64::from(stat.f_bsize);
            let mount_point = c_chars_to_string(&stat.f_mntonname);
            Mount {
                // On APFS, statfs free space is the whole container's, so per-volume
                // use has to come from ATTR_VOL_SPACEUSED instead.
                used_bytes: volume_space_used(&mount_point).unwrap_or(0),
                device: c_chars_to_string(&stat.f_mntfromname),
                fs_type: c_chars_to_string(&stat.f_fstypename),
                total_bytes: stat.f_blocks * block,
                free_bytes: stat.f_bavail * block,
                mount_point,
            }
        })
        .collect()
}

const ATTR_VOL_INFO: u32 = 0x8000_0000;
const ATTR_VOL_SPACEUSED: u32 = 0x0080_0000;

/// Bytes this one volume uses inside its shared APFS container (what `df` shows as Used).
fn volume_space_used(mount_point: &str) -> Option<u64> {
    let c_path = std::ffi::CString::new(mount_point).ok()?;
    let mut request = libc::attrlist {
        bitmapcount: libc::ATTR_BIT_MAP_COUNT,
        reserved: 0,
        commonattr: 0,
        volattr: ATTR_VOL_INFO | ATTR_VOL_SPACEUSED,
        dirattr: 0,
        fileattr: 0,
        forkattr: 0,
    };
    // Reply: u32 total length, then the off_t.
    let mut reply = [0u8; 12];
    // SAFETY: the buffer is large enough for the one requested attribute; we read it
    // unaligned and only after a successful call.
    let status = unsafe {
        libc::getattrlist(
            c_path.as_ptr(),
            &mut request as *mut libc::attrlist as *mut c_void,
            reply.as_mut_ptr() as *mut c_void,
            reply.len(),
            0,
        )
    };
    if status != 0 {
        return None;
    }
    let used = i64::from_ne_bytes(reply[4..12].try_into().ok()?);
    u64::try_from(used).ok()
}

fn c_chars_to_string(chars: &[c_char]) -> String {
    // SAFETY: statfs name fields are NUL-terminated within their fixed-size arrays.
    unsafe { CStr::from_ptr(chars.as_ptr()) }
        .to_string_lossy()
        .into_owned()
}

/// "/dev/disk3s5" or "/dev/disk3s1s1" → "disk3" (the APFS container).
fn container_of(device: &str) -> Option<&str> {
    let name = device.strip_prefix("/dev/")?;
    let digits = name.strip_prefix("disk")?;
    let digit_count = digits.chars().take_while(char::is_ascii_digit).count();
    (digit_count > 0).then(|| &name[..4 + digit_count])
}

fn volume_label(mount_point: &str) -> String {
    match mount_point {
        "/" => "macOS".into(),
        DATA_MOUNT => "Your files and apps".into(),
        "/System/Volumes/VM" => "Swap and sleep image".into(),
        "/System/Volumes/Preboot" => "Startup files".into(),
        "/System/Volumes/Update" => "macOS updates".into(),
        other => other.rsplit('/').next().unwrap_or(other).to_string(),
    }
}

fn local_snapshots() -> Vec<String> {
    Command::new("/usr/bin/tmutil")
        .args(["listlocalsnapshots", "/"])
        .output()
        .map(|output| parse_snapshot_list(&String::from_utf8_lossy(&output.stdout)))
        .unwrap_or_default()
}

/// Snapshot names from `tmutil listlocalsnapshots` (skips its "Snapshots for disk" header).
fn parse_snapshot_list(output: &str) -> Vec<String> {
    output
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with("com.apple") || line.contains(".local"))
        .map(str::to_string)
        .collect()
}

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    static kCFURLVolumeAvailableCapacityForImportantUsageKey: *const c_void;
    fn CFURLCreateFromFileSystemRepresentation(
        allocator: *const c_void,
        buffer: *const c_uchar,
        length: c_long,
        is_directory: c_uchar,
    ) -> *const c_void;
    fn CFURLCopyResourcePropertyForKey(
        url: *const c_void,
        key: *const c_void,
        value: *mut *const c_void,
        error: *mut *const c_void,
    ) -> c_uchar;
    fn CFNumberGetValue(number: *const c_void, number_type: c_long, value: *mut c_void) -> c_uchar;
    fn CFRelease(object: *const c_void);
}

const K_CF_NUMBER_SINT64_TYPE: c_long = 4;

/// Free space plus what macOS would purge for an important write — the figure
/// Finder shows as "available". Purgeable = this minus `statfs` free.
fn important_usage_capacity(path: &str) -> Option<u64> {
    // SAFETY: standard CoreFoundation create/copy/release; every object we create or
    // copy is released exactly once, and the number is read only on success.
    unsafe {
        let url = CFURLCreateFromFileSystemRepresentation(
            std::ptr::null(),
            path.as_ptr(),
            path.len() as c_long,
            1,
        );
        if url.is_null() {
            return None;
        }
        let mut number: *const c_void = std::ptr::null();
        let found = CFURLCopyResourcePropertyForKey(
            url,
            kCFURLVolumeAvailableCapacityForImportantUsageKey,
            &mut number,
            std::ptr::null_mut(),
        );
        CFRelease(url);
        if found == 0 || number.is_null() {
            return None;
        }
        let mut capacity: i64 = 0;
        let read = CFNumberGetValue(
            number,
            K_CF_NUMBER_SINT64_TYPE,
            &mut capacity as *mut i64 as *mut c_void,
        );
        CFRelease(number);
        (read != 0 && capacity >= 0).then_some(capacity as u64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn container_id_from_device_names() {
        assert_eq!(container_of("/dev/disk3s5"), Some("disk3"));
        assert_eq!(container_of("/dev/disk3s1s1"), Some("disk3"));
        assert_eq!(container_of("/dev/disk12s2"), Some("disk12"));
        assert_eq!(container_of("map auto_home"), None);
        assert_eq!(container_of("/dev/diskXs1"), None);
    }

    #[test]
    fn snapshot_list_skips_the_header() {
        let output = "Snapshots for disk /:\ncom.apple.TimeMachine.2026-09-29-101500.local\n";
        assert_eq!(
            parse_snapshot_list(output),
            vec!["com.apple.TimeMachine.2026-09-29-101500.local".to_string()]
        );
        assert!(parse_snapshot_list("Snapshots for disk /:\n").is_empty());
    }

    #[test]
    fn breakdown_of_this_mac_adds_up() {
        let breakdown = disk_breakdown().expect("startup Data volume is mounted");
        let used: u64 = breakdown.volumes.iter().map(|volume| volume.used_bytes).sum::<u64>()
            + breakdown.other_volumes_bytes;
        assert_eq!(used + breakdown.free_bytes, breakdown.container_bytes);
        assert!(breakdown.volumes.iter().any(|volume| volume.mount_point == DATA_MOUNT));
    }
}
