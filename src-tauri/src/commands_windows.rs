use std::os::windows::process::CommandExt;
use std::process::Command;
use storage_janitor_core::windows_os as win;
use winreg::{
    enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE},
    RegKey,
};

use storage_janitor_core::volume::{drives, Drive};

#[tauri::command(async)]
pub fn get_drives() -> Vec<Drive> {
    drives()
}

fn support_dir() -> PathBuf {
    PathBuf::from(std::env::var_os("LOCALAPPDATA").expect("Windows supplies LOCALAPPDATA"))
        .join("StorageJanitor")
}

fn audit_log_path() -> PathBuf {
    support_dir().join("history.jsonl")
}
fn access() -> Option<bool> {
    None
}

fn cleaner(snapshot: &Snapshot, running: RunningApps) -> Cleaner {
    let drive = &snapshot.drive;
    let root = if !drive.system && drive.profile().is_none() {
        Some(drive.root.clone())
    } else {
        win::native_on(&drive.root, &snapshot.home)
    };
    Cleaner::new(root.into_iter().map(|p| p.display().to_string()).collect())
        .on_drive(drive.clone())
        .with_trash(drive.root.clone())
        .with_running_apps(running)
}

#[tauri::command(async)]
pub fn get_fixes(state: tauri::State<'_, ScanState>) -> Vec<Fix> {
    state
        .snapshot()
        .filter(|snapshot| snapshot.drive.mounted())
        .map(|snapshot| views::windows_fixes(&snapshot))
        .unwrap_or_default()
}

fn windows_fix(id: &str, snapshot: &Snapshot) -> Result<FixReport, String> {
    let drive = &snapshot.drive;
    let root = &drive.root;
    if id == "empty-bin" {
        history_is_writable().map_err(|e| e.to_string())?;
        let before = drive.breakdown().ok_or("Drive unavailable.")?;
        let (count, _) = win::recycle_bin(root).ok_or("Cannot read the Recycle Bin.")?;
        if count == 0 {
            return Err("The Recycle Bin is already empty.".into());
        }
        win::empty_recycle_bin(root)?;
        let (left, _) = win::recycle_bin(root).ok_or("Check the Recycle Bin in File Explorer.")?;
        if left >= count {
            return Err("The Recycle Bin was not emptied.".into());
        }
        let freed_bytes = drive
            .breakdown()
            .map_or(0, |disk| disk.free_bytes.saturating_sub(before.free_bytes));
        let message = format!(
            "Removed {} of {count} items on {}",
            count - left,
            root.display()
        );
        return Ok(FixReport {
            freed_bytes,
            log_error: record_fix("Empty Recycle Bin", message.clone(), freed_bytes),
            message,
        });
    }
    let mut command = match id {
        "cleanup" => {
            let mut cmd = win::utility("cleanmgr.exe");
            cmd.args(["/d", &root.to_string_lossy()[..2]]);
            Some(cmd)
        }
        "restore" => Some(win::utility("SystemPropertiesProtection.exe")),
        "index" => {
            let mut cmd = win::utility("control.exe");
            cmd.args(["/name", "Microsoft.IndexingOptions"]);
            Some(cmd)
        }
        _ => None,
    };
    if let Some(cmd) = command.as_mut() {
        cmd.spawn().map_err(|e| e.to_string())?;
    } else {
        open_windows_page(id)?;
    }
    Ok(FixReport {
        freed_bytes: 0,
        message: "Opened in Windows.".into(),
        log_error: None,
    })
}

fn explorer() -> Command {
    Command::new(
        PathBuf::from(std::env::var_os("SystemRoot").expect("Windows supplies SystemRoot"))
            .join("explorer.exe"),
    )
}

