//! Sweep's core: scanning, classification, planning, execution and history.

pub mod classify;
pub mod commands;
pub mod elevate;
pub mod exec;
pub mod history;
pub mod plan;
pub mod platform;
pub mod rules;
pub mod scan;
pub mod view;

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(commands::AppState::default())
        .invoke_handler(tauri::generate_handler![
            commands::list_drives,
            commands::start_scan,
            commands::cancel_scan,
            commands::get_overview,
            commands::get_cleanup_groups,
            commands::get_children,
            commands::get_large_files,
            commands::get_dev_junk,
            commands::get_info,
            commands::reveal,
            commands::open_search,
            commands::create_plan,
            commands::discard_plan,
            commands::execute_plan,
            commands::stop_cleanup,
            commands::history_list,
            commands::history_get,
            commands::history_clear,
            commands::open_recycle_bin,
            commands::run_native_tool,
        ])
        .run(tauri::generate_context!())
        .expect("Sweep failed to start");
}
