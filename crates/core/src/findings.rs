//! Things worth pointing out that aren't a fixed location: rebuildable folders
//! inside code projects (node_modules, Rust `target`, Python venvs…) and large
//! files the user hasn't changed in a long time. Found by walking the scanned
//! tree under the home folder — no extra disk reads.

use crate::inventory::Verdict;
use crate::tree::{Node, NodeKind};
use serde::Serialize;

/// Build folders smaller than this aren't worth listing.
const MIN_BUILD_FOLDER_BYTES: u64 = 50_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum FindingKind {
    NodeModules,
    RustTarget,
    JavaTarget,
    PythonEnv,
    FrameworkCache,
    SwiftBuild,
    CocoaPods,
    Terraform,
    AppCache,
    LargeOldFile,
}

impl FindingKind {
    /// Title, description, why, and verdict shown for this kind of finding.
    pub fn explain(self) -> (&'static str, &'static str, &'static str, Verdict) {
        match self {
            FindingKind::NodeModules => (
                "node_modules",
                "Packages installed for a JavaScript project.",
                "Your project's install command (npm, yarn or pnpm install) brings them back. Until then the project won't run.",
                Verdict::Review,
            ),
            FindingKind::RustTarget => (
                "Rust build files",
                "Compiled output from cargo for this project.",
                "cargo rebuilds it on your next build; the first build afterwards is slower.",
                Verdict::Safe,
            ),
            FindingKind::JavaTarget => (
                "Java build files",
                "Compiled output from Maven for this project.",
                "Maven rebuilds it on your next build.",
                Verdict::Safe,
            ),
            FindingKind::PythonEnv => (
                "Python environment",
                "A virtual environment with the packages this Python project installed.",
                "Recreate it with python -m venv and reinstall your requirements. Until then the project won't run.",
                Verdict::Review,
            ),
            FindingKind::FrameworkCache => (
                "Framework build cache",
                "Build output from a web framework (Next.js, Nuxt, SvelteKit, Turborepo, Parcel or Angular).",
                "The framework recreates it on the next dev or build run.",
                Verdict::Safe,
            ),
            FindingKind::SwiftBuild => (
                "Swift build files",
                "Compiled output and fetched packages from Swift Package Manager.",
                "swift build recreates it; packages are fetched again.",
                Verdict::Safe,
            ),
            FindingKind::CocoaPods => (
                "CocoaPods",
                "iOS/macOS libraries CocoaPods installed for this project.",
                "pod install brings them back. Until then the project won't build.",
                Verdict::Review,
            ),
            FindingKind::Terraform => (
                "Terraform providers",
                "Provider plugins and modules Terraform downloaded for this project.",
                "terraform init downloads them again, but this folder also remembers the selected workspace and backend settings. Afterwards, check which workspace you are on before you apply.",
                Verdict::Review,
            ),
            FindingKind::AppCache => (
                "App cache",
                "Web content an app saved to load faster.",
                "The app downloads it again as you use it. Quit the app first.",
                Verdict::Safe,
            ),
            FindingKind::LargeOldFile => (
                "Large file",
                "A large file in your folders that hasn't changed in over 6 months.",
                if cfg!(windows) { "Check whether you still need this file. You can restore it from the Recycle Bin until you empty it." } else { "Check whether you still need it. Moved to the Trash, it can be restored until you empty the Trash. If this folder syncs with iCloud, removing the file here removes it from your other devices too." },
                Verdict::Review,
            ),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Finding {
    /// User-facing path (`/Users/you/code/app/node_modules`).
    pub path: String,
    pub bytes: u64,
    pub file_count: u64,
    pub kind: FindingKind,
    /// Files: last modified (Unix seconds); folders: 0.
    pub modified: i64,
}

#[derive(Debug, Default, Clone)]
pub struct Findings {
    /// Rebuildable caches inside apps' data folders (Electron/Chromium apps).
    pub app_caches: Vec<Finding>,
    pub build_folders: Vec<Finding>,
    pub large_old_files: Vec<Finding>,
    /// Code projects (folders that are Git repositories), user-facing paths.
    pub project_roots: Vec<String>,
}

/// Bundles and libraries whose insides belong to one app — never look inside them.
/// Compared against the lower-cased folder name.
const OPAQUE_SUFFIXES: [&str; 16] = [
    ".app", ".photoslibrary", ".musiclibrary", ".tvlibrary", ".fcpbundle", ".logicx", ".pvm", ".utm", ".vmwarevm", ".imovielibrary",
    ".sparsebundle", ".aplibrary", ".band", ".dtbase2", ".xcarchive", ".cocatalog",
];
/// Folders in home that sync with a cloud drive (lower case). A file removed there is
/// removed from the cloud and from every other device, so big files in them are never suggested.
const CLOUD_FOLDERS: [&str; 7] = ["dropbox", "google drive", "onedrive", "box", "mega", "pcloud drive", "icloud drive (archive)"];
const FRAMEWORK_CACHES: [&str; 6] = [".next", ".nuxt", ".svelte-kit", ".turbo", ".parcel-cache", ".angular"];

/// Walks the home folder part of the scanned tree (`home` is user-facing, e.g.
/// `/Users/you`). Skips `~/Library`, `~/Applications` and hidden tool folders
/// directly in home (`~/.nvm`, `~/.cargo`…), whose contents belong to those tools.
pub fn find(root: &Node, home: &str, now: i64, min_file_bytes: u64, min_age_days: i64) -> Findings {
    let mut findings = Findings::default();
    let Some(home_node) = root.find(home.trim_start_matches('/')) else {
        return findings;
    };
    let min_age_seconds = min_age_days * 86_400;
    for child in home_node.children.iter() {
        #[cfg(windows)]
        if child.name.eq_ignore_ascii_case("AppData") || is_cloud_folder(&child.name) || child.name.to_lowercase().starts_with("onedrive") {
            continue;
        }
        #[cfg(windows)]
        if home.is_empty() && (child.name.starts_with('$') || matches!(child.name.to_ascii_lowercase().as_str(),
            "windows" | "windows.old" | "program files" | "program files (x86)" | "programdata" | "users" | "boot" | "recovery" | "system volume information" | "windowsapps" | "wpsystem" | "msixvc" | "xboxgames" | "games" | "steamlibrary" | "pagefile.sys" | "swapfile.sys" | "hiberfil.sys")) {
            continue;
        }
        let hidden = child.name.starts_with('.');
        if child.kind != NodeKind::Folder || hidden || &*child.name == "Library" || &*child.name == "Applications" {
            if child.kind == NodeKind::File && is_large_and_old(child, now, min_file_bytes, min_age_seconds) {
                findings.large_old_files.push(finding(child, &format!("{home}/{}", child.name), FindingKind::LargeOldFile));
            }
            continue;
        }
        let synced = is_cloud_folder(&child.name);
        walk(child, &format!("{home}/{}", child.name), now, min_file_bytes, min_age_seconds, synced, &mut findings);
    }
    #[cfg(not(windows))]
    { findings.app_caches = app_caches(home_node, home, "Library/Application Support"); }
    #[cfg(windows)]
    if !home.is_empty() {
        for folder in ["AppData/Roaming", "AppData/Local"] {
            findings.app_caches.extend(app_caches(home_node, home, folder));
        }
    }
    findings.build_folders.sort_by_key(|finding| std::cmp::Reverse(finding.bytes));
    findings.large_old_files.sort_by_key(|finding| std::cmp::Reverse(finding.bytes));
    findings
}

/// Cache folders Electron/Chromium apps keep inside `~/Library/Application Support/<App>/`.
const APP_CACHE_FOLDERS: [&str; 5] = ["Cache", "Code Cache", "GPUCache", "DawnGraphiteCache", "DawnWebGPUCache"];
/// Folders Chromium keeps beside its caches. A folder named `Cache` only counts as a
/// rebuildable cache when one of these sits next to it; any other app may keep real
/// data under that name, so it stays with its Keep parent.
const CHROMIUM_SIBLINGS: [&str; 5] = ["Local Storage", "IndexedDB", "Session Storage", "Network", "Service Worker"];
/// App caches smaller than this aren't worth listing.
const MIN_APP_CACHE_BYTES: u64 = 20_000_000;

fn app_caches(home_node: &Node, home: &str, folder: &str) -> Vec<Finding> {
    let Some(support) = home_node.find(folder) else {
        return Vec::new();
    };
    let mut caches: Vec<Finding> = Vec::new();
    for app in support.children.iter().filter(|candidate| candidate.kind == NodeKind::Folder) {
        if !CHROMIUM_SIBLINGS.iter().any(|sibling| has_folder(app, sibling)) {
            continue;
        }
        let app_path = format!("{home}/{folder}/{}", app.name);
        for cache in app.children.iter().filter(|candidate| candidate.kind == NodeKind::Folder) {
            if APP_CACHE_FOLDERS.contains(&&*cache.name) && cache.size >= MIN_APP_CACHE_BYTES {
                caches.push(finding(cache, &format!("{app_path}/{}", cache.name), FindingKind::AppCache));
            }
        }
        #[cfg(not(windows))]
        // Service workers keep their cached web content in `Service Worker/CacheStorage`.
        if let Some(storage) = app.find("Service Worker/CacheStorage").filter(|storage| storage.size >= MIN_APP_CACHE_BYTES) {
            caches.push(finding(storage, &format!("{app_path}/Service Worker/CacheStorage"), FindingKind::AppCache));
        }
    }
    caches.sort_by_key(|finding| std::cmp::Reverse(finding.bytes));
    caches
}

/// "Dropbox", "Dropbox (Personal)", "OneDrive - Company": the provider's name, alone or
/// followed by a space. "Boxing photos" is not Box.
fn is_cloud_folder(name: &str) -> bool {
    let name = name.to_lowercase();
    CLOUD_FOLDERS.iter().any(|folder| name == *folder || name.starts_with(&format!("{folder} ")))
}

/// `in_hidden`: inside a hidden folder (`.terraform`, `.cache`…) or a cloud-synced one. Build folders are
/// still found there, but big files belong to the tool, so they aren't suggested.
fn walk(node: &Node, path: &str, now: i64, min_file_bytes: u64, min_age_seconds: i64, in_hidden: bool, findings: &mut Findings) {
    if cfg!(windows) && is_cloud_folder(&node.name) { return; }
    if OPAQUE_SUFFIXES.iter().any(|suffix| node.name.to_lowercase().ends_with(suffix)) || &*node.name == ".git" {
        return;
    }
    if let Some(kind) = build_folder_kind(node) {
        if node.size >= MIN_BUILD_FOLDER_BYTES {
            findings.build_folders.push(finding(node, path, kind));
        }
        return; // never look inside build output
    }
    if has_folder(node, ".git") {
        findings.project_roots.push(path.to_string());
    }
    for child in node.children.iter() {
        let child_path = format!("{path}/{}", child.name);
        match child.kind {
            NodeKind::Folder => {
                let hidden = in_hidden || child.name.starts_with('.');
                walk(child, &child_path, now, min_file_bytes, min_age_seconds, hidden, findings);
            }
            NodeKind::File if !in_hidden && is_large_and_old(child, now, min_file_bytes, min_age_seconds) => {
                findings.large_old_files.push(finding(child, &child_path, FindingKind::LargeOldFile));
            }
            _ => {}
        }
    }
}

fn is_large_and_old(node: &Node, now: i64, min_file_bytes: u64, min_age_seconds: i64) -> bool {
    node.size >= min_file_bytes && node.modified > 0 && now - node.modified >= min_age_seconds
}

fn finding(node: &Node, path: &str, kind: FindingKind) -> Finding {
    Finding {
        path: path.to_string(),
        bytes: node.size,
        file_count: node.file_count,
        kind,
        modified: node.modified,
    }
}

fn child<'a>(node: &'a Node, name: &str) -> Option<&'a Node> {
    node.children.iter().find(|candidate| candidate.kind == NodeKind::Folder && &*candidate.name == name)
}

fn has_folder(node: &Node, name: &str) -> bool {
    child(node, name).is_some()
}

/// What Maven writes into `target` beside `classes`.
const MAVEN_MARKERS: [&str; 4] = ["maven-status", "maven-archiver", "generated-sources", "test-classes"];

/// Recognises build output by its shape, not just its name. A Safe verdict means a
/// permanent delete, so the shape has to be unmistakable: a folder called `target` is
/// only Rust's if `debug`/`release` holds cargo's `.fingerprint`, and only Maven's if
/// it has `classes` plus a folder only Maven makes. Markers are folders, never files:
/// the scan rolls small files into one node, so their names aren't in the tree.
fn build_folder_kind(node: &Node) -> Option<FindingKind> {
    let name = &*node.name;
    if name == "node_modules" {
        return Some(FindingKind::NodeModules);
    }
    if FRAMEWORK_CACHES.contains(&name) {
        return Some(FindingKind::FrameworkCache);
    }
    let profile_with = |markers: &[&str]| {
        ["debug", "release"].iter().any(|profile| {
            child(node, profile).is_some_and(|build| markers.iter().any(|marker| has_folder(build, marker)))
        })
    };
    match name {
        "target" if profile_with(&[".fingerprint"]) => Some(FindingKind::RustTarget),
        "target" if has_folder(node, "classes") && MAVEN_MARKERS.iter().any(|marker| has_folder(node, marker)) => {
            Some(FindingKind::JavaTarget)
        }
        ".venv" | "venv" if (has_folder(node, "bin") && has_folder(node, "lib")) || (cfg!(windows) && has_folder(node, "Scripts") && has_folder(node, "Lib")) => Some(FindingKind::PythonEnv),
        ".build" if has_folder(node, "checkouts") || profile_with(&["ModuleCache", "index"]) => Some(FindingKind::SwiftBuild),
        "Pods" if has_folder(node, "Target Support Files") => Some(FindingKind::CocoaPods),
        ".terraform" if has_folder(node, "providers") || has_folder(node, "modules") => Some(FindingKind::Terraform),
        _ => None,
    }
}

#[cfg(all(test, not(windows)))]
mod tests {
    use super::*;

