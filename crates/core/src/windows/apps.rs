//! Windows apps are registered products. Only their IDs cross the uninstall boundary.
use super::InstalledApp;
use crate::windows_os::{powershell, system_root, utility};
use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use winreg::{enums::*, RegKey};

fn decode_name(name: &str) -> String {
    name.chars()
        .map(|c| match c {
            'a'..='m' | 'A'..='M' => (c as u8 + 13) as char,
            'n'..='z' | 'N'..='Z' => (c as u8 - 13) as char,
            _ => c,
        })
        .collect()
}

// Explorer's UserAssist records have a FILETIME at offset 60 on Windows 10/11.
// Missing records (including disabled launch tracking) must stay unknown.
fn launches() -> HashMap<String, i64> {
    let mut dates = HashMap::<String, i64>::new();
    let Ok(root) = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Explorer\UserAssist")
    else {
        return dates;
    };
    for guid in root.enum_keys().flatten() {
        let Ok(counts) = root.open_subkey(format!(r"{guid}\Count")) else {
            continue;
        };
        for (name, value) in counts.enum_values().flatten() {
            if value.bytes.len() != 72 {
                continue;
            }
            let ticks = i64::from_le_bytes(value.bytes[60..68].try_into().unwrap());
            let seconds = ticks / 10_000_000 - 11_644_473_600;
            if seconds <= 0 || seconds > chrono::Utc::now().timestamp() {
                continue;
            }
            let decoded = decode_name(&name);
            let base = decoded
                .rsplit('\\')
                .next()
                .unwrap_or("")
                .split('!')
                .next()
                .unwrap_or("");
            let entry = dates.entry(base.to_lowercase()).or_default();
            *entry = (*entry).max(seconds);
        }
    }
    dates
}

fn registered() -> Vec<InstalledApp> {
    let mut apps = Vec::new();
    let mut seen = HashSet::new();
    for (hive, scope) in [(HKEY_CURRENT_USER, "user"), (HKEY_LOCAL_MACHINE, "machine")] {
        for view in [KEY_WOW64_64KEY, KEY_WOW64_32KEY] {
            let Ok(root) = RegKey::predef(hive).open_subkey_with_flags(
                r"Software\Microsoft\Windows\CurrentVersion\Uninstall",
                KEY_READ | view,
            ) else {
                continue;
            };
            for key in root.enum_keys().flatten() {
                let Ok(app) = root.open_subkey(&key) else {
                    continue;
                };
                let Ok(name) = app.get_value::<String, _>("DisplayName") else {
                    continue;
                };
                if name.trim().is_empty()
                    || app.get_value::<u32, _>("SystemComponent").ok() == Some(1)
                    || app.get_value::<String, _>("ParentKeyName").is_ok()
                    || !seen.insert((scope, key.to_lowercase()))
                {
                    continue;
                }
                let icon = app
                    .get_value::<String, _>("DisplayIcon")
                    .ok()
                    .map(|s| {
                        s.rsplit_once(',')
                            .filter(|(_, i)| i.trim().parse::<i32>().is_ok())
                            .map(|(path, _)| path)
                            .unwrap_or(&s)
                            .trim_matches('"')
                            .to_string()
                    })
                    .filter(|s| s.to_lowercase().ends_with(".exe") && local_path(s));
                let install_dir = app
                    .get_value::<String, _>("InstallLocation")
                    .ok()
                    .map(|s| s.trim_matches('"').trim_end_matches('\\').to_owned())
                    .filter(|s| local_path(s));
                let msi = app.get_value::<u32, _>("WindowsInstaller").ok() == Some(1)
                    && product_code(&key);
                let source = if msi { "msi" } else { "desktop" };
                let executable = icon
                    .as_deref()
                    .and_then(|s| Path::new(s).file_name())
                    .map(|s| s.to_string_lossy().into_owned());
                let locked = app.get_value::<u32, _>("NoRemove").ok() == Some(1)
                    || (!msi && app.get_value::<String, _>("UninstallString").is_err())
                    || name.to_lowercase().starts_with("storagejanitor");
                apps.push(InstalledApp {
                    path: format!("app:{source}:{scope}:{key}"),
                    name,
                    last_used: None,
                    needs_admin: locked,
                    packaged: false,
                    estimated_bytes: u64::from(
                        app.get_value::<u32, _>("EstimatedSize").unwrap_or(0),
                    ) * 1024,
                    install_dir,
                    bundle_id: executable,
                    icon,
                });
            }
        }
    }
    apps
}

fn local_path(s: &str) -> bool {
    let bytes = s.as_bytes();
    bytes.len() > 3 && bytes[0].is_ascii_alphabetic() && &bytes[1..3] == b":\\" && !s.contains("..")
}

fn product_code(key: &str) -> bool {
    key.len() == 38
        && key.starts_with('{')
        && key.ends_with('}')
        && key.bytes().enumerate().skip(1).take(36).all(|(i, b)| {
            if matches!(i, 9 | 14 | 19 | 24) {
                b == b'-'
            } else {
                b.is_ascii_hexdigit()
            }
        })
}

#[derive(serde::Deserialize)]
struct Package {
    name: String,
    family: String,
    full: String,
    folder: String,
    locked: bool,
}

