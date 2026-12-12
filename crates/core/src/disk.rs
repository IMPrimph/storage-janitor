use serde::Serialize;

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
