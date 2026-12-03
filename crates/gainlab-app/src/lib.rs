//! The GainLab app: owns the on-device database and serves the UI in `ui/` through Tauri
//! commands.

mod commands;
mod db;
mod error;
mod repo;
mod rest;

use std::sync::Mutex;

use tauri::Manager;

pub struct AppState {
    db: Mutex<rusqlite::Connection>,
    rest: rest::RestTimer,
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            let conn = db::open(&dir.join("gainlab.sqlite3")).map_err(|e| e.0)?;
            app.manage(AppState {
                db: Mutex::new(conn),
                rest: rest::RestTimer::default(),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::today,
            commands::program,
            commands::save_program,
            commands::search_exercises,
            commands::add_custom_exercise,
            commands::exercise_detail,
            commands::progress,
            commands::recent_sessions,
            commands::start_session,
            commands::session,
            commands::log_set,
            commands::undo_set,
            commands::add_set,
            commands::swap_options,
            commands::swap_exercise,
            commands::finish_session,
            commands::discard_session,
            commands::skip_missed,
            commands::plates,
            commands::gyms,
            commands::save_gym,
            commands::delete_gym,
            commands::set_active_gym,
            commands::settings,
            commands::set_flag_window,
            commands::rest_start,
            commands::rest_cancel,
        ])
        .run(tauri::generate_context!())
        .expect("GainLab failed to start");
}
