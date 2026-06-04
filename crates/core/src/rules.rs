use serde::{Deserialize, Serialize};

/// One entry in the safety database: maps an app to its regenerable (`safe`) and
/// data (`protected`) path patterns. Patterns use `~` for the user's home directory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CacheRule {
    pub id: String,
    pub display_name: String,
    pub safe: Vec<String>,
    pub protected: Vec<String>,
    pub regenerates: bool,
    pub note: Option<String>,
}

const DEFAULT_RULES_JSON: &str = include_str!("default-rules.json");

#[derive(Deserialize)]
struct RuleDocument {
    #[allow(dead_code)]
    version: u32,
    rules: Vec<CacheRule>,
}

/// Holds the active set of [`CacheRule`]s — the "safety database".
pub struct RuleStore {
    pub rules: Vec<CacheRule>,
}

impl RuleStore {
    pub fn new(rules: Vec<CacheRule>) -> Self {
        Self { rules }
    }

    /// Loads the rules embedded in the binary (`default-rules.json`).
    pub fn load_default() -> Result<Self, serde_json::Error> {
        let document: RuleDocument = serde_json::from_str(DEFAULT_RULES_JSON)?;
        Ok(Self {
            rules: document.rules,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_rules_include_npm() {
        let store = RuleStore::load_default().expect("default rules parse");
        let npm = store.rules.iter().find(|rule| rule.id == "npm");
        assert!(npm.is_some(), "bundled rules include the npm rule");
        let npm = npm.unwrap();
        assert_eq!(npm.safe, vec!["~/.npm/_cacache".to_string()]);
        assert!(npm.regenerates);
    }
}
