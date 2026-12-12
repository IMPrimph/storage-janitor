//! Everything the screens show, computed from one scan `Snapshot` as plain
//! functions (no Tauri state), so they can be tested and dumped as dev fixtures.

use serde::Serialize;
use std::collections::HashSet;
use std::path::Path;
use std::sync::Arc;
#[cfg(not(windows))]
use storage_janitor_core::apps::app_folders;
use storage_janitor_core::apps::{installed_apps, is_leftover, known_ids, InstalledApp};
use storage_janitor_core::clean::Disposal;
use storage_janitor_core::findings::{self, Finding, Findings};
use storage_janitor_core::fixes::time_machine_dates;
use storage_janitor_core::growth::{grown_since, ScanRecord, RECORDED_FROM_BYTES};
use storage_janitor_core::inventory::{
    build_inventory, CategoryTotal, InventoryBox, KnowledgeBase, Location, PathRules, Verdict,
};
use storage_janitor_core::running::RunningApps;
use storage_janitor_core::tier::Tier;
use storage_janitor_core::tree::{self, Node, NodeKind, ScanProgress};
use storage_janitor_core::volume::{DiskBreakdown, DATA_MOUNT};

/// Categories where an app keeps its data, and so where leftovers of deleted apps are found.
const APP_DATA_CATEGORIES: [&str; 3] = ["app_data", "caches", "logs"];
/// Leftovers smaller than this aren't worth a recommendation.
const LEFTOVER_MIN_BYTES: u64 = 1_000_000;
/// "Haven't opened in a while" threshold for apps.
const UNUSED_APP_DAYS: i64 = 180;
/// Files at least this big, unchanged for `OLD_FILE_DAYS`, are suggested for review.
const LARGE_FILE_BYTES: u64 = 500_000_000;
const OLD_FILE_DAYS: i64 = 180;

/// One scan and everything derived from it.
#[derive(Clone)]
pub struct Snapshot {
    pub home: String,
    #[cfg(windows)]
    pub drive: storage_janitor_core::volume::Drive,
    #[cfg(windows)]
    pub leftovers: HashSet<String>,
    pub tree: Arc<Node>,
    pub inventory: Vec<CategoryTotal>,
    pub apps: Vec<InstalledApp>,
    /// Bundle ids of installed and running apps (lower-cased), for spotting leftovers.
    pub known_ids: HashSet<String>,
    pub knowledge: KnowledgeBase,
    /// The scan was stopped early: numbers are incomplete.
    pub partial: bool,
    /// Removed since the scan (the tree itself isn't rewalked).
    pub removed_paths: HashSet<String>,
    /// Bytes deleted outright since the scan (trashed items still use the disk).
    pub deleted_bytes: u64,
    /// Build folders in code projects, large old files, project roots.
    pub findings: Findings,
}

impl Snapshot {
    /// Scans the Data volume and lists installed apps at the same time.
    #[cfg(not(windows))]
    pub fn scan(home: &str, progress: &ScanProgress) -> Self {
        let (tree, apps) = std::thread::scope(|scope| {
            let apps = scope.spawn(|| installed_apps(&app_folders(Path::new(home))));
            let root = Path::new(DATA_MOUNT).to_owned();
            let tree = tree::scan(&root, progress);
            (tree, apps.join().unwrap_or_default())
        });
        let running = RunningApps::current();
        let partial = progress.cancelled.load(std::sync::atomic::Ordering::Relaxed);
        Self::from_parts(home, tree, apps, running.bundle_ids(), partial)
    }

    #[cfg(windows)]
    pub fn scan_drive(drive: storage_janitor_core::volume::Drive, progress: &ScanProgress) -> Self {
        let home = drive.profile().unwrap_or_else(|| "/:no-profile".into());
        let (tree, apps) = std::thread::scope(|scope| {
            let apps = scope.spawn(|| installed_apps(&[drive.root.clone()]));
            let tree = tree::scan(&drive.root, progress);
            (tree, apps.join().unwrap_or_default())
        });
        let running = RunningApps::current();
        let partial = progress.cancelled.load(std::sync::atomic::Ordering::Relaxed);
        Self::from_parts(&home, tree, apps, running.bundle_ids(), partial, drive)
    }

