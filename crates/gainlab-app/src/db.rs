//! Opening the on-device database: schema migrations and first-run seed data.

use std::path::Path;

use gainlab_core::{Equipment, Gym};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Deserialize;

use crate::error::Result;

/// Ids are UUIDs and every row a person creates has an owner-free shape, so the same rows can
/// be synced to the server later without renumbering.
const SCHEMA_V1: &str = "
CREATE TABLE exercise (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    equipment TEXT NOT NULL,
    primary_muscles TEXT NOT NULL,
    secondary_muscles TEXT NOT NULL,
    force TEXT,
    mechanic TEXT,
    level TEXT,
    instructions TEXT NOT NULL,
    image TEXT,
    custom INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX exercise_name ON exercise (name);

CREATE TABLE gym (
    id TEXT PRIMARY KEY,
    data TEXT NOT NULL
);

CREATE TABLE program (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    active INTEGER NOT NULL DEFAULT 0,
    created_on TEXT NOT NULL
);

CREATE TABLE program_day (
    id TEXT PRIMARY KEY,
    program_id TEXT NOT NULL REFERENCES program (id) ON DELETE CASCADE,
    weekday INTEGER NOT NULL CHECK (weekday BETWEEN 0 AND 6),
    name TEXT NOT NULL,
    UNIQUE (program_id, weekday)
);

CREATE TABLE program_exercise (
    id TEXT PRIMARY KEY,
    day_id TEXT NOT NULL REFERENCES program_day (id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    exercise_id TEXT NOT NULL REFERENCES exercise (id),
    sets INTEGER NOT NULL,
    rep_lo INTEGER NOT NULL,
    rep_hi INTEGER NOT NULL,
    rest_sec INTEGER NOT NULL
);

CREATE TABLE session (
    id TEXT PRIMARY KEY,
    date TEXT NOT NULL,
    day_id TEXT REFERENCES program_day (id) ON DELETE SET NULL,
    day_name TEXT NOT NULL,
    gym_id TEXT,
    started_at TEXT NOT NULL,
    finished_at TEXT
);
CREATE INDEX session_date ON session (date);

CREATE TABLE session_exercise (
    id TEXT PRIMARY KEY,
    session_id TEXT NOT NULL REFERENCES session (id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    exercise_id TEXT NOT NULL REFERENCES exercise (id),
    sets_target INTEGER NOT NULL,
    rep_lo INTEGER NOT NULL,
    rep_hi INTEGER NOT NULL,
    rest_sec INTEGER NOT NULL,
    swapped_from TEXT REFERENCES exercise (id),
    swap_mode TEXT
);
CREATE INDEX session_exercise_exercise ON session_exercise (exercise_id);

CREATE TABLE set_log (
    id TEXT PRIMARY KEY,
    session_exercise_id TEXT NOT NULL REFERENCES session_exercise (id) ON DELETE CASCADE,
    idx INTEGER NOT NULL,
    weight REAL NOT NULL,
    reps INTEGER NOT NULL,
    logged_at TEXT NOT NULL,
    UNIQUE (session_exercise_id, idx)
);

-- A missed training day that was skipped on purpose or made up on a later day.
CREATE TABLE day_resolution (
    date TEXT PRIMARY KEY,
    kind TEXT NOT NULL CHECK (kind IN ('skipped', 'made_up')),
    session_id TEXT REFERENCES session (id) ON DELETE CASCADE
);

CREATE TABLE setting (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
";

/// Bump when `data/exercises.json` changes so existing installs pick up the new library.
const LIBRARY_VERSION: &str = "free-exercise-db/2026-12-02";
const LIBRARY: &str = include_str!("../data/exercises.json");

#[derive(Deserialize)]
struct LibraryExercise {
    id: String,
    name: String,
    equipment: Option<String>,
    force: Option<String>,
    mechanic: Option<String>,
    level: Option<String>,
    primary: Vec<String>,
    secondary: Vec<String>,
    instructions: Vec<String>,
    image: Option<String>,
}

pub fn open(path: &Path) -> Result<Connection> {
    let conn = Connection::open(path)?;
    conn.query_row("PRAGMA journal_mode = WAL", [], |_| Ok(()))?;
    init(&conn)?;
    Ok(conn)
}

#[cfg(test)]
pub fn open_in_memory() -> Result<Connection> {
    let conn = Connection::open_in_memory()?;
    init(&conn)?;
    Ok(conn)
}

fn init(conn: &Connection) -> Result<()> {
    conn.execute_batch("PRAGMA foreign_keys = ON;")?;
    migrate(conn)?;
    seed(conn)?;
    Ok(())
}

fn migrate(conn: &Connection) -> Result<()> {
    let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if version < 1 {
        conn.execute_batch(&format!(
            "BEGIN; {SCHEMA_V1} PRAGMA user_version = 1; COMMIT;"
        ))?;
    }
    Ok(())
}

pub fn equipment_key(kind: Equipment) -> String {
    serde_json::to_value(kind)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_else(|| "other".into())
}

pub fn equipment_from_key(key: &str) -> Equipment {
    serde_json::from_value(serde_json::Value::String(key.into())).unwrap_or(Equipment::Other)
}

fn seed(conn: &Connection) -> Result<()> {
    let installed: Option<String> = conn
        .query_row(
            "SELECT value FROM setting WHERE key = 'library_version'",
            [],
            |r| r.get(0),
        )
        .optional()?;
    if installed.as_deref() != Some(LIBRARY_VERSION) {
        let library: Vec<LibraryExercise> = serde_json::from_str(LIBRARY)?;
        let tx = conn.unchecked_transaction()?;
        {
            let mut upsert = tx.prepare(
                "INSERT INTO exercise (id, name, equipment, primary_muscles, secondary_muscles,
                     force, mechanic, level, instructions, image, custom)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 0)
                 ON CONFLICT (id) DO UPDATE SET name = ?2, equipment = ?3, primary_muscles = ?4,
                     secondary_muscles = ?5, force = ?6, mechanic = ?7, level = ?8,
                     instructions = ?9, image = ?10
                 WHERE custom = 0",
            )?;
            for e in library {
                upsert.execute(params![
                    e.id,
                    e.name,
                    equipment_key(Equipment::from_library(e.equipment.as_deref())),
                    serde_json::to_string(&e.primary)?,
                    serde_json::to_string(&e.secondary)?,
                    e.force,
                    e.mechanic,
                    e.level,
                    serde_json::to_string(&e.instructions)?,
                    e.image,
                ])?;
            }
        }
        tx.execute(
            "INSERT INTO setting (key, value) VALUES ('library_version', ?1)
             ON CONFLICT (key) DO UPDATE SET value = ?1",
            [LIBRARY_VERSION],
        )?;
        tx.commit()?;
    }

    let gyms: i64 = conn.query_row("SELECT count(*) FROM gym", [], |r| r.get(0))?;
    if gyms == 0 {
        let gym = Gym::standard(uuid::Uuid::new_v4().to_string(), "My gym");
        conn.execute(
            "INSERT INTO gym (id, data) VALUES (?1, ?2)",
            params![gym.id, serde_json::to_string(&gym)?],
        )?;
        conn.execute(
            "INSERT INTO setting (key, value) VALUES ('active_gym', ?1)
             ON CONFLICT (key) DO UPDATE SET value = ?1",
            [&gym.id],
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seeds_library_and_a_gym_once() {
        let conn = open_in_memory().unwrap();
        let exercises: i64 = conn
            .query_row("SELECT count(*) FROM exercise", [], |r| r.get(0))
            .unwrap();
        assert!(exercises > 500, "library seeded ({exercises})");
        seed(&conn).unwrap();
        let gyms: i64 = conn
            .query_row("SELECT count(*) FROM gym", [], |r| r.get(0))
            .unwrap();
        assert_eq!(gyms, 1);
    }

    #[test]
    fn equipment_keys_round_trip() {
        for kind in Equipment::ALL {
            assert_eq!(equipment_from_key(&equipment_key(kind)), kind);
        }
    }
}
