//! Space the scan can't remove as files: local snapshots and the Spotlight index.
//! The commands here change the system, so each one validates what it is given.

use std::process::Command;

const TIME_MACHINE_PREFIX: &str = "com.apple.TimeMachine.";

/// The dates of the local Time Machine snapshots among `names` (as `tmutil` wants them,
/// e.g. `2026-10-01-194723`). Other snapshots, such as macOS update ones, are left out:
/// only macOS can remove those.
pub fn time_machine_dates(names: &[String]) -> Vec<String> {
    names
        .iter()
        .filter_map(|name| name.strip_prefix(TIME_MACHINE_PREFIX))
        .map(|rest| rest.trim_end_matches(".local").to_string())
        .filter(|date| is_snapshot_date(date))
        .collect()
}

/// `YYYY-MM-DD-HHMMSS`: digits and dashes only, so nothing else can reach the command line.
fn is_snapshot_date(date: &str) -> bool {
    date.len() == 17 && date.chars().all(|character| character.is_ascii_digit() || character == '-')
}

/// Removes one local Time Machine snapshot. Backups on a Time Machine disk are not touched.
pub fn delete_snapshot(date: &str) -> Result<(), String> {
    if !is_snapshot_date(date) {
        return Err(format!("'{date}' is not a snapshot date"));
    }
    let output = Command::new("/usr/bin/tmutil")
        .args(["deletelocalsnapshots", date])
        .output()
        .map_err(|spawn_error| spawn_error.to_string())?;
    let said = String::from_utf8_lossy(&output.stdout);
    // tmutil exits 0 even when it fails, so its message is the result.
    if said.contains("Deleted local snapshot") {
        Ok(())
    } else {
        Err(said.lines().next().unwrap_or("tmutil gave no answer").trim().to_string())
    }
}

/// The index that grows lives on the Data volume, not on the read-only system volume at `/`.
const SPOTLIGHT_VOLUME: &str = "/System/Volumes/Data";
const SWAP_FOLDER: &str = "/System/Volumes/VM";

/// Bytes in swap files, which a restart clears. The sleep image beside them is not counted:
/// a restart doesn't remove it.
pub fn swap_bytes() -> u64 {
    std::fs::read_dir(SWAP_FOLDER)
        .map(|entries| {
            entries
                .flatten()
                .filter(|entry| entry.file_name().to_string_lossy().starts_with("swapfile"))
                .filter_map(|entry| entry.metadata().ok())
                .map(|metadata| metadata.len())
                .sum()
        })
        .unwrap_or(0)
}

/// Runs one fixed command as an administrator: macOS shows its own password prompt.
/// `command` is only ever a constant from this file, never anything a caller supplies.
fn run_as_administrator(command: &str) -> Result<String, String> {
    let output = Command::new("/usr/bin/osascript")
        .args(["-e", &format!("do shell script \"{command}\" with administrator privileges")])
        .output()
        .map_err(|spawn_error| spawn_error.to_string())?;
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
    }
    let said = String::from_utf8_lossy(&output.stderr);
    // -128 is the user pressing Cancel in the password prompt.
    if said.contains("-128") {
        Err("Cancelled.".into())
    } else {
        Err(said.trim().to_string())
    }
}

/// Erases the Spotlight index so macOS rebuilds it. Search results are incomplete until
/// the rebuild finishes.
pub fn rebuild_spotlight_index() -> Result<(), String> {
    run_as_administrator(&format!("/usr/bin/mdutil -E {SPOTLIGHT_VOLUME}")).map(|_| ())
}

/// Bytes on disk of the Spotlight index. Only an administrator can read the folder, so the
/// scan sees it as empty; this asks for the password and reads the size, nothing else.
pub fn spotlight_index_bytes() -> Result<u64, String> {
    let said = run_as_administrator(&format!("/usr/bin/du -sk {SPOTLIGHT_VOLUME}/.Spotlight-V100")).map_err(|refusal| {
        // macOS guards the index beyond file permissions: even an administrator is refused
        // unless the app asking has Full Disk Access.
        if refusal.contains("Operation not permitted") {
            "macOS wouldn't let the index be read. Allow Full Disk Access for StorageJanitor, then try again.".to_string()
        } else {
            refusal
        }
    })?;
    parse_du_kilobytes(&said).ok_or_else(|| "Couldn't read the size of the index.".to_string())
}

/// `du -sk` prints `<kilobytes>\t<path>`.
fn parse_du_kilobytes(said: &str) -> Option<u64> {
    said.split_whitespace().next()?.parse::<u64>().ok().map(|kilobytes| kilobytes * 1024)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_time_machine_snapshots_are_offered() {
        let names = vec![
            "com.apple.TimeMachine.2026-10-01-194723.local".to_string(),
            "com.apple.os.update-0E7F1A2B".to_string(),
            "com.apple.TimeMachine.2026-09-30-081500.local".to_string(),
        ];
        assert_eq!(time_machine_dates(&names), vec!["2026-10-01-194723", "2026-09-30-081500"]);
    }

    #[test]
    fn a_snapshot_date_can_only_be_digits_and_dashes() {
        assert!(is_snapshot_date("2026-10-01-194723"));
        assert!(!is_snapshot_date("2026-10-01-194723; rm -rf ~"));
        assert!(!is_snapshot_date("/"), "tmutil would treat a mount point as 'delete everything'");
        let odd = vec!["com.apple.TimeMachine./.local".to_string()];
        assert!(time_machine_dates(&odd).is_empty());
        assert!(delete_snapshot("/").is_err());
    }

    #[test]
    fn the_index_size_is_read_from_what_du_prints() {
        assert_eq!(parse_du_kilobytes("41015296\t/System/Volumes/Data/.Spotlight-V100\n"), Some(41_999_663_104));
        assert_eq!(parse_du_kilobytes("du: cannot access"), None);
        assert_eq!(parse_du_kilobytes(""), None);
    }

    /// Run by hand: `cargo test -p storage-janitor-core fixes -- --ignored`.
    #[test]
    #[ignore = "changes the system: makes a real local snapshot, then removes it"]
    fn a_real_snapshot_is_removed() {
        let made = Command::new("/usr/bin/tmutil").arg("localsnapshot").output().unwrap();
        let said = String::from_utf8_lossy(&made.stdout);
        let date = said.rsplit(' ').next().unwrap().trim().to_string();
        assert!(is_snapshot_date(&date), "tmutil said: {said}");
        let listed = Command::new("/usr/bin/tmutil").args(["listlocalsnapshots", "/"]).output().unwrap();
        let names: Vec<String> = String::from_utf8_lossy(&listed.stdout).lines().map(|line| line.trim().to_string()).collect();
        assert!(time_machine_dates(&names).contains(&date));
        delete_snapshot(&date).expect("the snapshot is removed");
        let after = Command::new("/usr/bin/tmutil").args(["listlocalsnapshots", "/"]).output().unwrap();
        assert!(!String::from_utf8_lossy(&after.stdout).contains(&date));
        assert!(delete_snapshot(&date).is_err(), "removing it twice reports the failure");
    }
}
