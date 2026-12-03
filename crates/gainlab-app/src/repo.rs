//! Reads and writes behind each screen. Public functions return views shaped for the UI; the
//! rules themselves (flags, streaks, plate math, swaps) come from `gainlab-core`.

use std::collections::{HashMap, HashSet};

use gainlab_core::equipment::{Equipment, Gym};
use gainlab_core::plates::Load;
use gainlab_core::progression::{self, Flag, RepRange, SessionResult, SetResult};
use gainlab_core::schedule::{self, DayOutcome};
use gainlab_core::swap::{self, Alternative, ExerciseMeta};
use rusqlite::{Connection, OptionalExtension, params, params_from_iter};
use serde::{Deserialize, Serialize};
use time::format_description::well_known::Rfc3339;
use time::macros::format_description;
use time::{Date, Duration, OffsetDateTime, Weekday};

use crate::db::{equipment_from_key, equipment_key};
use crate::error::{Result, user};

const WEEKDAYS: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];

pub fn parse_date(s: &str) -> Result<Date> {
    Ok(Date::parse(s, format_description!("[year]-[month]-[day]"))?)
}

pub fn fmt_date(d: Date) -> String {
    format!("{:04}-{:02}-{:02}", d.year(), u8::from(d.month()), d.day())
}

fn now() -> String {
    OffsetDateTime::now_utc()
        .format(&Rfc3339)
        .unwrap_or_default()
}

fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

fn weekday_index(d: Date) -> u8 {
    d.weekday().number_days_from_monday()
}

fn weekday_name(i: u8) -> &'static str {
    WEEKDAYS[usize::from(i % 7)]
}

fn monday_of(d: Date) -> Date {
    d - Duration::days(i64::from(weekday_index(d)))
}

/// "135", "142.5".
pub fn lb(w: f64) -> String {
    if (w - w.round()).abs() < 1e-9 {
        format!("{}", w.round() as i64)
    } else {
        format!("{w:.1}")
    }
}

fn reps_list(reps: &[u32]) -> String {
    reps.iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(", ")
}

// ---------------------------------------------------------------- settings

fn setting(conn: &Connection, key: &str) -> Result<Option<String>> {
    Ok(conn
        .query_row("SELECT value FROM setting WHERE key = ?1", [key], |r| {
            r.get(0)
        })
        .optional()?)
}

fn put_setting(conn: &Connection, key: &str, value: &str) -> Result<()> {
    conn.execute(
        "INSERT INTO setting (key, value) VALUES (?1, ?2)
         ON CONFLICT (key) DO UPDATE SET value = ?2",
        params![key, value],
    )?;
    Ok(())
}

pub fn flag_window(conn: &Connection) -> Result<usize> {
    Ok(setting(conn, "flag_window")?
        .and_then(|v| v.parse().ok())
        .unwrap_or(3)
        .clamp(2, 6))
}

#[derive(Serialize)]
pub struct Settings {
    pub flag_window: usize,
    pub active_gym_id: String,
}

pub fn settings(conn: &Connection) -> Result<Settings> {
    Ok(Settings {
        flag_window: flag_window(conn)?,
        active_gym_id: active_gym(conn)?.id,
    })
}

pub fn set_flag_window(conn: &Connection, n: usize) -> Result<()> {
    put_setting(conn, "flag_window", &n.clamp(2, 6).to_string())
}

// ---------------------------------------------------------------- gyms

pub fn gyms(conn: &Connection) -> Result<Vec<Gym>> {
    let mut stmt = conn.prepare("SELECT data FROM gym ORDER BY rowid")?;
    let rows = stmt
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    rows.iter().map(|d| Ok(serde_json::from_str(d)?)).collect()
}

pub fn active_gym(conn: &Connection) -> Result<Gym> {
    let all = gyms(conn)?;
    let wanted = setting(conn, "active_gym")?;
    all.iter()
        .find(|g| Some(&g.id) == wanted.as_ref())
        .or_else(|| all.first())
        .cloned()
        .ok_or_else(|| user("No gym is set up."))
}

pub fn save_gym(conn: &Connection, mut gym: Gym) -> Result<Gym> {
    gym.name = gym.name.trim().to_string();
    if gym.name.is_empty() {
        return Err(user("Give the gym a name."));
    }
    gym.plates_lb.retain(|p| *p > 0.0);
    let steps = [
        gym.bar_lb,
        gym.ez_bar_lb,
        gym.dumbbell_step_lb,
        gym.kettlebell_step_lb,
        gym.machine_step_lb,
    ];
    if steps
        .iter()
        .any(|v| !v.is_finite() || *v < 0.0 || *v > 1000.0)
    {
        return Err(user("Bar weights and steps must be between 0 and 1000 lb."));
    }
    if gym.id.is_empty() {
        gym.id = new_id();
    }
    conn.execute(
        "INSERT INTO gym (id, data) VALUES (?1, ?2)
         ON CONFLICT (id) DO UPDATE SET data = ?2",
        params![gym.id, serde_json::to_string(&gym)?],
    )?;
    Ok(gym)
}

pub fn delete_gym(conn: &Connection, id: &str) -> Result<()> {
    if gyms(conn)?.len() <= 1 {
        return Err(user("Keep at least one gym."));
    }
    conn.execute("DELETE FROM gym WHERE id = ?1", [id])?;
    if setting(conn, "active_gym")?.as_deref() == Some(id) {
        let first = active_gym(conn)?;
        put_setting(conn, "active_gym", &first.id)?;
    }
    Ok(())
}

pub fn set_active_gym(conn: &Connection, id: &str) -> Result<()> {
    if !gyms(conn)?.iter().any(|g| g.id == id) {
        return Err(user("That gym doesn't exist any more."));
    }
    put_setting(conn, "active_gym", id)
}

#[derive(Serialize)]
pub struct GymRef {
    pub id: String,
    pub name: String,
}

fn gym_ref(g: &Gym) -> GymRef {
    GymRef {
        id: g.id.clone(),
        name: g.name.clone(),
    }
}

// ---------------------------------------------------------------- exercises

struct ExerciseRow {
    id: String,
    name: String,
    equipment: Equipment,
    primary: Vec<String>,
    secondary: Vec<String>,
    force: Option<String>,
    mechanic: Option<String>,
    level: Option<String>,
    instructions: Vec<String>,
    image: Option<String>,
    custom: bool,
}

const EX_COLS: &str = "id, name, equipment, primary_muscles, secondary_muscles, force, mechanic, \
                       level, instructions, image, custom";

fn ex_from_row(r: &rusqlite::Row) -> rusqlite::Result<ExerciseRow> {
    let list = |i: usize| -> rusqlite::Result<Vec<String>> {
        Ok(serde_json::from_str(&r.get::<_, String>(i)?).unwrap_or_default())
    };
    Ok(ExerciseRow {
        id: r.get(0)?,
        name: r.get(1)?,
        equipment: equipment_from_key(&r.get::<_, String>(2)?),
        primary: list(3)?,
        secondary: list(4)?,
        force: r.get(5)?,
        mechanic: r.get(6)?,
        level: r.get(7)?,
        instructions: list(8)?,
        image: r.get(9)?,
        custom: r.get::<_, i64>(10)? != 0,
    })
}

