use crate::rules::CacheRule;
use crate::tier::Tier;

/// Assigns a [`Tier`] to a path by matching it against the rule set.
///
/// Built **default-deny**: a path is `Safe` only when a rule's `safe` pattern
/// matches it. When both a `safe` and a `protected` pattern match (a safe cache
/// nested inside a protected parent, e.g. `~/.npm/_cacache` under `~/.npm`), the
/// **longest** matching pattern wins. Ties resolve to `Protected`.
pub struct Classifier {
    rules: Vec<CacheRule>,
    home_directory: String,
}

impl Classifier {
    pub fn new(rules: Vec<CacheRule>, home_directory: impl Into<String>) -> Self {
        Self {
            rules,
            home_directory: home_directory.into(),
        }
    }

    pub fn tier_for_path(&self, path: &str) -> Tier {
        let safe = self.longest_match(path, self.rules.iter().flat_map(|rule| rule.safe.iter()));
        let protected =
            self.longest_match(path, self.rules.iter().flat_map(|rule| rule.protected.iter()));

        match (safe, protected) {
            (None, None) => Tier::Review,
            (Some(_), None) => Tier::Safe,
            (None, Some(_)) => Tier::Protected,
            (Some(safe_len), Some(protected_len)) => {
                if safe_len > protected_len {
                    Tier::Safe
                } else {
                    Tier::Protected
                }
            }
        }
    }

    /// Length of the longest pattern the path falls under, or `None` if none match.
    fn longest_match<'a>(
        &self,
        path: &str,
        patterns: impl Iterator<Item = &'a String>,
    ) -> Option<usize> {
        patterns
            .map(|pattern| self.expand_home(pattern))
            .filter(|expanded| Self::matches(path, expanded))
            .map(|expanded| expanded.len())
            .max()
    }

    fn matches(path: &str, pattern: &str) -> bool {
        path == pattern || path.starts_with(&format!("{pattern}/"))
    }

    fn expand_home(&self, pattern: &str) -> String {
        match pattern.strip_prefix('~') {
            Some(rest) => format!("{}{}", self.home_directory, rest),
            None => pattern.to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn npm_rule() -> CacheRule {
        CacheRule {
            id: "npm".into(),
            display_name: "npm".into(),
            safe: vec!["~/.npm/_cacache".into()],
            protected: vec!["~/.npm".into()],
            regenerates: true,
            note: None,
        }
    }

    fn yarn_rule() -> CacheRule {
        CacheRule {
            id: "yarn".into(),
            display_name: "Yarn".into(),
            safe: vec!["~/Library/Caches/Yarn".into()],
            protected: vec![],
            regenerates: true,
            note: None,
        }
    }

    fn classifier() -> Classifier {
        Classifier::new(vec![npm_rule(), yarn_rule()], "/Users/test")
    }

    #[test]
    fn safe_cache_under_protected_parent_is_safe() {
        assert_eq!(
            classifier().tier_for_path("/Users/test/.npm/_cacache"),
            Tier::Safe
        );
    }

    #[test]
    fn sibling_under_protected_parent_stays_protected() {
        assert_eq!(
            classifier().tier_for_path("/Users/test/.npm/_logs"),
            Tier::Protected
        );
    }

    #[test]
    fn the_protected_directory_itself_is_protected() {
        assert_eq!(classifier().tier_for_path("/Users/test/.npm"), Tier::Protected);
    }

    #[test]
    fn unmatched_path_defaults_to_review() {
        assert_eq!(
            classifier().tier_for_path("/Users/test/Documents/thesis"),
            Tier::Review
        );
    }

    #[test]
    fn safe_cache_with_no_protected_parent_is_safe() {
        assert_eq!(
            classifier().tier_for_path("/Users/test/Library/Caches/Yarn"),
            Tier::Safe
        );
    }

    #[test]
    fn sibling_that_merely_prefixes_a_safe_path_is_not_matched() {
        assert_eq!(
            classifier().tier_for_path("/Users/test/Library/Caches/YarnExtra"),
            Tier::Review
        );
    }
}