pub fn open_windows_page(id: &str) -> Result<(), String> {
    let page = match id {
        "storage" => "ms-settings:storagesense",
        "apps" => "ms-settings:appsfeatures",
        "bin" => "shell:RecycleBinFolder",
        _ => return Err("Unknown Windows page.".into()),
    };
    explorer()
        .arg(page)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn open_full_disk_access_settings() -> Result<(), String> {
    open_windows_page("storage")
}

#[tauri::command]
pub fn reveal_in_finder(path: String, state: tauri::State<'_, ScanState>) -> Result<(), String> {
    let path = if path == "history:" {
        audit_log_path()
    } else {
        let snapshot = state.snapshot().ok_or("Scan first.")?;
        if !snapshot.drive.mounted() {
            return Err("Drive disconnected.".into());
        }
        win::native_on(&snapshot.drive.root, &path).ok_or("Invalid drive path.")?
    };
    if !path.exists() {
        return Err("The item is no longer here.".into());
    }
    explorer()
        .raw_arg(format!(r#"/select,"{}""#, path.display()))
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_app_icon(path: String, state: tauri::State<'_, ScanState>) -> Option<String> {
    state.snapshot()?.installed_app(&path)?.icon.clone()
}

#[tauri::command(async)]
pub fn quit_app(name: String) -> Result<(), String> {
    win::close_app(&name)
}

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const MEMORY: &str = "StorageJanitorMemory";
const DISK: &str = "StorageJanitorDisk";

fn enabled(name: &str) -> bool {
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(RUN_KEY, KEY_READ)
        .and_then(|key| key.get_value::<String, _>(name))
        .is_ok()
}

fn worker_lock(name: &str) -> std::io::Result<std::fs::File> {
    std::fs::create_dir_all(support_dir())?;
    let file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(support_dir().join(format!("{name}.lock")))?;
    file.try_lock()?;
    Ok(file)
}

fn worker_running(name: &str) -> bool {
    worker_lock(name).is_err_and(|e| e.kind() == std::io::ErrorKind::WouldBlock)
}

fn configure_worker(name: &str, flag: &str, on: bool) -> std::io::Result<()> {
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey_with_flags(RUN_KEY, KEY_READ | KEY_WRITE)?;
    if on {
        let exe = std::env::current_exe()?;
        let previous: Option<String> = key.get_value(name).ok();
        key.set_value(name, &format!(r#""{}" {flag}"#, exe.display()))?;
        if !worker_running(name) {
            if let Err(error) = Command::new(exe)
                .arg(flag)
                .creation_flags(0x08000000)
                .spawn()
            {
                match previous {
                    Some(value) => key.set_value(name, &value)?,
                    None => key.delete_value(name)?,
                }
                return Err(error);
            }
        }
    } else if let Err(e) = key.delete_value(name) {
        if e.kind() != std::io::ErrorKind::NotFound {
            return Err(e);
        }
    }
    Ok(())
}

pub fn repair_background_agents() {
    for (name, flag) in [(MEMORY, "--watch-memory"), (DISK, "--check-disk")] {
        if enabled(name) {
            let _ = configure_worker(name, flag, true);
        }
    }
}

pub fn watch_memory() {
    if let Ok(_lock) = worker_lock(MEMORY) {
        memwatch::run_while(&support_dir(), || enabled(MEMORY));
    }
}

pub fn check_disk() {
    let Ok(_lock) = worker_lock(DISK) else { return };

    while enabled(DISK) {
        for drive in drives() {
            let Some(disk) = drive.breakdown() else {
                continue;
            };
            let marker = support_dir().join(format!("low-disk-warned-{}", drive.id));
            let now = chrono::Utc::now().timestamp();
            let last = std::fs::read_to_string(&marker)
                .ok()
                .and_then(|t| t.parse().ok());
            if lowdisk::should_warn(disk.container_bytes, disk.free_bytes, last, now) {
                let body = format!(
                    "{:.1} GB free on {} Open StorageJanitor to review it.",
                    disk.free_bytes as f64 / 1e9,
                    drive.root.display()
                );
                if memwatch::notify("Disk space is low", &body)
                    .and_then(|mut p| p.wait())
                    .is_ok_and(|s| s.success())
                {
                    let _ = std::fs::write(&marker, now.to_string());
                }
            }
        }
        for _ in 0..720 {
            std::thread::sleep(std::time::Duration::from_secs(5));
            if !enabled(DISK) {
                return;
            }
        }
    }
}

#[tauri::command]
pub fn get_low_disk_warning() -> bool {
    enabled(DISK)
}
#[tauri::command(async)]
pub fn set_low_disk_warning(enabled: bool) -> Result<bool, String> {
    configure_worker(DISK, "--check-disk", enabled).map_err(|e| e.to_string())?;
    Ok(get_low_disk_warning())
}
#[tauri::command(async)]
pub fn get_memory_watch() -> MemoryWatch {
    MemoryWatch {
        enabled: enabled(MEMORY),
        running: worker_running(MEMORY),
    }
}
#[tauri::command(async)]
pub fn set_memory_watch(enabled: bool) -> Result<MemoryWatch, String> {
    configure_worker(MEMORY, "--watch-memory", enabled).map_err(|e| e.to_string())?;
    for _ in 0..30 {
        if enabled == worker_running(MEMORY) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    Ok(get_memory_watch())
}

// Only suggest data previously associated with an installation on this PC.
fn match_previous_apps(snapshot: &mut Snapshot) {
    let dir = data_dir(snapshot);
    match_app_folders(snapshot, &dir);
}

fn match_app_folders(snapshot: &mut Snapshot, dir: &std::path::Path) {
    use std::collections::{HashMap, HashSet};
    if snapshot.partial || snapshot.apps.is_empty() || snapshot.drive.profile().is_none() {
        return;
    }
    let path = dir.join("app-folders.json");
    let mut owners: HashMap<String, String> = std::fs::read(&path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();
    owners.retain(|folder, _| snapshot.tree.find(folder).is_some());
    let mut installed = HashSet::new();
    for app in &snapshot.apps {
        installed.insert(app.path.clone());
        for folder in snapshot.app_data(app) {
            owners.insert(folder.path.clone(), app.path.clone());
        }
    }
    snapshot.leftovers = owners
        .iter()
        .filter(|(folder, id)| {
            !installed.contains(*id) && folder.starts_with(&format!("{}/AppData/", snapshot.home))
        })
        .map(|(folder, _)| folder.clone())
        .collect();
    if std::fs::create_dir_all(dir).is_ok() {
        if let Ok(bytes) = serde_json::to_vec(&owners) {
            let tmp = dir.join("app-folders.tmp");
            if std::fs::write(&tmp, bytes).is_ok() {
                let _ = std::fs::rename(tmp, path);
            }
        }
    }
}

#[cfg(test)]
mod windows_tests {
    use super::*;
    use storage_janitor_core::apps::InstalledApp;
    use storage_janitor_core::tree::scan;

    fn test_app(name: &str) -> InstalledApp {
        InstalledApp {
            name: name.to_owned(),
            bundle_id: Some(format!("{name}.exe")),
            path: format!("app:desktop:user:{name}"),
            needs_admin: false,
            last_used: Some("2020-01-01 00:00:00 +0000".into()),
            estimated_bytes: 12_000_000,
            packaged: false,
            install_dir: None,
            icon: None,
        }
    }

    fn snapshot_fixture(folder: &std::path::Path) -> Snapshot {
        let drive = Drive::resolve(None).unwrap();
        let home = drive.profile().unwrap();
        let tree = scan(folder, &ScanProgress::default());
        Snapshot::from_parts(
            &home,
            tree,
            vec![test_app("Editor"), test_app("Other")],
            std::iter::empty(),
            false,
            drive,
        )
    }

    #[test]
    fn uninstall_preview_and_leftovers_require_matching_installations() {
        let temp = tempfile::tempdir().unwrap();
        let drive = Drive::resolve(None).unwrap();
        let folder = format!("{}/AppData/Roaming/Editor", drive.profile().unwrap());
        let data = temp.path().join(folder.trim_start_matches('/'));
        std::fs::create_dir_all(&data).unwrap();
        std::fs::write(data.join("project.db"), vec![1u8; 2_000_000]).unwrap();
        let mut snapshot = snapshot_fixture(temp.path());
        let id = snapshot.apps[0].path.clone();
        assert_eq!(snapshot.app_data(&snapshot.apps[0]).len(), 1);
        assert_eq!(
            views::plan_removal(&snapshot, &folder, false, &[]).tier,
            Tier::Protected
        );
        assert_eq!(
            views::plan_removal(&snapshot, &folder, false, &[id.clone()]).tier,
            Tier::Review
        );
        let plans = plan_batch(
            &snapshot,
            &cleaner(&snapshot, RunningApps::default()),
            &[id.clone()],
            false,
        );
        assert!(plans[0].going());
        let home = serde_json::to_value(views::home(&snapshot, None, None, &[])).unwrap();
        assert!(home["recommendations"]
            .as_array()
            .unwrap()
            .iter()
            .any(|entry| entry["id"] == "unused_apps"));
        let ledger = tempfile::tempdir().unwrap();
        match_app_folders(&mut snapshot, ledger.path());
        assert!(snapshot.leftovers.is_empty());
        snapshot.apps.remove(0);
        match_app_folders(&mut snapshot, ledger.path());
        assert!(snapshot.leftovers.contains(&folder));
        let removal = views::plan_removal(&snapshot, &folder, false, &[]);
        assert_eq!(removal.tier, Tier::Review);
        assert_eq!(removal.disposal, Disposal::Trash);
        assert_eq!(
            views::plan_removal(&snapshot, &id, false, &[]).tier,
            Tier::Protected
        );
        assert!(data.exists());
    }

    #[test]
    fn apps_on_another_drive_are_never_uninstall_targets() {
        let temp = tempfile::tempdir().unwrap();
        let mut snapshot = snapshot_fixture(temp.path());
        let id = snapshot.apps[0].path.clone();
        let other = if snapshot.drive.root == std::path::Path::new(r"D:\") {
            r"E:\"
        } else {
            r"D:\"
        };
        snapshot.apps[0].install_dir = Some(format!(r"{other}Apps\Editor"));
        assert!(snapshot.installed_app(&id).is_none());
        assert_eq!(views::apps(&snapshot).len(), 1);
        assert_eq!(
            views::plan_removal(&snapshot, &id, false, &[]).tier,
            Tier::Protected
        );
        snapshot.drive.system = false;
        snapshot.drive.root = other.into();
        assert!(snapshot.installed_app(&id).is_some());
        assert_eq!(views::apps(&snapshot).len(), 1);
    }

    #[test]
    fn switched_volumes_do_not_share_paths_or_growth() {
        let temp = tempfile::tempdir().unwrap();
        let mut snapshot = snapshot_fixture(temp.path());
        assert!(verify_drive(&snapshot, Some(&snapshot.drive.id)).is_ok());
        assert!(verify_drive(&snapshot, Some("stale")).is_err());
        assert!(verify_drive(&snapshot, None).is_err());
        let system = data_dir(&snapshot);
        snapshot.drive.system = false;
        snapshot.drive.id = "other".into();
        assert_ne!(data_dir(&snapshot), system);
        assert!(verify_drive(&snapshot, Some("other")).is_err());
    }
}
