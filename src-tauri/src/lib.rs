mod commands;
pub mod views;

pub use commands::{check_disk, watch_memory};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    commands::repair_background_agents();
    tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .manage(commands::ScanState::default())
        .invoke_handler(tauri::generate_handler![
            commands::start_scan,
            commands::cancel_scan,
            commands::scan_progress,
            commands::get_disk,
            commands::get_home,
            commands::get_overview,
            commands::get_category,
            commands::get_tree,
            commands::get_apps,
            commands::get_history,
            commands::get_fixes,
            commands::get_low_disk_warning,
            commands::set_low_disk_warning,
            commands::get_memory_watch,
            commands::set_memory_watch,
            commands::get_memory_now,
            commands::get_memory_history,
            commands::get_exclusions,
            commands::set_excluded,
            commands::get_growth,
            commands::run_fix,
            commands::get_access,
            commands::get_licence,
            commands::activate_licence,
            commands::remove_licence,
            commands::open_purchase_page,
            commands::open_full_disk_access_settings,
            commands::reveal_in_finder,
            commands::get_app_icon,
            commands::quit_app,
            commands::preview_removal,
            commands::remove_items,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
