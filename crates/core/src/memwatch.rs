//! Memory watch: samples the Mac's memory every few seconds, keeps a short history on disk and
//! warns before the Mac runs out. The history is what makes a freeze explainable afterwards:
//! macOS itself keeps no useful record of one. It holds app names and sizes, never file contents,
//! and it stays on this Mac.

use crate::audit::append_line;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};

/// The launch agent's label, and its file name under `~/Library/LaunchAgents`.
pub const AGENT_LABEL: &str = "com.storagejanitor.memorywatch";
const SAMPLE_EVERY_SECONDS: u64 = 5;
/// How far back growth is measured.
const GROWTH_WINDOW_SECONDS: i64 = 180;
// ponytail: provisional thresholds, a guess until recordings of real freezes exist. Stage 2 sets
// them from those recordings.
/// An app growing by this share of the Mac's memory within the window is growing fast...
const FAST_GROWTH_SHARE: f64 = 0.15;
/// ...if it also holds at least this share now.
const LARGE_APP_SHARE: f64 = 0.25;
/// The same warning isn't repeated more often than this. A more serious one always gets through.
const QUIET_SECONDS: i64 = 300;
/// Apps recorded per sample, largest first.
const RECORDED_APPS: usize = 6;
/// The history is two files of at most this size: at this rate, several days of samples.
const ROTATE_AT_BYTES: u64 = 32_000_000;
/// While memory is fine, a sample reaches the disk at least this often. A forced restart loses
/// what hasn't. Under pressure every sample does.
const SYNC_EVERY_SAMPLES: u64 = 6;

/// `kern.memorystatus_vm_pressure_level`: what Activity Monitor's graph shows as yellow and red.
const PRESSURE_WARNING: u32 = 2;
const PRESSURE_CRITICAL: u32 = 4;


/// One line of the history.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Sample {
    /// Unix seconds.
    pub time: i64,
    /// When the Mac last started; a new value means it restarted since the previous sample.
    pub boot_time: i64,
    pub pressure: u32,
    /// What macOS reports as the share of memory it could still make available.
    pub free_percent: u32,
    pub swap_used: u64,
    pub swap_total: u64,
    pub wired: u64,
    pub compressed: u64,
    /// The apps holding the most memory (all their helper processes together), largest first.
    pub apps: Vec<(String, u64)>,
    /// The largest single process. One browser helper this big usually means one tab.
    pub largest_process: Option<(String, u64)>,
    /// The warning shown at this sample, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alert: Option<String>,
}

/// The app a process belongs to: the outermost `.app` in its path, otherwise the file's own name.
/// So every Chrome helper counts as Google Chrome.
pub fn owning_app(executable: &str) -> &str {
    // A tool installed by version (`.../claude/versions/2.1.316`) is named by the folder around it.
    let named = |part: &&str| *part != "versions" && part.chars().any(char::is_alphabetic);
    executable
        .split('/')
        .find_map(|part| part.strip_suffix(".app"))
        .or_else(|| executable.rsplit('/').find(named))
        .unwrap_or(executable)
}

/// An app that is growing fast.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grower {
    pub app: String,
    pub grew: u64,
    pub now: u64,
}

