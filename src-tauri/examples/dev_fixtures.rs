//! Writes real scan results as JSON for the UI's browser dev harness:
//! `cargo run --release -p tauri-app --example dev_fixtures` → `dev-fixtures/` (git-ignored: it holds your paths; served only by the Vite dev server).

use std::path::Path;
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
    let home = std::env::var("HOME").unwrap_or_default();
    // home.json is the licensed view (licence key in SJ_LICENCE, else whatever this Mac has).
    // Without one it would silently be the free view again, so stop before the scan.
    let support = std::path::PathBuf::from(&home).join("Library/Application Support/StorageJanitor");
    let Some(licence) = std::env::var("SJ_LICENCE")
        .ok()
        .and_then(|key| storage_janitor_core::license::verify(&key).ok())
        .or_else(|| storage_janitor_core::license::LicenceStore::new(support.join("licence.key")).load())
    else {
        eprintln!("No valid licence found, so home.json can't be the licensed view. Set SJ_LICENCE to a licence key, or activate one in the app, and run this again.");
        std::process::exit(1);
    };
    let snapshot = Snapshot::scan(&home, &ScanProgress::default());
    let access = full_disk_access(Path::new(&home));
    let overview = views::overview(&snapshot, disk_breakdown(), access);
    let licensed = storage_janitor_core::license::Entitlement::new(Some(licence), &[]);
    let free = storage_janitor_core::license::Entitlement::new(None, &[]);
    write("home.json", &views::home(&snapshot, disk_breakdown(), access, &licensed, &[]));
    write("home-free.json", &views::home(&snapshot, disk_breakdown(), access, &free, &[]));
    write("overview.json", &overview);
    write("apps.json", &views::apps(&snapshot));
    write("tree.json", &views::tree_listing(&snapshot, None));
    for total in &snapshot.inventory {
        write(&format!("category-{}.json", total.id), &views::category(&snapshot, &total.id, 400));
    }
}
