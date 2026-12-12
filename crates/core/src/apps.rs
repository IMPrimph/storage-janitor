//! Installed apps (name, bundle id, last opened) and the folders apps leave
//! behind after they're deleted.

use serde::Serialize;
use std::collections::HashSet;
#[cfg(not(windows))]
use std::os::unix::fs::MetadataExt;
#[cfg(not(windows))]
use std::path::{Path, PathBuf};
#[cfg(not(windows))]
use std::process::Command;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledApp {
    pub name: String,
    pub bundle_id: Option<String>,
    pub path: String,
    /// When the app was last opened (Spotlight's `kMDItemLastUsedDate`), if known.
    pub last_used: Option<String>,
    /// Installed by the App Store or an installer: removing it needs an admin password.
    pub needs_admin: bool,
    #[cfg(windows)]
    pub estimated_bytes: u64,
    #[cfg(windows)]
    #[serde(skip)]
    pub install_dir: Option<String>,
    #[cfg(windows)]
    pub packaged: bool,
    #[cfg(windows)]
    #[serde(skip)]
    pub icon: Option<String>,
}

/// `.app` bundles directly inside `folders` (and one level down, e.g. `/Applications/Utilities`).
#[cfg(not(windows))]
pub fn installed_apps(folders: &[PathBuf]) -> Vec<InstalledApp> {
    let mut bundles: Vec<PathBuf> = Vec::new();
    for folder in folders {
        let Ok(entries) = std::fs::read_dir(folder) else { continue };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|extension| extension == "app") {
                bundles.push(path);
            } else if path.is_dir() && !path.is_symlink() {
                if let Ok(inner) = std::fs::read_dir(&path) {
                    bundles.extend(
                        inner
                            .flatten()
                            .map(|inner_entry| inner_entry.path())
                            .filter(|inner_path| inner_path.extension().is_some_and(|extension| extension == "app")),
                    );
                }
            }
        }
    }
    // A bundle that doesn't resolve (a dangling `Foo.app` symlink) makes `mdls` stop
    // at it, losing the values of every bundle after it in the same call.
    bundles.retain(|bundle| bundle.exists());
    // A link to an app that lives elsewhere (Safari in /Applications points into /System) is
    // listed where the app really is, so macOS's own apps are told apart from installed ones.
    for bundle in &mut bundles {
        if bundle.is_symlink() {
            if let Ok(real) = std::fs::canonicalize(&*bundle) {
                *bundle = real;
            }
        }
    }
    bundles.sort();
    bundles.dedup();

    let mut apps = Vec::with_capacity(bundles.len());
    for chunk in bundles.chunks(64) {
        let metadata = spotlight_metadata(chunk);
        for (bundle, (bundle_id, display_name, last_used)) in chunk.iter().zip(metadata) {
            let fallback_name = bundle
                .file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
                .unwrap_or_default();
            apps.push(InstalledApp {
                name: display_name
                    .map(|name| name.trim_end_matches(".app").to_string())
                    .unwrap_or(fallback_name),
                // Spotlight may be off or not have indexed the app yet; without an id the
                // app's data would look like a deleted app's leftovers, so read it directly.
                bundle_id: bundle_id.or_else(|| bundle_id_from_plist(bundle)),
                path: bundle.to_string_lossy().into_owned(),
                last_used,
                needs_admin: std::fs::metadata(bundle).map(|meta| meta.uid() == 0).unwrap_or(false),
            });
        }
    }
    apps
}

/// `CFBundleIdentifier` straight from the bundle's Info.plist (binary or XML).
#[cfg(not(windows))]
fn bundle_id_from_plist(bundle: &Path) -> Option<String> {
    let output = Command::new("/usr/libexec/PlistBuddy")
        .args(["-c", "Print :CFBundleIdentifier"])
        .arg(bundle.join("Contents/Info.plist"))
        .output()
        .ok()?;
    let id = String::from_utf8_lossy(&output.stdout).trim().to_string();
    (output.status.success() && !id.is_empty()).then_some(id)
}

#[cfg(not(windows))]
type SpotlightFields = (Option<String>, Option<String>, Option<String>);

/// One `mdls` call for many bundles: bundle id, display name, last used date.
#[cfg(not(windows))]
fn spotlight_metadata(bundles: &[PathBuf]) -> Vec<SpotlightFields> {
    let output = Command::new("/usr/bin/mdls")
        .args(["-raw", "-name", "kMDItemCFBundleIdentifier", "-name", "kMDItemDisplayName", "-name", "kMDItemLastUsedDate"])
        .args(bundles)
        .output();
    match output {
        Ok(output) => parse_mdls(&String::from_utf8_lossy(&output.stdout), bundles.len()),
        Err(_) => vec![(None, None, None); bundles.len()],
    }
}