fn exercise(conn: &Connection, id: &str) -> Result<ExerciseRow> {
    conn.query_row(
        &format!("SELECT {EX_COLS} FROM exercise WHERE id = ?1"),
        [id],
        ex_from_row,
    )
    .optional()?
    .ok_or_else(|| user("That exercise isn't in the library."))
}

impl ExerciseRow {
    fn meta(&self) -> ExerciseMeta {
        ExerciseMeta {
            id: self.id.clone(),
            name: self.name.clone(),
            equipment: self.equipment,
            primary: self.primary.clone(),
            secondary: self.secondary.clone(),
            force: self.force.clone(),
            mechanic: self.mechanic.clone(),
        }
    }

    fn brief(&self) -> ExerciseBrief {
        ExerciseBrief {
            id: self.id.clone(),
            name: self.name.clone(),
            equipment: self.equipment,
            equipment_label: self.equipment.label(),
            muscles: self.primary.join(", "),
            custom: self.custom,
        }
    }
}

#[derive(Serialize)]
pub struct ExerciseBrief {
    pub id: String,
    pub name: String,
    pub equipment: Equipment,
    pub equipment_label: &'static str,
    pub muscles: String,
    pub custom: bool,
}

/// Every word must appear in the name or the primary muscles. Names that start with the query
/// come first.
pub fn search_exercises(
    conn: &Connection,
    query: &str,
    limit: usize,
) -> Result<Vec<ExerciseBrief>> {
    let words: Vec<String> = query
        .split_whitespace()
        .take(6)
        .map(|w| format!("%{}%", w.replace(['%', '_'], "")))
        .collect();
    let mut sql = format!("SELECT {EX_COLS} FROM exercise WHERE 1 = 1");
    for i in 1..=words.len() {
        sql.push_str(&format!(
            " AND (name LIKE ?{i} OR primary_muscles LIKE ?{i})"
        ));
    }
    let starts = words.len() + 1;
    sql.push_str(&format!(
        " ORDER BY custom DESC, (name LIKE ?{starts}) DESC, length(name), name LIMIT {}",
        limit.min(200)
    ));
    let mut args = words;
    args.push(format!("{}%", query.trim()));
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt
        .query_map(params_from_iter(args.iter()), ex_from_row)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows.iter().map(ExerciseRow::brief).collect())
}

pub fn add_custom_exercise(
    conn: &Connection,
    name: &str,
    equipment: Equipment,
    muscles: Vec<String>,
) -> Result<ExerciseBrief> {
    let name = name.trim();
    if name.is_empty() {
        return Err(user("Give the exercise a name."));
    }
    let id = format!("custom-{}", new_id());
    conn.execute(
        "INSERT INTO exercise (id, name, equipment, primary_muscles, secondary_muscles, force,
             mechanic, level, instructions, image, custom)
         VALUES (?1, ?2, ?3, ?4, '[]', NULL, NULL, NULL, '[]', NULL, 1)",
        params![
            id,
            name,
            equipment_key(equipment),
            serde_json::to_string(&muscles)?
        ],
    )?;
    Ok(exercise(conn, &id)?.brief())
}

fn library_metas(conn: &Connection) -> Result<Vec<ExerciseMeta>> {
    let mut stmt = conn.prepare(&format!("SELECT {EX_COLS} FROM exercise"))?;
    let rows = stmt
        .query_map([], ex_from_row)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows.iter().map(ExerciseRow::meta).collect())
}

// ---------------------------------------------------------------- history and flags

struct Past {
    session_id: String,
    date: String,
    sets: Vec<SetResult>,
}

impl Past {
    fn result(&self) -> SessionResult {
        SessionResult {
            sets: self.sets.clone(),
        }
    }
}

/// Finished sessions of one exercise, oldest first, at most `limit` of the most recent.
fn history(
    conn: &Connection,
    exercise_id: &str,
    exclude: Option<&str>,
    limit: usize,
) -> Result<Vec<Past>> {
    let mut stmt = conn.prepare(
        "SELECT s.id, s.date, sl.weight, sl.reps
         FROM set_log sl
         JOIN session_exercise se ON se.id = sl.session_exercise_id
         JOIN session s ON s.id = se.session_id
         WHERE se.exercise_id = ?1 AND s.finished_at IS NOT NULL AND s.id != ?2
         ORDER BY s.started_at DESC, s.id, sl.idx",
    )?;
    let rows = stmt.query_map(params![exercise_id, exclude.unwrap_or("")], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, f64>(2)?,
            r.get::<_, u32>(3)?,
        ))
    })?;
    let mut out: Vec<Past> = Vec::new();
    for row in rows {
        let (sid, date, weight, reps) = row?;
        if out.last().map(|p| &p.session_id) != Some(&sid) {
            if out.len() == limit {
                break;
            }
            out.push(Past {
                session_id: sid,
                date,
                sets: Vec::new(),
            });
        }
        if let Some(last) = out.last_mut() {
            last.sets.push(SetResult { weight, reps });
        }
    }
    out.reverse();
    Ok(out)
}

#[derive(Serialize, Clone)]
pub struct FlagView {
    pub kind: &'static str,
    pub title: String,
    pub detail: String,
}

fn flag_view(flag: &Flag, gym: &Gym, kind: Equipment, range: RepRange) -> FlagView {
    match *flag {
        Flag::Coasting { weight, sessions } => {
            let next = gym
                .next_load(kind, weight)
                .map(|n| format!(" Consider {} next.", lb(n)))
                .unwrap_or_default();
            FlagView {
                kind: "coasting",
                title: "Ready to go up".into(),
                detail: format!(
                    "{} × {} on every set for {sessions} sessions.{next}",
                    lb(weight),
                    range.hi
                ),
            }
        }
        Flag::Stalled { weight, sessions } => FlagView {
            kind: "stalled",
            title: "Stalled".into(),
            detail: format!(
                "No more reps at {} for {sessions} sessions. Try a smaller jump, a different \
                 rep range, or a swap.",
                lb(weight)
            ),
        },
        Flag::Regressing {
            from_e1rm,
            to_e1rm,
            sessions,
        } => FlagView {
            kind: "regressing",
            title: "Slipping".into(),
            detail: format!(
                "Estimated max down from {} to {} over {sessions} sessions. Check sleep and \
                 food, or take a lighter week.",
                lb(from_e1rm.round()),
                lb(to_e1rm.round())
            ),
        },
    }
}

fn evaluate_flag(
    hist: &[Past],
    range: RepRange,
    window: usize,
    gym: &Gym,
    kind: Equipment,
) -> Option<FlagView> {
    let results: Vec<SessionResult> = hist.iter().map(Past::result).collect();
    progression::evaluate(&results, range, window).map(|f| flag_view(&f, gym, kind, range))
}

#[derive(Serialize, Clone)]
pub struct LastView {
    pub date: String,
    pub weight: f64,
    pub reps: Vec<u32>,
    pub sets: Vec<SetResult>,
    pub summary: String,
}

