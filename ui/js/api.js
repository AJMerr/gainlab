// Calls into the Rust side. Argument names are camelCase here; Tauri maps them to the
// commands' snake_case parameters. Objects (programs, gyms) keep snake_case fields.

const tauri = window.__TAURI__;

function invoke(cmd, args = {}) {
  if (!tauri) return Promise.reject(new Error("GainLab has to run inside the app: use `cargo tauri dev`."));
  return tauri.core.invoke(cmd, args);
}

/** Today's date on this device, as YYYY-MM-DD. */
export function localDate(d = new Date()) {
  const p = (n) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}`;
}

export const api = {
  today: () => invoke("today", { date: localDate() }),
  program: () => invoke("program", { date: localDate() }),
  saveProgram: (program) => invoke("save_program", { date: localDate(), program }),
  searchExercises: (query) => invoke("search_exercises", { query }),
  addCustomExercise: (name, equipment, muscles) => invoke("add_custom_exercise", { name, equipment, muscles }),
  exerciseDetail: (id) => invoke("exercise_detail", { id }),
  progress: () => invoke("progress"),
  recentSessions: () => invoke("recent_sessions"),
  startSession: (dayId, makeupFor = null) => invoke("start_session", { date: localDate(), dayId, makeupFor }),
  session: (id) => invoke("session", { id }),
  logSet: (sxId, idx, weight, reps) => invoke("log_set", { sxId, idx, weight, reps }),
  undoSet: (sxId, idx) => invoke("undo_set", { sxId, idx }),
  addSet: (sxId) => invoke("add_set", { sxId }),
  swapOptions: (sxId) => invoke("swap_options", { sxId }),
  swapExercise: (sxId, exerciseId, mode) => invoke("swap_exercise", { sxId, exerciseId, mode }),
  finishSession: (id) => invoke("finish_session", { id }),
  discardSession: (id) => invoke("discard_session", { id }),
  skipMissed: (date) => invoke("skip_missed", { date }),
  plates: (equipment, total) => invoke("plates", { equipment, total }),
  gyms: () => invoke("gyms"),
  saveGym: (gym) => invoke("save_gym", { gym }),
  deleteGym: (id) => invoke("delete_gym", { id }),
  setActiveGym: (id) => invoke("set_active_gym", { id }),
  settings: () => invoke("settings"),
  setFlagWindow: (sessions) => invoke("set_flag_window", { sessions }),
  restStart: (seconds, next) => invoke("rest_start", { seconds, next }),
  restCancel: () => invoke("rest_cancel"),
};