/// `mdls -raw` prints each file's values NUL-separated, attributes in alphabetical
/// order (CFBundleIdentifier, DisplayName, LastUsedDate); `(null)` when missing.
/// Anything but three values per file means `mdls` stopped early with an error in its
/// output: the values can't be matched to files, so none are used.
#[cfg(not(windows))]
fn parse_mdls(output: &str, count: usize) -> Vec<SpotlightFields> {
    let values: Vec<Option<String>> = output
        .split('\0')
        .map(|value| (value != "(null)" && !value.is_empty()).then(|| value.to_string()))
        .collect();
    if values.len() != count * 3 {
        return vec![(None, None, None); count];
    }
    (0..count)
        .map(|index| {
            let field = |offset: usize| values.get(index * 3 + offset).cloned().flatten();
            (field(0), field(1), field(2))
        })
        .collect()
}

/// The reverse-DNS app id inside a data folder name, if it looks like one:
/// `com.foo.Bar`, `group.com.foo.Bar`, `ABCDE12345.com.foo.Bar` (team-prefixed group containers).
fn bundle_id_in(folder_name: &str) -> Option<&str> {
    let mut name = folder_name.strip_prefix("group.").unwrap_or(folder_name);
    if let Some((prefix, rest)) = name.split_once('.') {
        let team_id = prefix.len() == 10 && prefix.chars().all(|character| character.is_ascii_uppercase() || character.is_ascii_digit());
        if team_id {
            name = rest.strip_prefix("group.").unwrap_or(rest);
        }
    }
    let parts: Vec<&str> = name.split('.').collect();
    let looks_like_id = parts.len() >= 3
        && matches!(parts[0], "com" | "org" | "net" | "io" | "co" | "dev" | "app" | "me")
        && parts.iter().all(|part| !part.is_empty() && !part.contains(' '));
    looks_like_id.then_some(name)
}

/// Ids command-line tools (not apps) keep their data under. No `.app` is ever installed
/// for these, so without this list their folders would always look like leftovers.
const COMMAND_LINE_TOOL_IDS: [&str; 3] = ["com.vercel.cli", "org.swift.swiftpm", "org.carthage.carthagekit"];

/// The vendor part of a reverse-DNS id: its first two parts (`com.google`).
fn vendor_of(id: &str) -> &str {
    id.match_indices('.').nth(1).map_or(id, |(second_dot, _)| &id[..second_dot])
}

/// True when `folder_name` names an app id whose vendor has no installed or running
/// app — i.e. data left behind by an app that was deleted. Apple's own ids never count.
pub fn is_leftover(folder_name: &str, known_ids: &HashSet<String>) -> bool {
    let Some(id) = bundle_id_in(folder_name) else { return false };
    let id = id.to_lowercase();
    // Apple's own, and shared runtimes/helpers many apps use, are never called leftovers.
    const SHARED: [&str; 7] =
        ["com.apple.", "com.github.electron", "com.electron.", "org.chromium.", "org.python.", "org.mozilla.", "io.branch."];
    if SHARED.iter().any(|prefix| id.starts_with(prefix)) || id.contains(".helper") {
        return false;
    }
    if COMMAND_LINE_TOOL_IDS.iter().any(|tool| id == *tool || id.starts_with(&format!("{tool}."))) {
        return false;
    }
    // Anything from a vendor that still has an app here is in use: the app itself, its
    // helpers (com.foo.App.helper, com.foo.App-launcher), and sibling ids the vendor
    // shares data under (group.net.whatsapp.family, com.google.GoogleUpdater).
    let vendor = vendor_of(&id);
    !known_ids.iter().any(|known| vendor_of(known) == vendor)
}

/// Lower-cased bundle ids of `apps`, for `is_leftover`.
pub fn known_ids<'a>(ids: impl Iterator<Item = &'a str>) -> HashSet<String> {
    ids.map(str::to_lowercase).collect()
}

/// Folders apps are installed in, most specific last.
#[cfg(not(windows))]
pub fn app_folders(home: &Path) -> Vec<PathBuf> {
    vec![
        PathBuf::from("/Applications"),
        home.join("Applications"),
        PathBuf::from("/System/Applications"),
        PathBuf::from("/System/Library/CoreServices"),
    ]
}

#[cfg(all(test, not(windows)))]
mod tests {
    use super::*;

    #[test]
    fn parses_batched_mdls_output() {
        let output = "com.google.Chrome\0Google Chrome\x002026-09-29 16:02:58 +0000\0(null)\0Old Tool\0(null)";
        let parsed = parse_mdls(output, 2);
        assert_eq!(parsed[0].0.as_deref(), Some("com.google.Chrome"));
        assert_eq!(parsed[0].2.as_deref(), Some("2026-09-29 16:02:58 +0000"));
        assert_eq!(parsed[1], (None, Some("Old Tool".to_string()), None));
    }

