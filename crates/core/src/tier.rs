use serde::{Deserialize, Serialize};

/// Safety classification for a scanned path. Controls what the Cleaner may do with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tier {
    /// Rebuilds itself (a known cache, a log, build output): may be deleted outright.
    Safe,
    /// The user might want it: only ever moved to the Trash.
    Review,
    /// Never touched: the user's files, app data, system files, and anything not found in the last scan.
    Protected,
}
