use super::{Sample, RECORDED_APPS};
use crate::windows_os::powershell;
use std::collections::HashMap;
use sysinfo::{ProcessRefreshKind, RefreshKind, System};

pub(super) fn total_ram() -> u64 {
    let mut system = System::new();
    system.refresh_memory();
    system.total_memory()
}

pub fn read_sample(now: i64) -> (Sample, HashMap<String, u64>) {
    let mut system = System::new_with_specifics(
        RefreshKind::nothing().with_processes(ProcessRefreshKind::nothing().with_memory()),
    );
    system.refresh_memory();
    let free_percent = (100 * system.available_memory() / system.total_memory().max(1)) as u32;
    let mut sizes = HashMap::new();
    let mut largest_process = None;
    for process in system.processes().values() {
        let bytes = process.memory();
        let name = process.name().to_string_lossy().into_owned();
        *sizes.entry(name.clone()).or_default() += bytes;
        if largest_process
            .as_ref()
            .is_none_or(|(_, biggest)| bytes > *biggest)
        {
            largest_process = Some((name, bytes));
        }
    }
    let mut apps: Vec<_> = sizes
        .iter()
        .map(|(name, bytes)| (name.clone(), *bytes))
        .collect();
    apps.sort_by_key(|app| std::cmp::Reverse(app.1));
    apps.truncate(RECORDED_APPS);
    let pressure = if free_percent < 5 {
        4
    } else if free_percent < 12 {
        2
    } else {
        1
    };
    (
        Sample {
            time: now,
            boot_time: System::boot_time() as i64,
            pressure,
            free_percent,
            swap_used: system.used_swap(),
            swap_total: system.total_swap(),
            wired: 0,
            compressed: 0,
            apps,
            largest_process,
            alert: None,
        },
        sizes,
    )
}

pub fn notify(title: &str, body: &str) -> std::io::Result<std::process::Child> {
    powershell().args(["-NoProfile", "-NonInteractive", "-Command",
        "Add-Type -AssemblyName System.Windows.Forms; $n=New-Object Windows.Forms.NotifyIcon; $n.Icon=[Drawing.SystemIcons]::Information; $n.Visible=$true; $n.ShowBalloonTip(6000,$env:SJ_TITLE,$env:SJ_BODY,'Info'); Start-Sleep -Seconds 7; $n.Dispose()"])
        .env("SJ_TITLE",title).env("SJ_BODY",body).spawn()
}
