//! Windows paths at the OS boundary. Inventory paths start at the system volume
//! and use '/' on both platforms, so history, exclusions and rules agree.
use crate::apps::InstalledApp;
use std::collections::{HashMap, HashSet};
use std::fs::{self, OpenOptions};
use std::io;
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use windows::core::HSTRING;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::*;
use winreg::{enums::*, RegKey};

pub fn system_root() -> PathBuf {
    let drive = std::env::var("SystemDrive").expect("Windows supplies SystemDrive");
    PathBuf::from(format!("{drive}\\"))
}

pub fn logical(path: &Path) -> Option<String> {
    let relative = path.strip_prefix(system_root()).ok()?;
    Some(format!("/{}", relative.to_str()?.replace('\\', "/")))
}

pub fn native(path: &str) -> Option<PathBuf> {
    let relative = path.strip_prefix('/')?;
    if relative.is_empty() {
        return Some(system_root());
    }
    // Reject NT device/UNC names, streams, parent components and Win32 aliases.
    for part in relative.split('/') {
        if part.is_empty() || part.contains(['\\', ':', '\0']) || part.ends_with(['.', ' ']) {
            return None;
        }
        let stem = part.split('.').next()?.to_ascii_uppercase();
        if ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"].contains(&stem.as_str())
            || ["COM", "LPT"].iter().any(|prefix| {
                stem.strip_prefix(prefix)
                    .is_some_and(|n| n.len() == 1 && n.as_bytes()[0].is_ascii_digit())
            })
        {
            return None;
        }
    }
    Some(system_root().join(relative.replace('/', "\\")))
}

pub fn protected_attributes(attrs: u32) -> bool {
    attrs & (FILE_ATTRIBUTE_REPARSE_POINT.0 | FILE_ATTRIBUTE_OFFLINE.0 | 0x40000 | 0x400000) != 0
}

/// Metadata-only handle, with no cloud recall or traversal of the final reparse point.
pub fn file_info(path: &Path) -> Option<(u64, u64, u32)> {
    let file = OpenOptions::new()
        .access_mode(FILE_READ_ATTRIBUTES.0)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0)
        .open(path)
        .ok()?;
    let handle = HANDLE(file.as_raw_handle());
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    let mut size = FILE_STANDARD_INFO::default();
    unsafe {
        GetFileInformationByHandle(handle, &mut info).ok()?;
        if protected_attributes(info.dwFileAttributes) {
            return None;
        }
        GetFileInformationByHandleEx(
            handle,
            FileStandardInfo,
            (&raw mut size).cast(),
            std::mem::size_of_val(&size) as u32,
        )
        .ok()?;
    }
    Some((
        size.AllocationSize.max(0) as u64,
        (u64::from(info.nFileIndexHigh) << 32) | u64::from(info.nFileIndexLow),
        info.nNumberOfLinks,
    ))
}

// Keep the token buffer alive while comparing its embedded SID. File owners
// such as SYSTEM, TrustedInstaller and other accounts fail this check.
fn current_user_sid() -> Option<windows::Win32::Security::PSID> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::Security::*;
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    static TOKEN: std::sync::OnceLock<Option<Vec<usize>>> = std::sync::OnceLock::new();
    let buffer = TOKEN
        .get_or_init(|| unsafe {
            let mut token = HANDLE::default();
            OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).ok()?;
            let mut len = 0;
            let _ = GetTokenInformation(token, TokenUser, None, 0, &mut len);
            let mut buffer = vec![0usize; (len as usize).div_ceil(std::mem::size_of::<usize>())];
            let result = GetTokenInformation(
                token,
                TokenUser,
                Some(buffer.as_mut_ptr().cast()),
                len,
                &mut len,
            );
            let _ = CloseHandle(token);
            result.ok().map(|_| buffer)
        })
        .as_ref()?;
    Some(unsafe { (*buffer.as_ptr().cast::<TOKEN_USER>()).User.Sid })
}

fn owned_by_current_user(path: &Path) -> bool {
    use windows::Win32::Foundation::{LocalFree, HLOCAL};
    use windows::Win32::Security::Authorization::{GetNamedSecurityInfoW, SE_FILE_OBJECT};
    use windows::Win32::Security::*;
    let Some(user) = current_user_sid() else {
        return false;
    };
    unsafe {
        let mut owner = PSID::default();
        let mut descriptor = PSECURITY_DESCRIPTOR::default();
        let status = GetNamedSecurityInfoW(
            &HSTRING::from(path.as_os_str()),
            SE_FILE_OBJECT,
            OWNER_SECURITY_INFORMATION,
            Some(&mut owner),
            None,
            None,
            None,
            &mut descriptor,
        );
        if status.is_err() {
            return false;
        }
        let same = EqualSid(owner, user).is_ok();
        LocalFree(Some(HLOCAL(descriptor.0)));
        same
    }
}