/// The app that grew most within the window kept in `earlier`, if it counts as growing fast.
/// Growth is measured from the app's smallest size in the window. An app absent from an earlier
/// sample counts from zero: it wasn't running. Without earlier samples nothing has grown.
pub fn fastest_grower(earlier: &VecDeque<(i64, HashMap<String, u64>)>, current: &HashMap<String, u64>, ram: u64) -> Option<Grower> {
    if earlier.is_empty() {
        return None;
    }
    current
        .iter()
        .map(|(app, &now)| {
            let smallest = earlier.iter().map(|(_, sizes)| sizes.get(app).copied().unwrap_or(0)).min().unwrap_or(now);
            Grower { app: app.clone(), grew: now.saturating_sub(smallest), now }
        })
        .filter(|grower| grower.grew as f64 >= ram as f64 * FAST_GROWTH_SHARE && grower.now as f64 >= ram as f64 * LARGE_APP_SHARE)
        .max_by_key(|grower| grower.grew)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Alert {
    Pressure { biggest: Option<(String, u64)> },
    FastGrowth(Grower),
    Critical { biggest: Option<(String, u64)> },
}

impl Alert {
    fn seriousness(&self) -> u8 {
        match self {
            Alert::Pressure { .. } => 1,
            Alert::FastGrowth(_) => 2,
            Alert::Critical { .. } => 3,
        }
    }

    /// The notification: title, then text.
    pub fn message(&self) -> (String, String) {
        let gigabytes = |bytes: u64| format!("{:.1} GB", bytes as f64 / 1e9);
        let holder = |biggest: &Option<(String, u64)>| match biggest {
            Some((app, bytes)) => format!("{app} is using {}. ", gigabytes(*bytes)),
            None => String::new(),
        };
        let tab_hint = |app: &str| {
            // On a Mac, Chrome's task manager has no shortcut (Google lists Shift+Esc for Windows and Linux only).
            if app == "Google Chrome" {
                " In Chrome, Window > Task Manager shows which tab."
            } else {
                ""
            }
        };
        match self {
            Alert::Critical { biggest } => (
                "Your computer may freeze soon".into(),
                format!("Memory is critically low. {}Save your work and quit what you can.", holder(biggest)),
            ),
            Alert::FastGrowth(grower) => (
                format!("{} is growing fast", grower.app),
                format!(
                    "It grew {} in the last few minutes and now uses {}. Save your work before it slows your computer.{}",
                    gigabytes(grower.grew),
                    gigabytes(grower.now),
                    tab_hint(&grower.app)
                ),
            ),
            Alert::Pressure { biggest } => (
                "Memory is running low".into(),
                format!("{}Quit what you don't need to keep your computer responsive.", holder(biggest)),
            ),
        }
    }
}

/// What to warn about now, if anything. `last_shown` is when the last warning went out and how
/// serious it was.
pub fn decide(pressure: u32, grower: Option<Grower>, biggest: Option<(String, u64)>, last_shown: Option<(i64, u8)>, now: i64) -> Option<Alert> {
    let alert = if pressure >= PRESSURE_CRITICAL {
        Alert::Critical { biggest }
    } else if let Some(grower) = grower {
        Alert::FastGrowth(grower)
    } else if pressure >= PRESSURE_WARNING {
        Alert::Pressure { biggest }
    } else {
        return None;
    };
    let quiet = last_shown.is_some_and(|(shown_at, seriousness)| now - shown_at < QUIET_SECONDS && alert.seriousness() <= seriousness);
    (!quiet).then_some(alert)
}

// ── Reading the system ─────────────────────────────────────────────────────

#[cfg_attr(windows, path = "windows/memory.rs")]
#[cfg_attr(not(windows), path = "memory_macos.rs")]
mod platform;
pub use platform::{notify, read_sample};

// ── The history ────────────────────────────────────────────────────────────

/// The history file and its one older generation.
pub struct History {
    path: PathBuf,
}

impl History {
    pub fn new(folder: &Path) -> Self {
        Self { path: folder.join("memory-history.jsonl") }
    }

    fn older_path(&self) -> PathBuf {
        self.path.with_extension("jsonl.1")
    }

    pub fn append(&self, sample: &Sample, sync: bool) -> std::io::Result<()> {
        if std::fs::metadata(&self.path).is_ok_and(|metadata| metadata.len() >= ROTATE_AT_BYTES) {
            std::fs::rename(&self.path, self.older_path())?;
        }
        append_line(&self.path, &serde_json::to_string(sample).map_err(std::io::Error::other)?)?;
        if sync {
            std::fs::OpenOptions::new().write(true).open(&self.path)?.sync_data()?;
        }
        Ok(())
    }

    /// Every well-formed sample, oldest first. A line torn by a forced restart is skipped.
    pub fn load(&self) -> Vec<Sample> {
        [self.older_path(), self.path.clone()]
            .iter()
            .filter_map(|path| std::fs::read_to_string(path).ok())
            .flat_map(|contents| contents.lines().filter_map(|line| serde_json::from_str(line).ok()).collect::<Vec<Sample>>())
            .collect()
    }
}

/// Watches until the process is stopped. Reading and writing never stop it: a sample that can't
/// be saved is reported to stderr, and the warning still goes out.
pub fn run_while(folder: &Path, enabled: impl Fn() -> bool) {
    let history = History::new(folder);
    let ram = platform::total_ram();
    let mut earlier: VecDeque<(i64, HashMap<String, u64>)> = VecDeque::new();
    let mut last_shown: Option<(i64, u8)> = None;
    let mut sample_number = 0u64;
    while enabled() {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|elapsed| elapsed.as_secs() as i64).unwrap_or(0);
        let (mut sample, sizes) = read_sample(now);
        earlier.retain(|(taken, _)| now - taken <= GROWTH_WINDOW_SECONDS);
        let grower = fastest_grower(&earlier, &sizes, ram);
        if let Some(alert) = decide(sample.pressure, grower, sample.apps.first().cloned(), last_shown, now) {
            let (title, body) = alert.message();
            match notify(&title, &body) {
                // Waited for elsewhere: a slow notification must not hold up the next sample.
                Ok(mut child) => {
                    std::thread::spawn(move || child.wait());
                }
                Err(notify_error) => eprintln!("couldn't show a notification: {notify_error}"),
            }
            sample.alert = Some(format!("{title}: {body}"));
            last_shown = Some((now, alert.seriousness()));
        }
        sample_number += 1;
        let sync = sample.pressure >= PRESSURE_WARNING || sample.alert.is_some() || sample_number.is_multiple_of(SYNC_EVERY_SAMPLES);
        if let Err(history_error) = history.append(&sample, sync) {
            eprintln!("couldn't save a sample: {history_error}");
        }
        earlier.push_back((now, sizes));
        std::thread::sleep(std::time::Duration::from_secs(SAMPLE_EVERY_SECONDS));
    }
}

