//! Thin Tauri adapters over `storage_janitor_core`. All filesystem logic and the
//! deletion guards live in the core crate; these commands only marshal data to
//! and from the React UI.

use std::path::{Path, PathBuf};
use storage_janitor_core::aggregator::{AppGroup, Aggregator};
use storage_janitor_core::audit::{AuditEntry, AuditLog};
use storage_janitor_core::clean::{CleanCandidate, CleanOutcome, CleanPlanItem, CleanResult, Cleaner};
use storage_janitor_core::rules::{CacheRule, RuleStore};
use storage_janitor_core::scanner::{ChildEntry, FileScanner};
use storage_janitor_core::tier::Tier;

fn home_dir() -> String {
    std::env::var("HOME").unwrap_or_default()
}

fn rules() -> Vec<CacheRule> {
    RuleStore::load_default().map(|store| store.rules).unwrap_or_default()
}

fn audit_log_path() -> PathBuf {
    PathBuf::from(home_dir()).join("Library/Application Support/StorageJanitor/history.jsonl")
}

fn expand_home(home: &str, pattern: &str) -> String {
    match pattern.strip_prefix('~') {
        Some(rest) => format!("{home}{rest}"),
        None => pattern.to_string(),
    }
}

/// Safe-cache candidates for one app, expanded to absolute paths.
fn safe_candidates(home: &str, rule: &CacheRule) -> Vec<CleanCandidate> {
    rule.safe
        .iter()
        .map(|pattern| CleanCandidate {
            path: expand_home(home, pattern),
            tier: Tier::Safe,
        })
        .collect()
}

/// Per-app cache-vs-data rollup for the Cleanup tab.
/// `async` so the heavy disk scan runs off Tauri's main thread (keeps the UI responsive).
#[tauri::command]
pub async fn get_groups() -> Vec<AppGroup> {
    Aggregator::new(home_dir()).groups(&rules())
}

/// Dry-run confirm-preview: exact paths + sizes that an app's Clean would remove.
#[tauri::command]
pub async fn plan_app(app_id: String) -> Vec<CleanPlanItem> {
    let home = home_dir();
    let cleaner = Cleaner::new(vec![home.clone()]);
    let candidates: Vec<CleanCandidate> = rules()
        .iter()
        .filter(|rule| rule.id == app_id)
        .flat_map(|rule| safe_candidates(&home, rule))
        .collect();
    cleaner.plan(&candidates)
}

/// Cleans an app's safe caches, recording each item in the audit log.
/// `async` so the delete (which can remove tens of thousands of files) runs off the main thread.
#[tauri::command]
pub async fn clean_app(app_id: String) -> Vec<CleanResult> {
    let home = home_dir();
    let cleaner = Cleaner::new(vec![home.clone()]);
    let log = AuditLog::new(audit_log_path());
    let timestamp = chrono::Utc::now().to_rfc3339();
    let operation_id = format!("op-{timestamp}");

    let rule = match rules().into_iter().find(|rule| rule.id == app_id) {
        Some(rule) => rule,
        None => return Vec::new(),
    };

    let mut results = Vec::new();
    for pattern in &rule.safe {
        let path = expand_home(&home, pattern);
        if !Path::new(&path).exists() {
            continue;
        }

        let result = cleaner.clean(&path, Tier::Safe);
        let (status, bytes) = match &result.outcome {
            CleanOutcome::Deleted { bytes_freed } => ("deleted".to_string(), *bytes_freed),
            CleanOutcome::Rejected { reason } => (format!("rejected:{reason:?}"), 0),
            CleanOutcome::Failed { message } => (format!("failed:{message}"), 0),
        };

        let _ = log.append(&AuditEntry {
            operation_id: operation_id.clone(),
            timestamp: timestamp.clone(),
            trigger: format!("Clean: {}", rule.display_name),
            app: Some(rule.id.clone()),
            path: path.clone(),
            bytes_freed: bytes,
            status,
            regenerates: rule.regenerates,
        });
        results.push(result);
    }
    results
}

/// The deletion history, newest first.
#[tauri::command]
pub fn get_history() -> Vec<AuditEntry> {
    let mut entries = AuditLog::new(audit_log_path()).read_all().unwrap_or_default();
    entries.reverse();
    entries
}

/// Volume usage (total / used / free) for the Overview donut.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskUsage {
    total_bytes: u64,
    used_bytes: u64,
    free_bytes: u64,
}

#[tauri::command]
pub async fn get_disk() -> DiskUsage {
    let (total, free) = disk_usage(&home_dir());
    DiskUsage {
        total_bytes: total,
        used_bytes: total.saturating_sub(free),
        free_bytes: free,
    }
}

/// `statvfs` on `path` → (total bytes, bytes available to the user).
fn disk_usage(path: &str) -> (u64, u64) {
    let Ok(c_path) = std::ffi::CString::new(path) else {
        return (0, 0);
    };
    // SAFETY: zeroed statvfs is a valid initial state; we only read fields after a 0 return.
    unsafe {
        let mut stat: libc::statvfs = std::mem::zeroed();
        if libc::statvfs(c_path.as_ptr(), &mut stat) == 0 {
            let block = stat.f_frsize as u64;
            (stat.f_blocks as u64 * block, stat.f_bavail as u64 * block)
        } else {
            (0, 0)
        }
    }
}

/// A directory listing for the Explore treemap: the resolved root + its children.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TreeListing {
    path: String,
    children: Vec<ChildEntry>,
}

/// Immediate children (by size) of a directory for the Explore treemap + drill-in.
/// Bounded to the user's home so the UI can't traverse outside it.
#[tauri::command]
pub async fn get_tree(path: Option<String>) -> TreeListing {
    let home = home_dir();
    let target = match path {
        Some(requested) if !requested.is_empty() && requested.starts_with(&home) => requested,
        _ => home,
    };
    let children = FileScanner::new().child_sizes(&target);
    TreeListing {
        path: target,
        children,
    }
}