    /// The developer guide states these verdicts in words (`scripts/build_website.py`). Change both together.
    #[test]
    fn the_verdicts_the_website_states_for_things_found_by_shape() {
        use FindingKind::*;
        let safe = [RustTarget, JavaTarget, FrameworkCache, SwiftBuild, AppCache];
        let check_first = [NodeModules, PythonEnv, CocoaPods, Terraform, LargeOldFile];
        assert!(safe.iter().all(|kind| kind.explain().3 == Verdict::Safe));
        assert!(check_first.iter().all(|kind| kind.explain().3 == Verdict::Review));
    }
    use crate::tree::{scan, ScanProgress};
    use std::fs;
    use std::path::Path;
    use tempfile::tempdir;

    fn write_file(root: &Path, relative: &str, bytes: usize) {
        let path = root.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, vec![1u8; bytes]).unwrap();
    }

    fn findings_in(root: &Path, now: i64) -> Findings {
        let tree = scan(root, &ScanProgress::default());
        // Tiny thresholds so small test files count.
        find(&tree, "/Users/test", now, 1 << 20, 180)
    }

    fn now() -> i64 {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64
    }

    #[test]
    fn finds_build_folders_by_shape_and_projects_by_git() {
        let disk = tempdir().unwrap();
        let root = disk.path();
        write_file(root, "Users/test/code/web/.git/HEAD", 10);
        write_file(root, "Users/test/code/web/node_modules/react/index.js", 60_000_000);
        write_file(root, "Users/test/code/web/node_modules/nested/node_modules/x.js", 10);
        write_file(root, "Users/test/code/rusty/target/debug/deps/lib.rlib", 60_000_000);
        write_file(root, "Users/test/code/rusty/target/debug/.fingerprint/x", 10);
        write_file(root, "Users/test/Documents/target/notes.txt", 60_000_000); // not Rust's
        write_file(root, "Users/test/code/javaish/target/classes/App.class", 60_000_000);
        write_file(root, "Users/test/code/javaish/target/maven-status/plugin/files.lst", 10);
        let findings = findings_in(root, now());
        let kinds: Vec<(String, FindingKind)> = findings
            .build_folders
            .iter()
            .map(|finding| (finding.path.clone(), finding.kind))
            .collect();
        assert!(kinds.contains(&("/Users/test/code/web/node_modules".into(), FindingKind::NodeModules)));
        assert!(kinds.contains(&("/Users/test/code/rusty/target".into(), FindingKind::RustTarget)));
        assert!(kinds.contains(&("/Users/test/code/javaish/target".into(), FindingKind::JavaTarget)));
        assert_eq!(kinds.len(), 3, "nested node_modules and a plain `target` folder aren't separate findings: {kinds:?}");
        assert_eq!(findings.project_roots, vec!["/Users/test/code/web".to_string()]);
    }

