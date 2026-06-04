mod commands;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .invoke_handler(tauri::generate_handler![
            commands::get_groups,
            commands::plan_app,
            commands::clean_app,
            commands::get_history,
            commands::get_disk,
            commands::get_tree,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