pub fn is_protected(path: &str) -> bool {
    fn guarded(path: &Path) -> bool {
        fs::symlink_metadata(path).map_or(true, |meta| {
            protected_attributes(meta.file_attributes())
                || meta.file_attributes() & FILE_ATTRIBUTE_SYSTEM.0 != 0
        }) || !owned_by_current_user(path)
    }
    let path = Path::new(path);
    if path.ancestors().any(|p| {
        fs::symlink_metadata(p).map_or(true, |m| protected_attributes(m.file_attributes()))
    }) {
        return true;
    }
    walkdir::WalkDir::new(path)
        .follow_links(false)
        .into_iter()
        .any(|entry| entry.map_or(true, |e| guarded(e.path())))
}

pub fn bytes_on_disk(path: &Path) -> u64 {
    let mut total = 0;
    let mut links_seen = HashMap::new();
    for (size, id, links) in walkdir::WalkDir::new(path)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| {
            !fs::symlink_metadata(e.path())
                .map_or(true, |m| protected_attributes(m.file_attributes()))
        })
        .flatten()
        .filter(|e| e.file_type().is_file())
        .filter_map(|e| file_info(e.path()))
    {
        let count = links_seen.entry(id).or_insert(0u32);
        *count += 1;
        if *count == links {
            total += size;
        }
    }
    total
}

pub fn recycle(path: &Path, _: &Path) -> io::Result<PathBuf> {
    // The shell requires a single-threaded COM apartment. Tauri workers may already use MTA.
    let source = path.to_owned();
    std::thread::spawn(move || -> io::Result<PathBuf> {
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED)
                .ok()
                .map_err(io::Error::other)?;
            let result = (|| -> windows::core::Result<bool> {
                let item: IShellItem =
                    SHCreateItemFromParsingName(&HSTRING::from(source.as_os_str()), None)?;
                let op: IFileOperation =
                    CoCreateInstance(&FileOperation, None, CLSCTX_INPROC_SERVER)?;
                op.SetOperationFlags(
                    FOFX_RECYCLEONDELETE
                        | FOFX_EARLYFAILURE
                        | FOF_NOERRORUI
                        | FOF_NO_CONNECTED_ELEMENTS
                        | FOF_WANTNUKEWARNING,
                )?;
                op.DeleteItem(&item, None)?;
                op.PerformOperations()?;
                Ok(!op.GetAnyOperationsAborted()?.as_bool())
            })();
            CoUninitialize();
            if !result.map_err(io::Error::other)? || source.try_exists()? {
                return Err(io::Error::other("Windows could not recycle this item."));
            }
        }
        Ok(source)
    })
    .join()
    .map_err(|_| io::Error::other("Recycle Bin operation interrupted"))?
}

pub fn app_folders(_: &Path) -> Vec<PathBuf> {
    Vec::new()
}

/// Enumerate registered desktop uninstall entries. Windows owns uninstallation.
pub fn installed_apps(_: &[PathBuf]) -> Vec<InstalledApp> {
    let mut apps = Vec::new();
    let mut seen = HashSet::new();
    for hive in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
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
                {
                    continue;
                }
                if !seen.insert((name.to_lowercase(), key.clone())) {
                    continue;
                }
                let path = app
                    .get_value::<String, _>("InstallLocation")
                    .ok()
                    .and_then(|p| logical(Path::new(p.trim_matches('"'))))
                    .filter(|p| p.len() > 1)
                    .unwrap_or_else(|| format!("registry:{key}:{name}"));
                apps.push(InstalledApp {
                    name,
                    bundle_id: None,
                    last_used: None,
                    path,
                    needs_admin: true,
                    estimated_bytes: u64::from(
                        app.get_value::<u32, _>("EstimatedSize").unwrap_or(0),
                    ) * 1024,
                });
            }
        }
    }
    apps
}

pub fn process_names() -> Vec<String> {
    let sys = sysinfo::System::new_with_specifics(
        sysinfo::RefreshKind::nothing().with_processes(sysinfo::ProcessRefreshKind::nothing()),
    );
    sys.processes()
        .values()
        .map(|p| p.name().to_string_lossy().to_string())
        .collect()
}

/// Visible top-level windows that can accept a normal close request. Background
/// services, the desktop shell, and this app never get a Quit button.
pub fn app_windows() -> Vec<(String, windows::Win32::Foundation::HWND)> {
    use windows::core::BOOL;
    use windows::Win32::Foundation::{HWND, LPARAM};
    use windows::Win32::UI::WindowsAndMessaging::*;
    unsafe extern "system" fn visit(window: HWND, context: LPARAM) -> BOOL {
        unsafe {
            if IsWindowVisible(window).as_bool()
                && GetWindowTextLengthW(window) > 0
                && window != GetShellWindow()
                && GetWindow(window, GW_OWNER).is_err()
            {
                let mut pid = 0;
                GetWindowThreadProcessId(window, Some(&mut pid));
                if pid != std::process::id() {
                    (*(context.0 as *mut Vec<(u32, HWND)>)).push((pid, window));
                }
            }
        }
        true.into()
    }
    let mut windows: Vec<(u32, HWND)> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(visit), LPARAM((&raw mut windows) as isize));
    }
    let sys = sysinfo::System::new_with_specifics(
        sysinfo::RefreshKind::nothing().with_processes(sysinfo::ProcessRefreshKind::nothing()),
    );
    windows
        .into_iter()
        .filter_map(|(pid, window)| {
            let name = sys
                .process(sysinfo::Pid::from_u32(pid))?
                .name()
                .to_string_lossy();
            (!name.eq_ignore_ascii_case("explorer.exe")).then(|| (name.into_owned(), window))
        })
        .collect()
}

