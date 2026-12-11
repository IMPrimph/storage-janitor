use std::os::windows::process::CommandExt;
use std::process::Command;
use storage_janitor_core::windows_os as win;
use winreg::{
    enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE},
    RegKey,
};

fn home_dir() -> String {
    std::env::var_os("USERPROFILE")
        .and_then(|p| win::logical(Path::new(&p)))
        .unwrap_or_else(|| "/:outside-system-drive".into())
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

fn cleaner(running: RunningApps) -> Cleaner {
    let roots = win::native(&home_dir())
        .into_iter()
        .map(|p| p.display().to_string())
        .collect();
    Cleaner::new(roots)
        .with_trash(win::system_root())
        .with_running_apps(running)
}

#[tauri::command]
pub fn get_fixes() -> Vec<Fix> {
    views::windows_fixes()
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
pub fn reveal_in_finder(path: String) -> Result<(), String> {
    let path = if path == "history:" {
        audit_log_path()
    } else {
        win::native(&path).ok_or("Invalid drive path.")?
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
pub fn get_app_icon(path: String) -> Option<String> {
    let _ = path;
    None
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
    let marker = support_dir().join("low-disk-warned");
    while enabled(DISK) {
        if let Some(disk) = disk_breakdown() {
            let now = chrono::Utc::now().timestamp();
            let last = std::fs::read_to_string(&marker)
                .ok()
                .and_then(|t| t.parse().ok());
            if lowdisk::should_warn(disk.container_bytes, disk.free_bytes, last, now) {
                let body = format!(
                    "{:.1} GB free on the system drive. Open StorageJanitor to review it.",
                    disk.free_bytes as f64 / 1e9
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
