//! Thin Tauri adapters: scan state plus the commands the React UI calls. What the
//! screens show is computed in `views`; every removal goes through the core `Cleaner`.

use crate::views::{self, AppRow, CategoryDetail, Fix, Growth, Home, Overview, Snapshot, TreeListing};
use base64::Engine;
use tauri::Emitter;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::Instant;
use storage_janitor_core::access::full_disk_access;
use storage_janitor_core::audit::{AuditEntry, AuditLog};
use storage_janitor_core::clean::{CleanOutcome, CleanRejection, CleanResult, Cleaner, Disposal};
use storage_janitor_core::fixes;
use storage_janitor_core::growth::{self, ScanStore};
use storage_janitor_core::license::{self, AllowanceMark, Entitlement, Feature, Licence, LicenceEvent, LicenceStore};
use storage_janitor_core::lowdisk;
use storage_janitor_core::memwatch;
use storage_janitor_core::running::RunningApps;
use storage_janitor_core::tier::Tier;
use storage_janitor_core::tree::ScanProgress;
use storage_janitor_core::volume::{disk_breakdown, DiskBreakdown};

/// Where "Buy a licence" sends people.
const PURCHASE_PAGE: &str = "https://storage-janitor.vercel.app/pricing/";

fn home_dir() -> String {
    std::env::var("HOME").unwrap_or_default()
}

fn audit_log_path() -> PathBuf {
    PathBuf::from(home_dir()).join("Library/Application Support/StorageJanitor/history.jsonl")
}

fn support_dir() -> PathBuf {
    PathBuf::from(home_dir()).join("Library/Application Support/StorageJanitor")
}

fn licence_store() -> LicenceStore {
    LicenceStore::new(support_dir().join("licence.key"))
}

fn allowance_mark() -> AllowanceMark {
    AllowanceMark::new(PathBuf::from(home_dir()).join("Library/Preferences/com.storagejanitor.app.allowance"))
}

/// What this copy may do: the licence on disk, and how much of the free allowance has been used.
fn entitlement() -> Entitlement {
    entitlement_from(licence_store().load(), &AuditLog::new(audit_log_path()), &allowance_mark())
}

/// The history says what was removed without a licence. The mark is a second note of that total,
/// kept outside the support folder, so deleting the history doesn't bring the allowance back.
fn entitlement_from(licence: Option<Licence>, history: &AuditLog, mark: &AllowanceMark) -> Entitlement {
    match history.read_all() {
        Ok(history) => Entitlement::new(licence, &history).remembering(mark),
        // The history is there but can't be read: what was already spent is unknown, so
        // nothing is left. (A missing history is a fresh allowance, and reads as empty.)
        Err(_) => {
            let mut unknown = Entitlement::new(licence, &[]);
            unknown.allowance_used = unknown.allowance_bytes;
            unknown
        }
    }
}

fn scan_store() -> ScanStore {
    ScanStore::new(support_dir().join("scans.jsonl"))
}

/// Scans made within this many hours count as "the same sitting": only the first is
/// remembered, and growth is measured against a scan older than that.
const SAME_SITTING_HOURS: i64 = 20;