    #[test]
    fn a_folder_that_only_looks_like_build_output_is_not_a_build_folder() {
        let disk = tempdir().unwrap();
        let root = disk.path();
        write_file(root, "Users/test/Documents/Teaching/target/classes/week1/lecture.mov", 60_000_000);
        write_file(root, "Users/test/Documents/Client/target/release/build/installer.pkg", 60_000_000);
        write_file(root, "Users/test/Documents/Other/target/debug/deps/archive.zip", 60_000_000);
        let found = findings_in(root, now()).build_folders;
        assert!(found.is_empty(), "the user's own folders are never offered for deletion: {found:?}");
    }

    #[test]
    fn document_packages_are_never_looked_inside() {
        let disk = tempdir().unwrap();
        let root = disk.path();
        write_file(root, "Users/test/Backups/Mac.sparsebundle/bands/1f", 2 << 20);
        write_file(root, "Users/test/Notes/Research.dtBase2/Files.noindex/scan.pdf", 2 << 20);
        let a_year_from_now = now() + 365 * 86_400;
        assert!(findings_in(root, a_year_from_now).large_old_files.is_empty(), "a file inside a package isn't a forgotten file");
    }

    #[test]
    fn skips_tool_folders_library_and_app_bundles() {
        let disk = tempdir().unwrap();
        let root = disk.path();
        write_file(root, "Users/test/.nvm/versions/node/lib/node_modules/npm/x.js", 60_000_000);
        write_file(root, "Users/test/Library/Application Support/Code/node_modules/x.js", 60_000_000);
        write_file(root, "Users/test/Tools/Thing.app/Contents/Resources/node_modules/x.js", 60_000_000);
        assert!(findings_in(root, now()).build_folders.is_empty());
    }

