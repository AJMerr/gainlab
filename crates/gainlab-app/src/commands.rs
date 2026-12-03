//! Tauri commands: thin wrappers that lock the database and call into `repo`.
//!
//! Dates come from the UI as local `YYYY-MM-DD` strings, because the phone's local date is
//! what matters and the `time` crate can't read the local offset from a threaded process.

use gainlab_core::Equipment;
use gainlab_core::Gym;
use gainlab_core::plates::Load;
use gainlab_core::swap::Alternative;
use tauri::{AppHandle, State};

use crate::AppState;
use crate::error::{Result, user};
use crate::repo::{self, parse_date};

fn with_db<T>(
    state: &State<AppState>,
    f: impl FnOnce(&rusqlite::Connection) -> Result<T>,
) -> Result<T> {
    let conn = state
        .db
        .lock()
        .map_err(|_| user("The database is busy. Try again."))?;
    f(&conn)
}

#[tauri::command]
pub fn today(state: State<AppState>, date: String) -> Result<repo::TodayView> {
    let date = parse_date(&date)?;
    with_db(&state, |c| repo::today_view(c, date))
}

#[tauri::command]
pub fn program(state: State<AppState>, date: String) -> Result<Option<repo::ProgramView>> {
    let date = parse_date(&date)?;
    with_db(&state, |c| repo::program_view(c, date))
}

#[tauri::command]
pub fn save_program(
    state: State<AppState>,
    date: String,
    program: repo::ProgramInput,
) -> Result<String> {
    let date = parse_date(&date)?;
    with_db(&state, |c| repo::save_program(c, date, program))
}

#[tauri::command]
pub fn search_exercises(state: State<AppState>, query: String) -> Result<Vec<repo::ExerciseBrief>> {
    with_db(&state, |c| repo::search_exercises(c, &query, 60))
}

#[tauri::command]
pub fn add_custom_exercise(
    state: State<AppState>,
    name: String,
    equipment: Equipment,
    muscles: Vec<String>,
) -> Result<repo::ExerciseBrief> {
    with_db(&state, |c| {
        repo::add_custom_exercise(c, &name, equipment, muscles)
    })
}

#[tauri::command]
pub fn exercise_detail(state: State<AppState>, id: String) -> Result<repo::ExerciseDetail> {
    with_db(&state, |c| repo::exercise_detail(c, &id))
}

#[tauri::command]
pub fn progress(state: State<AppState>) -> Result<Vec<repo::ProgressRow>> {
    with_db(&state, repo::progress)
}

#[tauri::command]
pub fn recent_sessions(state: State<AppState>) -> Result<Vec<repo::RecentSession>> {
    with_db(&state, |c| repo::recent_sessions(c, 8))
}

#[tauri::command]
pub fn start_session(
    state: State<AppState>,
    date: String,
    day_id: String,
    makeup_for: Option<String>,
) -> Result<String> {
    let date = parse_date(&date)?;
    let makeup = makeup_for.as_deref().map(parse_date).transpose()?;
    with_db(&state, |c| repo::start_session(c, date, &day_id, makeup))
}

#[tauri::command]
pub fn session(state: State<AppState>, id: String) -> Result<repo::SessionView> {
    with_db(&state, |c| repo::session_view(c, &id))
}

#[tauri::command]
pub fn log_set(
    state: State<AppState>,
    sx_id: String,
    idx: u32,
    weight: f64,
    reps: u32,
) -> Result<repo::SessionView> {
    with_db(&state, |c| {
        let id = repo::log_set(c, &sx_id, idx, weight, reps)?;
        repo::session_view(c, &id)
    })
}

#[tauri::command]
pub fn undo_set(state: State<AppState>, sx_id: String, idx: u32) -> Result<repo::SessionView> {
    with_db(&state, |c| {
        let id = repo::undo_set(c, &sx_id, idx)?;
        repo::session_view(c, &id)
    })
}

#[tauri::command]
pub fn add_set(state: State<AppState>, sx_id: String) -> Result<repo::SessionView> {
    with_db(&state, |c| {
        let id = repo::add_set(c, &sx_id)?;
        repo::session_view(c, &id)
    })
}

#[tauri::command]
pub fn swap_options(state: State<AppState>, sx_id: String) -> Result<Vec<Alternative>> {
    with_db(&state, |c| repo::swap_options(c, &sx_id))
}

#[tauri::command]
pub fn swap_exercise(
    state: State<AppState>,
    sx_id: String,
    exercise_id: String,
    mode: String,
) -> Result<repo::SessionView> {
    with_db(&state, |c| {
        let id = repo::swap_exercise(c, &sx_id, &exercise_id, &mode)?;
        repo::session_view(c, &id)
    })
}

#[tauri::command]
pub fn finish_session(state: State<AppState>, id: String) -> Result<repo::SessionSummary> {
    state.rest.cancel();
    with_db(&state, |c| repo::finish_session(c, &id))
}

#[tauri::command]
pub fn discard_session(state: State<AppState>, id: String) -> Result<()> {
    state.rest.cancel();
    with_db(&state, |c| repo::discard_session(c, &id))
}

#[tauri::command]
pub fn skip_missed(state: State<AppState>, date: String) -> Result<()> {
    let date = parse_date(&date)?;
    with_db(&state, |c| repo::skip_missed(c, date))
}

#[tauri::command]
pub fn plates(state: State<AppState>, equipment: Equipment, total: f64) -> Result<Option<Load>> {
    with_db(&state, |c| repo::plates(c, equipment, total))
}

#[tauri::command]
pub fn gyms(state: State<AppState>) -> Result<Vec<Gym>> {
    with_db(&state, repo::gyms)
}

#[tauri::command]
pub fn save_gym(state: State<AppState>, gym: Gym) -> Result<Gym> {
    with_db(&state, |c| repo::save_gym(c, gym))
}

#[tauri::command]
pub fn delete_gym(state: State<AppState>, id: String) -> Result<()> {
    with_db(&state, |c| repo::delete_gym(c, &id))
}

#[tauri::command]
pub fn set_active_gym(state: State<AppState>, id: String) -> Result<()> {
    with_db(&state, |c| repo::set_active_gym(c, &id))
}

#[tauri::command]
pub fn settings(state: State<AppState>) -> Result<repo::Settings> {
    with_db(&state, repo::settings)
}

#[tauri::command]
pub fn set_flag_window(state: State<AppState>, sessions: usize) -> Result<()> {
    with_db(&state, |c| repo::set_flag_window(c, sessions))
}

#[tauri::command]
pub fn rest_start(app: AppHandle, state: State<AppState>, seconds: u64, next: String) {
    state.rest.start(&app, seconds.min(900), next);
}

#[tauri::command]
pub fn rest_cancel(state: State<AppState>) {
    state.rest.cancel();
}