/// A timestamp `hours` ago, in the one format scan records use (so they compare as text).
fn scan_timestamp(hours_ago: i64) -> String {
    (chrono::Utc::now() - chrono::Duration::hours(hours_ago)).to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

fn exclusions_path() -> PathBuf {
    support_dir().join("exclusions.json")
}

/// Folders the user asked never to have suggested.
fn exclusions() -> Vec<String> {
    std::fs::read_to_string(exclusions_path())
        .ok()
        .and_then(|contents| serde_json::from_str(&contents).ok())
        .unwrap_or_default()
}

#[tauri::command]
pub fn get_exclusions() -> Vec<String> {
    exclusions()
}

/// Adds or removes a folder from the never-suggest list; returns the new list.
#[tauri::command]
pub fn set_excluded(path: String, excluded: bool) -> Result<Vec<String>, String> {
    let mut folders = exclusions();
    folders.retain(|folder| folder != &path);
    if excluded {
        folders.push(path);
    }
    std::fs::create_dir_all(support_dir()).map_err(|create_error| create_error.to_string())?;
    let contents = serde_json::to_string_pretty(&folders).map_err(|json_error| json_error.to_string())?;
    std::fs::write(exclusions_path(), contents).map_err(|write_error| write_error.to_string())?;
    Ok(folders)
}

// ── Low-disk warning ─────────────────────────────────────────────────────

fn agent_path() -> PathBuf {
    PathBuf::from(home_dir()).join("Library/LaunchAgents").join(format!("{}.plist", lowdisk::AGENT_LABEL))
}

fn launchctl(action: &str, agent: &Path) {
    // A failure here leaves the agent file in place; it is then picked up at the next login.
    let _ = std::process::Command::new("/bin/launchctl").arg(action).arg(agent).output();
}

/// The agent's hourly run: warns once a day while less than a tenth of the disk is available.
/// The agent can outlive the licence it was turned on with, so the licence is checked each run.
pub fn check_disk() {
    if !entitlement().allows(Feature::LowDiskWarning) {
        return;
    }
    let Some(disk) = disk_breakdown() else { return };
    // What Finder calls "available": free now, plus what macOS clears by itself when asked.
    let available_bytes = disk.free_bytes + disk.purgeable_bytes;
    let marker = support_dir().join("low-disk-warned");
    let last_warned = std::fs::read_to_string(&marker).ok().and_then(|contents| contents.trim().parse().ok());
    let now = chrono::Utc::now().timestamp();
    if !lowdisk::should_warn(disk.container_bytes, available_bytes, last_warned, now) {
        return;
    }
    let available_gb = available_bytes as f64 / 1e9;
    let script = format!(
        "display notification \"Only {available_gb:.1} GB is available. Open StorageJanitor to see what is safe to remove.\" with title \"Your Mac is almost full\""
    );
    let shown = std::process::Command::new("/usr/bin/osascript").args(["-e", &script]).status();
    if shown.is_ok_and(|status| status.success()) {
        let _ = std::fs::create_dir_all(support_dir());
        let _ = std::fs::write(marker, now.to_string());
    }
}

/// At launch: if a background agent is on but points at another path (the app was moved, or an
/// earlier build wrote it), write it again for this copy.
pub fn repair_background_agents() {
    let Ok(executable) = std::env::current_exe() else { return };
    let executable = executable.to_string_lossy();
    for (agent, wanted) in [(agent_path(), lowdisk::agent_plist(&executable)), (memory_agent_path(), memory_agent_plist(&executable))] {
        match std::fs::read_to_string(&agent) {
            Ok(current) if current != wanted => {
                launchctl("unload", &agent);
                if std::fs::write(&agent, wanted).is_ok() {
                    launchctl("load", &agent);
                }
            }
            _ => {}
        }
    }
}

#[tauri::command]
pub fn get_low_disk_warning() -> bool {
    agent_path().exists()
}

/// Installs or removes the hourly check. Returns whether it is now on.
#[tauri::command]
pub fn set_low_disk_warning(enabled: bool) -> Result<bool, String> {
    if enabled {
        if !entitlement().allows(Feature::LowDiskWarning) {
            return Err("The low-disk warning needs the full version.".into());
        }
        let executable = std::env::current_exe().map_err(|path_error| path_error.to_string())?;
        let folder = agent_path().parent().map(Path::to_path_buf).ok_or("No LaunchAgents folder.")?;
        std::fs::create_dir_all(folder).map_err(|create_error| create_error.to_string())?;
        std::fs::write(agent_path(), lowdisk::agent_plist(&executable.to_string_lossy())).map_err(|write_error| write_error.to_string())?;
        launchctl("load", &agent_path());
    } else {
        launchctl("unload", &agent_path());
        match std::fs::remove_file(agent_path()) {
            Err(remove_error) if remove_error.kind() != std::io::ErrorKind::NotFound => return Err(remove_error.to_string()),
            _ => {}
        }
    }
    Ok(agent_path().exists())
}

// ── Memory watch ─────────────────────────────────────────────────────────

fn memory_agent_path() -> PathBuf {
    PathBuf::from(home_dir()).join("Library/LaunchAgents").join(format!("{}.plist", memwatch::AGENT_LABEL))
}

fn memory_agent_plist(executable: &str) -> String {
    memwatch::agent_plist(executable, &support_dir().join("memory-watch-errors.log").to_string_lossy())
}

/// The launch agent's run: watches memory until stopped. Never returns.
pub fn watch_memory() {
    if let Err(folder_error) = std::fs::create_dir_all(support_dir()) {
        eprintln!("couldn't create {}: {folder_error}", support_dir().display());
    }
    memwatch::run(&support_dir())
}

/// Asks macOS rather than trusting the agent file: the file can be there while the watcher isn't running.
fn memory_watcher_running() -> bool {
    // SAFETY: getuid has no arguments and can't fail.
    let service = format!("gui/{}/{}", unsafe { libc::getuid() }, memwatch::AGENT_LABEL);
    std::process::Command::new("/bin/launchctl")
        .args(["print", &service])
        .output()
        .is_ok_and(|output| memwatch::agent_is_running(&String::from_utf8_lossy(&output.stdout)))
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryWatch {
    /// The user turned it on.
    enabled: bool,
    /// macOS says the watcher is running now. On but not running means no warnings.
    running: bool,
}

#[tauri::command(async)]
pub fn get_memory_watch() -> MemoryWatch {
    MemoryWatch { enabled: memory_agent_path().exists(), running: memory_watcher_running() }
}

/// Starts or stops the background watcher, and says so only once macOS confirms it.
#[tauri::command(async)]
pub fn set_memory_watch(enabled: bool) -> Result<MemoryWatch, String> {
    let agent = memory_agent_path();
    launchctl("unload", &agent);
    if enabled {
        let executable = std::env::current_exe().map_err(|path_error| path_error.to_string())?;
        let folder = agent.parent().map(Path::to_path_buf).ok_or("No LaunchAgents folder.")?;
        std::fs::create_dir_all(folder).map_err(|create_error| create_error.to_string())?;
        std::fs::write(&agent, memory_agent_plist(&executable.to_string_lossy())).map_err(|write_error| write_error.to_string())?;
        launchctl("load", &agent);
        // launchctl reports no failure here, and the watcher takes a moment to start.
        let started = (0..10).any(|_| {
            std::thread::sleep(std::time::Duration::from_millis(200));
            memory_watcher_running()
        });
        if !started {
            return Err("Memory watch couldn't start, so you won't get warnings. Try again, or restart your Mac.".into());
        }
    } else if let Err(remove_error) = std::fs::remove_file(&agent) {
        if remove_error.kind() != std::io::ErrorKind::NotFound {
            return Err(remove_error.to_string());
        }
    }
    Ok(get_memory_watch())
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryApp {
    name: String,
    bytes: u64,
    /// A running app that can be asked to quit, not a command-line tool or this app.
    can_quit: bool,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryNow {
    /// 1 fine, 2 low, 4 critically low (what Activity Monitor's graph shows).
    pressure: u32,
    free_percent: u32,
    swap_used: u64,
    apps: Vec<MemoryApp>,
}

/// The Mac's memory right now. Cheap enough to poll.
#[tauri::command(async)]
pub fn get_memory_now() -> MemoryNow {
    let (sample, _) = memwatch::read_sample(chrono::Utc::now().timestamp());
    let running = RunningApps::current();
    MemoryNow {
        pressure: sample.pressure,
        free_percent: sample.free_percent,
        swap_used: sample.swap_used,
        apps: sample
            .apps
            .into_iter()
            .map(|(name, bytes)| MemoryApp {
                can_quit: name != "StorageJanitor" && running.owner_of(&format!("/{name}.app"), &[]).is_some(),
                name,
                bytes,
            })
            .collect(),
    }
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryHistory {
    /// Newest first.
    restarts: Vec<memwatch::Restart>,
    /// (Unix seconds, text), newest first.
    alerts: Vec<(i64, String)>,
}

/// What the watcher recorded: the warnings it showed and the state before each restart.
#[tauri::command(async)]
pub fn get_memory_history() -> MemoryHistory {
    let samples = memwatch::History::new(&support_dir()).load();
    let mut restarts = memwatch::restarts(&samples);
    restarts.truncate(3);
    MemoryHistory { restarts, alerts: memwatch::recent_alerts(&samples, 5) }
}

fn access() -> Option<bool> {
    full_disk_access(Path::new(&home_dir()))
}

/// The latest scan, shared by every view, plus the counters of the scan in flight.
#[derive(Default)]
pub struct ScanState {
    snapshot: Mutex<Option<Arc<Snapshot>>>,
    progress: Mutex<Arc<ScanProgress>>,
    /// The last disk measurement and when it was taken.
    disk: Mutex<Option<(Instant, DiskBreakdown)>>,
    /// Held for the whole of a removal, so two can't spend the same free allowance or
    /// overwrite each other's changes to the snapshot.
    removal: tauri::async_runtime::Mutex<()>,
    /// The Spotlight index's size, once the user has had it measured (it needs their password).
    spotlight_bytes: Mutex<Option<u64>>,
}

/// A refresh asks several commands for the disk at once; measuring it runs `tmutil`,
/// so they share one measurement for this long.
const DISK_FRESH_FOR: std::time::Duration = std::time::Duration::from_secs(2);

impl ScanState {
    fn spotlight_bytes(&self) -> Option<u64> {
        self.spotlight_bytes.lock().ok().and_then(|measured| *measured)
    }

    fn set_spotlight_bytes(&self, bytes: u64) {
        if let Ok(mut measured) = self.spotlight_bytes.lock() {
            *measured = Some(bytes);
        }
    }

    fn disk(&self) -> Option<DiskBreakdown> {
        let mut cached = self.disk.lock().ok()?;
        if let Some((taken, breakdown)) = cached.as_ref() {
            if taken.elapsed() < DISK_FRESH_FOR {
                return Some(breakdown.clone());
            }
        }
        let breakdown = disk_breakdown()?;
        *cached = Some((Instant::now(), breakdown.clone()));
        Some(breakdown)
    }

    /// After anything that changes free space, the next read measures again.
    fn forget_disk(&self) {
        if let Ok(mut cached) = self.disk.lock() {
            *cached = None;
        }
    }

    fn snapshot(&self) -> Option<Arc<Snapshot>> {
        self.snapshot.lock().ok().and_then(|slot| slot.clone())
    }
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanSummary {
    size_bytes: u64,
    file_count: u64,
    unreadable_folders: u64,
    /// Stopped early by `cancel_scan`: the results are incomplete.
    cancelled: bool,
}

/// Walks the whole Data volume into an in-memory tree (live, every time it's called)
/// and lists installed apps alongside.
#[tauri::command]
pub async fn start_scan(state: tauri::State<'_, ScanState>) -> Result<ScanSummary, String> {
    let progress = Arc::new(ScanProgress::default());
    if let Ok(mut current) = state.progress.lock() {
        current.cancelled.store(true, Ordering::Relaxed);
        *current = progress.clone();
    }
    let snapshot = tauri::async_runtime::spawn_blocking(move || Snapshot::scan(&home_dir(), &progress))
        .await
        .map_err(|join_error| join_error.to_string())?;
    let summary = ScanSummary {
        size_bytes: snapshot.tree.size,
        file_count: snapshot.tree.file_count,
        unreadable_folders: snapshot.tree.unreadable,
        cancelled: snapshot.partial,
    };
    // A complete scan is remembered (sizes only) so a later one can say what grew.
    // Failing to write it costs that comparison, never the scan.
    if !snapshot.partial {
        let _ = scan_store().save(snapshot.record(scan_timestamp(0), access() == Some(true)), &scan_timestamp(SAME_SITTING_HOURS));
    }
    if let Ok(mut slot) = state.snapshot.lock() {
        *slot = Some(Arc::new(snapshot));
    }
    Ok(summary)
}

/// Stops the scan in flight; `start_scan` then returns what it had read so far.
#[tauri::command]
pub fn cancel_scan(state: tauri::State<'_, ScanState>) {
    if let Ok(current) = state.progress.lock() {
        current.cancelled.store(true, Ordering::Relaxed);
    }
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveProgress {
    files: u64,
    bytes: u64,
    /// The area being read now.
    current: String,
    /// The biggest areas finished so far (name, bytes), largest first.
    found: Vec<(String, u64)>,
}

/// Counters of the scan in flight, polled by the UI while `start_scan` runs.
#[tauri::command]
pub fn scan_progress(state: tauri::State<'_, ScanState>) -> LiveProgress {
    let progress = state.progress.lock().map(|current| current.clone()).unwrap_or_default();
    let mut found = progress.finished.lock().map(|finished| finished.clone()).unwrap_or_default();
    found.sort_by_key(|area| std::cmp::Reverse(area.1));
    found.truncate(6);
    LiveProgress {
        files: progress.files.load(Ordering::Relaxed),
        bytes: progress.bytes.load(Ordering::Relaxed),
        current: progress.current.lock().map(|current| current.clone()).unwrap_or_default(),
        found,
    }
}

/// Volume sizes only — cheap, and available before any scan (the scan screen's progress uses it).
#[tauri::command(async)]
pub fn get_disk() -> Option<DiskBreakdown> {
    disk_breakdown()
}

#[tauri::command(async)]
pub fn get_home(state: tauri::State<'_, ScanState>) -> Option<Home> {
    let snapshot = state.snapshot()?;
    let entitlement = entitlement();
    let mut home = views::home(&snapshot, state.disk(), access(), &entitlement, &exclusions());
    // The button says what the removal sheet will: the same plan decides both.
    let paths: Vec<String> = home.safe.iter().map(|item| item.path.clone()).collect();
    let plans = plan_batch(&snapshot, &cleaner(RunningApps::current()), &paths, false, entitlement.allowance_left());
    settle_one_click(&mut home, &plans);
    Some(home)
}

#[tauri::command(async)]
pub fn get_overview(state: tauri::State<'_, ScanState>) -> Option<Overview> {
    state.snapshot().map(|snapshot| views::overview(&snapshot, state.disk(), access()))
}

#[tauri::command]
pub fn get_category(id: String, limit: Option<usize>, state: tauri::State<'_, ScanState>) -> Option<CategoryDetail> {
    state.snapshot().and_then(|snapshot| views::category(&snapshot, &id, limit.unwrap_or(400)))
}

#[tauri::command(async)]
pub fn get_tree(path: Option<String>, state: tauri::State<'_, ScanState>) -> Option<TreeListing> {
    state.snapshot().map(|snapshot| views::tree_listing(&snapshot, path.as_deref()))
}

#[tauri::command]
pub fn get_apps(state: tauri::State<'_, ScanState>) -> Vec<AppRow> {
    state.snapshot().map(|snapshot| views::apps(&snapshot)).unwrap_or_default()
}

#[tauri::command(async)]
pub fn get_growth(state: tauri::State<'_, ScanState>) -> Option<Growth> {
    let snapshot = state.snapshot()?;
    let records = scan_store().load();
    let baseline = growth::baseline(&records, &scan_timestamp(SAME_SITTING_HOURS));
    Some(views::growth(&snapshot, baseline, &entitlement(), access() == Some(true)))
}

#[tauri::command(async)]
pub fn get_fixes(state: tauri::State<'_, ScanState>) -> Vec<Fix> {
    state
        .snapshot()
        .map(|snapshot| {
            let disk = state.disk();
            // macOS shows the Spotlight index to an administrator only when the app has Full Disk Access.
            let only_macos_reads = (access() == Some(true)).then(|| views::not_visible_bytes(&snapshot, disk.as_ref()));
            views::fixes(disk.as_ref(), fixes::swap_bytes(), state.spotlight_bytes(), only_macos_reads, &entitlement())
        })
        .unwrap_or_default()
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FixReport {
    /// Space that came back, measured on the disk before and after.
    freed_bytes: u64,
    message: String,
    /// Set when the history couldn't be written: the fix happened but isn't recorded.
    log_error: Option<String>,
}

/// Carries out a fix. The licence is checked here; the fix is recorded in the history.
/// Measuring the Spotlight index removes nothing, so it is free and not recorded.
#[tauri::command]
pub async fn run_fix(id: String, state: tauri::State<'_, ScanState>) -> Result<FixReport, String> {
    if id == "spotlight-measure" {
        let index_bytes = tauri::async_runtime::spawn_blocking(fixes::spotlight_index_bytes)
            .await
            .map_err(|join_error| join_error.to_string())??;
        state.set_spotlight_bytes(index_bytes);
        return Ok(FixReport { freed_bytes: 0, message: views::spotlight_measured(index_bytes), log_error: None });
    }
    if !entitlement().allows(Feature::SystemFixes) {
        return Err("This fix needs the full version.".into());
    }
    let rebuilding = id == "spotlight";
    let outcome = tauri::async_runtime::spawn_blocking(move || match id.as_str() {
        "snapshots" => remove_local_snapshots(),
        "spotlight" => rebuild_spotlight_index(),
        _ => Err("Unknown fix.".into()),
    })
    .await
    .map_err(|join_error| join_error.to_string());
    // Whatever was measured while the fix ran is out of date, even if the fix stopped part-way.
    state.forget_disk();
    let report = outcome??;
    if rebuilding {
        // The index was just erased; it isn't offered again until it is measured large again.
        state.set_spotlight_bytes(0);
    }
    Ok(report)
}

/// One line in the history for a whole fix. Returns why it couldn't be written, if it couldn't:
/// a failed write doesn't undo the fix.
fn record_fix(trigger: &str, what: String, freed_bytes: u64) -> Option<String> {
    let timestamp = chrono::Utc::now().to_rfc3339();
    AuditLog::new(audit_log_path())
        .append(&AuditEntry {
            operation_id: format!("fix-{timestamp}"),
            timestamp,
            trigger: trigger.into(),
            path: what,
            bytes_freed: freed_bytes,
            status: "deleted".into(),
            regenerates: false,
            metered: false,
        })
        .err()
        .map(|append_error| append_error.to_string())
}

fn rebuild_spotlight_index() -> Result<FixReport, String> {
    fixes::rebuild_spotlight_index()?;
    Ok(FixReport {
        freed_bytes: 0,
        message: "macOS is rebuilding the index. The space comes back as it works; scan again later to see it.".into(),
        log_error: record_fix("Rebuild the Spotlight index", "The Spotlight search index (macOS builds a new one)".into(), 0),
    })
}

fn remove_local_snapshots() -> Result<FixReport, String> {
    let before = disk_breakdown().ok_or("Couldn't read the disk.")?;
    let dates = fixes::time_machine_dates(&before.local_snapshots);
    let mut removed = 0;
    let mut first_error = None;
    for date in &dates {
        match fixes::delete_snapshot(date) {
            Ok(()) => removed += 1,
            Err(message) => {
                first_error.get_or_insert(message);
            }
        }
    }
    if removed == 0 {
        return Err(first_error.unwrap_or_else(|| "There were no snapshots to remove.".into()));
    }
    // macOS hands the space back over a few seconds, so measure after a short wait.
    std::thread::sleep(std::time::Duration::from_secs(3));
    let freed_bytes = disk_breakdown().map(|after| after.free_bytes.saturating_sub(before.free_bytes)).unwrap_or(0);
    Ok(FixReport {
        freed_bytes,
        message: format!("Removed {removed} of {} snapshots. More space can come back over the next few minutes.", dates.len()),
        log_error: record_fix("Remove local snapshots", format!("{removed} of {} local Time Machine snapshots", dates.len()), freed_bytes),
    })
}

/// The deletion history, newest first.
#[tauri::command]
pub fn get_history() -> Vec<AuditEntry> {
    let mut entries = AuditLog::new(audit_log_path()).read_all().unwrap_or_default();
    entries.reverse();
    entries
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LicenceView {
    licensed: bool,
    /// The order reference of the licence in use.
    licence_id: Option<String>,
    issued: Option<String>,
    allowance_bytes: u64,
    allowance_used: u64,
    /// What the free version may still remove; `None` when licensed.
    allowance_left: Option<u64>,
}

fn licence_view() -> LicenceView {
    let entitlement = entitlement();
    LicenceView {
        licensed: entitlement.licensed(),
        licence_id: entitlement.licence.as_ref().map(|licence| licence.id.clone()),
        issued: entitlement.licence.as_ref().map(|licence| licence.issued.clone()),
        allowance_bytes: entitlement.allowance_bytes,
        allowance_used: entitlement.allowance_used,
        allowance_left: entitlement.allowance_left(),
    }
}

fn record_licence_event(event: &str, detail: &str) {
    // The log is a convenience record; failing to write it must never block the licence itself.
    let _ = license::record_event(
        &support_dir().join("licence.jsonl"),
        &LicenceEvent { timestamp: chrono::Utc::now().to_rfc3339(), event: event.into(), detail: detail.into() },
    );
}

#[tauri::command]
pub fn get_licence() -> LicenceView {
    licence_view()
}

/// Turns what the buyer typed into a signed licence. Today the key they are given IS the
/// signed licence; when a payment provider is wired in, its one activation call goes here.
fn exchange_key(key: &str) -> Result<String, String> {
    Ok(key.trim().to_string())
}

#[tauri::command]
pub fn activate_licence(key: String) -> Result<LicenceView, String> {
    let token = exchange_key(&key)?;
    match license::verify(&token) {
        Ok(licence) => {
            licence_store().save(&token).map_err(|save_error| format!("Couldn't save the license: {save_error}"))?;
            record_licence_event("activated", &licence.id);
            Ok(licence_view())
        }
        Err(licence_error) => {
            record_licence_event("rejected", &format!("{licence_error:?}"));
            Err(licence_error.message().into())
        }
    }
}

/// Opens the page where a licence is bought, in the default browser.
#[tauri::command]
pub fn open_purchase_page() -> Result<(), String> {
    std::process::Command::new("/usr/bin/open")
        .arg(PURCHASE_PAGE)
        .status()
        .map(|_| ())
        .map_err(|open_error| open_error.to_string())
}

/// Takes the licence off this Mac (the key itself stays valid).
#[tauri::command]
pub fn remove_licence() -> Result<LicenceView, String> {
    licence_store().clear().map_err(|clear_error| clear_error.to_string())?;
    record_licence_event("removed", "");
    Ok(licence_view())
}

/// Whether the app has Full Disk Access (`None` = can't tell). Cheap enough to poll.
#[tauri::command]
pub fn get_access() -> Option<bool> {
    access()
}

/// Opens System Settings ▸ Privacy & Security ▸ Full Disk Access.
#[tauri::command]
pub fn open_full_disk_access_settings() -> Result<(), String> {
    std::process::Command::new("/usr/bin/open")
        .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles")
        .status()
        .map(|_| ())
        .map_err(|open_error| open_error.to_string())
}

/// Shows an item selected in a Finder window.
#[tauri::command]
pub fn reveal_in_finder(path: String) -> Result<(), String> {
    if !Path::new(&path).exists() {
        return Err("This item no longer exists.".into());
    }
    std::process::Command::new("/usr/bin/open")
        .args(["-R", &path])
        .status()
        .map(|_| ())
        .map_err(|open_error| open_error.to_string())
}

/// An app's icon as a PNG data URL (cached under ~/Library/Caches/StorageJanitor).
#[tauri::command]
pub async fn get_app_icon(path: String) -> Option<String> {
    tauri::async_runtime::spawn_blocking(move || app_icon(&path)).await.ok().flatten()
}

fn app_icon(path: &str) -> Option<String> {
    if !path.ends_with(".app") {
        return None;
    }
    let bundle = Path::new(path);
    let icon_name = std::process::Command::new("/usr/libexec/PlistBuddy")
        .args(["-c", "Print :CFBundleIconFile"])
        .arg(bundle.join("Contents/Info.plist"))
        .output()
        .ok()
        .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_string())
        .filter(|name| !name.is_empty())?;
    let icon_file = if icon_name.ends_with(".icns") { icon_name } else { format!("{icon_name}.icns") };
    let source = bundle.join("Contents/Resources").join(icon_file);
    let cache = PathBuf::from(home_dir()).join("Library/Caches/StorageJanitor/icons");
    std::fs::create_dir_all(&cache).ok()?;
    let cached = cache.join(format!("{:x}.png", fnv1a(path.as_bytes())));
    if !cached.exists() {
        std::process::Command::new("/usr/bin/sips")
            .args(["-s", "format", "png", "-Z", "64"])
            .arg(&source)
            .arg("--out")
            .arg(&cached)
            .output()
            .ok()?;
    }
    let bytes = std::fs::read(&cached).ok()?;
    Some(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes)))
}

fn fnv1a(bytes: &[u8]) -> u64 {
    bytes
        .iter()
        .fold(0xcbf2_9ce4_8422_2325, |hash, byte| (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3))
}

/// Asks a running app to quit (like choosing Quit in its menu), so its files can be removed.
/// The app may take a while to answer (an unsaved-changes dialog), so this never runs on the main thread.
#[tauri::command]
pub async fn quit_app(name: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        if RunningApps::current().owner_of(&format!("/{name}.app"), &[]).is_none() {
            return Err(format!("{name} isn't open."));
        }
        // The name comes from the running-apps list; strip quotes anyway before it reaches AppleScript.
        let script = format!("tell application \"{}\" to quit", name.replace(['"', '\\'], ""));
        let status = std::process::Command::new("/usr/bin/osascript")
            .args(["-e", &script])
            .status()
            .map_err(|quit_error| quit_error.to_string())?;
        if status.success() {
            Ok(())
        } else {
            Err(format!("{name} didn't quit. Quit it yourself, then try again."))
        }
    })
    .await
    .map_err(|join_error| join_error.to_string())?
}

fn cleaner(running: RunningApps) -> Cleaner {
    // `/Applications` is allowed so apps can be moved to the Trash; the tier gate
    // means nothing there can ever be deleted outright.
    Cleaner::new(vec![home_dir(), "/Applications".into()])
        .with_trash(PathBuf::from(home_dir()).join(".Trash"))
        .with_running_apps(running)
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemovalPreviewItem {
    path: String,
    bytes: u64,
    disposal: Disposal,
    /// `None` when every guard clears it; otherwise why it will be skipped, in plain words.
    blocked_reason: Option<String>,
    /// When blocked by an open app: its name, so the UI can offer "Quit".
    running_app: Option<String>,
    /// Skipped only because the free version doesn't cover it; a licence unlocks it.
    needs_licence: bool,
}

fn describe_rejection(reason: CleanRejection, path: &str) -> String {
    match reason {
        CleanRejection::AppRunning => "Its app is open".into(),
        CleanRejection::NotSafeTier => "Marked Keep".into(),
        CleanRejection::OutsideAllowedRoots | CleanRejection::SymlinkEscape => "Outside your home folder".into(),
        CleanRejection::SystemOwned if path.starts_with("/Applications/") => {
            "Installed by the App Store or an installer — drag it to the Trash in Finder (asks for your password)".into()
        }
        // Only reached inside the home folder (elsewhere is refused first, as out of bounds),
        // where a root-owned item was put there with administrator rights, not by macOS.
        CleanRejection::SystemOwned => "Owned by the administrator account, not by you".into(),
        CleanRejection::NoTrash => "Trash isn't available".into(),
    }
}

/// The batch without anything inside another item of the batch: it goes, or stays, with that
/// item. Handled on its own it would be charged to the free limit twice, and would be gone
/// by the time its turn came. The preview and the removal both start from this list.
fn outermost(paths: Vec<String>) -> Vec<String> {
    let inside_another = |path: &String| paths.iter().any(|other| path.starts_with(&format!("{other}/")));
    paths.iter().filter(|path| !inside_another(path)).cloned().collect()
}

/// What will happen to one path in a batch.
struct Planned {
    removal: views::Removal,
    /// The guard that stops it, if any.
    rejection: Option<CleanRejection>,
    /// Stopped only by the free limit.
    needs_licence: bool,
}

impl Planned {
    fn going(&self) -> bool {
        self.rejection.is_none() && !self.needs_licence
    }

    /// Stopped by a guard that quitting an app won't lift: the app can never remove it.
    fn never_going(&self) -> bool {
        self.rejection.is_some_and(|reason| reason != CleanRejection::AppRunning)
    }
}

/// Decides a whole batch once, for the preview and the removal alike. An app's data is
/// removable only together with its app, so each path is planned against the paths that
/// will really go: if the app is stopped (a guard, or the free limit), its data stays too.
///
/// Stopping is final. An item stopped in one pass (by a guard or by the free limit) stays
/// stopped and is never charged to the allowance, even if stopping something else would
/// have made room for it. So each pass can only stop more, and the plan settles in at most
/// one pass per path. Planning the settled set again gives the same answer.
fn plan_batch(snapshot: &Snapshot, cleaner: &Cleaner, paths: &[String], always_trash: bool, allowance: Option<u64>) -> Vec<Planned> {
    let mut stopped: Vec<Option<Planned>> = paths.iter().map(|_| None).collect();
    // Apps are charged to the allowance first, so an app that fits isn't refused because its
    // own data, listed before it, used the room up.
    let mut apps_first: Vec<usize> = (0..paths.len()).collect();
    apps_first.sort_by_key(|&index| snapshot.installed_app(&paths[index]).is_none());
    loop {
        let going: Vec<String> = paths.iter().zip(&stopped).filter(|(_, stop)| stop.is_none()).map(|(path, _)| path.clone()).collect();
        let mut allowance_left = allowance;
        let mut cleared: Vec<Option<Planned>> = paths.iter().map(|_| None).collect();
        let mut stopped_more = false;
        for &index in &apps_first {
            let path = &paths[index];
            if stopped[index].is_some() {
                continue;
            }
            let removal = views::plan_removal(snapshot, path, always_trash, &going);
            let rejection = cleaner.rejection(path, removal.tier, removal.disposal, &removal.owner_hints);
            // The guards speak first; only a removal they allow is charged to the free allowance.
            let needs_licence =
                rejection.is_none() && views::is_metered(snapshot, path) && views::over_allowance(removal.bytes, &mut allowance_left);
            let plan = Planned { removal, rejection, needs_licence };
            if plan.going() {
                cleared[index] = Some(plan);
            } else {
                stopped[index] = Some(plan);
                stopped_more = true;
            }
        }
        if !stopped_more {
            return stopped.into_iter().zip(cleared).filter_map(|(stop, clear)| stop.or(clear)).collect();
        }
    }
}

/// Makes the home screen say what the removal sheet will, from the plan for its safe items
/// (one plan per item, in order). The button frees what the plan lets through. An item that
/// only waits for its app to be quit stays in the one-click set; one a guard will always
/// refuse (a cache owned by the administrator account) is not "safe to delete right now",
/// so it is left out of the set and its total.
fn settle_one_click(home: &mut Home, plans: &[Planned]) {
    let planned_bytes = |wanted: fn(&Planned) -> bool| plans.iter().filter(|plan| wanted(plan)).map(|plan| plan.removal.bytes).sum();
    home.free_now_bytes = planned_bytes(Planned::going);
    home.over_free_limit_bytes = planned_bytes(|plan| plan.needs_licence);
    let mut plan_of_each = plans.iter();
    home.safe.retain(|_| !plan_of_each.next().is_some_and(Planned::never_going));
    home.safe_bytes = home.safe.iter().map(|item| item.bytes).sum();
}

/// Dry run of a removal: what happens to each item, and what would be skipped and why.
#[tauri::command(async)]
pub fn preview_removal(paths: Vec<String>, always_trash: bool, state: tauri::State<'_, ScanState>) -> Vec<RemovalPreviewItem> {
    let Some(snapshot) = state.snapshot() else { return Vec::new() };
    let paths = outermost(paths);
    let running = RunningApps::current();
    let cleaner = cleaner(running.clone());
    let plans = plan_batch(&snapshot, &cleaner, &paths, always_trash, entitlement().allowance_left());
    paths
        .iter()
        .zip(plans)
        .map(|(path, plan)| {
            // Data kept back because its app is: say so, and count it with the app when the app is only open.
            let held_app = (plan.rejection == Some(CleanRejection::NotSafeTier))
                .then(|| views::requested_app_of(&snapshot, path, &paths))
                .flatten();
            let open_owner = match held_app {
                Some(app) => running.owner_of(&app.path, &app.bundle_id.clone().into_iter().collect::<Vec<_>>()),
                None if plan.rejection == Some(CleanRejection::AppRunning) => running.owner_of(path, &plan.removal.owner_hints),
                None => None,
            };
            RemovalPreviewItem {
                path: path.clone(),
                bytes: plan.removal.bytes,
                disposal: plan.removal.disposal,
                blocked_reason: if plan.needs_licence {
                    Some(OVER_FREE_LIMIT.into())
                } else if held_app.is_some() {
                    Some(APP_STAYS.into())
                } else {
                    plan.rejection.map(|reason| describe_rejection(reason, path))
                },
                running_app: open_owner.map(|app| app.name.clone()),
                needs_licence: plan.needs_licence,
            }
        })
        .collect()
}

const OVER_FREE_LIMIT: &str = "Over the free limit";
/// Why an app's data is skipped when the app itself isn't going.
const APP_STAYS: &str = "Its app isn't being removed, so its data stays";

/// An item of a batch that is still where it was, and why.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkippedItem {
    path: String,
    reason: String,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemovalReport {
    /// What the Cleaner did with each item it was handed, apps first.
    results: Vec<CleanResult>,
    /// Space freed right away (deleted items, and the deleted part of one that failed half-way).
    freed_bytes: u64,
    /// Moved to the Trash: freed once the Trash is emptied.
    trashed_bytes: u64,
    /// Set when the history couldn't be written. The batch stops there: the item being
    /// removed at that moment is gone but not recorded, and nothing after it was touched.
    log_error: Option<String>,
    /// Every item that was not removed (refused by a guard, failed, or over the free limit).
    skipped: Vec<SkippedItem>,
}

#[derive(serde::Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct RemovalProgress {
    done: usize,
    total: usize,
    path: String,
}

/// Removes a batch through the Cleaner's guards and records each item in the history.
/// `on_progress` is told how many items are done and which one is next.
fn remove_batch(
    snapshot: &Snapshot,
    cleaner: &Cleaner,
    log: &AuditLog,
    paths: &[String],
    always_trash: bool,
    entitlement: &Entitlement,
    mut on_progress: impl FnMut(usize, &str),
) -> RemovalReport {
    let timestamp = chrono::Utc::now().to_rfc3339();
    let operation_id = format!("op-{timestamp}");
    let plans = plan_batch(snapshot, cleaner, paths, always_trash, entitlement.allowance_left());
    let mut going: Vec<String> = paths.iter().zip(&plans).filter(|(_, plan)| plan.going()).map(|(path, _)| path.clone()).collect();
    // Apps first: an app's data may only go once the app itself really has.
    let mut order: Vec<usize> = (0..paths.len()).collect();
    order.sort_by_key(|&index| snapshot.installed_app(&paths[index]).is_none());

    let mut report = RemovalReport { results: Vec::new(), freed_bytes: 0, trashed_bytes: 0, log_error: None, skipped: Vec::new() };
    for (done, index) in order.into_iter().enumerate() {
        let (path, plan) = (&paths[index], &plans[index]);
        on_progress(done, path);
        // Every removal is recorded. Once the history can't be written, nothing more is removed.
        if report.log_error.is_some() {
            report.skipped.push(SkippedItem { path: path.clone(), reason: "Not removed: History couldn't be updated".into() });
            continue;
        }
        // The free limit is enforced here, not in the UI: an item over it is never handed to the Cleaner.
        if plan.needs_licence {
            report.skipped.push(SkippedItem { path: path.clone(), reason: OVER_FREE_LIMIT.into() });
            continue;
        }
        // Planned again against what has really gone: if its app is still here, an app's data
        // is back to Keep and the Cleaner refuses it.
        let removal = views::plan_removal(snapshot, path, always_trash, &going);
        let app_stayed = removal.tier == Tier::Protected && plan.removal.tier != Tier::Protected;
        let result = match plan.rejection {
            // What the plan stopped stays stopped, even if the guard would pass by now.
            Some(reason) => CleanResult { path: path.clone(), outcome: CleanOutcome::Rejected { reason } },
            None => cleaner.clean(path, removal.tier, removal.disposal, &removal.owner_hints),
        };
        let (status, bytes, skip_reason) = match &result.outcome {
            CleanOutcome::Deleted { bytes_freed } => {
                report.freed_bytes += bytes_freed;
                ("deleted".to_string(), *bytes_freed, None)
            }
            CleanOutcome::Trashed { bytes } => {
                report.trashed_bytes += bytes;
                ("trashed".to_string(), *bytes, None)
            }
            CleanOutcome::Rejected { reason } => {
                let why = if app_stayed { APP_STAYS.into() } else { describe_rejection(*reason, path) };
                (format!("rejected:{reason:?}"), 0, Some(why))
            }
            // A folder can fail part-way: what was deleted before the failure is still freed.
            CleanOutcome::Failed { message, bytes_freed } => {
                report.freed_bytes += bytes_freed;
                (format!("failed:{message}"), *bytes_freed, Some(format!("Couldn't be removed: {message}")))
            }
        };
        if let Some(reason) = skip_reason {
            going.retain(|still_going| still_going != path);
            report.skipped.push(SkippedItem { path: path.clone(), reason });
        }
        if let Err(append_error) = log.append(&AuditEntry {
            operation_id: operation_id.clone(),
            timestamp: timestamp.clone(),
            trigger: "Free up space".into(),
            path: path.clone(),
            bytes_freed: bytes,
            status,
            regenerates: removal.tier == Tier::Safe,
            metered: !entitlement.licensed() && views::is_metered(snapshot, path),
        }) {
            report.log_error = Some(append_error.to_string());
        }
        report.results.push(result);
    }
    report
}

/// Fails unless a line can be added to the history, creating the file if it isn't there yet.
fn history_is_writable() -> std::io::Result<()> {
    std::fs::create_dir_all(support_dir())?;
    std::fs::OpenOptions::new().create(true).append(true).open(audit_log_path()).map(|_| ())
}

/// Removes items through the Cleaner's guards — deleting what rebuilds itself,
/// trashing the rest — and records each one in the audit log.
#[tauri::command]
pub async fn remove_items(
    paths: Vec<String>,
    always_trash: bool,
    app: tauri::AppHandle,
    state: tauri::State<'_, ScanState>,
) -> Result<RemovalReport, String> {
    // One removal at a time: the allowance is read and spent, and the snapshot updated, under this lock.
    let _removal_turn = state.removal.lock().await;
    let snapshot = state.snapshot().ok_or("Scan first.")?;
    let paths = outermost(paths);
    history_is_writable().map_err(|history_error| format!("Nothing was removed, because History can't be written: {history_error}"))?;
    let cleaner = cleaner(RunningApps::current());
    let total = paths.len();
    let report = remove_batch(&snapshot, &cleaner, &AuditLog::new(audit_log_path()), &paths, always_trash, &entitlement(), |done, path| {
        // Progress for the UI; a failed emit only costs the progress bar, never the removal.
        let _ = app.emit("removal-progress", RemovalProgress { done, total, path: path.to_string() });
    });

    let removed: Vec<&str> = report
        .results
        .iter()
        .filter(|result| matches!(result.outcome, CleanOutcome::Deleted { .. } | CleanOutcome::Trashed { .. }))
        .map(|result| result.path.as_str())
        .collect();
    // Applied to the snapshot that is current now: a scan may have finished while this ran.
    if let Ok(mut slot) = state.snapshot.lock() {
        if let Some(current) = slot.as_mut() {
            views::forget_removed(Arc::make_mut(current), &removed, report.freed_bytes);
        }
    }
    state.forget_disk();
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use storage_janitor_core::apps::InstalledApp;
    use storage_janitor_core::tree;

    /// Outside the test Cleaner's roots, so its guards refuse it (as they would a root-owned app).
    const RUNNER_APP: &str = "/Applications/Runner.app";

    /// A home folder that is really on disk (the Cleaner resolves every path it is given),
    /// and a scan of a copy of it laid out like a Data volume, so the scan's paths are the real ones.
    struct Fixture {
        home: tempfile::TempDir,
        volume: tempfile::TempDir,
    }

    impl Fixture {
        /// Two apps with data (1.2 MB and 1.5 MB) and a file in the Trash. Neither app bundle is
        /// really on disk: Runner is outside the allowed roots, and Kept's folder exists without it.
        fn new() -> Self {
            let fixture = Self { home: tempfile::tempdir().unwrap(), volume: tempfile::tempdir().unwrap() };
            for (relative, bytes) in [
                ("Library/Application Support/com.runner.app/db", 1_200_000),
                ("Library/Application Support/com.kept.app/db", 1_500_000),
                (".Trash/deleted.mov", 5_000_000),
            ] {
                write_file(&fixture.home.path().join(relative), bytes);
                fixture.write_scanned(&fixture.in_home(relative), bytes);
            }
            fixture.write_scanned(&format!("{RUNNER_APP}/Contents/binary"), 500_000);
            fixture.write_scanned(&format!("{}/Contents/binary", fixture.kept_app()), 800_000);
            std::fs::create_dir_all(fixture.home.path().join("Applications")).unwrap();
            fixture
        }

        fn in_home(&self, relative: &str) -> String {
            format!("{}/{relative}", self.home.path().display())
        }

        fn runner_data(&self) -> String {
            self.in_home("Library/Application Support/com.runner.app")
        }

        fn kept_data(&self) -> String {
            self.in_home("Library/Application Support/com.kept.app")
        }

        fn kept_app(&self) -> String {
            self.in_home("Applications/Kept.app")
        }

        fn trashed(&self) -> String {
            self.in_home(".Trash/deleted.mov")
        }

        /// Puts a file where the scan will find it at the user-facing `path`.
        fn write_scanned(&self, path: &str, bytes: usize) {
            write_file(&self.volume.path().join(path.trim_start_matches('/')), bytes);
        }

        fn snapshot(&self) -> Snapshot {
            let scanned = tree::scan(self.volume.path(), &ScanProgress::default());
            let apps = vec![installed("Runner", "com.runner.app", RUNNER_APP), installed("Kept", "com.kept.app", &self.kept_app())];
            Snapshot::from_parts(&self.home.path().to_string_lossy(), scanned, apps, std::iter::empty(), false)
        }

        fn cleaner(&self) -> Cleaner {
            Cleaner::new(vec![self.home.path().to_string_lossy().into()]).with_trash(self.home.path().join(".Trash"))
        }

        /// The paths a plan lets through.
        fn going(&self, paths: &[String], allowance: Option<u64>) -> Vec<String> {
            let plans = plan_batch(&self.snapshot(), &self.cleaner(), paths, false, allowance);
            assert_eq!(plans.len(), paths.len(), "one plan per path, in order");
            paths.iter().zip(&plans).filter(|(_, plan)| plan.going()).map(|(path, _)| path.clone()).collect()
        }
    }

    fn write_file(path: &Path, bytes: usize) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, vec![1u8; bytes]).unwrap();
    }

    fn installed(name: &str, bundle_id: &str, path: &str) -> InstalledApp {
        InstalledApp { name: name.into(), bundle_id: Some(bundle_id.into()), path: path.into(), last_used: None, needs_admin: false }
    }

    fn licensed() -> Entitlement {
        Entitlement::new(Some(license::Licence::for_tests()), &[])
    }

    #[test]
    fn a_root_owned_item_in_the_home_folder_is_not_blamed_on_macos() {
        let reason = describe_rejection(CleanRejection::SystemOwned, "/Users/test/Library/Caches/node-gyp");
        assert!(!reason.contains("macOS") && reason.contains("administrator"), "{reason}");
    }

    #[test]
    fn what_the_app_can_never_remove_is_left_out_of_the_one_click_set() {
        let volume = tempfile::tempdir().unwrap();
        for (cache, bytes) in [("Google/Chrome", 3_000_000), ("pip", 2_000_000), ("Yarn", 1_000_000)] {
            write_file(&volume.path().join("Users/test/Library/Caches").join(cache).join("data"), bytes);
        }
        let scanned = tree::scan(volume.path(), &ScanProgress::default());
        let snapshot = Snapshot::from_parts("/Users/test", scanned, Vec::new(), std::iter::empty(), false);
        let mut home = views::home(&snapshot, None, Some(true), &licensed(), &[]);
        let caches: Vec<String> = home.safe.iter().map(|item| item.path.rsplit('/').next().unwrap().to_string()).collect();
        assert_eq!(caches, vec!["Chrome", "pip", "Yarn"], "largest first");
        let (chrome, yarn) = (home.safe[0].bytes, home.safe[2].bytes);

        // Chrome is open, pip's cache belongs to the administrator account, Yarn's can go.
        let stopped_by = [Some(CleanRejection::AppRunning), Some(CleanRejection::SystemOwned), None];
        let plans: Vec<Planned> = home
            .safe
            .iter()
            .zip(stopped_by)
            .map(|(item, rejection)| Planned {
                removal: views::Removal { tier: Tier::Safe, disposal: Disposal::Delete, owner_hints: Vec::new(), bytes: item.bytes },
                rejection,
                needs_licence: false,
            })
            .collect();
        settle_one_click(&mut home, &plans);

        let left: Vec<&str> = home.safe.iter().map(|item| item.path.rsplit('/').next().unwrap()).collect();
        assert_eq!(left, vec!["Chrome", "Yarn"], "quitting Chrome frees its cache; nothing frees pip's");
        assert_eq!(home.safe_bytes, chrome + yarn);
        assert_eq!(home.free_now_bytes, yarn);
    }

    #[test]
    fn an_item_inside_another_item_of_the_batch_goes_with_it() {
        let batch = ["/a/project", "/a/project/node_modules", "/a/project-old", "/b/file"].map(String::from).to_vec();
        assert_eq!(outermost(batch), ["/a/project", "/a/project-old", "/b/file"].map(String::from).to_vec());
    }

    #[test]
    fn app_data_goes_with_its_app_when_there_is_no_limit() {
        let fixture = Fixture::new();
        let paths = vec![fixture.kept_data(), fixture.kept_app()];
        assert_eq!(fixture.going(&paths, None), paths);
        assert!(fixture.going(&[fixture.kept_data()], None).is_empty(), "never on its own");
    }

    #[test]
    fn data_never_goes_when_its_app_is_stopped_by_a_guard_or_the_limit() {
        let fixture = Fixture::new();
        // The reviewer's trace: stopping the first app's data frees allowance, which must not
        // let the second app's data go while its app stays.
        let paths = vec![fixture.runner_data(), RUNNER_APP.to_string(), fixture.kept_data(), fixture.kept_app()];
        let allowance = Some(2_100_000);
        let plans = plan_batch(&fixture.snapshot(), &fixture.cleaner(), &paths, false, allowance);
        assert_eq!(plans[1].rejection, Some(CleanRejection::OutsideAllowedRoots));
        assert_eq!(plans[0].rejection, Some(CleanRejection::NotSafeTier), "its app stays, so it is Keep again");
        assert!(plans[2].needs_licence, "stopped by the limit in the first pass, and stays stopped");
        let cleared = fixture.going(&paths, allowance);
        assert_eq!(cleared, vec![fixture.kept_app()]);
        // The sheet sends only what the preview cleared; the removal must plan it the same way.
        assert_eq!(fixture.going(&cleared, allowance), cleared);
    }

    #[test]
    fn a_tight_allowance_cannot_flip_the_plan_back_and_forth() {
        let fixture = Fixture::new();
        // Only one of the app and its data fits. The old loop swung between "data goes" and
        // "app goes" and stopped on whichever pass came last. The app is charged first, so in
        // either order the app goes and its data stays.
        let allowance = Some(2_000_000);
        let data_first = fixture.going(&[fixture.kept_data(), fixture.kept_app()], allowance);
        assert_eq!(data_first, vec![fixture.kept_app()]);
        let app_first = fixture.going(&[fixture.kept_app(), fixture.kept_data()], allowance);
        assert_eq!(app_first, vec![fixture.kept_app()]);
        assert_eq!(fixture.going(&app_first, allowance), app_first, "the removal plans what the preview cleared the same way");
    }

    #[test]
    fn emptying_the_trash_is_not_checked_against_the_allowance() {
        let fixture = Fixture::new();
        let paths = vec![fixture.trashed(), fixture.kept_app()];
        let plans = plan_batch(&fixture.snapshot(), &fixture.cleaner(), &paths, false, Some(900_000));
        assert!(plans.iter().all(Planned::going), "5 MB in the Trash costs nothing, so the app still fits");
        assert!(plans[0].removal.bytes > 900_000);
    }

    #[test]
    fn when_an_app_cannot_be_removed_its_data_is_kept() {
        let fixture = Fixture::new();
        let log = AuditLog::new(fixture.volume.path().join("history.jsonl"));
        // The data is listed first; the app is still handled first. The app isn't really on
        // disk, so moving it to the Trash fails, as it would for a locked bundle.
        let paths = vec![fixture.kept_data(), fixture.kept_app()];
        let mut progress = Vec::new();
        let report = remove_batch(&fixture.snapshot(), &fixture.cleaner(), &log, &paths, false, &licensed(), |done, path| {
            progress.push((done, path.to_string()))
        });
        assert_eq!(progress, vec![(0, fixture.kept_app()), (1, fixture.kept_data())]);
        assert!(matches!(report.results[0].outcome, CleanOutcome::Failed { .. }), "{:?}", report.results[0]);
        assert_eq!(report.results[1].path, fixture.kept_data());
        assert_eq!(report.results[1].outcome, CleanOutcome::Rejected { reason: CleanRejection::NotSafeTier }, "never handed over as removable");
        assert!(Path::new(&fixture.kept_data()).join("db").exists(), "the data is still there");
        assert_eq!(report.skipped.len(), 2);
        assert!(report.skipped[0].path == fixture.kept_app() && report.skipped[0].reason.starts_with("Couldn't be removed"));
        assert_eq!(report.skipped[1].reason, APP_STAYS);
        assert_eq!((report.freed_bytes, report.trashed_bytes, report.log_error.is_none()), (0, 0, true));
        let history = log.read_all().unwrap();
        assert_eq!(history.len(), 2, "refusals and failures are recorded too");
        assert!(history[0].status.starts_with("failed:") && history[1].status == "rejected:NotSafeTier");
    }

    #[test]
    fn an_app_and_its_data_go_to_the_trash_together() {
        let fixture = Fixture::new();
        write_file(&Path::new(&fixture.kept_app()).join("Contents/binary"), 800_000);
        let log = AuditLog::new(fixture.volume.path().join("history.jsonl"));
        let paths = vec![fixture.kept_data(), fixture.kept_app()];
        let report = remove_batch(&fixture.snapshot(), &fixture.cleaner(), &log, &paths, false, &licensed(), |_, _| {});
        assert!(report.skipped.is_empty() && report.trashed_bytes > 2_000_000 && report.freed_bytes == 0);
        assert!(fixture.home.path().join(".Trash/Kept.app/Contents/binary").exists());
        assert!(fixture.home.path().join(".Trash/com.kept.app/db").exists());
        assert!(!Path::new(&fixture.kept_data()).exists());
    }

    #[test]
    fn the_batch_stops_when_the_history_cannot_be_written() {
        let fixture = Fixture::new();
        // A folder where the history file should be: every append fails.
        let log = AuditLog::new(fixture.volume.path());
        let paths = vec![fixture.kept_app(), fixture.trashed()];
        let report = remove_batch(&fixture.snapshot(), &fixture.cleaner(), &log, &paths, false, &licensed(), |_, _| {});
        assert!(report.log_error.is_some());
        assert_eq!(report.results.len(), 1, "the second item was never handed to the Cleaner");
        assert_eq!(report.skipped.last().map(|item| item.path.as_str()), Some(fixture.trashed().as_str()));
        assert!(Path::new(&fixture.trashed()).exists());
    }

    #[test]
    fn deleting_the_history_file_does_not_reset_the_free_allowance() {
        let folder = tempfile::tempdir().unwrap();
        let history_file = folder.path().join("support/history.jsonl");
        std::fs::create_dir_all(history_file.parent().unwrap()).unwrap();
        let history = AuditLog::new(&history_file);
        let mark = AllowanceMark::new(folder.path().join("elsewhere/allowance"));
        history
            .append(&AuditEntry {
                operation_id: "op-1".into(),
                timestamp: "2026-10-13T10:00:00Z".into(),
                trigger: "Free up space".into(),
                path: "/Users/test/Library/Caches/Example".into(),
                bytes_freed: 1_500_000_000,
                status: "deleted".into(),
                regenerates: true,
                metered: true,
            })
            .unwrap();
        assert_eq!(entitlement_from(None, &history, &mark).allowance_left(), Some(500_000_000));

        std::fs::remove_dir_all(history_file.parent().unwrap()).unwrap();
        assert_eq!(entitlement_from(None, &history, &mark).allowance_left(), Some(500_000_000), "the support folder is gone, the allowance is not back");
    }
}
