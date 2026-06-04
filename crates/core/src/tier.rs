use serde::{Deserialize, Serialize};

/// Safety classification for a scanned path. Controls what the UI may do with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tier {
    /// On the curated allowlist of regenerable caches — eligible for deletion.
    Safe,
    /// Large/unknown, neither clearly cache nor explicitly protected — shown for awareness only.
    Review,
    /// Application data, system, or other protected location — never deletable.
    Protected,
}
