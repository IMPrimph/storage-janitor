use crate::rules::CacheRule;
use crate::scanner::FileScanner;
use serde::{Deserialize, Serialize};

/// One row of the Cleanup tab: an app's reclaimable cache vs the data we keep.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppGroup {
    pub id: String,
    pub display_name: String,
    /// Reclaimable (safe / 🟢) bytes — what the Clean button would free.
    pub cache_bytes: u64,
    /// Application data (protected / 🔴) bytes — never deleted.
    pub data_bytes: u64,
    pub regenerates: bool,
}

/// Rolls the rule set up into per-app groups by sizing each rule's `safe` and
/// `protected` paths on disk. Drives the Overview headline and the Cleanup list.
pub struct Aggregator {
    scanner: FileScanner,
    home_directory: String,
}

impl Aggregator {
    pub fn new(home_directory: impl Into<String>) -> Self {
        Self {
            scanner: FileScanner::new(),
            home_directory: home_directory.into(),
        }
    }

    /// One `AppGroup` per rule that has anything on disk, most-reclaimable first.
    pub fn groups(&self, rules: &[CacheRule]) -> Vec<AppGroup> {
        let mut groups: Vec<AppGroup> = rules
            .iter()
            .map(|rule| self.make_group(rule))
            .filter(|group| group.cache_bytes > 0 || group.data_bytes > 0)
            .collect();
        groups.sort_by(|left, right| right.cache_bytes.cmp(&left.cache_bytes));
        groups
    }

    fn make_group(&self, rule: &CacheRule) -> AppGroup {
        let protected_paths: Vec<String> =
            rule.protected.iter().map(|p| self.expand_home(p)).collect();

        // Size each safe path exactly once (npm's _cacache is huge — never scan it twice).
        let safe_sizes: Vec<(String, u64)> = rule
            .safe
            .iter()
            .map(|pattern| {
                let path = self.expand_home(pattern);
                let size = self.scanner.total_size(&path);
                (path, size)
            })
            .collect();

        let cache_bytes: u64 = safe_sizes.iter().map(|(_, size)| size).sum();

        // Data = protected total, minus any cache nested inside it (avoid double-count).
        let protected_total: u64 = protected_paths
            .iter()
            .map(|p| self.scanner.total_size(p))
            .sum();
        let nested_cache: u64 = safe_sizes
            .iter()
            .filter(|(path, _)| protected_paths.iter().any(|prot| is_under(path, prot)))
            .map(|(_, size)| size)
            .sum();
        let data_bytes = protected_total.saturating_sub(nested_cache);

        AppGroup {
            id: rule.id.clone(),
            display_name: rule.display_name.clone(),
            cache_bytes,
            data_bytes,
            regenerates: rule.regenerates,
        }
    }

    fn expand_home(&self, pattern: &str) -> String {
        match pattern.strip_prefix('~') {
            Some(rest) => format!("{}{}", self.home_directory, rest),
            None => pattern.to_string(),
        }
    }
}

fn is_under(path: &str, parent: &str) -> bool {
    path == parent || path.starts_with(&format!("{parent}/"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::Path;
    use tempfile::tempdir;

    fn write_file(path: &Path, byte_count: usize) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, vec![0u8; byte_count]).unwrap();
    }

    fn rule(id: &str, name: &str, safe: &[&str], protected: &[&str]) -> CacheRule {
        CacheRule {
            id: id.into(),
            display_name: name.into(),
            safe: safe.iter().map(|s| s.to_string()).collect(),
            protected: protected.iter().map(|s| s.to_string()).collect(),
            regenerates: true,
            note: None,
        }
    }

    #[test]
    fn per_app_cache_vs_data() {
        let home = tempdir().unwrap();
        // npm: 2000 of cache nested inside its protected data dir + 500 of data.
        write_file(&home.path().join(".npm/_cacache/blob.bin"), 2000);
        write_file(&home.path().join(".npm/registry.json"), 500);
        // yarn: 1000 of cache, no protected data.
        write_file(&home.path().join("Library/Caches/Yarn/x.bin"), 1000);

        let rules = vec![
            rule("npm", "npm", &["~/.npm/_cacache"], &["~/.npm"]),
            rule("yarn", "Yarn", &["~/Library/Caches/Yarn"], &[]),
            rule("docker", "Docker", &["~/Library/Containers/com.docker.docker"], &[]),
        ];

        let aggregator = Aggregator::new(home.path().to_string_lossy().into_owned());
        let groups = aggregator.groups(&rules);

        assert_eq!(groups.len(), 2, "skips apps with nothing on disk (Docker absent)");
        assert_eq!(groups[0].id, "npm", "most-reclaimable app first");
        assert_eq!(groups[0].cache_bytes, 2000, "cache = sum of safe paths");
        assert_eq!(
            groups[0].data_bytes, 500,
            "data = protected minus nested cache (no double-count)"
        );

        let yarn = groups.iter().find(|group| group.id == "yarn").unwrap();
        assert_eq!(yarn.cache_bytes, 1000);
        assert_eq!(yarn.data_bytes, 0, "yarn has no protected data");
    }
}
