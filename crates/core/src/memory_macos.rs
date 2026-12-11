use std::sync::OnceLock;
use std::os::raw::c_int;
use std::ffi::{c_void, CStr};
use super::*;
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct SwapUsage {
    total: u64,
    available: u64,
    used: u64,
    page_size: u32,
    encrypted: u32,
}

/// `struct rusage_info_v0` from <sys/resource.h>.
#[repr(C)]
#[derive(Default)]
struct UsageInfo {
    uuid: [u8; 16],
    user_time: u64,
    system_time: u64,
    package_idle_wakeups: u64,
    interrupt_wakeups: u64,
    page_ins: u64,
    wired_size: u64,
    resident_size: u64,
    /// What Activity Monitor's Memory column shows.
    physical_footprint: u64,
    start_time: u64,
    exit_time: u64,
}

extern "C" {
    fn proc_pid_rusage(pid: c_int, flavor: c_int, buffer: *mut c_void) -> c_int;
    fn mach_host_self() -> u32;
    fn host_statistics64(host: u32, flavor: c_int, info: *mut c_int, count: *mut u32) -> c_int;
}

/// One named sysctl value, read into `T`. `None` when it can't be read.
fn sysctl_value<T: Copy + Default>(name: &CStr) -> Option<T> {
    let mut value = T::default();
    let mut size = std::mem::size_of::<T>();
    // SAFETY: `value` is a plain value of `size` bytes and the kernel writes at most `size`.
    let status = unsafe { libc::sysctlbyname(name.as_ptr(), &mut value as *mut T as *mut c_void, &mut size, std::ptr::null_mut(), 0) };
    (status == 0).then_some(value)
}

/// Wired and compressed bytes.
fn wired_and_compressed() -> (u64, u64) {
    // Each call to mach_host_self adds a reference to the port, so it is asked once.
    static HOST: OnceLock<u32> = OnceLock::new();
    // SAFETY: no arguments, and it returns this task's own host port.
    let host = *HOST.get_or_init(|| unsafe { mach_host_self() });
    // SAFETY: an all-zero vm_statistics64 is valid, and the kernel writes at most `count` integers.
    unsafe {
        let mut statistics: libc::vm_statistics64 = std::mem::zeroed();
        let mut count = libc::HOST_VM_INFO64_COUNT;
        if host_statistics64(host, libc::HOST_VM_INFO64, &mut statistics as *mut _ as *mut c_int, &mut count) != 0 {
            return (0, 0);
        }
        let page_bytes = libc::sysconf(libc::_SC_PAGESIZE) as u64;
        (u64::from(statistics.wire_count) * page_bytes, u64::from(statistics.compressor_page_count) * page_bytes)
    }
}

/// (executable path, memory footprint) of every process this user may look at. Other accounts'
/// processes and macOS's own daemons are refused, so they aren't listed.
fn processes() -> Vec<(String, u64)> {
    let mut pids = vec![0 as c_int; 8192];
    let byte_count = (pids.len() * std::mem::size_of::<c_int>()) as c_int;
    // SAFETY: the buffer holds `byte_count` bytes.
    let found = unsafe { libc::proc_listallpids(pids.as_mut_ptr() as *mut c_void, byte_count) };
    pids.truncate(found.max(0) as usize);

    let mut path_buffer = vec![0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
    pids.into_iter()
        .filter_map(|pid| {
            let mut usage = UsageInfo::default();
            // SAFETY: flavor 0 (RUSAGE_INFO_V0) writes one rusage_info_v0, which is `UsageInfo`.
            if unsafe { proc_pid_rusage(pid, 0, &mut usage as *mut UsageInfo as *mut c_void) } != 0 {
                return None;
            }
            // SAFETY: the buffer holds the size passed, and the return value is the bytes written.
            let length = unsafe { libc::proc_pidpath(pid, path_buffer.as_mut_ptr() as *mut c_void, path_buffer.len() as u32) };
            (length > 0).then(|| (String::from_utf8_lossy(&path_buffer[..length as usize]).into_owned(), usage.physical_footprint))
        })
        .collect()
}

/// A sample of the Mac now, plus every app's size (the sample records only the largest).
pub fn read_sample(now: i64) -> (Sample, HashMap<String, u64>) {
    let swap: SwapUsage = sysctl_value(c"vm.swapusage").unwrap_or_default();
    let boot: [i64; 2] = sysctl_value(c"kern.boottime").unwrap_or_default();
    let (wired, compressed) = wired_and_compressed();

    let mut sizes: HashMap<String, u64> = HashMap::new();
    let mut largest_process: Option<(String, u64)> = None;
    for (path, footprint) in processes() {
        *sizes.entry(owning_app(&path).to_string()).or_default() += footprint;
        if largest_process.as_ref().is_none_or(|(_, largest)| footprint > *largest) {
            let name = path.rsplit('/').next().unwrap_or(&path).to_string();
            largest_process = Some((name, footprint));
        }
    }
    let mut apps: Vec<(String, u64)> = sizes.iter().map(|(app, bytes)| (app.clone(), *bytes)).collect();
    apps.sort_by_key(|app| std::cmp::Reverse(app.1));
    apps.truncate(RECORDED_APPS);

    let sample = Sample {
        time: now,
        boot_time: boot[0],
        pressure: sysctl_value(c"kern.memorystatus_vm_pressure_level").unwrap_or(0),
        free_percent: sysctl_value(c"kern.memorystatus_level").unwrap_or(0),
        swap_used: swap.used,
        swap_total: swap.total,
        wired,
        compressed,
        apps,
        largest_process,
        alert: None,
    };
    (sample, sizes)
}

/// Shows a notification. The text travels as arguments, so an app's name can't become part of the script.
pub fn notify(title: &str, body: &str) -> std::io::Result<std::process::Child> {
    std::process::Command::new("/usr/bin/osascript")
        .args(["-e", "on run argv", "-e", "display notification (item 2 of argv) with title (item 1 of argv) sound name \"Funk\"", "-e", "end run", title, body])
        .spawn()
}


pub(super) fn total_ram() -> u64 { sysctl_value(c"hw.memsize").unwrap_or(0) }
