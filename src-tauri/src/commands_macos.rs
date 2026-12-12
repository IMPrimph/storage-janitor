use base64::Engine;
use storage_janitor_core::access::full_disk_access;
use storage_janitor_core::fixes;

fn home_dir() -> String {
    std::env::var("HOME").unwrap_or_default()
}

fn audit_log_path() -> PathBuf {
    PathBuf::from(home_dir()).join("Library/Application Support/StorageJanitor/history.jsonl")
}

fn support_dir() -> PathBuf {
    PathBuf::from(home_dir()).join("Library/Application Support/StorageJanitor")
}

fn agent_path() -> PathBuf {
    PathBuf::from(home_dir()).join("Library/LaunchAgents").join(format!("{}.plist", lowdisk::AGENT_LABEL))
}

fn launchctl(action: &str, agent: &Path) {
    // A failure here leaves the agent file in place; it is then picked up at the next login.
    let _ = std::process::Command::new("/bin/launchctl").arg(action).arg(agent).output();
}

/// The agent's hourly run: warns once a day while less than a tenth of the disk is available.
pub fn check_disk() {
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
    memwatch::run_while(&support_dir(), || true)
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

fn access() -> Option<bool> {
    full_disk_access(Path::new(&home_dir()))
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

fn cleaner(_snapshot: &Snapshot, running: RunningApps) -> Cleaner {
    // `/Applications` is allowed so apps can be moved to the Trash; the tier gate
    // means nothing there can ever be deleted outright.
    Cleaner::new(vec![home_dir(), "/Applications".into()])
        .with_trash(PathBuf::from(home_dir()).join(".Trash"))
        .with_running_apps(running)
}