    /// Builds a snapshot from a scanned tree (paths relative to the Data volume root).
    pub fn from_parts<'a>(
        home: &str,
        tree: Node,
        apps: Vec<InstalledApp>,
        running_ids: impl Iterator<Item = &'a str>,
        partial: bool,
        #[cfg(windows)] drive: storage_janitor_core::volume::Drive,
    ) -> Self {
        let knowledge = KnowledgeBase::load_default().expect("embedded locations.json is valid (checked by core tests)");
        let mut known_ids = known_ids(apps.iter().filter_map(|app| app.bundle_id.as_deref()));
        known_ids.extend(running_ids.map(str::to_lowercase));
        let inventory = build_inventory(&tree, home, &knowledge);
        #[cfg(windows)]
        let search = if !drive.system && drive.profile().is_none() { "" } else { home };
        #[cfg(not(windows))]
        let search = home;
        let findings = findings::find(&tree, search, chrono::Utc::now().timestamp(), LARGE_FILE_BYTES, OLD_FILE_DAYS);
        Self {
            findings,
            #[cfg(windows)]
            drive,
            #[cfg(windows)]
            leftovers: HashSet::new(),
            home: home.to_string(),
            tree: Arc::new(tree),
            inventory,
            apps,
            known_ids,
            knowledge,
            partial,
            removed_paths: HashSet::new(),
            deleted_bytes: 0,
        }
    }

    fn find_finding(&self, path: &str) -> Option<&Finding> {
        self.all_findings().find(|finding| finding.path == path)
    }

    fn all_findings(&self) -> impl Iterator<Item = &Finding> {
        self.findings
            .app_caches
            .iter()
            .chain(&self.findings.build_folders)
            .chain(&self.findings.large_old_files)
    }

    /// A build folder or large file as a list item. Named after its project (build
    /// folders) or itself (files), with what it is underneath.
    pub fn finding_detail(&self, finding: &Finding) -> BoxDetail {
        let (kind_title, description, why, verdict) = finding.kind.explain();
        let mut title = kind_title.to_string();
        let path = Path::new(&finding.path);
        let file_name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        let is_file = finding.kind == findings::FindingKind::LargeOldFile;
        let (name, description, category) = if is_file {
            let changed = chrono::DateTime::from_timestamp(finding.modified, 0)
                .map(|date| format!(" Last changed {}.", date.format("%B %Y")))
                .unwrap_or_default();
            let category = self.find_containing_box(&finding.path).map(|item| self.location(item).category.clone());
            (file_name, format!("{description}{changed}"), category.unwrap_or_else(|| "home_other".into()))
        } else if finding.kind == findings::FindingKind::AppCache {
            // Named after its app: ~/Library/Application Support/<App>/Cache.
            let app = path
                .ancestors()
                .find(|ancestor| ancestor.parent().and_then(Path::file_name).is_some_and(|name| name == "Application Support" || (cfg!(windows) && (name == "Roaming" || name == "Local"))))
                .and_then(Path::file_name)
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or(file_name);
            // One app can have several caches; say which one this is.
            title = match path.file_name().and_then(|name| name.to_str()) {
                Some("Code Cache") => "Compiled code cache",
                Some("GPUCache" | "DawnGraphiteCache" | "DawnWebGPUCache") => "Graphics cache",
                Some("CacheStorage") => "Offline web cache",
                _ => "App cache",
            }
            .to_string();
            (app, description.to_string(), "caches".to_string())
        } else {
            let folder = path
                .parent()
                .and_then(Path::file_name)
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or(file_name);
            // In a monorepo the folder name repeats across checkouts; name the repository too.
            let repository = self
                .findings
                .project_roots
                .iter()
                .filter(|root| finding.path.starts_with(&format!("{root}/")))
                .max_by_key(|root| root.len())
                .and_then(|root| Path::new(root).file_name())
                .map(|name| name.to_string_lossy().into_owned());
            if let Some(repository) = repository.filter(|repository| *repository != folder) {
                title = format!("{kind_title} · in {repository}");
            }
            (folder, description.to_string(), "developer".to_string())
        };
        BoxDetail {
            path: finding.path.clone(),
            name,
            bytes: finding.bytes,
            file_count: finding.file_count,
            unreadable_folders: 0,
            is_folder: !is_file,
            explanation: Location::custom(&category, &title, verdict, description, why),
            leftover: false,
        }
    }

    /// The inventory item a path lives inside (e.g. the "archer" folder for a node_modules in it).
    fn find_containing_box(&self, path: &str) -> Option<&InventoryBox> {
        self.boxes()
            .filter(|item| !item.path.is_empty() && path.starts_with(&format!("{}/", item.path)))
            .max_by_key(|item| item.path.len())
    }

    /// What the scan saw, minus what's been deleted since.
    fn scanned_bytes(&self) -> u64 {
        self.tree.size.saturating_sub(self.deleted_bytes)
    }

    /// An app the user installed (not part of macOS) at `path`.
    pub fn installed_app(&self, path: &str) -> Option<&InstalledApp> {
        self.apps.iter().find(|app| app.path == path && !app.path.starts_with("/System/") && self.on_scanned_drive(app))
    }

    /// An installed app as a list item, whether or not it has an inventory entry of its
    /// own (apps in subfolders like /Applications/Utilities don't).
    fn on_scanned_drive(&self, _app: &InstalledApp) -> bool {
        #[cfg(windows)]
        {
            // Keep the full registry for matching AppData, but offer removal only
            // on the install volume. Unknown locations appear on the system drive.
            _app.install_dir.as_deref().map_or(self.drive.system, |dir| Path::new(dir).starts_with(&self.drive.root))
        }
        #[cfg(not(windows))]
        { true }
    }

    fn app_bytes(&self, app: &InstalledApp) -> u64 {
        #[cfg(windows)]
        {
            let measured = app.install_dir.as_deref()
                .and_then(|dir| Path::new(dir).strip_prefix(&self.drive.root).ok())
                .and_then(Path::to_str)
                .filter(|relative| !relative.is_empty())
                .map_or(0, |relative| self.size_at(&relative.replace('\\', "/")));
            if measured == 0 { app.estimated_bytes } else { measured }
        }
        #[cfg(not(windows))]
        self.size_at(&app.path)
    }

    fn app_detail(&self, app: &InstalledApp) -> BoxDetail {
        let mut explanation = PathRules::new(&self.home, &self.knowledge)
            .explain(&app.path)
            .map(|index| self.knowledge.locations[index].clone())
            .unwrap_or_else(|| self.knowledge.locations[0].clone());
        explanation.category = "applications".into();
        explanation.title = "Application".into();
        #[cfg(windows)]
        {
            explanation.description = "Windows will run the app’s uninstaller. It may ask for confirmation.".into();
            explanation.why = app.last_used.as_ref().map(|date| format!("Last recorded launch on {}.", &date[..10]));
        }
        explanation.verdict = Verdict::Review;
        BoxDetail {
            path: app.path.clone(),
            name: app.name.clone(),
            bytes: self.app_bytes(app),
            file_count: 0,
            unreadable_folders: 0,
            is_folder: true,
            explanation,
            leftover: false,
        }
    }

    fn boxes(&self) -> impl Iterator<Item = &InventoryBox> {
        self.inventory.iter().flat_map(|total| total.boxes.iter())
    }

    fn location(&self, item: &InventoryBox) -> &Location {
        &self.knowledge.locations[item.location]
    }

    /// Data an app that's no longer installed left behind (only in your home
    /// folder — the only place we can remove it from).
    fn is_leftover(&self, item: &InventoryBox) -> bool {
        #[cfg(windows)]
        if self.leftovers.contains(&item.path) && self.location(item).category == "app_data" && item.is_folder {
            let relative = item.path.strip_prefix(&format!("{}/AppData/", self.home));
            return matches!(relative.and_then(|path| path.split_once('/')), Some(("Local" | "LocalLow" | "Roaming", child)) if !child.contains('/'))
                && !self.apps.iter().any(|app| windows_data_matches(&item.name, app));
        }
        !cfg!(windows) && item.path.starts_with(&format!("{}/", self.home))
            && APP_DATA_CATEGORIES.contains(&self.location(item).category.as_str())
            && is_leftover(&item.name, &self.known_ids)
    }

    fn find_box(&self, path: &str) -> Option<&InventoryBox> {
        self.boxes().find(|item| !item.path.is_empty() && item.path == path)
    }

    pub fn detail(&self, item: &InventoryBox) -> BoxDetail {
        let leftover = self.is_leftover(item);
        let mut explanation = self.location(item).clone();
        if leftover {
            explanation.title = "Left behind by a deleted app".into();
            explanation.verdict = Verdict::Review;
            explanation.description = "No installed app seems to use this any more. It was most likely left behind when an app was deleted.".into();
            explanation.why = Some(if cfg!(windows) {
                "An earlier scan matched this folder to an app no longer listed. Check its contents before moving it to the Recycle Bin."
            } else { "Moving it to the Trash is safe to try: if something turns out to need it, drag it back out." }.into());
        }
        if self.findings.project_roots.contains(&item.path) {
            let rebuildable: u64 = self
                .findings
                .build_folders
                .iter()
                .filter(|finding| finding.path.starts_with(&format!("{}/", item.path)))
                .map(|finding| finding.bytes)
                .sum();
            explanation.title = "Code project".into();
            explanation.description = if rebuildable > 0 {
                format!(
                    "A code project (a Git repository). {:.1} GB of it is build files you can rebuild — see “Rebuildable files in code projects”.",
                    rebuildable as f64 / 1e9
                )
            } else {
                "A code project (a Git repository).".into()
            };
        }
        // A folder that holds an app's data (com.openai.codex, VS Code's "Code") reads better
        // as the app's name; so does any folder named exactly after an app's id.
        let app_name = self
            .apps
            .iter()
            .find(|app| self.is_data_of(app, item) || app.bundle_id.as_deref().is_some_and(|id| id.eq_ignore_ascii_case(&item.name)))
            .map(|app| app.name.clone());
        BoxDetail {
            path: item.path.clone(),
            name: app_name.unwrap_or_else(|| item.name.clone()),
            bytes: item.bytes,
            file_count: item.file_count,
            unreadable_folders: item.unreadable_folders,
            is_folder: item.is_folder,
            explanation,
            leftover,
        }
    }

    /// Bytes of the scanned node at a user-facing path (`/Applications/X.app`).
    fn size_at(&self, path: &str) -> u64 {
        self.tree.find(path.trim_start_matches('/')).map(|node| node.size).unwrap_or(0)
    }

    /// Whether an app-data box belongs to `app` (named after its bundle id or its name).
    fn is_data_of(&self, app: &InstalledApp, item: &InventoryBox) -> bool {
        if item.path.is_empty() || !APP_DATA_CATEGORIES.contains(&self.location(item).category.as_str()) {
            return false;
        }
        #[cfg(windows)]
        {
            if !item.is_folder || self.location(item).category != "app_data" { return false; }
            let Some(relative) = item.path.strip_prefix(&format!("{}/AppData/", self.home)) else {return false};
            if !matches!(relative.split_once('/'), Some(("Local" | "LocalLow" | "Roaming", child)) if !child.contains('/')) {return false}
            windows_data_matches(&item.name, app)
                && !self.apps.iter().any(|other| other.path != app.path && windows_data_matches(&item.name,other))
        }
        #[cfg(not(windows))]
        names_data_of(&item.name, app)
    }

    /// App-data boxes that belong to `app`.
    pub(crate) fn app_data(&self, app: &InstalledApp) -> Vec<&InventoryBox> {
        self.boxes().filter(|item| self.is_data_of(app, item)).collect()
    }

    /// Bundle ids of the apps that own a finding at `path`: those the knowledge base lists for
    /// the item it lives in, plus the installed app whose data that item is. The app-running
    /// guard then holds even when the folder isn't named like the running app.
    fn finding_owner_hints(&self, path: &str) -> Vec<String> {
        let Some(container) = self.find_containing_box(path) else { return Vec::new() };
        let mut hints = self.location(container).apps.clone();
        #[cfg(windows)]
        if path.contains("/AppData/Roaming/Code/") { hints.push("Code.exe".into()); }
        hints.extend(self.apps.iter().filter(|app| self.is_data_of(app, container)).filter_map(|app| app.bundle_id.clone()));
        hints
    }
}

