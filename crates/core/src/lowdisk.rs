//! The low-disk warning: an hourly check run by a launch agent, so the app doesn't
//! have to stay open. This module is the decision and the agent's definition; the
//! app shell runs the check and installs or removes the agent.

/// The launch agent's label, and its file name under `~/Library/LaunchAgents`.
pub const AGENT_LABEL: &str = "com.storagejanitor.lowdisk";
/// Warn when less than this share of the disk is free.
const LOW_SHARE: f64 = 0.10;
/// Don't repeat the warning more often than this.
const QUIET_SECONDS: i64 = 24 * 60 * 60;
const CHECK_EVERY_SECONDS: u32 = 60 * 60;

/// Whether to warn now. `last_warned` and `now` are Unix seconds.
pub fn should_warn(total_bytes: u64, free_bytes: u64, last_warned: Option<i64>, now: i64) -> bool {
    let low = total_bytes > 0 && (free_bytes as f64) < (total_bytes as f64) * LOW_SHARE;
    let quiet = last_warned.is_some_and(|warned| now - warned < QUIET_SECONDS);
    low && !quiet
}

/// The launch agent that runs `<executable> --check-disk` once an hour.
pub fn agent_plist(executable: &str) -> String {
    let executable = executable.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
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
        <string>--check-disk</string>
    </array>
    <key>StartInterval</key>
    <integer>{CHECK_EVERY_SECONDS}</integer>
    <key>RunAtLoad</key>
    <false/>
</dict>
</plist>
"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const GB: u64 = 1_000_000_000;

    #[test]
    fn warns_below_a_tenth_free_and_not_again_for_a_day() {
        assert!(should_warn(500 * GB, 40 * GB, None, 1_000_000));
        assert!(!should_warn(500 * GB, 60 * GB, None, 1_000_000), "12% free is not low");
        assert!(!should_warn(500 * GB, 40 * GB, Some(1_000_000 - 3_600), 1_000_000), "warned an hour ago");
        assert!(should_warn(500 * GB, 40 * GB, Some(1_000_000 - 90_000), 1_000_000), "warned over a day ago");
        assert!(!should_warn(0, 0, None, 1_000_000), "an unreadable disk never warns");
    }

    #[test]
    fn the_agent_runs_the_check_hourly_and_escapes_the_path() {
        let plist = agent_plist("/Applications/A & B.app/Contents/MacOS/app");
        assert!(plist.contains("<string>/Applications/A &amp; B.app/Contents/MacOS/app</string>"));
        assert!(plist.contains("<string>--check-disk</string>"));
        assert!(plist.contains("<integer>3600</integer>"));
        assert!(plist.contains(AGENT_LABEL));
    }
}