pub fn close_app(name: &str) -> Result<(), String> {
    use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_CLOSE};
    let mut found = false;
    for (_, window) in app_windows()
        .into_iter()
        .filter(|(app, _)| app.eq_ignore_ascii_case(name))
    {
        unsafe {
            PostMessageW(
                Some(window),
                WM_CLOSE,
                Default::default(),
                Default::default(),
            )
        }
        .map_err(|e| e.to_string())?;
        found = true;
    }
    if found {
        Ok(())
    } else {
        Err("Close the app from its window, then try again.".into())
    }
}

/// Windows system utilities are addressed by absolute path; no console is shown in the desktop app.
pub fn utility(name: &str) -> Command {
    let directory =
        PathBuf::from(std::env::var_os("SystemRoot").expect("Windows supplies SystemRoot"));
    let mut cmd = Command::new(directory.join("System32").join(name));
    cmd.creation_flags(0x08000000);
    cmd
}

pub fn powershell() -> Command {
    utility(r"WindowsPowerShell\v1.0\powershell.exe")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fixture_scan_and_clean_respect_allocated_bytes_and_boundaries() {
        use crate::clean::{CleanOutcome, CleanRejection, Cleaner, Disposal};
        use crate::tier::Tier;
        use crate::tree::{scan, ScanProgress};
        let root = tempfile::tempdir_in(std::env::var_os("LOCALAPPDATA").unwrap()).unwrap();
        let first = root.path().join("cache.bin");
        let second = root.path().join("another-link.bin");
        fs::write(&first, vec![17; 2 * 1024 * 1024]).unwrap();
        fs::hard_link(&first, &second).unwrap();
        let (allocated, _, links) = file_info(&first).unwrap();
        assert_eq!(links, 2);
        assert_eq!(scan(root.path(), &ScanProgress::default()).size, allocated);
        let cleaner =
            Cleaner::new(vec![root.path().display().to_string()]).with_trash(system_root());
        let path = logical(&first).expect("test folder on the system drive");
        assert_eq!(
            cleaner.rejection(&path, Tier::Review, Disposal::Delete, &[]),
            Some(CleanRejection::NotSafeTier)
        );
        assert_eq!(
            cleaner.rejection(
                &logical(root.path()).unwrap(),
                Tier::Safe,
                Disposal::Delete,
                &[]
            ),
            Some(CleanRejection::OutsideAllowedRoots)
        );
        if !owned_by_current_user(&first) {
            // Elevated Windows runners can assign Administrators as the default owner.
            assert_eq!(
                cleaner.rejection(&path, Tier::Safe, Disposal::Delete, &[]),
                Some(CleanRejection::SystemOwned)
            );
            use windows::Win32::Security::Authorization::{SetNamedSecurityInfoW, SE_FILE_OBJECT};
            use windows::Win32::Security::OWNER_SECURITY_INFORMATION;
            unsafe {
                SetNamedSecurityInfoW(
                    &HSTRING::from(first.as_os_str()),
                    SE_FILE_OBJECT,
                    OWNER_SECURITY_INFORMATION,
                    Some(current_user_sid().expect("read the test user's SID")),
                    None,
                    None,
                    None,
                )
                .ok()
                .expect("take ownership of the test file");
            }
        }
        assert_eq!(
            cleaner
                .clean(&path, Tier::Safe, Disposal::Delete, &[])
                .outcome,
            CleanOutcome::Deleted { bytes_freed: 0 }
        );
        assert!(second.exists());
    }
    #[test]
    fn only_volume_relative_inventory_paths_reach_the_os() {
        for bad in [
            "/../etc",
            "//server/share",
            "/C:/Windows",
            "/users/a:stream",
            "/a/CON.txt",
            "/a/b.",
            "/a\\b",
            "relative",
        ] {
            assert!(native(bad).is_none(), "{bad}");
        }
        assert_eq!(
            logical(&native("/Users/Test/a b").unwrap()).as_deref(),
            Some("/Users/Test/a b")
        );
    }
    #[test]
    fn reparse_and_cloud_attributes_are_excluded() {
        assert!(protected_attributes(FILE_ATTRIBUTE_REPARSE_POINT.0));
        assert!(protected_attributes(FILE_ATTRIBUTE_OFFLINE.0));
        assert!(!protected_attributes(FILE_ATTRIBUTE_ARCHIVE.0));
    }
}