/// Data folders that carry neither their app's name nor its bundle id (folder, bundle id),
/// both in lower case.
#[cfg(windows)]
fn windows_data_matches(folder: &str, app: &InstalledApp) -> bool {
    if app.packaged || ["Microsoft", "Windows", "Google", "Adobe", "Apple", "Packages", "Programs", "Temp", "Common", "StorageJanitor"].iter().any(|name| folder.eq_ignore_ascii_case(name)) {
        return false;
    }
    let product = app.name.trim_end_matches(" (User)").trim_end_matches(" (x64)");
    folder.eq_ignore_ascii_case(product)
        || (folder.eq_ignore_ascii_case("Code") && product == "Microsoft Visual Studio Code")
}

#[cfg(not(windows))]
const DATA_FOLDER_OWNERS: [(&str, &str); 2] =
    [("code", "com.microsoft.vscode"), ("code - insiders", "com.microsoft.vscodeinsiders")];

/// Whether a folder with this name holds `app`'s data: it is named after the app, after its
/// bundle id (alone, or with something before or after it), or is a known exception.
#[cfg(not(windows))]
fn names_data_of(folder_name: &str, app: &InstalledApp) -> bool {
    let folder = folder_name.to_lowercase();
    folder == app.name.to_lowercase()
        || app.bundle_id.as_deref().map(str::to_lowercase).is_some_and(|id| {
            folder == id
                || folder.starts_with(&format!("{id}."))
                || folder.ends_with(&format!(".{id}"))
                || DATA_FOLDER_OWNERS.contains(&(folder.as_str(), id.as_str()))
        })
}

/// One item the user can read about and act on.
#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct BoxDetail {
    pub path: String,
    pub name: String,
    pub bytes: u64,
    pub file_count: u64,
    pub unreadable_folders: u64,
    pub is_folder: bool,
    pub explanation: Location,
    /// Data left behind by an app that's no longer installed.
    pub leftover: bool,
}

// ── What's using space ────────────────────────────────────────────────────

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CategorySummary {
    id: String,
    name: String,
    description: String,
    system_data: bool,
    bytes: u64,
    file_count: u64,
    safe_bytes: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    disk: Option<DiskBreakdown>,
    scanned_bytes: u64,
    unreadable_folders: u64,
    /// Data-volume space the scan couldn't account for (protected or unreadable folders).
    not_visible_bytes: u64,
    full_disk_access: Option<bool>,
    categories: Vec<CategorySummary>,
    /// The largest items on the disk, whatever category they're in.
    biggest: Vec<BoxDetail>,
    /// The scan was stopped early.
    partial: bool,
}

fn data_volume_used(disk: Option<&DiskBreakdown>) -> u64 {
    disk.and_then(|breakdown| breakdown.volumes.iter().find(|volume| volume.mount_point == DATA_MOUNT))
        .map(|volume| volume.used_bytes)
        .unwrap_or(0)
}

/// Space on the Data volume the scan couldn't look inside.
pub fn not_visible_bytes(snapshot: &Snapshot, disk: Option<&DiskBreakdown>) -> u64 {
    data_volume_used(disk).saturating_sub(snapshot.scanned_bytes())
}