fn last_view(hist: &[Past]) -> Option<LastView> {
    let last = hist.last()?;
    let weight = last.result().working_weight()?;
    let reps: Vec<u32> = last.sets.iter().map(|s| s.reps).collect();
    let uniform = last.sets.iter().all(|s| (s.weight - weight).abs() < 0.01);
    let summary = if uniform {
        format!("{} × {}", lb(weight), reps_list(&reps))
    } else {
        last.sets
            .iter()
            .map(|s| format!("{}×{}", lb(s.weight), s.reps))
            .collect::<Vec<_>>()
            .join(", ")
    };
    Some(LastView {
        date: last.date.clone(),
        weight,
        reps,
        sets: last.sets.clone(),
        summary,
    })
}

// ---------------------------------------------------------------- programs

#[derive(Deserialize)]
pub struct ProgramInput {
    pub id: Option<String>,
    pub name: String,
    pub days: Vec<DayInput>,
}

#[derive(Deserialize)]
pub struct DayInput {
    pub weekday: u8,
    pub name: String,
    pub exercises: Vec<PlannedInput>,
}

#[derive(Deserialize)]
pub struct PlannedInput {
    pub exercise_id: String,
    pub sets: u32,
    pub rep_lo: u32,
    pub rep_hi: u32,
    pub rest_sec: u32,
}

/// Creates or replaces the program and makes it the active one. Training days keep their ids
/// when their weekday is unchanged, so past sessions stay linked.
pub fn save_program(conn: &Connection, today: Date, input: ProgramInput) -> Result<String> {
    let name = input.name.trim();
    if name.is_empty() {
        return Err(user("Give the program a name."));
    }
    if input.days.is_empty() {
        return Err(user("Pick at least one training day."));
    }
    let mut seen = HashSet::new();
    for day in &input.days {
        if day.weekday > 6 || !seen.insert(day.weekday) {
            return Err(user("Each weekday can only have one workout."));
        }
        if day.name.trim().is_empty() {
            return Err(user(format!(
                "Name {}'s workout.",
                weekday_name(day.weekday)
            )));
        }
        for e in &day.exercises {
            if !(1..=10).contains(&e.sets) || e.rep_lo == 0 || e.rep_hi < e.rep_lo || e.rep_hi > 100
            {
                return Err(user(format!(
                    "Check the sets and rep range on {}'s exercises.",
                    weekday_name(day.weekday)
                )));
            }
            if e.rest_sec > 900 {
                return Err(user("Rest is capped at 15 minutes."));
            }
        }
    }

    let tx = conn.unchecked_transaction()?;
    let existing = match &input.id {
        Some(id) => tx
            .query_row("SELECT id FROM program WHERE id = ?1", [id], |r| {
                r.get::<_, String>(0)
            })
            .optional()?,
        None => None,
    };
    let program_id = match existing {
        Some(id) => {
            tx.execute(
                "UPDATE program SET name = ?2 WHERE id = ?1",
                params![id, name],
            )?;
            id
        }
        None => {
            let id = new_id();
            tx.execute(
                "INSERT INTO program (id, name, active, created_on) VALUES (?1, ?2, 1, ?3)",
                params![id, name, fmt_date(today)],
            )?;
            id
        }
    };
    tx.execute("UPDATE program SET active = (id = ?1)", [&program_id])?;

    let mut day_ids: HashMap<u8, String> = HashMap::new();
    {
        let mut stmt = tx.prepare("SELECT weekday, id FROM program_day WHERE program_id = ?1")?;
        for row in stmt.query_map([&program_id], |r| {
            Ok((r.get::<_, u8>(0)?, r.get::<_, String>(1)?))
        })? {
            let (weekday, id) = row?;
            day_ids.insert(weekday, id);
        }
    }
    for (weekday, id) in &day_ids {
        if !seen.contains(weekday) {
            tx.execute("DELETE FROM program_day WHERE id = ?1", [id])?;
        }
    }
    for day in &input.days {
        let day_id = day_ids.get(&day.weekday).cloned().unwrap_or_else(new_id);
        tx.execute(
            "INSERT INTO program_day (id, program_id, weekday, name) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (id) DO UPDATE SET name = ?4",
            params![day_id, program_id, day.weekday, day.name.trim()],
        )?;
        tx.execute("DELETE FROM program_exercise WHERE day_id = ?1", [&day_id])?;
        for (pos, e) in day.exercises.iter().enumerate() {
            exercise(&tx, &e.exercise_id)?;
            tx.execute(
                "INSERT INTO program_exercise (id, day_id, position, exercise_id, sets, rep_lo,
                     rep_hi, rest_sec)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    new_id(),
                    day_id,
                    i64::try_from(pos).unwrap_or(i64::MAX),
                    e.exercise_id,
                    e.sets,
                    e.rep_lo,
                    e.rep_hi,
                    e.rest_sec
                ],
            )?;
        }
    }
    tx.commit()?;
    Ok(program_id)
}

#[derive(Serialize)]
pub struct PlannedView {
    pub exercise_id: String,
    pub name: String,
    pub equipment: Equipment,
    pub equipment_label: &'static str,
    pub sets: u32,
    pub rep_lo: u32,
    pub rep_hi: u32,
    pub rest_sec: u32,
    pub last: Option<LastView>,
    pub flag: Option<FlagView>,
}

#[derive(Serialize)]
pub struct DayView {
    pub id: String,
    pub weekday: u8,
    pub weekday_name: &'static str,
    pub name: String,
    pub exercises: Vec<PlannedView>,
}

#[derive(Serialize)]
pub struct WeekSlot {
    pub weekday: u8,
    pub short: &'static str,
    pub date: String,
    pub name: Option<String>,
    /// rest, done, today, planned, missed, made_up, skipped
    pub status: &'static str,
}

#[derive(Serialize)]
pub struct ProgramView {
    pub id: String,
    pub name: String,
    pub created_on: String,
    pub days: Vec<DayView>,
    pub week: Vec<WeekSlot>,
}

struct ProgramRow {
    id: String,
    name: String,
    created_on: Date,
}

fn active_program(conn: &Connection) -> Result<Option<ProgramRow>> {
    let row = conn
        .query_row(
            "SELECT id, name, created_on FROM program WHERE active = 1 LIMIT 1",
            [],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                ))
            },
        )
        .optional()?;
    row.map(|(id, name, created)| {
        Ok(ProgramRow {
            id,
            name,
            created_on: parse_date(&created)?,
        })
    })
    .transpose()
}

