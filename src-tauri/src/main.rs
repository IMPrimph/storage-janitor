// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // Run by the low-disk launch agent: check, maybe notify, and exit without opening a window.
    if std::env::args().any(|argument| argument == "--check-disk") {
        tauri_app_lib::check_disk();
        return;
    }
    // Run by the memory launch agent: watches until stopped, without opening a window.
    if std::env::args().any(|argument| argument == "--watch-memory") {
        tauri_app_lib::watch_memory();
        return;
    }
    tauri_app_lib::run()
}