pub fn overview(snapshot: &Snapshot, disk: Option<DiskBreakdown>, access: Option<bool>) -> Overview {
    let categories = snapshot
        .inventory
        .iter()
        .filter_map(|total| {
            let category = snapshot.knowledge.categories.iter().find(|category| category.id == total.id)?;
            Some(CategorySummary {
                id: total.id.clone(),
                name: category.name.clone(),
                description: category.description.clone(),
                system_data: category.system_data,
                bytes: total.bytes,
                file_count: total.file_count,
                safe_bytes: total
                    .boxes
                    .iter()
                    .filter(|item| snapshot.location(item).verdict == Verdict::Safe && !snapshot.is_leftover(item))
                    .map(|item| item.bytes)
                    .sum(),
            })
        })
        .collect();
    let mut biggest: Vec<&InventoryBox> = snapshot.boxes().filter(|item| !item.path.is_empty()).collect();
    biggest.sort_by_key(|item| std::cmp::Reverse(item.bytes));
    Overview {
        not_visible_bytes: data_volume_used(disk.as_ref()).saturating_sub(snapshot.scanned_bytes()),
        disk,
        scanned_bytes: snapshot.scanned_bytes(),
        partial: snapshot.partial,
        unreadable_folders: snapshot.tree.unreadable,
        full_disk_access: access,
        categories,
        biggest: biggest.into_iter().take(25).map(|item| snapshot.detail(item)).collect(),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryDetail {
    id: String,
    bytes: u64,
    /// Largest first, at most `limit`.
    boxes: Vec<BoxDetail>,
    more_count: usize,
    more_bytes: u64,
}

pub fn category(snapshot: &Snapshot, id: &str, limit: usize) -> Option<CategoryDetail> {
    let total = snapshot.inventory.iter().find(|total| total.id == id)?;
    let rest = total.boxes.iter().skip(limit);
    Some(CategoryDetail {
        id: total.id.clone(),
        bytes: total.bytes,
        boxes: total.boxes.iter().take(limit).map(|item| snapshot.detail(item)).collect(),
        more_count: rest.clone().count(),
        more_bytes: rest.map(|item| item.bytes).sum(),
    })
}

// ── Free up space ─────────────────────────────────────────────────────────

/// A suggestion on the home screen: one sentence, one size, one action.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Recommendation {
    id: String,
    title: String,
    detail: String,
    bytes: u64,
    /// "review" (open its items) or "allowAccess" (Full Disk Access).
    action: String,
    items: Vec<BoxDetail>,
    item_count: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Home {
    total_bytes: u64,
    used_bytes: u64,
    free_bytes: u64,
    purgeable_bytes: u64,
    /// Everything safe to delete (rebuilds itself), largest first — the one-click set.
    pub(crate) safe: Vec<BoxDetail>,
    pub(crate) safe_bytes: u64,
    /// What removing the safe items would free right now: those the guards let through.
    /// Filled in by the command, which knows what is running.
    pub(crate) free_now_bytes: u64,
    recommendations: Vec<Recommendation>,
    /// Big things marked Keep that come with advice on making them smaller (Photos, Messages,
    /// cloud files). Not a suggestion: the app can't free these, only the user can.
    shrinkable: Vec<BoxDetail>,
    full_disk_access: Option<bool>,
    /// The scan was stopped early.
    partial: bool,
}

fn recommendation(id: &str, title: &str, detail: String, items: Vec<BoxDetail>) -> Option<Recommendation> {
    let bytes: u64 = items.iter().map(|item| item.bytes).sum();
    (bytes > 0).then(|| Recommendation {
        id: id.into(),
        title: title.into(),
        detail,
        bytes,
        action: "review".into(),
        item_count: items.len(),
        items,
    })
}

fn days_since(date: &str, now: chrono::DateTime<chrono::Utc>) -> Option<i64> {
    chrono::DateTime::parse_from_str(date, "%Y-%m-%d %H:%M:%S %z")
        .ok()
        .map(|then| (now - then.with_timezone(&chrono::Utc)).num_days())
}

/// A Keep item this big is worth pointing out, with how to make it smaller.
const WORTH_SHRINKING: u64 = 5_000_000_000;

/// Whether `path` is one of the folders the user asked never to be offered, or inside one.
fn is_excluded(path: &str, excluded: &[String]) -> bool {
    excluded.iter().any(|folder| path == folder || path.starts_with(&format!("{folder}/")))
}

/// `excluded` are folders the user never wants suggested; they stay visible everywhere else.
pub fn home(
    snapshot: &Snapshot,
    disk: Option<DiskBreakdown>,
    access: Option<bool>,
    excluded: &[String],
) -> Home {
    let details_in = |category: &str, filter: &dyn Fn(&InventoryBox) -> bool| -> Vec<BoxDetail> {
        snapshot
            .boxes()
            .filter(|item| !item.path.is_empty() && snapshot.location(item).category == category && filter(item))
            .map(|item| snapshot.detail(item))
            .collect()
    };

    // The Trash has its own suggestion: emptying it isn't "caches and logs".
    let mut safe: Vec<BoxDetail> = snapshot
        .boxes()
        .filter(|item| {
            let location = snapshot.location(item);
            // A leftover is only ever moved to the Trash, so it frees nothing in one click.
            !item.path.is_empty() && location.verdict == Verdict::Safe && location.category != "trash" && !snapshot.is_leftover(item)
        })
        .map(|item| snapshot.detail(item))
        .chain(snapshot.findings.app_caches.iter().map(|finding| snapshot.finding_detail(finding)))
        .collect();
    safe.retain(|item| !is_excluded(&item.path, excluded));
    safe.sort_by_key(|item| std::cmp::Reverse(item.bytes));

    let installers: &[&str] = if cfg!(windows) { &[".exe", ".msi", ".msix", ".zip", ".iso"] } else { &[".dmg", ".pkg", ".zip", ".iso", ".xip"] };
    let now = chrono::Utc::now();
    let unused_apps: Vec<BoxDetail> = snapshot
        .apps
        .iter()
        .filter(|app| !app.path.starts_with("/System/") && !app.needs_admin)
        .filter(|app| snapshot.on_scanned_drive(app))
        .filter(|app| app.last_used.as_deref().and_then(|date| days_since(date, now)).is_some_and(|days| days > UNUSED_APP_DAYS))
        .map(|app| snapshot.app_detail(app))
        .collect();
    let mut leftovers: Vec<BoxDetail> = snapshot
        .boxes()
        .filter(|item| !item.path.is_empty() && item.bytes >= LEFTOVER_MIN_BYTES && snapshot.is_leftover(item))
        .map(|item| snapshot.detail(item))
        .collect();
    leftovers.sort_by_key(|item| std::cmp::Reverse(item.bytes));

    let mut recommendations: Vec<Recommendation> = [
        recommendation(
            "trash",
            "Empty the Trash",
            "Files you already deleted. They keep using space until the Trash is emptied.".into(),
            details_in("trash", &|_| !cfg!(windows)),
        ),
        recommendation(
            "backups",
            "iPhone and iPad backups",
            "Local backups of your devices. Check that you have a newer backup before removing one.".into(),
            details_in("ios_backups", &|_| true),
        ),
        recommendation("crashes", "Crash reports", "Review saved diagnostics you no longer need.".into(),
            details_in("logs", &|item| cfg!(windows) && snapshot.location(item).verdict == Verdict::Review)),
        recommendation(
            "installers",
            "Installers and archives in Downloads",
            "Disk images, installers and zip archives. Installers you've already used are not needed again; check archives before removing them.".into(),
            details_in("downloads", &|item| installers.iter().any(|extension| item.name.to_lowercase().ends_with(extension))),
        ),
        recommendation(
            "developer",
            "Large developer files",
            "Review large files from development tools and local AI models.".into(),
            details_in("developer", &|item| {
                item.bytes >= 500_000_000 && snapshot.location(item).verdict == Verdict::Review
            }),
        ),
        recommendation(
            "build_folders",
            "Rebuildable files in code projects",
            "node_modules, build output and Python environments. Your project's install or build command brings them back.".into(),
            snapshot.findings.build_folders.iter().map(|finding| snapshot.finding_detail(finding)).collect(),
        ),
        recommendation(
            "large_files",
            "Large files you haven't changed in 6 months",
            (if cfg!(windows) { "Review large files on this drive before moving them to the Recycle Bin." } else { "Big files in your folders. Check whether you still need them; they go to the Trash, so you can get them back." }).into(),
            snapshot.findings.large_old_files.iter().map(|finding| snapshot.finding_detail(finding)).collect(),
        ),
        recommendation(
            "unused_apps",
            "Apps you haven't opened in 6 months",
            "Remove what you don't use; most can be reinstalled later.".into(),
            unused_apps,
        ),
        recommendation(
            "leftovers",
            "Left behind by deleted apps",
            "Settings and caches that no installed app seems to use any more.".into(),
            leftovers,
        ),
    ]
    .into_iter()
    .flatten()
    .collect();
    for recommendation in &mut recommendations {
        recommendation.items.retain(|item| !is_excluded(&item.path, excluded));
        recommendation.bytes = recommendation.items.iter().map(|item| item.bytes).sum();
        recommendation.item_count = recommendation.items.len();
    }
    recommendations.retain(|recommendation| recommendation.bytes > 0);
    recommendations.sort_by_key(|recommendation| std::cmp::Reverse(recommendation.bytes));

    let not_visible = not_visible_bytes(snapshot, disk.as_ref());
    if access == Some(false) && not_visible > 0 {
        recommendations.insert(
            0,
            Recommendation {
                id: "access".into(),
                title: "Let StorageJanitor measure the folders macOS keeps private".into(),
                detail: "Some of this is in folders macOS keeps private (like Photos, Mail and Messages) until you allow Full Disk Access; the rest belongs to macOS itself.".into(),
                bytes: not_visible,
                action: "allowAccess".into(),
                items: Vec::new(),
                item_count: 0,
            },
        );
    }

    let mut shrinkable: Vec<BoxDetail> = snapshot
        .boxes()
        .filter(|item| {
            let location = snapshot.location(item);
            !item.path.is_empty()
                && item.bytes >= WORTH_SHRINKING
                && location.verdict == Verdict::Keep
                && location.why.is_some()
                && ["photos", "mail_messages", "icloud", "cloud", "developer"].contains(&location.category.as_str())
        })
        .map(|item| snapshot.detail(item))
        .collect();
    shrinkable.sort_by_key(|item| std::cmp::Reverse(item.bytes));

    let total_bytes = disk.as_ref().map(|breakdown| breakdown.container_bytes).unwrap_or(0);
    let free_bytes = disk.as_ref().map(|breakdown| breakdown.free_bytes).unwrap_or(0);
    Home {
        total_bytes,
        used_bytes: total_bytes.saturating_sub(free_bytes),
        free_bytes,
        purgeable_bytes: disk.as_ref().map(|breakdown| breakdown.purgeable_bytes).unwrap_or(0),
        safe_bytes: safe.iter().map(|item| item.bytes).sum(),
        free_now_bytes: safe.iter().map(|item| item.bytes).sum(),
        safe,
        recommendations,
        shrinkable,
        full_disk_access: access,
        partial: snapshot.partial,
    }
}

// ── What grew ─────────────────────────────────────────────────────────────

/// An item that is bigger than it was at an earlier scan.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GrownItem {
    #[serde(flatten)]
    detail: BoxDetail,
    /// How much bigger it is now.
    grew_bytes: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Growth {
    /// When the scan being compared against was made; `None` when there is no earlier scan yet.
    since: Option<String>,
    grew_bytes: u64,
    item_count: usize,
    /// Most-grown first.
    items: Vec<GrownItem>,
}

/// Growth smaller than this is everyday churn, not worth listing.
const WORTH_LISTING: u64 = 200_000_000;

impl Snapshot {
    /// The sizes this scan found, for comparing a later scan against.
    /// `full_disk_access` is whether this scan could read the folders macOS keeps private.
    pub fn record(&self, timestamp: String, full_disk_access: bool) -> ScanRecord {
        ScanRecord {
            timestamp,
            full_disk_access,
            scanned_bytes: self.scanned_bytes(),
            items: self
                .boxes()
                .filter(|item| !item.path.is_empty() && item.bytes >= RECORDED_FROM_BYTES)
                .map(|item| (item.path.clone(), item.bytes))
                .collect(),
        }
    }
}

/// `full_disk_access` is whether the current scan had it. When the earlier scan did not, an
/// item it never saw (Photos, Mail) is newly visible, not newly grown, and is left out.
pub fn growth(snapshot: &Snapshot, earlier: Option<&ScanRecord>, full_disk_access: bool) -> Growth {
    let Some(earlier) = earlier else {
        return Growth { since: None, grew_bytes: 0, item_count: 0, items: Vec::new() };
    };
    let sees_more_than_earlier = full_disk_access && !earlier.full_disk_access;
    let seen_earlier: HashSet<&str> = earlier.items.iter().map(|(path, _)| path.as_str()).collect();
    let now: Vec<(String, u64)> = snapshot
        .boxes()
        .filter(|item| !item.path.is_empty() && (!sees_more_than_earlier || seen_earlier.contains(item.path.as_str())))
        .map(|item| (item.path.clone(), item.bytes))
        .collect();
    let grown = grown_since(earlier, &now, WORTH_LISTING);
    let items: Vec<GrownItem> = grown
        .iter()
        .filter_map(|item| Some(GrownItem { detail: snapshot.detail(snapshot.find_box(&item.path)?), grew_bytes: item.by() }))
        .collect();
    Growth {
        since: Some(earlier.timestamp.clone()),
        grew_bytes: items.iter().map(|item| item.grew_bytes).sum(),
        item_count: items.len(),
        items,
    }
}

// ── Behind the scenes ─────────────────────────────────────────────────────

/// Space that isn't a file the user can pick: snapshots, the Spotlight index, swap.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Fix {
    /// "snapshots" | "spotlight-check" | "restart".
    id: String,
    title: String,
    detail: String,
    /// Known size, when there is one (macOS doesn't report snapshot sizes).
    bytes: Option<u64>,
    /// The button, or `None` when the app can only explain (a restart is the user's to do).
    action: Option<String>,
    /// What happens if they go ahead, shown before they confirm.
    consequence: String,
    needs_password: bool,
    /// Whether going ahead removes something.
    removes: bool,
    /// Terminal commands for the person to run themselves, when the app can't do it (each with a Copy button).
    commands: Vec<String>,
}

#[cfg(windows)]
pub fn windows_fixes(snapshot: &Snapshot) -> Vec<Fix> {
    use storage_janitor_core::windows_os::recycle_bin;
    let drive = &snapshot.drive;
    let mut result = Vec::new();
    let mut add = |id: &str, title: &str, detail: &str, action: &str, bytes, consequence: &str| {
        result.push(Fix {
            id: id.into(), title: title.into(), detail: detail.into(), action: Some(action.into()), bytes,
            consequence: consequence.into(), needs_password: false, removes: id == "empty-bin", commands: Vec::new(),
        });
    };
    if let Some((count, bytes)) = recycle_bin(&drive.root).filter(|(n,_)| *n > 0) {
        add("empty-bin", "Empty the Recycle Bin", &format!("{count} deleted item(s) on {}", drive.root.display()),
            "Empty", Some(bytes), "Windows will ask for confirmation. Emptying the bin permanently removes these items from the selected drive.");
    }
    add("bin", "Review deleted files", "Restore files before emptying the bin.", "Open Recycle Bin", None,
        "File Explorer opens the Recycle Bin for all drives.");
    if !drive.removable {
        add("cleanup", "Disk Cleanup", "Choose temporary files and system files to remove from this drive.", "Review files", None,
            "Windows calculates how much space you can reclaim. Review the categories before confirming in Disk Cleanup.");
        add("restore", "Restore points", "Check how much space System Protection has reserved for previous versions.", "Manage", None,
            "Choose the drive in System Protection and select Configure. Deleting restore points removes the ability to return to those versions.");
    }
    if drive.system {
        let temp = snapshot.inventory.iter().find(|total| total.id == "temporary").map(|total|total.bytes);
        add("storage", "Storage Sense", "Review temporary files and set automatic cleanup preferences.", "Storage settings", temp,
            "Windows opens Storage settings. Review the schedule and Downloads options before turning on automatic cleanup.");
        let index = snapshot.size_at("/ProgramData/Microsoft/Search/Data");
        add("index", "Windows Search index", "Reduce the folders Windows indexes or rebuild a large index.", "Indexing options", (index > 0).then_some(index),
            "Use Modify to change indexed folders. Rebuilding under Advanced can temporarily make search results incomplete.");
        let swap = snapshot.size_at("/pagefile.sys");
        if swap > 0 {
            result.push(Fix { id:"paging".into(), title:"Windows paging file".into(), bytes:Some(swap),
                detail:"Windows uses this space when programs need more memory. Windows manages its size.".into(),
                action:None, consequence:String::new(), needs_password:false, removes:false, commands:Vec::new() });
        }
    }
    result
}

/// A healthy index is a few GB: below this much unreadable space it can't be unusually large.
const SPOTLIGHT_WORTH_CHECKING: u64 = 10_000_000_000;
const SWAP_WORTH_MENTIONING: u64 = 2_000_000_000;

/// `swap_bytes` is what the swap files hold now (a restart clears them). `only_macos_reads` is
/// the space the scan couldn't look inside although Full Disk Access is on (`None` without it).
/// The Spotlight index is part of that space. macOS won't let an app read the index's size, even
/// as administrator, so when there is enough of that space to matter the person is shown how to
/// check it in Terminal.
pub fn fixes(disk: Option<&DiskBreakdown>, swap_bytes: u64, only_macos_reads: Option<u64>) -> Vec<Fix> {
    let mut found = Vec::new();

    let snapshots = disk.map(|breakdown| time_machine_dates(&breakdown.local_snapshots)).unwrap_or_default();
    if !snapshots.is_empty() {
        let count = snapshots.len();
        found.push(Fix {
            id: "snapshots".into(),
            title: format!("macOS is keeping {count} backup snapshot{} on this disk", if count == 1 { "" } else { "s" }),
            detail: "Copies of recently changed files that macOS keeps on this disk between backups. They are counted in System Data, and macOS doesn't say how big they are.".into(),
            bytes: None,
            action: Some("Remove".into()),
            consequence: "Your files and the backups on your Time Machine disk are not touched. You lose the ability to restore the last day's versions without that disk connected.".into(),
            needs_password: false,
            removes: true,
            commands: Vec::new(),
        });
    }

    if let Some(unread_bytes) = only_macos_reads.filter(|unread_bytes| *unread_bytes >= SPOTLIGHT_WORTH_CHECKING) {
        found.push(Fix {
            id: "spotlight-check".into(),
            title: "Check the size of the Spotlight index".into(),
            detail: format!(
                "{:.1} GB of this disk can only be read by macOS. The Spotlight index, which makes search fast, may be part of it: it is normally a few GB, but on some Macs it grows to tens of GB. macOS doesn't let apps read its size, so you check it in Terminal.",
                unread_bytes as f64 / 1e9
            ),
            bytes: None,
            action: Some("Show how".into()),
            consequence: "Run the first command in Terminal to see the index's size. If it is tens of GB, the second makes macOS erase the index and build a new one: search results are incomplete for an hour or more while it works, and nothing else changes. If Terminal says \"Operation not permitted\", allow Full Disk Access for Terminal in System Settings, then try again.".into(),
            needs_password: true,
            removes: false,
            commands: vec!["sudo du -sh /System/Volumes/Data/.Spotlight-V100".into(), "sudo mdutil -E /System/Volumes/Data".into()],
        });
    }

    if swap_bytes >= SWAP_WORTH_MENTIONING {
        found.push(Fix {
            id: "restart".into(),
            title: "Restarting your Mac gives space back".into(),
            detail: "Memory that macOS has written to disk because apps needed more than fits in RAM. It is cleared when the Mac restarts.".into(),
            bytes: Some(swap_bytes),
            action: None,
            consequence: String::new(),
            needs_password: false,
            removes: false,
            commands: Vec::new(),
        });
    }
    found
}

// ── Apps ──────────────────────────────────────────────────────────────────

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppRow {
    #[serde(flatten)]
    app: InstalledApp,
    /// The app itself.
    bytes: u64,
    /// Its settings, caches and logs.
    data_bytes: u64,
    data: Vec<AppData>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppData {
    path: String,
    bytes: u64,
}

/// Apps a user installed (not macOS's own), largest first.
pub fn apps(snapshot: &Snapshot) -> Vec<AppRow> {
    let mut rows: Vec<AppRow> = snapshot
        .apps
        .iter()
        .filter(|app| !app.path.starts_with("/System/") && snapshot.on_scanned_drive(app))
        .map(|app| {
            let data = snapshot.app_data(app);
            AppRow {
                bytes: snapshot.app_bytes(app),
                data_bytes: data.iter().map(|item| item.bytes).sum(),
                data: data
                    .iter()
                    .map(|item| AppData { path: item.path.clone(), bytes: item.bytes })
                    .collect(),
                app: app.clone(),
            }
        })
        .collect();
    rows.sort_by_key(|row| std::cmp::Reverse(row.bytes + row.data_bytes));
    rows
}

// ── All folders ───────────────────────────────────────────────────────────

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TreeChild {
    name: String,
    /// User-facing path; empty for rolled-up small files (not drillable).
    path: String,
    size: u64,
    is_dir: bool,
    file_count: u64,
    unreadable_folders: u64,
    explanation: Option<Location>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TreeListing {
    path: String,
    size: u64,
    children: Vec<TreeChild>,
}

/// What a row in "Folders" says about the folder or file at `path`. A rule about the things
/// inside a folder (`/Applications`: each app is "Check first") doesn't describe the folder:
/// on the folder's own row its verdict would read as advice about the whole folder, which is
/// never removed as one. Such a folder is shown as its category, and kept.
fn folder_explanation(snapshot: &Snapshot, rules: &PathRules, path: &str) -> Option<Location> {
    let mut explanation = snapshot.knowledge.locations[rules.explain(path)?].clone();
    let about_its_contents = rules.contents(path).is_some();
    if about_its_contents && explanation.verdict != Verdict::Keep {
        if let Some(category) = snapshot.knowledge.categories.iter().find(|category| category.id == explanation.category) {
            explanation.title = category.name.clone();
            explanation.description = category.description.clone();
        }
        explanation.verdict = Verdict::Keep;
        explanation.why = None;
    }
    Some(explanation)
}

pub fn tree_listing(snapshot: &Snapshot, requested: Option<&str>) -> TreeListing {
    let relative = requested.unwrap_or_default().trim_matches('/');
    let (folder_path, folder) = match snapshot.tree.find(relative) {
        Some(folder) if !relative.is_empty() => (format!("/{relative}"), folder),
        _ => ("/".to_string(), snapshot.tree.as_ref()),
    };
    let rules = PathRules::new(&snapshot.home, &snapshot.knowledge);
    let children = folder
        .children
        .iter()
        .filter(|child| {
            let path = format!("{}/{}", folder_path.trim_end_matches('/'), child.name);
            !snapshot.removed_paths.contains(&path)
        })
        .map(|child| {
            let (name, path) = match child.kind {
                NodeKind::SmallFiles => (tree::small_files_name(child.file_count), String::new()),
                _ => (child.name.to_string(), format!("{}/{}", folder_path.trim_end_matches('/'), child.name)),
            };
            let explanation = (!path.is_empty()).then(|| folder_explanation(snapshot, &rules, &path)).flatten();
            TreeChild {
                name,
                path,
                size: child.size,
                is_dir: child.kind == NodeKind::Folder,
                file_count: child.file_count,
                unreadable_folders: child.unreadable,
                explanation,
            }
        })
        .collect();
    TreeListing {
        path: folder_path,
        size: folder.size,
        children,
    }
}

// ── Removal planning ──────────────────────────────────────────────────────

/// How the backend will treat one requested path — decided from the scan and the
/// knowledge base, never from anything the UI sends.
pub struct Removal {
    pub tier: Tier,
    pub disposal: Disposal,
    pub owner_hints: Vec<String>,
    pub bytes: u64,
}

/// `requested` is the whole batch: an app's own data becomes removable (to the
/// Trash) only when that app is being removed in the same batch.
pub fn plan_removal(snapshot: &Snapshot, path: &str, always_trash: bool, requested: &[String]) -> Removal {
    // An installed app always goes to the Trash (it may live in a subfolder with no entry of its own).
    if let Some(app) = snapshot.installed_app(path) {
        return Removal {
            tier: Tier::Review,
            disposal: Disposal::Trash,
            owner_hints: app.bundle_id.clone().into_iter().collect(),
            bytes: snapshot.app_bytes(app),
        };
    }
    if let Some(finding) = snapshot.find_finding(path) {
        let tier = match finding.kind.explain().3 {
            Verdict::Safe => Tier::Safe,
            _ => Tier::Review,
        };
        return Removal {
            tier,
            disposal: if tier == Tier::Safe && !always_trash { Disposal::Delete } else { Disposal::Trash },
            owner_hints: snapshot.finding_owner_hints(path),
            bytes: finding.bytes,
        };
    }
    let Some(item) = snapshot.find_box(path) else {
        return Removal { tier: Tier::Protected, disposal: Disposal::Trash, owner_hints: Vec::new(), bytes: 0 };
    };
    let location = snapshot.location(item);
    let data_of_removed_app = requested_app_of(snapshot, path, requested).is_some();
    let tier = match location.verdict {
        // A leftover is shown as "Check first", so it's handled as one: to the Trash.
        _ if snapshot.is_leftover(item) => Tier::Review,
        Verdict::Safe => Tier::Safe,
        Verdict::Review => Tier::Review,
        Verdict::Keep if data_of_removed_app => Tier::Review,
        Verdict::Keep => Tier::Protected,
    };
    // Items already in the Trash can only be deleted — moving them to the Trash means nothing.
    let in_trash = location.category == "trash";
    Removal {
        tier,
        // Only things that rebuild themselves are deleted outright; the rest go to the Trash.
        disposal: if tier == Tier::Safe && (in_trash || !always_trash) { Disposal::Delete } else { Disposal::Trash },
        owner_hints: location.apps.clone(),
        bytes: item.bytes,
    }
}

/// The app among `requested` whose data `path` is, if any: that data only goes with it.
pub fn requested_app_of<'a>(snapshot: &'a Snapshot, path: &str, requested: &[String]) -> Option<&'a InstalledApp> {

    snapshot
        .apps
        .iter()
        .filter(|app| snapshot.on_scanned_drive(app) && requested.contains(&app.path))
        .find(|app| snapshot.app_data(app).iter().any(|data| data.path == path))
}

/// Drops removed paths from every view so they reflect the removal without a rescan.
/// `deleted_bytes` is what was deleted outright (not moved to the Trash).
pub fn forget_removed(snapshot: &mut Snapshot, removed: &[&str], deleted_bytes: u64) {
    snapshot.deleted_bytes += deleted_bytes;
    snapshot.removed_paths.extend(removed.iter().map(|path| path.to_string()));
    // A removed build folder or file shrinks the item it lived in (e.g. its project).
    let removed_findings: Vec<(String, u64)> = snapshot
        .all_findings()
        .filter(|finding| removed.contains(&finding.path.as_str()))
        .map(|finding| (finding.path.clone(), finding.bytes))
        .collect();
    for (path, bytes) in &removed_findings {
        for total in &mut snapshot.inventory {
            if let Some(item) = total
                .boxes
                .iter_mut()
                .filter(|item| !item.path.is_empty() && path.starts_with(&format!("{}/", item.path)))
                .max_by_key(|item| item.path.len())
            {
                item.bytes = item.bytes.saturating_sub(*bytes);
                total.bytes = total.bytes.saturating_sub(*bytes);
            }
        }
    }
    // A finding goes when it was removed itself or lived under something that was.
    let still_there = |finding: &Finding| {
        !removed.iter().any(|gone| finding.path == *gone || finding.path.starts_with(&format!("{gone}/")))
    };
    snapshot.findings.app_caches.retain(still_there);
    snapshot.findings.build_folders.retain(still_there);
    snapshot.findings.large_old_files.retain(still_there);
    snapshot.apps.retain(|app| !removed.contains(&app.path.as_str()));
    for total in &mut snapshot.inventory {
        total.boxes.retain(|item| {
            let gone = removed.contains(&item.path.as_str());
            if gone {
                total.bytes -= item.bytes;
                total.file_count -= item.file_count;
            }
            !gone
        });
    }
}

#[cfg(all(test, not(windows)))]
mod tests {
    use super::*;
    use std::fs;

    const HOME: &str = "/Users/test";

    fn write_file(root: &Path, relative: &str, bytes: usize) {
        let path = root.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, vec![1u8; bytes]).unwrap();
    }

    fn app(name: &str, bundle_id: &str, path: &str) -> InstalledApp {
        InstalledApp {
            name: name.into(),
            bundle_id: Some(bundle_id.into()),
            path: path.into(),
            last_used: None,
            needs_admin: false,
        }
    }

    /// A fake Data volume: a leftover log, an installed app with data, an app in a
    /// subfolder, an app cache, and something in the Trash.
    fn snapshot() -> (tempfile::TempDir, Snapshot) {
        let disk = tempfile::tempdir().unwrap();
        let root = disk.path();
        write_file(root, "Users/test/Library/Logs/com.gone.app/old.log", 2_000_000);
        write_file(root, "Users/test/Library/Application Support/com.kept.app/db", 3_000_000);
        write_file(root, "Applications/Kept.app/Contents/binary", 1_000_000);
        write_file(root, "Applications/Utilities/Tool.app/Contents/binary", 1_000_000);
        write_file(root, "Users/test/Library/Caches/Google/Chrome/data", 4_000_000);
        write_file(root, "Users/test/.Trash/deleted.mov", 5_000_000);
        let tree = tree::scan(root, &ScanProgress::default());
        let apps = vec![
            app("Kept", "com.kept.app", "/Applications/Kept.app"),
            app("Tool", "com.tool.app", "/Applications/Utilities/Tool.app"),
        ];
        (disk, Snapshot::from_parts(HOME, tree, apps, std::iter::empty(), false))
    }

    #[test]
    fn an_excluded_folder_is_never_suggested() {
        let (_disk, snapshot) = snapshot();
        let excluded = vec!["/Users/test/Library/Caches/Google".to_string()];
        let home = home(&snapshot, None, Some(true), &excluded);
        assert!(home.safe.iter().all(|item| !item.path.contains("/Google/Chrome")), "inside an excluded folder");
        assert!(!is_excluded("/Users/test/Library/Caches/GoogleUpdater", &excluded), "a sibling with the same prefix is not excluded");
    }

    fn disk_with_snapshots() -> DiskBreakdown {
        DiskBreakdown {
            container_bytes: 500,
            free_bytes: 100,
            purgeable_bytes: 0,
            volumes: Vec::new(),
            other_volumes_bytes: 0,
            local_snapshots: vec![
                "com.apple.TimeMachine.2026-10-01-194723.local".into(),
                "com.apple.TimeMachine.2026-09-30-081500.local".into(),
                "com.apple.os.update-0E7F".into(),
            ],
        }
    }

    #[test]
    fn fixes_say_what_macos_keeps_and_how_to_check_the_spotlight_index() {
        let disk = disk_with_snapshots();
        let found = fixes(Some(&disk), 3_000_000_000, Some(4_000_000_000));
        let snapshots = found.iter().find(|fix| fix.id == "snapshots").expect("a snapshots fix");
        assert_eq!(snapshots.title, "macOS is keeping 2 backup snapshots on this disk", "the macOS update snapshot isn't ours to remove");
        assert!(snapshots.action.is_some() && snapshots.commands.is_empty());
        let restart = found.iter().find(|fix| fix.id == "restart").expect("a restart note");
        assert_eq!((restart.bytes, restart.action.is_some()), (Some(3_000_000_000), false));
        assert!(found.iter().all(|fix| !fix.id.starts_with("spotlight")), "too little unread space to hold a big index");

        let check = fixes(None, 0, Some(30_000_000_000));
        assert_eq!(check.len(), 1);
        assert_eq!(check[0].id, "spotlight-check");
        assert!(!check[0].removes && check[0].commands.len() == 2, "the app can't read the index, so it shows the commands");
        assert!(fixes(None, 0, None).is_empty(), "without Full Disk Access the unread space isn't known");
    }

    #[test]
    fn growth_is_listed() {
        let (_disk, snapshot) = snapshot();
        let chrome = "/Users/test/Library/Caches/Google/Chrome";
        let earlier = ScanRecord { timestamp: "2026-09-30T10:00:00Z".into(), scanned_bytes: 0, full_disk_access: true, items: vec![(chrome.into(), 0)] };
        // The test disk is tiny, so growth is measured here against the list's own threshold.
        let now: Vec<(String, u64)> = vec![(chrome.to_string(), WORTH_LISTING)];
        assert_eq!(grown_since(&earlier, &now, WORTH_LISTING).len(), 1);
        let view = growth(&snapshot, Some(&earlier), true);
        assert_eq!(view.since.as_deref(), Some("2026-09-30T10:00:00Z"));
    }

    #[test]
    fn growth_below_what_is_worth_listing_is_left_out() {
        let (_disk, snapshot) = snapshot();
        let chrome = "/Users/test/Library/Caches/Google/Chrome";
        let mut earlier = snapshot.record("2026-09-30T10:00:00Z".into(), true);
        assert!(earlier.items.is_empty(), "the test disk has nothing big enough to record");
        earlier.items.push((chrome.into(), 0));
        let view = growth(&snapshot, Some(&earlier), true);
        assert_eq!(view.item_count, 0, "4 MB of growth is below what is worth listing");
        assert_eq!(growth(&snapshot, None, true).since, None);
    }

    #[test]
    fn every_suggestion_lists_its_items() {
        let (_disk, snapshot) = snapshot();
        let home = home(&snapshot, None, Some(true), &[]);
        let leftovers = home.recommendations.iter().find(|recommendation| recommendation.id == "leftovers").expect("leftovers");
        assert!(!leftovers.items.is_empty() && leftovers.item_count == leftovers.items.len());
    }

    #[test]
    fn leftovers_are_trashed_even_in_safe_locations() {
        let (_disk, snapshot) = snapshot();
        let removal = plan_removal(&snapshot, "/Users/test/Library/Logs/com.gone.app", false, &[]);
        assert_eq!(removal.tier, Tier::Review, "shown as Check first, so handled as one");
        assert_eq!(removal.disposal, Disposal::Trash);
    }

    #[test]
    fn app_data_is_removable_only_together_with_its_app() {
        let (_disk, snapshot) = snapshot();
        let data = "/Users/test/Library/Application Support/com.kept.app";
        assert_eq!(plan_removal(&snapshot, data, false, &[]).tier, Tier::Protected);
        let batch = vec!["/Applications/Kept.app".to_string(), data.to_string()];
        let removal = plan_removal(&snapshot, data, false, &batch);
        assert_eq!(removal.tier, Tier::Review);
        assert_eq!(removal.disposal, Disposal::Trash);
    }

    #[test]
    fn a_data_folder_is_matched_to_its_app_by_name_id_or_known_exception() {
        let code = app("Visual Studio Code", "com.microsoft.VSCode", "/Applications/Visual Studio Code.app");
        assert!(names_data_of("Code", &code), "VS Code keeps its data in a folder called Code");
        assert!(names_data_of("com.microsoft.VSCode.ShipIt", &code));
        assert!(names_data_of("Visual Studio Code", &code));
        assert!(!names_data_of("Code", &app("Kept", "com.kept.app", "/Applications/Kept.app")), "the exception is for that app only");
        assert!(!names_data_of("Codex", &code));
    }

    #[test]
    fn apps_go_to_the_trash_even_from_subfolders() {
        let (_disk, snapshot) = snapshot();
        let removal = plan_removal(&snapshot, "/Applications/Utilities/Tool.app", false, &[]);
        assert_eq!(removal.tier, Tier::Review);
        assert_eq!(removal.disposal, Disposal::Trash);
        assert!(removal.bytes > 0);
    }

    #[test]
    fn unknown_paths_are_never_removable() {
        let (_disk, snapshot) = snapshot();
        assert_eq!(plan_removal(&snapshot, "/Users/test/Documents/thesis.pdf", false, &[]).tier, Tier::Protected);
    }

    #[test]
    fn trash_items_are_deleted_even_when_everything_goes_to_the_trash() {
        let (_disk, snapshot) = snapshot();
        let trashed = plan_removal(&snapshot, "/Users/test/.Trash/deleted.mov", true, &[]);
        assert_eq!((trashed.tier, trashed.disposal), (Tier::Safe, Disposal::Delete));
        let cache = plan_removal(&snapshot, "/Users/test/Library/Caches/Google/Chrome", true, &[]);
        assert_eq!((cache.tier, cache.disposal), (Tier::Safe, Disposal::Trash), "the user asked for undo");
    }

    #[test]
    fn the_trash_is_its_own_suggestion_not_part_of_one_click() {
        let (_disk, snapshot) = snapshot();
        let home = home(&snapshot, None, Some(true), &[]);
        assert!(home.safe.iter().all(|item| !item.path.contains("/.Trash")));
        assert!(home.safe.iter().any(|item| item.path.ends_with("/Google/Chrome")));
        let trash = home.recommendations.iter().find(|suggestion| suggestion.id == "trash").expect("trash suggestion");
        assert_eq!(trash.items.len(), 1);
    }

    #[test]
    fn build_folders_are_removable_and_shrink_their_project() {
        let disk = tempfile::tempdir().unwrap();
        let root = disk.path();
        write_file(root, "Users/test/Documents/web/.git/HEAD", 10);
        write_file(root, "Users/test/Documents/web/node_modules/react/index.js", 60_000_000);
        write_file(root, "Users/test/Documents/web/src/app.js", 1_000);
        let tree = tree::scan(root, &ScanProgress::default());
        let mut snapshot = Snapshot::from_parts(HOME, tree, Vec::new(), std::iter::empty(), false);
        let modules = "/Users/test/Documents/web/node_modules";
        let removal = plan_removal(&snapshot, modules, false, &[]);
        assert_eq!((removal.tier, removal.disposal), (Tier::Review, Disposal::Trash), "needs an install to come back");
        let project = snapshot.find_box("/Users/test/Documents/web").unwrap();
        assert_eq!(snapshot.detail(project).explanation.title, "Code project");
        let before = project.bytes;
        forget_removed(&mut snapshot, &[modules], 0);
        assert!(snapshot.find_box("/Users/test/Documents/web").unwrap().bytes < before);
        assert!(snapshot.find_finding(modules).is_none());
    }

    #[test]
    fn electron_app_caches_join_the_one_click_set() {
        let disk = tempfile::tempdir().unwrap();
        write_file(disk.path(), "Users/test/Library/Application Support/Slack/Cache/data", 30_000_000);
        write_file(disk.path(), "Users/test/Library/Application Support/Slack/IndexedDB/db", 30_000_000);
        let tree = tree::scan(disk.path(), &ScanProgress::default());
        let snapshot = Snapshot::from_parts(HOME, tree, Vec::new(), std::iter::empty(), false);
        let home = home(&snapshot, None, Some(true), &[]);
        let cache = home.safe.iter().find(|item| item.path.ends_with("/Slack/Cache")).expect("Slack's cache is safe");
        assert_eq!(cache.name, "Slack");
        let removal = plan_removal(&snapshot, &cache.path, false, &[]);
        assert_eq!((removal.tier, removal.disposal), (Tier::Safe, Disposal::Delete));
        let data = "/Users/test/Library/Application Support/Slack";
        assert_eq!(plan_removal(&snapshot, data, false, &[]).tier, Tier::Protected, "the app's data stays protected");
    }

    #[test]
    fn newly_visible_folders_are_not_counted_as_growth() {
        let disk = tempfile::tempdir().unwrap();
        write_file(disk.path(), "Users/test/Library/Caches/Google/Chrome/data", WORTH_LISTING as usize + 1_000_000);
        let tree = tree::scan(disk.path(), &ScanProgress::default());
        let snapshot = Snapshot::from_parts(HOME, tree, Vec::new(), std::iter::empty(), false);
        let without_access = ScanRecord { timestamp: "2026-09-30T10:00:00Z".into(), scanned_bytes: 0, full_disk_access: false, items: Vec::new() };
        assert_eq!(growth(&snapshot, Some(&without_access), true).item_count, 0, "seen for the first time, not grown");
        assert_eq!(growth(&snapshot, Some(&without_access), false).item_count, 1, "same access both times: it is new");
        let with_access = snapshot.record("2026-09-30T10:00:00Z".into(), true);
        assert!(with_access.full_disk_access);
        let mut smaller = with_access.clone();
        smaller.items.clear();
        assert_eq!(growth(&snapshot, Some(&smaller), true).item_count, 1);
    }

    #[test]
    fn leftovers_are_not_in_the_one_click_set() {
        let (_disk, snapshot) = snapshot();
        let leftover = "/Users/test/Library/Logs/com.gone.app";
        let home = home(&snapshot, None, Some(true), &[]);
        assert!(home.safe.iter().all(|item| item.path != leftover), "it only goes to the Trash, so it frees nothing in one click");
        let leftovers = home.recommendations.iter().find(|suggestion| suggestion.id == "leftovers").expect("leftovers");
        assert!(leftovers.items.iter().any(|item| item.path == leftover));
        let logs = overview(&snapshot, None, Some(true)).categories.into_iter().find(|category| category.id == "logs").expect("logs");
        assert_eq!(logs.safe_bytes, 0, "the only log folder here is a leftover");
    }

    #[test]
    fn a_cache_inside_an_apps_data_is_guarded_by_that_apps_id() {
        let disk = tempfile::tempdir().unwrap();
        write_file(disk.path(), "Users/test/Library/Application Support/Slack/Cache/data", 30_000_000);
        write_file(disk.path(), "Users/test/Library/Application Support/Slack/IndexedDB/db", 30_000_000);
        let tree = tree::scan(disk.path(), &ScanProgress::default());
        let apps = vec![app("Slack", "com.tinyspeck.slackmacgap", "/Applications/Slack.app")];
        let snapshot = Snapshot::from_parts(HOME, tree, apps, std::iter::empty(), false);
        let removal = plan_removal(&snapshot, "/Users/test/Library/Application Support/Slack/Cache", false, &[]);
        assert_eq!(removal.owner_hints, vec!["com.tinyspeck.slackmacgap".to_string()]);
    }

    #[test]
    fn a_removed_app_and_what_was_inside_a_removed_folder_are_forgotten() {
        let disk = tempfile::tempdir().unwrap();
        let root = disk.path();
        write_file(root, "Users/test/Documents/web/.git/HEAD", 10);
        write_file(root, "Users/test/Documents/web/node_modules/react/index.js", 60_000_000);
        write_file(root, "Applications/Kept.app/Contents/binary", 1_000_000);
        let tree = tree::scan(root, &ScanProgress::default());
        let installed = vec![app("Kept", "com.kept.app", "/Applications/Kept.app")];
        let mut snapshot = Snapshot::from_parts(HOME, tree, installed, std::iter::empty(), false);
        assert!(snapshot.find_finding("/Users/test/Documents/web/node_modules").is_some());
        forget_removed(&mut snapshot, &["/Users/test/Documents/web", "/Applications/Kept.app"], 0);
        assert!(snapshot.find_finding("/Users/test/Documents/web/node_modules").is_none(), "its project is gone");
        assert!(apps(&snapshot).is_empty(), "the uninstalled app is off the Apps screen");
    }

    #[test]
    fn a_folder_whose_rule_is_about_its_contents_is_not_given_their_verdict() {
        let (_disk, snapshot) = snapshot();
        let row = |folder: Option<&str>, path: &str| {
            let listing = tree_listing(&snapshot, folder);
            let child = listing.children.into_iter().find(|child| child.path == path).unwrap_or_else(|| panic!("no row for {path}"));
            let explanation = child.explanation.expect("an explanation");
            (explanation.title, explanation.verdict)
        };
        assert_eq!(row(None, "/Applications"), ("Applications".to_string(), Verdict::Keep), "the folder is never removed as a whole");
        assert_eq!(row(Some("/Applications"), "/Applications/Kept.app"), ("Application".to_string(), Verdict::Review), "each app keeps its own verdict");
        assert_eq!(row(Some("/Users/test/Library"), "/Users/test/Library/Logs"), ("Logs".to_string(), Verdict::Keep));
        assert_eq!(row(None, "/Users"), ("Accounts".to_string(), Verdict::Keep), "a Keep folder is already described as itself");
        let applications = tree_listing(&snapshot, None).children.into_iter().find(|child| child.path == "/Applications").unwrap();
        assert_eq!(applications.explanation.unwrap().why, None, "the advice about removing an app belongs to each app");
    }

    #[test]
    fn one_small_file_in_a_folder_listing_is_singular() {
        let (_disk, snapshot) = snapshot();
        let listing = tree_listing(&snapshot, Some("/Applications/Kept.app/Contents"));
        let names: Vec<&str> = listing.children.iter().map(|child| child.name.as_str()).collect();
        assert_eq!(names, vec!["1 small file"]);
    }

    #[test]
    fn removed_items_disappear_from_every_view() {
        let (_disk, mut snapshot) = snapshot();
        let chrome = "/Users/test/Library/Caches/Google/Chrome";
        let before = snapshot.scanned_bytes();
        forget_removed(&mut snapshot, &[chrome], 4_000_000);
        assert!(snapshot.find_box(chrome).is_none());
        assert_eq!(snapshot.scanned_bytes(), before - 4_000_000);
        let listing = tree_listing(&snapshot, Some("/Users/test/Library/Caches/Google"));
        assert!(listing.children.iter().all(|child| child.path != chrome));
    }
}