    #[test]
    fn mdls_output_that_stopped_early_is_not_matched_to_the_wrong_apps() {
        // What `mdls` prints for [Calculator.app, a missing bundle, Chess.app].
        let output = "com.apple.calculator\0Calculator\0(null)/System/Applications/Calculator.app: could not find /missing.app.\n";
        assert_eq!(parse_mdls(output, 3), vec![(None, None, None); 3]);
        assert_eq!(parse_mdls("", 2), vec![(None, None, None); 2]);
    }

    #[test]
    fn a_dangling_app_link_is_not_an_installed_app() {
        let folder = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(folder.path().join("Gone.app"), folder.path().join("Foo.app")).unwrap();
        assert!(installed_apps(&[folder.path().to_path_buf()]).is_empty());
    }

    #[test]
    fn an_app_linked_from_another_folder_is_listed_where_it_really_is() {
        let folder = tempfile::tempdir().unwrap();
        let real = folder.path().join("elsewhere/Real.app");
        std::fs::create_dir_all(real.join("Contents")).unwrap();
        let applications = folder.path().join("Applications");
        std::fs::create_dir_all(&applications).unwrap();
        // How Safari sits in /Applications: a link to the app inside /System.
        std::os::unix::fs::symlink(&real, applications.join("Linked.app")).unwrap();
        let apps = installed_apps(&[applications]);
        assert_eq!(apps.len(), 1);
        assert_eq!(apps[0].path, std::fs::canonicalize(&real).unwrap().to_string_lossy());
    }

    #[test]
    fn a_cache_named_after_a_shared_component_is_not_a_leftover() {
        let known = known_ids(["com.google.Chrome"].into_iter());
        assert!(!is_leftover("io.branch.network.cache", &known), "apps that embed Branch keep writing to it");
    }

    #[test]
    fn finds_leftovers_of_deleted_apps_only() {
        let known = known_ids(["com.google.Chrome", "com.spotify.client", "com.docker.docker"].into_iter());
        assert!(is_leftover("com.skype.skype", &known), "Skype is gone");
        assert!(is_leftover("ABCDE12345.com.old.app.shared", &known), "team-prefixed group container");
        assert!(!is_leftover("com.google.Chrome", &known));
        assert!(!is_leftover("com.google.Chrome.helper", &known), "helper of an installed app");
        assert!(!is_leftover("com.docker", &known), "vendor folder of an installed app");
        assert!(!is_leftover("com.apple.Safari", &known), "Apple's own");
        assert!(!is_leftover("Google", &known), "plain names are too ambiguous to call");
        assert!(!is_leftover("group.com.spotify.client", &known));
        assert!(!is_leftover("com.spotify.client-launcher", &known), "launcher of an installed app");
        assert!(!is_leftover("com.github.Electron.helper", &known), "shared runtime");
        assert!(!is_leftover("org.python.python", &known), "shared runtime");
    }

    #[test]
    fn data_shared_across_a_vendors_apps_is_not_a_leftover() {
        let known = known_ids(["net.whatsapp.WhatsApp", "com.google.Chrome"].into_iter());
        assert!(!is_leftover("group.net.whatsapp.family", &known), "WhatsApp is installed");
        assert!(!is_leftover("com.google.GoogleUpdater", &known), "Chrome's updater");
        assert!(is_leftover("group.com.facebook.family", &known), "no app from this vendor is here");
        assert!(is_leftover("net.whatsappx.thing", &known), "a vendor is a whole id part, not a text prefix");
    }

    #[test]
    fn command_line_tools_are_not_leftovers() {
        let known = known_ids(std::iter::empty());
        assert!(!is_leftover("com.vercel.cli", &known), "the vercel command keeps its login here");
        assert!(!is_leftover("org.swift.swiftpm", &known));
        assert!(!is_leftover("org.carthage.CarthageKit", &known));
        assert!(is_leftover("com.vercel.desktop", &known), "only the listed ids, not the vendor");
    }

    #[test]
    fn reads_the_bundle_id_from_info_plist_without_spotlight() {
        let id = bundle_id_from_plist(Path::new("/System/Applications/Calculator.app"));
        assert_eq!(id.as_deref(), Some("com.apple.calculator"));
        assert_eq!(bundle_id_from_plist(Path::new("/nonexistent.app")), None);
    }

    #[test]
    fn lists_real_apps_on_this_mac() {
        let apps = installed_apps(&[PathBuf::from("/System/Applications")]);
        let calculator = apps.iter().find(|app| app.path.ends_with("Calculator.app")).expect("Calculator ships with macOS");
        assert_eq!(calculator.bundle_id.as_deref(), Some("com.apple.calculator"));
    }
}

#[cfg(windows)]
#[path = "windows/apps.rs"]
mod native;
#[cfg(windows)]
pub use native::{installed_apps, uninstall};