// ── What happened before a restart ─────────────────────────────────────────

/// An app's state at the last sample before a restart.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RestartApp {
    pub name: String,
    pub bytes: u64,
    /// Bytes more (or fewer) than a few minutes earlier; `None` when the history doesn't reach that far.
    pub grew: Option<i64>,
}

/// The Mac's last recorded state before it restarted. A normal restart is listed too: memory
/// that was fine rules memory out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Restart {
    /// Unix seconds of the last sample before the restart.
    pub time: i64,
    pub pressure: u32,
    pub free_percent: u32,
    pub swap_used: u64,
    pub swap_total: u64,
    pub apps: Vec<RestartApp>,
}

fn same_boot(a: i64, b: i64) -> bool {
    // On Windows boot time is derived from the system clock minus uptime.
    if cfg!(windows) { a.abs_diff(b) <= 2 } else { a == b }
}

/// Every restart in the history, newest first.
pub fn restarts(samples: &[Sample]) -> Vec<Restart> {
    let mut found = Vec::new();
    for position in 1..samples.len() {
        let last = &samples[position - 1];
        if same_boot(last.boot_time, samples[position].boot_time) {
            continue;
        }
        let before = samples[..position - 1]
            .iter()
            .rev()
            .find(|sample| last.time - sample.time >= GROWTH_WINDOW_SECONDS && same_boot(sample.boot_time, last.boot_time));
        let apps = last
            .apps
            .iter()
            .map(|(name, bytes)| RestartApp {
                name: name.clone(),
                bytes: *bytes,
                grew: before.map(|sample| {
                    let then = sample.apps.iter().find(|(earlier_name, _)| earlier_name == name).map_or(0, |(_, size)| *size);
                    *bytes as i64 - then as i64
                }),
            })
            .collect();
        found.push(Restart {
            time: last.time,
            pressure: last.pressure,
            free_percent: last.free_percent,
            swap_used: last.swap_used,
            swap_total: last.swap_total,
            apps,
        });
    }
    found.reverse();
    found
}

/// The warnings shown, newest first: (Unix seconds, text).
pub fn recent_alerts(samples: &[Sample], limit: usize) -> Vec<(i64, String)> {
    samples.iter().rev().filter_map(|sample| Some((sample.time, sample.alert.clone()?))).take(limit).collect()
}

/// Whether `launchctl print` says the agent is running now. Its first `state` line is the agent's
/// own; "not running" and "spawn scheduled" (crashing and being restarted) don't count.
pub fn agent_is_running(launchctl_print: &str) -> bool {
    launchctl_print.lines().map(str::trim).find(|line| line.starts_with("state = ")) == Some("state = running")
}

