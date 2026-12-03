//! GainLab's domain types and rules.
//!
//! Everything here is plain Rust with no I/O, so the same logic runs on the phone (inside the
//! Tauri app) and on the server, and can be unit-tested on its own.

pub mod equipment;
pub mod plates;
pub mod progression;
pub mod schedule;
pub mod swap;

pub use equipment::{Equipment, Gym};
pub use progression::{Flag, RepRange, SessionResult, SetResult};
