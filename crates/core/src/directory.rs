/// One immediate child in a filesystem listing.
pub struct Entry {
    pub name: String,
    pub is_dir: bool,
    pub is_file: bool,
    /// Bytes actually allocated on disk (what deleting the file frees, before clones/snapshots).
    pub alloc_size: u64,
    pub file_id: u64,
    pub link_count: u32,
    /// A directory another volume is mounted on — walking into it would leave this volume.
    pub is_mount_point: bool,
    /// Last modified, seconds since the Unix epoch.
    pub modified: i64,
    /// APFS clone id (same id = pure clones sharing their data).
    pub clone_id: u64,
    /// APFS says this file may share blocks with another (a clone).
    pub may_share_blocks: bool,
}

/// What could be read of one directory.
pub struct Listing {
    pub entries: Vec<Entry>,
    /// False when reading stopped on an error: `entries` is only part of the directory.
    pub complete: bool,
}