/// The launch agent that keeps `<executable> --watch-memory` running, also after a restart.
pub fn agent_plist(executable: &str, errors_file: &str) -> String {
    let escape = |text: &str| text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let (executable, errors_file) = (escape(executable), escape(errors_file));
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>{AGENT_LABEL}</string>
    <key>ProgramArguments</key>
    <array>
        <string>{executable}</string>
        <string>--watch-memory</string>
    </array>
    <key>RunAtLoad</key>
    <true/>
    <key>KeepAlive</key>
    <true/>
    <key>ProcessType</key>
    <string>Interactive</string>
    <key>StandardErrorPath</key>
    <string>{errors_file}</string>
</dict>
</plist>
"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const GB: u64 = 1_000_000_000;
    const RAM: u64 = 24 * GB;

    fn sizes(apps: &[(&str, u64)]) -> HashMap<String, u64> {
        apps.iter().map(|(app, bytes)| (app.to_string(), *bytes)).collect()
    }

    fn window(steps: &[&[(&str, u64)]]) -> VecDeque<(i64, HashMap<String, u64>)> {
        steps.iter().enumerate().map(|(index, apps)| (index as i64, sizes(apps))).collect()
    }

    fn sample(time: i64, boot_time: i64, apps: &[(&str, u64)]) -> Sample {
        Sample {
            time,
            boot_time,
            pressure: 1,
            free_percent: 50,
            swap_used: 0,
            swap_total: 0,
            wired: 0,
            compressed: 0,
            apps: apps.iter().map(|(app, bytes)| (app.to_string(), *bytes)).collect(),
            largest_process: None,
            alert: None,
        }
    }

    #[test]
    fn helpers_count_as_their_app() {
        assert_eq!(
            owning_app("/Applications/Google Chrome.app/Contents/Frameworks/Google Chrome Framework.framework/Helpers/Google Chrome Helper (Renderer).app/Contents/MacOS/Google Chrome Helper (Renderer)"),
            "Google Chrome"
        );
        assert_eq!(owning_app("/opt/homebrew/bin/python3"), "python3");
        assert_eq!(owning_app("/Users/you/.local/share/claude/versions/2.1.316"), "claude", "a version number is no name");
    }

    #[test]
    fn a_tab_that_balloons_is_caught_and_a_large_steady_app_is_not() {
        let earlier = window(&[&[("Google Chrome", 2 * GB), ("Final Cut Pro", 10 * GB)], &[("Google Chrome", 5 * GB), ("Final Cut Pro", 10 * GB)]]);
        let grower = fastest_grower(&earlier, &sizes(&[("Google Chrome", 10 * GB), ("Final Cut Pro", 10 * GB)]), RAM).expect("Chrome grew");
        assert_eq!(grower, Grower { app: "Google Chrome".into(), grew: 8 * GB, now: 10 * GB });
    }

    #[test]
    fn small_growth_and_growth_that_stays_small_are_not_alerts() {
        let earlier = window(&[&[("Slack", GB)]]);
        assert_eq!(fastest_grower(&earlier, &sizes(&[("Slack", 2 * GB)]), RAM), None, "under the growth share");
        let earlier = window(&[&[("Slack", 0)]]);
        assert_eq!(fastest_grower(&earlier, &sizes(&[("Slack", 4 * GB)]), RAM), None, "grew a lot, still holds under a quarter");
    }

    #[test]
    fn an_app_that_just_started_counts_from_zero_but_the_first_sample_never_alerts() {
        let current = sizes(&[("Model Server", 9 * GB)]);
        assert_eq!(fastest_grower(&window(&[&[("Slack", GB)]]), &current, RAM).map(|grower| grower.grew), Some(9 * GB));
        assert_eq!(fastest_grower(&VecDeque::new(), &current, RAM), None, "nothing to compare with");
    }

    #[test]
    fn a_warning_is_not_repeated_but_a_more_serious_one_gets_through() {
        let shown = Some((1000, Alert::Pressure { biggest: None }.seriousness()));
        assert!(decide(PRESSURE_WARNING, None, None, None, 1000).is_some());
        assert_eq!(decide(1, None, None, None, 1000), None, "normal pressure stays silent");
        assert_eq!(decide(PRESSURE_WARNING, None, None, shown, 1100), None, "just warned");
        assert!(decide(PRESSURE_WARNING, None, None, shown, 1000 + QUIET_SECONDS).is_some(), "still low after the quiet time");
        assert!(matches!(decide(PRESSURE_CRITICAL, None, None, shown, 1100), Some(Alert::Critical { .. })), "worse now");
    }

    #[test]
    fn browsers_get_a_pointer_to_the_tab_and_other_apps_do_not() {
        let text = |app: &str| Alert::FastGrowth(Grower { app: app.into(), grew: 8 * GB, now: 10 * GB }).message().1;
        assert!(text("Google Chrome").contains("Window > Task Manager"));
        assert!(!text("Final Cut Pro").contains("Task Manager"));
        assert!(text("Google Chrome").contains("8.0 GB"));
    }

    #[test]
    fn memory_can_be_read_without_special_rights() {
        let (sample, sizes) = read_sample(0);
        assert!([1, PRESSURE_WARNING, PRESSURE_CRITICAL].contains(&sample.pressure), "pressure {}", sample.pressure);
        assert!(sample.boot_time > 1_000_000_000, "boot time {}", sample.boot_time);
        assert!(sample.free_percent <= 100 && (cfg!(windows) || sample.wired > 0));
        assert!(!sizes.is_empty() && sizes.values().any(|bytes| *bytes > 0), "this test's own process at least");
        assert!(platform::total_ram() > GB);
    }

    #[test]
    fn the_history_rotates_and_survives_a_torn_line() {
        let folder = tempfile::tempdir().unwrap();
        let history = History::new(folder.path());
        history.append(&sample(1, 100, &[]), true).unwrap();
        std::fs::write(history.older_path(), std::fs::read_to_string(&history.path).unwrap()).unwrap();
        let contents = std::fs::read_to_string(&history.path).unwrap();
        std::fs::write(&history.path, contents + "{\"time\":2,\"boo").unwrap();
        history.append(&sample(3, 100, &[]), false).unwrap();
        let times: Vec<i64> = history.load().iter().map(|sample| sample.time).collect();
        assert_eq!(times, vec![1, 1, 3], "older file first; the torn line is skipped");

        let big = std::fs::File::options().append(true).open(&history.path).unwrap();
        big.set_len(ROTATE_AT_BYTES).unwrap();
        history.append(&sample(4, 100, &[]), false).unwrap();
        assert!(std::fs::metadata(&history.path).unwrap().len() < 1000, "a full file moves aside");
        assert!(std::fs::metadata(history.older_path()).unwrap().len() >= ROTATE_AT_BYTES);
    }

    #[test]
    fn a_restart_is_reported_with_what_grew_before_it() {
        let samples = [
            sample(1000, 500, &[("Google Chrome", 2 * GB)]),
            sample(1000 + GROWTH_WINDOW_SECONDS, 500, &[("Google Chrome", 10 * GB)]),
            sample(2000, 900, &[("Finder", GB)]),
        ];
        let found = restarts(&samples);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].time, 1000 + GROWTH_WINDOW_SECONDS);
        assert_eq!(found[0].apps, vec![RestartApp { name: "Google Chrome".into(), bytes: 10 * GB, grew: Some(8 * GB as i64) }]);
        assert!(restarts(&samples[..2]).is_empty());
    }

    #[test]
    fn a_restart_soon_after_the_history_began_has_no_growth_to_report() {
        let found = restarts(&[sample(1000, 500, &[("Slack", GB)]), sample(1100, 900, &[])]);
        assert_eq!(found[0].apps[0].grew, None);
    }

    #[test]
    fn the_latest_warnings_come_first() {
        let mut warned = sample(1000, 500, &[]);
        warned.alert = Some("first".into());
        let mut warned_again = sample(2000, 500, &[]);
        warned_again.alert = Some("second".into());
        let samples = [warned, sample(1500, 500, &[]), warned_again];
        assert_eq!(recent_alerts(&samples, 1), vec![(2000, "second".to_string())]);
        assert_eq!(recent_alerts(&samples, 5).len(), 2);
    }

    #[test]
    fn only_a_running_agent_counts_as_running() {
        let printed = |state: &str| format!("gui/501/label = {{\n\tactive count = 1\n\tstate = {state}\n\tjetsam = {{\n\t\tstate = active\n\t}}\n}}\n");
        assert!(agent_is_running(&printed("running")));
        assert!(!agent_is_running(&printed("not running")));
        assert!(!agent_is_running(&printed("spawn scheduled")));
        assert!(!agent_is_running("Could not find service"));
    }

    #[test]
    fn the_agent_keeps_the_watcher_running_and_escapes_paths() {
        let plist = agent_plist("/Applications/A & B.app/Contents/MacOS/app", "/tmp/errors.log");
        assert!(plist.contains("<string>/Applications/A &amp; B.app/Contents/MacOS/app</string>"));
        assert!(plist.contains("<string>--watch-memory</string>"));
        assert!(plist.contains("<key>KeepAlive</key>"));
        assert!(plist.contains(AGENT_LABEL));
    }
}
