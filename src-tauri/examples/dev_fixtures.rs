//! Writes real scan results as JSON for the UI's browser dev harness:
//! `cargo run --release -p tauri-app --example dev_fixtures` → `dev-fixtures/` (git-ignored: it holds your paths; served only by the Vite dev server).

use std::path::Path;
#[cfg(not(windows))]
use storage_janitor_core::access::full_disk_access;
use storage_janitor_core::tree::ScanProgress;
use storage_janitor_core::volume::disk_breakdown;
use tauri_app_lib::views::{self, Snapshot};

fn write(name: &str, value: &impl serde::Serialize) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../dev-fixtures").join(name);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, serde_json::to_vec(value).unwrap()).unwrap();
    println!("wrote {}", path.display());
}

fn main() {
    #[cfg(not(windows))]
    let home = std::env::var("HOME").unwrap_or_default();
    #[cfg(windows)]
    let snapshot = Snapshot::scan_drive(storage_janitor_core::volume::Drive::resolve(None).unwrap(), &ScanProgress::default());
    #[cfg(not(windows))]
    let snapshot = Snapshot::scan(&home, &ScanProgress::default());
    #[cfg(not(windows))]
    let access = full_disk_access(Path::new(&home));
    #[cfg(windows)]
    let access = None;
    let overview = views::overview(&snapshot, disk_breakdown(), access);
    write("home.json", &views::home(&snapshot, disk_breakdown(), access, &[]));
    write("overview.json", &overview);
    write("apps.json", &views::apps(&snapshot));
    write("tree.json", &views::tree_listing(&snapshot, None));
    for total in &snapshot.inventory {
        write(&format!("category-{}.json", total.id), &views::category(&snapshot, &total.id, 400));
    }
}