fn day_views(conn: &Connection, program_id: &str, with_history: bool) -> Result<Vec<DayView>> {
    let gym = active_gym(conn)?;
    let window = flag_window(conn)?;
    let mut stmt = conn.prepare(
        "SELECT id, weekday, name FROM program_day WHERE program_id = ?1 ORDER BY weekday",
    )?;
    let days = stmt
        .query_map([program_id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, u8>(1)?,
                r.get::<_, String>(2)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut out = Vec::new();
    for (id, weekday, name) in days {
        let mut stmt = conn.prepare(
            "SELECT exercise_id, sets, rep_lo, rep_hi, rest_sec FROM program_exercise
             WHERE day_id = ?1 ORDER BY position",
        )?;
        let rows = stmt
            .query_map([&id], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, u32>(1)?,
                    r.get::<_, u32>(2)?,
                    r.get::<_, u32>(3)?,
                    r.get::<_, u32>(4)?,
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let mut exercises = Vec::new();
        for (exercise_id, sets, rep_lo, rep_hi, rest_sec) in rows {
            let ex = exercise(conn, &exercise_id)?;
            let range = RepRange {
                lo: rep_lo,
                hi: rep_hi,
            };
            let (last, flag) = if with_history {
                let hist = history(conn, &exercise_id, None, window.max(1))?;
                (
                    last_view(&hist),
                    evaluate_flag(&hist, range, window, &gym, ex.equipment),
                )
            } else {
                (None, None)
            };
            exercises.push(PlannedView {
                exercise_id,
                name: ex.name,
                equipment: ex.equipment,
                equipment_label: ex.equipment.label(),
                sets,
                rep_lo,
                rep_hi,
                rest_sec,
                last,
                flag,
            });
        }
        out.push(DayView {
            id,
            weekday,
            weekday_name: weekday_name(weekday),
            name,
            exercises,
        });
    }
    Ok(out)
}

/// What happened on each date, for streaks, missed days and the week strip.
struct PlanFacts {
    training: HashMap<u8, (String, String)>,
    created_on: Date,
    trained: HashSet<Date>,
    resolutions: HashMap<Date, String>,
}

fn plan_facts(conn: &Connection, program: &ProgramRow) -> Result<PlanFacts> {
    let mut training = HashMap::new();
    {
        let mut stmt =
            conn.prepare("SELECT weekday, id, name FROM program_day WHERE program_id = ?1")?;
        for row in stmt.query_map([&program.id], |r| {
            Ok((
                r.get::<_, u8>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })? {
            let (weekday, id, name) = row?;
            training.insert(weekday, (id, name));
        }
    }
    let mut trained = HashSet::new();
    {
        let mut stmt = conn.prepare(
            "SELECT DISTINCT s.date FROM session s WHERE EXISTS (
                 SELECT 1 FROM set_log sl JOIN session_exercise se ON se.id = sl.session_exercise_id
                 WHERE se.session_id = s.id)",
        )?;
        for row in stmt.query_map([], |r| r.get::<_, String>(0))? {
            trained.insert(parse_date(&row?)?);
        }
    }
    let mut resolutions = HashMap::new();
    {
        let mut stmt = conn.prepare("SELECT date, kind FROM day_resolution")?;
        for row in stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
            let (date, kind) = row?;
            resolutions.insert(parse_date(&date)?, kind);
        }
    }
    Ok(PlanFacts {
        training,
        created_on: program.created_on,
        trained,
        resolutions,
    })
}

impl PlanFacts {
    fn is_training(&self, d: Date) -> bool {
        self.training.contains_key(&weekday_index(d))
    }

    fn outcome(&self, d: Date, today: Date) -> DayOutcome {
        if d < self.created_on {
            DayOutcome::NoPlan
        } else if self.trained.contains(&d) {
            DayOutcome::Trained
        } else if d == today {
            DayOutcome::Pending
        } else if !self.is_training(d) {
            DayOutcome::Rest
        } else if self.resolutions.get(&d).map(String::as_str) == Some("made_up") {
            DayOutcome::MadeUp
        } else {
            DayOutcome::Missed
        }
    }

    fn streak(&self, today: Date) -> u32 {
        let days: Vec<DayOutcome> = (0..=730)
            .map(|back| self.outcome(today - Duration::days(back), today))
            .take_while(|o| *o != DayOutcome::NoPlan)
            .collect();
        schedule::streak(&days)
    }

    fn missed(&self, today: Date) -> Vec<Date> {
        let weekdays: Vec<Weekday> = self
            .training
            .keys()
            .map(|i| Weekday::Monday.nth_next(*i))
            .collect();
        let resolved: HashSet<Date> = self.resolutions.keys().copied().collect();
        schedule::missed_this_week(today, &weekdays, &self.trained, &resolved)
            .into_iter()
            .filter(|d| *d >= self.created_on)
            .collect()
    }

    fn week(&self, today: Date) -> Vec<WeekSlot> {
        let monday = monday_of(today);
        (0..7u8)
            .map(|i| {
                let d = monday + Duration::days(i64::from(i));
                let planned = self.training.get(&i).map(|(_, n)| n.clone());
                let status = if self.trained.contains(&d) {
                    "done"
                } else if planned.is_none() {
                    "rest"
                } else if d == today {
                    "today"
                } else if d > today || d < self.created_on {
                    "planned"
                } else {
                    match self.resolutions.get(&d).map(String::as_str) {
                        Some("made_up") => "made_up",
                        Some("skipped") => "skipped",
                        _ => "missed",
                    }
                };
                WeekSlot {
                    weekday: i,
                    short: &WEEKDAYS[usize::from(i)][..3],
                    date: fmt_date(d),
                    name: planned,
                    status,
                }
            })
            .collect()
    }
}

pub fn program_view(conn: &Connection, today: Date) -> Result<Option<ProgramView>> {
    let Some(program) = active_program(conn)? else {
        return Ok(None);
    };
    let facts = plan_facts(conn, &program)?;
    Ok(Some(ProgramView {
        days: day_views(conn, &program.id, true)?,
        week: facts.week(today),
        id: program.id,
        name: program.name,
        created_on: fmt_date(program.created_on),
    }))
}

// ---------------------------------------------------------------- today

#[derive(Serialize)]
pub struct MissedView {
    pub date: String,
    pub weekday_name: &'static str,
    pub day_id: String,
    pub day_name: String,
}

#[derive(Serialize)]
pub struct NamedFlag {
    pub exercise_name: String,
    pub flag: FlagView,
}

#[derive(Serialize)]
pub struct NextDay {
    pub weekday_name: &'static str,
    pub name: String,
}

#[derive(Serialize)]
pub struct SessionSummary {
    pub id: String,
    pub day_name: String,
    pub minutes: i64,
    pub sets: u32,
    pub volume: f64,
}

#[derive(Serialize)]
pub struct TodayView {
    pub date: String,
    pub weekday_name: &'static str,
    pub program: Option<GymRef>,
    pub gym: GymRef,
    pub day: Option<DayView>,
    pub next_day: Option<NextDay>,
    pub active_session: Option<String>,
    pub done_today: Option<SessionSummary>,
    pub missed: Vec<MissedView>,
    pub streak: u32,
    pub week_done: u32,
    pub week_planned: u32,
    pub week_volume: f64,
    pub flags: Vec<NamedFlag>,
}

pub fn today_view(conn: &Connection, today: Date) -> Result<TodayView> {
    let gym = active_gym(conn)?;
    let active_session = active_session(conn)?;
    let done_today = conn
        .query_row(
            "SELECT id FROM session WHERE date = ?1 AND finished_at IS NOT NULL
             ORDER BY finished_at DESC LIMIT 1",
            [fmt_date(today)],
            |r| r.get::<_, String>(0),
        )
        .optional()?
        .map(|id| session_summary(conn, &id))
        .transpose()?;
    let week_volume: f64 = conn.query_row(
        "SELECT coalesce(sum(sl.weight * sl.reps), 0) FROM set_log sl
         JOIN session_exercise se ON se.id = sl.session_exercise_id
         JOIN session s ON s.id = se.session_id
         WHERE s.date >= ?1 AND s.date <= ?2",
        params![fmt_date(monday_of(today)), fmt_date(today)],
        |r| r.get(0),
    )?;

    let mut view = TodayView {
        date: fmt_date(today),
        weekday_name: weekday_name(weekday_index(today)),
        program: None,
        gym: gym_ref(&gym),
        day: None,
        next_day: None,
        active_session,
        done_today,
        missed: Vec::new(),
        streak: 0,
        week_done: 0,
        week_planned: 0,
        week_volume,
        flags: Vec::new(),
    };
    let Some(program) = active_program(conn)? else {
        return Ok(view);
    };
    let facts = plan_facts(conn, &program)?;
    let days = day_views(conn, &program.id, true)?;
    let today_idx = weekday_index(today);

    view.streak = facts.streak(today);
    view.week_planned = u32::try_from(facts.training.len()).unwrap_or(0);
    let monday = monday_of(today);
    view.week_done = u32::try_from(
        facts
            .trained
            .iter()
            .filter(|d| **d >= monday && **d <= today)
            .count(),
    )
    .unwrap_or(0);
    view.missed = facts
        .missed(today)
        .into_iter()
        .filter_map(|d| {
            let (day_id, day_name) = facts.training.get(&weekday_index(d))?.clone();
            Some(MissedView {
                date: fmt_date(d),
                weekday_name: weekday_name(weekday_index(d)),
                day_id,
                day_name,
            })
        })
        .collect();
    view.next_day = (1..=7u8)
        .map(|ahead| (today_idx + ahead) % 7)
        .find_map(|i| facts.training.get(&i).map(|(_, name)| (i, name.clone())))
        .map(|(i, name)| NextDay {
            weekday_name: weekday_name(i),
            name,
        });
    view.day = days.into_iter().find(|d| d.weekday == today_idx);
    if let Some(day) = &view.day {
        view.flags = day
            .exercises
            .iter()
            .filter_map(|e| {
                e.flag.clone().map(|flag| NamedFlag {
                    exercise_name: e.name.clone(),
                    flag,
                })
            })
            .collect();
    }
    view.program = Some(GymRef {
        id: program.id,
        name: program.name,
    });
    Ok(view)
}

// ---------------------------------------------------------------- sessions

pub fn active_session(conn: &Connection) -> Result<Option<String>> {
    Ok(conn
        .query_row(
            "SELECT id FROM session WHERE finished_at IS NULL ORDER BY started_at DESC LIMIT 1",
            [],
            |r| r.get(0),
        )
        .optional()?)
}

/// Starts the workout for a program day, or returns the one already in progress. A make-up
/// marks the missed date as made up.
pub fn start_session(
    conn: &Connection,
    today: Date,
    day_id: &str,
    makeup_for: Option<Date>,
) -> Result<String> {
    if let Some(id) = active_session(conn)? {
        return Ok(id);
    }
    let day_name: String = conn
        .query_row(
            "SELECT name FROM program_day WHERE id = ?1",
            [day_id],
            |r| r.get(0),
        )
        .optional()?
        .ok_or_else(|| user("That workout isn't in your program any more."))?;
    let gym = active_gym(conn)?;
    let id = new_id();
    let tx = conn.unchecked_transaction()?;
    tx.execute(
        "INSERT INTO session (id, date, day_id, day_name, gym_id, started_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![id, fmt_date(today), day_id, day_name, gym.id, now()],
    )?;
    tx.execute(
        "INSERT INTO session_exercise (id, session_id, position, exercise_id, sets_target, rep_lo,
             rep_hi, rest_sec)
         SELECT lower(hex(randomblob(16))), ?1, position, exercise_id, sets, rep_lo, rep_hi, rest_sec
         FROM program_exercise WHERE day_id = ?2",
        params![id, day_id],
    )?;
    if let Some(date) = makeup_for {
        tx.execute(
            "INSERT INTO day_resolution (date, kind, session_id) VALUES (?1, 'made_up', ?2)
             ON CONFLICT (date) DO UPDATE SET kind = 'made_up', session_id = ?2",
            params![fmt_date(date), id],
        )?;
    }
    tx.commit()?;
    Ok(id)
}

#[derive(Serialize)]
pub struct SetView {
    pub idx: u32,
    pub done: bool,
    /// The logged value, or the prefill for a set not logged yet.
    pub weight: Option<f64>,
    pub reps: Option<u32>,
    pub too_heavy: bool,
}

#[derive(Serialize)]
pub struct SessionExerciseView {
    pub id: String,
    pub exercise_id: String,
    pub name: String,
    pub equipment: Equipment,
    pub equipment_label: &'static str,
    pub bar_loaded: bool,
    /// How much the weight buttons change the load at this gym.
    pub step: f64,
    pub rep_lo: u32,
    pub rep_hi: u32,
    pub rest_sec: u32,
    pub swap_note: Option<String>,
    pub last: Option<LastView>,
    pub flag: Option<FlagView>,
    pub heavy: Option<FlagView>,
    pub sets: Vec<SetView>,
}

#[derive(Serialize)]
pub struct SessionView {
    pub id: String,
    pub date: String,
    pub day_name: String,
    pub gym: GymRef,
    pub started_at_ms: i64,
    pub finished: bool,
    pub exercises: Vec<SessionExerciseView>,
}

pub fn session_view(conn: &Connection, id: &str) -> Result<SessionView> {
    let (date, day_name, gym_id, started_at, finished_at) = conn
        .query_row(
            "SELECT date, day_name, gym_id, started_at, finished_at FROM session WHERE id = ?1",
            [id],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Option<String>>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, Option<String>>(4)?,
                ))
            },
        )
        .optional()?
        .ok_or_else(|| user("That workout doesn't exist any more."))?;
    let gym = gyms(conn)?
        .into_iter()
        .find(|g| Some(&g.id) == gym_id.as_ref())
        .map_or_else(|| active_gym(conn), Ok)?;
    let window = flag_window(conn)?;
    let started_at_ms = OffsetDateTime::parse(&started_at, &Rfc3339)
        .map(|t| i64::try_from(t.unix_timestamp_nanos() / 1_000_000).unwrap_or(0))
        .unwrap_or(0);

    let mut stmt = conn.prepare(
        "SELECT id, exercise_id, sets_target, rep_lo, rep_hi, rest_sec, swapped_from, swap_mode
         FROM session_exercise WHERE session_id = ?1 ORDER BY position",
    )?;
    let rows = stmt
        .query_map([id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, u32>(2)?,
                r.get::<_, u32>(3)?,
                r.get::<_, u32>(4)?,
                r.get::<_, u32>(5)?,
                r.get::<_, Option<String>>(6)?,
                r.get::<_, Option<String>>(7)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    let mut exercises = Vec::new();
    for (sx_id, exercise_id, sets_target, rep_lo, rep_hi, rest_sec, swapped_from, swap_mode) in rows
    {
        let ex = exercise(conn, &exercise_id)?;
        let range = RepRange {
            lo: rep_lo,
            hi: rep_hi,
        };
        let hist = history(conn, &exercise_id, Some(id), window.max(1))?;
        let last = last_view(&hist);
        let flag = evaluate_flag(&hist, range, window, &gym, ex.equipment);

        let mut logged: HashMap<u32, SetResult> = HashMap::new();
        {
            let mut stmt = conn
                .prepare("SELECT idx, weight, reps FROM set_log WHERE session_exercise_id = ?1")?;
            for row in stmt.query_map([&sx_id], |r| {
                Ok((
                    r.get::<_, u32>(0)?,
                    r.get::<_, f64>(1)?,
                    r.get::<_, u32>(2)?,
                ))
            })? {
                let (idx, weight, reps) = row?;
                logged.insert(idx, SetResult { weight, reps });
            }
        }
        let count = sets_target.max(logged.keys().map(|i| i + 1).max().unwrap_or(0));
        let mut sets = Vec::new();
        let mut heavy = None;
        let mut prev_weight: Option<f64> = None;
        for idx in 0..count {
            let past = last
                .as_ref()
                .and_then(|l| l.sets.get(idx as usize).copied());
            let view = match logged.get(&idx) {
                Some(s) => {
                    let too_heavy = progression::too_heavy(s.reps, range);
                    if too_heavy {
                        let lighter = gym
                            .load_at_most(ex.equipment, s.weight * 0.9)
                            .filter(|w| *w < s.weight)
                            .map(|w| format!(" Consider about {} for the rest.", lb(w)))
                            .unwrap_or_default();
                        heavy = Some(FlagView {
                            kind: "too_heavy",
                            title: "Too heavy".into(),
                            detail: format!(
                                "{} × {} is well under {}–{}.{lighter}",
                                lb(s.weight),
                                s.reps,
                                rep_lo,
                                rep_hi
                            ),
                        });
                    }
                    prev_weight = Some(s.weight);
                    SetView {
                        idx,
                        done: true,
                        weight: Some(s.weight),
                        reps: Some(s.reps),
                        too_heavy,
                    }
                }
                None => SetView {
                    idx,
                    done: false,
                    weight: prev_weight
                        .or(past.map(|p| p.weight))
                        .or(last.as_ref().map(|l| l.weight)),
                    reps: past.map(|p| p.reps),
                    too_heavy: false,
                },
            };
            sets.push(view);
        }

        let swap_note = match (swap_mode.as_deref(), swapped_from) {
            (Some(mode), Some(from)) => {
                let from = exercise(conn, &from).map(|e| e.name).unwrap_or(from);
                Some(match mode {
                    "program" => format!("Replaced {from} in the program"),
                    _ => format!("Swapped for {from} today"),
                })
            }
            _ => None,
        };
        exercises.push(SessionExerciseView {
            id: sx_id,
            exercise_id,
            name: ex.name,
            equipment: ex.equipment,
            equipment_label: ex.equipment.label(),
            bar_loaded: matches!(ex.equipment, Equipment::Barbell | Equipment::EzBar),
            step: gym.step(ex.equipment).unwrap_or(5.0),
            rep_lo,
            rep_hi,
            rest_sec,
            swap_note,
            last,
            flag,
            heavy,
            sets,
        });
    }
    Ok(SessionView {
        id: id.to_string(),
        date,
        day_name,
        gym: gym_ref(&gym),
        started_at_ms,
        finished: finished_at.is_some(),
        exercises,
    })
}

fn session_of(conn: &Connection, sx_id: &str) -> Result<(String, u32)> {
    conn.query_row(
        "SELECT session_id, sets_target FROM session_exercise WHERE id = ?1",
        [sx_id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
    .optional()?
    .ok_or_else(|| user("That exercise isn't in this workout any more."))
}

/// Logs (or corrects) one set and returns the session id.
pub fn log_set(conn: &Connection, sx_id: &str, idx: u32, weight: f64, reps: u32) -> Result<String> {
    if !weight.is_finite() || !(0.0..=2000.0).contains(&weight) {
        return Err(user("Enter a weight between 0 and 2000 lb."));
    }
    if reps > 200 {
        return Err(user("That's a lot of reps. Check the number."));
    }
    let (session_id, target) = session_of(conn, sx_id)?;
    if idx > target {
        return Err(user("Add a set first."));
    }
    if idx == target {
        conn.execute(
            "UPDATE session_exercise SET sets_target = sets_target + 1 WHERE id = ?1",
            [sx_id],
        )?;
    }
    conn.execute(
        "INSERT INTO set_log (id, session_exercise_id, idx, weight, reps, logged_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT (session_exercise_id, idx) DO UPDATE SET weight = ?4, reps = ?5, logged_at = ?6",
        params![new_id(), sx_id, idx, weight, reps, now()],
    )?;
    Ok(session_id)
}

pub fn undo_set(conn: &Connection, sx_id: &str, idx: u32) -> Result<String> {
    let (session_id, _) = session_of(conn, sx_id)?;
    conn.execute(
        "DELETE FROM set_log WHERE session_exercise_id = ?1 AND idx = ?2",
        params![sx_id, idx],
    )?;
    Ok(session_id)
}

pub fn add_set(conn: &Connection, sx_id: &str) -> Result<String> {
    let (session_id, target) = session_of(conn, sx_id)?;
    if target >= 10 {
        return Err(user("Ten sets is the limit."));
    }
    conn.execute(
        "UPDATE session_exercise SET sets_target = sets_target + 1 WHERE id = ?1",
        [sx_id],
    )?;
    Ok(session_id)
}

pub fn swap_options(conn: &Connection, sx_id: &str) -> Result<Vec<Alternative>> {
    let (session_id, _) = session_of(conn, sx_id)?;
    let exercise_id: String = conn.query_row(
        "SELECT exercise_id FROM session_exercise WHERE id = ?1",
        [sx_id],
        |r| r.get(0),
    )?;
    let gym_id: Option<String> = conn.query_row(
        "SELECT gym_id FROM session WHERE id = ?1",
        [&session_id],
        |r| r.get(0),
    )?;
    let gym = gyms(conn)?
        .into_iter()
        .find(|g| Some(&g.id) == gym_id.as_ref())
        .map_or_else(|| active_gym(conn), Ok)?;
    let target = exercise(conn, &exercise_id)?.meta();
    Ok(swap::alternatives(&target, &library_metas(conn)?, &gym, 12))
}

/// Swaps an exercise that has no sets logged yet. `mode` is "today" or "program".
pub fn swap_exercise(
    conn: &Connection,
    sx_id: &str,
    exercise_id: &str,
    mode: &str,
) -> Result<String> {
    let (session_id, _) = session_of(conn, sx_id)?;
    exercise(conn, exercise_id)?;
    let logged: i64 = conn.query_row(
        "SELECT count(*) FROM set_log WHERE session_exercise_id = ?1",
        [sx_id],
        |r| r.get(0),
    )?;
    if logged > 0 {
        return Err(user("Undo the logged sets before swapping this exercise."));
    }
    let (old, original): (String, Option<String>) = conn.query_row(
        "SELECT exercise_id, swapped_from FROM session_exercise WHERE id = ?1",
        [sx_id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let mode = if mode == "program" {
        "program"
    } else {
        "today"
    };
    let original = original.unwrap_or_else(|| old.clone());
    let tx = conn.unchecked_transaction()?;
    tx.execute(
        "UPDATE session_exercise SET exercise_id = ?2, swapped_from = ?3, swap_mode = ?4 WHERE id = ?1",
        params![sx_id, exercise_id, original, mode],
    )?;
    if mode == "program" {
        // The program still holds the original after a "today" swap, or the previous pick
        // after an earlier "program" swap.
        tx.execute(
            "UPDATE program_exercise SET exercise_id = ?4
             WHERE exercise_id IN (?2, ?3)
               AND day_id = (SELECT day_id FROM session WHERE id = ?1)",
            params![session_id, original, old, exercise_id],
        )?;
    }
    tx.commit()?;
    Ok(session_id)
}

fn session_summary(conn: &Connection, id: &str) -> Result<SessionSummary> {
    let (day_name, started_at, finished_at): (String, String, Option<String>) = conn.query_row(
        "SELECT day_name, started_at, finished_at FROM session WHERE id = ?1",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let (sets, volume): (u32, f64) = conn.query_row(
        "SELECT count(*), coalesce(sum(sl.weight * sl.reps), 0) FROM set_log sl
         JOIN session_exercise se ON se.id = sl.session_exercise_id WHERE se.session_id = ?1",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let start = OffsetDateTime::parse(&started_at, &Rfc3339).ok();
    let end = finished_at
        .and_then(|f| OffsetDateTime::parse(&f, &Rfc3339).ok())
        .unwrap_or_else(OffsetDateTime::now_utc);
    let minutes = start.map_or(0, |s| (end - s).whole_minutes().max(0));
    Ok(SessionSummary {
        id: id.to_string(),
        day_name,
        minutes,
        sets,
        volume,
    })
}

/// Finishes a workout. One with no sets logged is thrown away instead.
pub fn finish_session(conn: &Connection, id: &str) -> Result<SessionSummary> {
    let summary = session_summary(conn, id)?;
    if summary.sets == 0 {
        discard_session(conn, id)?;
        return Ok(summary);
    }
    conn.execute(
        "UPDATE session SET finished_at = ?2 WHERE id = ?1 AND finished_at IS NULL",
        params![id, now()],
    )?;
    session_summary(conn, id)
}

pub fn discard_session(conn: &Connection, id: &str) -> Result<()> {
    conn.execute("DELETE FROM session WHERE id = ?1", [id])?;
    Ok(())
}

pub fn skip_missed(conn: &Connection, date: Date) -> Result<()> {
    conn.execute(
        "INSERT INTO day_resolution (date, kind, session_id) VALUES (?1, 'skipped', NULL)
         ON CONFLICT (date) DO NOTHING",
        [fmt_date(date)],
    )?;
    Ok(())
}

#[derive(Serialize)]
pub struct RecentSession {
    pub id: String,
    pub date: String,
    pub day_name: String,
    pub minutes: i64,
    pub sets: u32,
    pub volume: f64,
}

pub fn recent_sessions(conn: &Connection, limit: usize) -> Result<Vec<RecentSession>> {
    let mut stmt = conn.prepare(
        "SELECT id, date FROM session WHERE finished_at IS NOT NULL
         ORDER BY started_at DESC LIMIT ?1",
    )?;
    let rows = stmt
        .query_map([i64::try_from(limit).unwrap_or(i64::MAX)], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    rows.into_iter()
        .map(|(id, date)| {
            let s = session_summary(conn, &id)?;
            Ok(RecentSession {
                id,
                date,
                day_name: s.day_name,
                minutes: s.minutes,
                sets: s.sets,
                volume: s.volume,
            })
        })
        .collect()
}

// ---------------------------------------------------------------- progress

#[derive(Serialize)]
pub struct ProgressRow {
    pub exercise_id: String,
    pub name: String,
    pub last_date: String,
    pub best_e1rm: f64,
    pub recent: Vec<f64>,
}

pub fn progress(conn: &Connection) -> Result<Vec<ProgressRow>> {
    let mut stmt = conn.prepare(
        "SELECT se.exercise_id, max(s.date) AS last FROM session_exercise se
         JOIN session s ON s.id = se.session_id
         WHERE s.finished_at IS NOT NULL
           AND EXISTS (SELECT 1 FROM set_log sl WHERE sl.session_exercise_id = se.id)
         GROUP BY se.exercise_id ORDER BY last DESC",
    )?;
    let rows = stmt
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    rows.into_iter()
        .map(|(exercise_id, last_date)| {
            let ex = exercise(conn, &exercise_id)?;
            let hist = history(conn, &exercise_id, None, 12)?;
            let recent: Vec<f64> = hist
                .iter()
                .map(|p| p.result().best_e1rm().round())
                .collect();
            Ok(ProgressRow {
                best_e1rm: recent.iter().copied().fold(0.0, f64::max),
                exercise_id,
                name: ex.name,
                last_date,
                recent,
            })
        })
        .collect()
}

#[derive(Serialize)]
pub struct HistoryPoint {
    pub date: String,
    pub sets: Vec<SetResult>,
    pub best_e1rm: f64,
    pub top_weight: f64,
}

#[derive(Serialize)]
pub struct ExerciseDetail {
    pub id: String,
    pub name: String,
    pub equipment_label: &'static str,
    pub primary: Vec<String>,
    pub secondary: Vec<String>,
    pub level: Option<String>,
    pub instructions: Vec<String>,
    pub image: Option<String>,
    pub history: Vec<HistoryPoint>,
}

pub fn exercise_detail(conn: &Connection, id: &str) -> Result<ExerciseDetail> {
    let ex = exercise(conn, id)?;
    let history = history(conn, id, None, 60)?
        .into_iter()
        .map(|p| {
            let r = p.result();
            HistoryPoint {
                best_e1rm: (r.best_e1rm() * 10.0).round() / 10.0,
                top_weight: r.working_weight().unwrap_or(0.0),
                date: p.date,
                sets: p.sets,
            }
        })
        .collect();
    Ok(ExerciseDetail {
        id: ex.id,
        name: ex.name,
        equipment_label: ex.equipment.label(),
        primary: ex.primary,
        secondary: ex.secondary,
        level: ex.level,
        instructions: ex.instructions,
        image: ex.image,
        history,
    })
}

pub fn plates(conn: &Connection, equipment: Equipment, total: f64) -> Result<Option<Load>> {
    Ok(active_gym(conn)?.plates_for(equipment, total))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_in_memory;
    use time::macros::date;

    fn find(conn: &Connection, name: &str) -> String {
        search_exercises(conn, name, 5).unwrap()[0].id.clone()
    }

    fn program(conn: &Connection, created: Date) -> (String, String) {
        let row = find(conn, "Bent Over Barbell Row");
        let curl = find(conn, "Hammer Curls");
        let input = ProgramInput {
            id: None,
            name: "Upper twice".into(),
            days: vec![
                DayInput {
                    weekday: 0,
                    name: "Push".into(),
                    exercises: vec![PlannedInput {
                        exercise_id: curl,
                        sets: 3,
                        rep_lo: 10,
                        rep_hi: 12,
                        rest_sec: 60,
                    }],
                },
                DayInput {
                    weekday: 2,
                    name: "Pull".into(),
                    exercises: vec![PlannedInput {
                        exercise_id: row.clone(),
                        sets: 3,
                        rep_lo: 6,
                        rep_hi: 10,
                        rest_sec: 150,
                    }],
                },
            ],
        };
        (save_program(conn, created, input).unwrap(), row)
    }

    fn train(conn: &Connection, on: Date, day_id: &str, weight: f64, reps: &[u32]) {
        let id = start_session(conn, on, day_id, None).unwrap();
        let view = session_view(conn, &id).unwrap();
        let sx = &view.exercises[0].id;
        for (i, r) in reps.iter().enumerate() {
            log_set(conn, sx, i as u32, weight, *r).unwrap();
        }
        finish_session(conn, &id).unwrap();
    }

    fn pull_day(conn: &Connection, today: Date) -> String {
        program_view(conn, today).unwrap().unwrap().days[1]
            .id
            .clone()
    }

    #[test]
    fn missed_day_make_up_and_streak() {
        let conn = open_in_memory().unwrap();
        // Program created Monday Nov 30 2026; today is Wednesday Dec 2.
        program(&conn, date!(2026 - 11 - 30));
        let today = date!(2026 - 12 - 02);
        let v = today_view(&conn, today).unwrap();
        assert_eq!(v.missed.len(), 1, "Monday's Push is missed");
        assert_eq!(v.missed[0].day_name, "Push");
        assert_eq!(v.day.as_ref().map(|d| d.name.as_str()), Some("Pull"));
        assert_eq!(
            v.streak, 1,
            "Tuesday's rest counts; the missed Monday ends it"
        );

        let id = start_session(
            &conn,
            today,
            &v.missed[0].day_id,
            Some(date!(2026 - 11 - 30)),
        )
        .unwrap();
        let s = session_view(&conn, &id).unwrap();
        log_set(&conn, &s.exercises[0].id, 0, 30.0, 12).unwrap();
        finish_session(&conn, &id).unwrap();

        let v = today_view(&conn, today).unwrap();
        assert!(v.missed.is_empty());
        assert_eq!(v.streak, 3, "made-up Monday, rest Tuesday, trained today");
        assert!(v.done_today.is_some());
    }

    #[test]
    fn coasting_flag_appears_after_three_sessions_at_the_top() {
        let conn = open_in_memory().unwrap();
        program(&conn, date!(2026 - 11 - 02));
        let pull = pull_day(&conn, date!(2026 - 11 - 04));
        for day in [
            date!(2026 - 11 - 11),
            date!(2026 - 11 - 18),
            date!(2026 - 11 - 25),
        ] {
            train(&conn, day, &pull, 135.0, &[10, 10, 10]);
        }
        let v = today_view(&conn, date!(2026 - 12 - 02)).unwrap();
        assert_eq!(v.flags.len(), 1);
        assert_eq!(v.flags[0].flag.kind, "coasting");
        assert!(
            v.flags[0].flag.detail.contains("Consider 140"),
            "{}",
            v.flags[0].flag.detail
        );

        // Prefill comes from the last session, set by set.
        let id = start_session(&conn, date!(2026 - 12 - 02), &pull, None).unwrap();
        let s = session_view(&conn, &id).unwrap();
        assert_eq!(s.exercises[0].sets[0].weight, Some(135.0));
        assert_eq!(s.exercises[0].sets[2].reps, Some(10));
    }

    #[test]
    fn swap_for_today_or_in_program() {
        let conn = open_in_memory().unwrap();
        let (_, row) = program(&conn, date!(2026 - 11 - 30));
        let pull = pull_day(&conn, date!(2026 - 12 - 02));
        let id = start_session(&conn, date!(2026 - 12 - 02), &pull, None).unwrap();
        let sx = session_view(&conn, &id).unwrap().exercises[0].id.clone();
        let options = swap_options(&conn, &sx).unwrap();
        assert!(!options.is_empty());
        let alt = options[0].id.clone();

        swap_exercise(&conn, &sx, &alt, "today").unwrap();
        let days = program_view(&conn, date!(2026 - 12 - 02))
            .unwrap()
            .unwrap()
            .days;
        assert_eq!(days[1].exercises[0].exercise_id, row, "program unchanged");

        swap_exercise(&conn, &sx, &find(&conn, "Seated Cable Rows"), "program").unwrap();
        let days = program_view(&conn, date!(2026 - 12 - 02))
            .unwrap()
            .unwrap()
            .days;
        assert_ne!(days[1].exercises[0].exercise_id, row, "program updated");
        let view = session_view(&conn, &id).unwrap();
        assert!(
            view.exercises[0]
                .swap_note
                .as_deref()
                .unwrap_or("")
                .contains("Bent Over Barbell Row")
        );
    }

    #[test]
    fn too_heavy_set_is_flagged_in_session() {
        let conn = open_in_memory().unwrap();
        program(&conn, date!(2026 - 11 - 30));
        let pull = pull_day(&conn, date!(2026 - 12 - 02));
        let id = start_session(&conn, date!(2026 - 12 - 02), &pull, None).unwrap();
        let sx = session_view(&conn, &id).unwrap().exercises[0].id.clone();
        log_set(&conn, &sx, 0, 185.0, 2).unwrap();
        let v = session_view(&conn, &id).unwrap();
        let heavy = v.exercises[0].heavy.as_ref().expect("too heavy");
        assert!(heavy.detail.contains("165"), "{}", heavy.detail);
        assert_eq!(
            v.exercises[0].sets[1].weight,
            Some(185.0),
            "next set prefills the weight just used"
        );
    }

    #[test]
    fn empty_workout_is_discarded() {
        let conn = open_in_memory().unwrap();
        program(&conn, date!(2026 - 11 - 30));
        let pull = pull_day(&conn, date!(2026 - 12 - 02));
        let id = start_session(&conn, date!(2026 - 12 - 02), &pull, None).unwrap();
        assert_eq!(finish_session(&conn, &id).unwrap().sets, 0);
        assert!(active_session(&conn).unwrap().is_none());
        assert!(recent_sessions(&conn, 5).unwrap().is_empty());
    }
}
