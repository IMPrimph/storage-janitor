//! Which apps are running right now, so the Cleaner never removes a cache out
//! from under the app using it (a running app can crash, corrupt its data, or
//! simply rebuild the cache immediately).

#[cfg(not(windows))]
use std::process::Command;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunningApp {
    pub name: String,
    pub bundle_id: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct RunningApps {
    apps: Vec<RunningApp>,
}

impl RunningApps {
    /// Apps registered with Launch Services right now (`lsappinfo list`).
    /// ponytail: GUI apps only — a command-line tool (npm, cargo) using its cache
    /// isn't seen; add a process-name check if that bites.
#[cfg(not(windows))]
    pub fn current() -> Self {
        Command::new("/usr/bin/lsappinfo")
            .arg("list")
            .output()
            .map(|output| Self::from_lsappinfo(&String::from_utf8_lossy(&output.stdout)))
            .unwrap_or_default()
    }

    #[cfg(windows)]
    pub fn current() -> Self {
        let apps = crate::windows_os::process_names().into_iter().map(|name| RunningApp {
            bundle_id: Some(name.clone()), name,
        }).collect();
        Self { apps }
    }

    /// Parses `lsappinfo list`: ` 12) "Name" ASN:…` headers, each followed by `bundleID="…"`.
    pub fn from_lsappinfo(output: &str) -> Self {
        let mut apps: Vec<RunningApp> = Vec::new();
        for line in output.lines().map(str::trim) {
            let is_header = line.split_once(") \"").is_some_and(|(index, _)| {
                !index.is_empty() && index.chars().all(|character| character.is_ascii_digit())
            });
            if is_header {
                if let Some(name) = line.split('"').nth(1) {
                    apps.push(RunningApp {
                        name: printable(name),
                        bundle_id: None,
                    });
                }
            } else if let Some(bundle_id) = line.strip_prefix("bundleID=\"").and_then(|rest| rest.strip_suffix('"')) {
                if let Some(app) = apps.last_mut() {
                    app.bundle_id = Some(bundle_id.to_string());
                }
            }
        }
        Self { apps }
    }

    /// Bundle ids of every running app.
    pub fn bundle_ids(&self) -> impl Iterator<Item = &str> {
        self.apps.iter().filter_map(|app| app.bundle_id.as_deref())
    }

    /// The running app that owns `path`: its bundle id or name is one of the path's
    /// folder names (`~/Library/Caches/com.spotify.client`), a folder name starts with
    /// its bundle id and a dot (`com.tinyspeck.slackmacgap.ShipIt`), or it's one of
    /// the `hints` (bundle ids the knowledge base lists for that location).
    pub fn owner_of(&self, path: &str, hints: &[String]) -> Option<&RunningApp> {
        let components: Vec<String> = path
            .split(['/', '\\'])
            .filter(|part| !part.is_empty())
            .map(str::to_lowercase)
            .collect();
        self.apps.iter().find(|app| {
            let bundle_id = app.bundle_id.as_deref().map(str::to_lowercase);
            let hinted = bundle_id
                .as_deref()
                .is_some_and(|id| hints.iter().any(|hint| hint.eq_ignore_ascii_case(id)));
            let name = app.name.to_lowercase();
            let named_in_path = components.iter().any(|component| {
                *component == name
                    || *component == format!("{name}.app")
                    || (cfg!(windows) && name.strip_suffix(".exe") == Some(component.as_str()))
                    || bundle_id.as_deref().is_some_and(|id| component == id || component.starts_with(&format!("{id}.")))
            });
            hinted || named_in_path
        })
    }
}

/// `name` without invisible characters. Launch Services reports some apps with a
/// leading left-to-right mark, which would never match a folder name.
fn printable(name: &str) -> String {
    let invisible = |character: char| {
        character.is_control() || matches!(character, '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{2064}' | '\u{FEFF}')
    };
    name.chars().filter(|character| !invisible(*character)).collect::<String>().trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#" 1) "loginwindow" ASN:0x0-0x2002:
    bundleID="com.apple.loginwindow"
    pid = 425 type="UIElement"
 2) "universalaccessd" ASN:0x0-0xb00b:
    bundleID=[ NULL ]
 3) "Spotify" ASN:0x0-0x5f05f:
    bundleID="com.spotify.client"
 4) "Google Chrome" ASN:0x0-0x6f06f:
    bundleID="com.google.Chrome"
"#;

    #[test]
    fn parses_names_and_bundle_ids() {
        let running = RunningApps::from_lsappinfo(SAMPLE);
        assert_eq!(running.apps.len(), 4);
        assert_eq!(running.apps[1].bundle_id, None);
        assert_eq!(running.apps[2].name, "Spotify");
        assert_eq!(running.apps[2].bundle_id.as_deref(), Some("com.spotify.client"));
    }

    #[test]
    fn finds_the_owner_by_bundle_id_name_or_hint() {
        let running = RunningApps::from_lsappinfo(SAMPLE);
        let owner = |path: &str, hints: &[String]| running.owner_of(path, hints).map(|app| app.name.clone());
        assert_eq!(owner("/Users/a/Library/Caches/com.spotify.client", &[]).as_deref(), Some("Spotify"));
        assert_eq!(owner("/Users/a/Library/Logs/Spotify", &[]).as_deref(), Some("Spotify"));
        assert_eq!(
            owner("/Users/a/Library/Caches/Google/Chrome", &["com.google.Chrome".into()]).as_deref(),
            Some("Google Chrome")
        );
        assert_eq!(owner("/Applications/Spotify.app", &[]).as_deref(), Some("Spotify"), "the app bundle itself");
        assert_eq!(owner("/Users/a/Library/Caches/Yarn", &[]), None);
        assert_eq!(
            owner("/Users/a/Library/Caches/com.spotify.client.ShipIt", &[]).as_deref(),
            Some("Spotify"),
            "a folder named after the app's id plus a suffix"
        );
        assert_eq!(owner("/Users/a/Library/Caches/com.spotify.clientele", &[]), None, "another id that merely starts the same");
    }

    #[test]
    fn invisible_characters_in_app_names_are_dropped() {
        let running = RunningApps::from_lsappinfo(" 5) \"\u{200E}WhatsApp\" ASN:0x0-0x7f07f:\n    bundleID=\"net.whatsapp.WhatsApp\"\n");
        assert_eq!(running.apps[0].name, "WhatsApp");
        assert!(running.owner_of("/Users/a/Library/Logs/WhatsApp", &[]).is_some());
    }
}