    #[test]
    fn finds_electron_app_caches_but_not_their_data() {
        let disk = tempdir().unwrap();
        let root = disk.path();
        write_file(root, "Users/test/Library/Application Support/Slack/Cache/data", 30_000_000);
        write_file(root, "Users/test/Library/Application Support/Slack/Service Worker/CacheStorage/x", 30_000_000);
        write_file(root, "Users/test/Library/Application Support/Slack/IndexedDB/messages", 30_000_000);
        let paths: Vec<String> = findings_in(root, now()).app_caches.into_iter().map(|finding| finding.path).collect();
        assert_eq!(paths.len(), 2, "{paths:?}");
        assert!(paths.contains(&"/Users/test/Library/Application Support/Slack/Cache".to_string()));
        assert!(paths.iter().all(|path| !path.contains("IndexedDB")), "app data is never a cache");
    }

    #[test]
    fn a_cache_folder_in_an_app_that_is_not_chromium_is_left_alone() {
        let disk = tempdir().unwrap();
        let root = disk.path();
        write_file(root, "Users/test/Library/Application Support/com.tinyapp.TablePlus/Cache/offline", 30_000_000);
        write_file(root, "Users/test/Library/Application Support/com.tinyapp.TablePlus/Data/connections", 30_000_000);
        assert!(findings_in(root, now()).app_caches.is_empty(), "no Chromium folders beside it: not known to rebuild");
    }

