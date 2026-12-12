pub use crate::directory::{Entry, Listing};
use crate::windows_os::{file_info, protected_attributes};
use std::fs;
use std::os::windows::fs::MetadataExt;
use std::path::Path;

pub fn read_dir(path: &Path) -> Option<Listing> {
    let mut listing = Listing {
        entries: Vec::new(),
        complete: true,
    };
    if protected_attributes(fs::symlink_metadata(path).ok()?.file_attributes()) {
        return None;
    }
    for child in fs::read_dir(path).ok()? {
        let Some((child, meta)) = child
            .ok()
            .and_then(|child| child.metadata().ok().map(|meta| (child, meta)))
        else {
            listing.complete = false;
            continue;
        };
        // Opening a junction or cloud placeholder can cross volumes or download a remote file.
        if protected_attributes(meta.file_attributes()) {
            listing.complete = false;
            continue;
        }
        let (alloc_size, file_id, link_count) = if meta.is_file() {
            let Some(info) = file_info(&child.path()) else {
                listing.complete = false;
                continue;
            };
            info
        } else {
            (0, 0, 1)
        };
        let Ok(name) = child.file_name().into_string() else {
            listing.complete = false;
            continue;
        };
        listing.entries.push(Entry {
            name,
            is_dir: meta.is_dir(),
            is_file: meta.is_file(),
            alloc_size,
            file_id,
            link_count,
            is_mount_point: false,
            modified: meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(0, |t| t.as_secs() as i64),
            clone_id: 0,
            may_share_blocks: false,
        });
    }
    Some(listing)
}