fn shell_metadata(apps: &mut Vec<InstalledApp>) {
    #[derive(serde::Deserialize)]
    struct Metadata {
        packages: Vec<Package>,
        icons: HashMap<String, String>,
    }
    let files: Vec<_> = apps.iter().filter_map(|app| app.icon.as_ref()).collect();
    let Ok(mut child) = powershell()
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            include_str!("apps.ps1"),
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    else {
        return;
    };
    if let Some(mut input) = child.stdin.take() {
        let _ = input.write_all(&serde_json::to_vec(&files).unwrap_or_default());
    }
    let Ok(out) = child.wait_with_output() else {
        return;
    };
    let Ok(data) = serde_json::from_slice::<Metadata>(&out.stdout) else {
        return;
    };
    for app in apps.iter_mut() {
        app.icon = app
            .icon
            .take()
            .and_then(|key| data.icons.get(&key).cloned());
    }
    for pkg in data.packages {
        apps.push(InstalledApp {
            path: format!("app:package:{}", pkg.full),
            name: pkg.name,
            bundle_id: Some(pkg.family),
            last_used: None,
            needs_admin: pkg.locked,
            estimated_bytes: 0,
            install_dir: Some(pkg.folder),
            packaged: true,
            icon: None,
        });
    }
}

pub fn installed_apps(folders: &[PathBuf]) -> Vec<InstalledApp> {
    let mut apps = registered();
    shell_metadata(&mut apps);
    let used = launches();
    let root = folders.first().cloned().unwrap_or_else(system_root);
    let processes = crate::windows_os::process_names();
    for app in &mut apps {
        let id = app.bundle_id.as_deref().unwrap_or("");
        let running = processes.iter().any(|p| p.eq_ignore_ascii_case(id));
        let latest = if running {
            Some(chrono::Utc::now().timestamp())
        } else {
            [
                id.to_lowercase(),
                format!("{}.exe", app.name.to_lowercase()),
                format!("{}.lnk", app.name.to_lowercase()),
            ]
            .iter()
            .filter_map(|name| used.get(name))
            .copied()
            .max()
        };
        app.last_used = latest
            .and_then(|seconds| chrono::DateTime::from_timestamp(seconds, 0))
            .map(|date| date.format("%Y-%m-%d %H:%M:%S %z").to_string());
        let located = app.install_dir.is_some();
        app.install_dir = app
            .install_dir
            .take()
            .and_then(|dir| {
                let relative = Path::new(&dir).strip_prefix(&root).ok()?;
                Some(format!("/{}", relative.to_str()?.replace('\\', "/")))
            })
            .filter(|dir| dir.len() > 1);
        if located && app.install_dir.is_none() {
            app.estimated_bytes = 0;
        }
    }
    apps
}

// Re-resolve registrations before dispatch. Never pass a registry command line to a shell.
pub fn uninstall(app: &InstalledApp) -> Result<(), String> {
    if app.needs_admin {
        return Err("Windows manages this app. Open Installed apps to review it.".into());
    }
    let status = if let Some(package) = app.path.strip_prefix("app:package:") {
        powershell().args(["-NoProfile","-NonInteractive","-Command",r#"
            $ErrorActionPreference='Stop'
            $match = @(Get-AppxPackage | Where-Object { $_.PackageFullName -eq $env:SJ_PACKAGE -and !$_.NonRemovable -and !$_.IsFramework -and $_.Name -ne 'Microsoft.WindowsStore' })
            if ($match.Count -ne 1) { exit 1 }
            Remove-AppxPackage -Package $match[0].PackageFullName
        "#]).env("SJ_PACKAGE",package).status()
    } else {
        let current = registered();
        if !current.iter().any(|item|item.path==app.path && item.name==app.name && !item.needs_admin) {
            return Err("The installation changed. Scan again.".into())
        }
        let mut parts = app.path.splitn(4, ':');
        let source = parts.nth(1).ok_or("Missing installer type")?;
        let scope = parts.next().ok_or("Missing install scope")?;
        let key = parts.next().ok_or("Missing product ID")?;
        if source=="msi" && product_code(key) {
            utility("msiexec.exe").args(["/x",key,"/norestart"]).status()
        } else {
            if current.iter().filter(|candidate|candidate.name.eq_ignore_ascii_case(&app.name)).count() != 1 {
                return Err("More than one installation has that name. Select the edition in Windows Settings.".into());
            }
            let winget=PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("Missing LocalAppData")?)
                .join(r"Microsoft\WindowsApps\winget.exe");
            Command::new(winget).creation_flags(0x08000000)
                .args(["uninstall","--name",&app.name,"--exact","--scope",scope,"--interactive","--disable-interactivity","--source","winget"]).status()
        }
    }.map_err(|e|format!("Could not start the uninstaller ({e}). Use Installed apps in Settings."))?;
    if !status.success() && status.code() != Some(3010) {
        return Err(
            "Uninstall cancelled or unavailable. You can also use Installed apps in Settings."
                .into(),
        );
    }
    if !app.packaged && registered().iter().any(|a| a.path == app.path) {
        return Err("The app is still registered. Finish uninstalling, then scan again.".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn identifiers_and_launch_names_are_exact() {
        assert_eq!(decode_name(r"P:\Nccf\Pbybe.rkr"), r"C:\Apps\Color.exe");
        assert!(product_code("{12345678-1234-1234-1234-123456789ABC}"));
        assert!(!product_code("{12345678-1234-1234-1234-123456789ABC} /qn"));
        assert!(!local_path(r"\\server\share\app.exe"));
    }
}

#[test]
fn read_desktop_inventory_without_starting_uninstallers() {
    let apps = installed_apps(&[system_root()]);
    assert!(!apps.is_empty());
    let mut ids = HashSet::new();
    for app in &apps {
        assert!(app.path.starts_with("app:"));
        assert!(ids.insert(&app.path));
        assert!(!app.name.trim().is_empty());
        assert!(app
            .icon
            .as_ref()
            .is_none_or(|icon| icon.starts_with("data:image/png;base64,")));
    }
}