    #[test]
    fn large_files_count_only_when_old() {
        let disk = tempdir().unwrap();
        let root = disk.path();
        write_file(root, "Users/test/Movies/export.mov", 2 << 20);
        let a_year_from_now = now() + 365 * 86_400;
        assert!(findings_in(root, now()).large_old_files.is_empty(), "just written: not old");
        write_file(root, "Users/test/infra/.terraform/providers/aws/provider.bin", 2 << 20);
        let old = findings_in(root, a_year_from_now);
        assert_eq!(old.large_old_files.len(), 1, "a tool's file in a hidden folder isn't a forgotten file");
        assert_eq!(old.large_old_files[0].path, "/Users/test/Movies/export.mov");
    }

    #[test]
    fn big_files_in_cloud_synced_folders_are_never_suggested() {
        let disk = tempdir().unwrap();
        let root = disk.path();
        write_file(root, "Users/test/Dropbox/archive.zip", 2 << 20);
        write_file(root, "Users/test/OneDrive - Acme/video.mov", 2 << 20);
        write_file(root, "Users/test/Boxing photos/fight.mov", 2 << 20);
        let old = findings_in(root, now() + 365 * 86_400);
        let paths: Vec<&str> = old.large_old_files.iter().map(|finding| finding.path.as_str()).collect();
        assert_eq!(paths, vec!["/Users/test/Boxing photos/fight.mov"], "removing a synced file removes it everywhere");
    }
}
