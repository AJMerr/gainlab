//! Progression flags: spotting when a lift is ready to go up, has stalled, or is slipping.
//!
//! The rules only flag. They never pick a weight; the lifter always does.

use serde::{Deserialize, Serialize};

/// The target rep range for an exercise, e.g. 8–12.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RepRange {
    pub lo: u32,
    pub hi: u32,
}

/// One logged set.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SetResult {
    pub weight: f64,
    pub reps: u32,
}

/// The sets of one exercise in one session.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SessionResult {
    pub sets: Vec<SetResult>,
}

impl SessionResult {
    /// The heaviest weight used: the session's working weight.
    pub fn working_weight(&self) -> Option<f64> {
        self.sets.iter().map(|s| s.weight).reduce(f64::max)
    }

    fn working_sets(&self) -> impl Iterator<Item = &SetResult> {
        let top = self.working_weight().unwrap_or(0.0);
        self.sets.iter().filter(move |s| same_weight(s.weight, top))
    }

    fn working_reps(&self) -> u32 {
        self.working_sets().map(|s| s.reps).sum()
    }

    /// The best estimated one-rep max among the sets.
    pub fn best_e1rm(&self) -> f64 {
        self.sets
            .iter()
            .map(|s| e1rm(s.weight, s.reps))
            .fold(0.0, f64::max)
    }
}

/// Estimated one-rep max (Epley).
pub fn e1rm(weight: f64, reps: u32) -> f64 {
    match reps {
        0 => 0.0,
        1 => weight,
        r => weight * (1.0 + f64::from(r) / 30.0),
    }
}

/// What the history of an exercise says.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Flag {
    /// Every working set hit the top of the range at the same weight, session after session.
    Coasting { weight: f64, sessions: u32 },
    /// Same weight, still under the top of the range, and reps haven't gone up.
    Stalled { weight: f64, sessions: u32 },
    /// Estimated strength has dropped across the sessions.
    Regressing {
        from_e1rm: f64,
        to_e1rm: f64,
        sessions: u32,
    },
}

/// Looks at the last `window` sessions (oldest first in `history`) and returns a flag if one
/// applies. Sessions without sets are ignored. Needs at least `window` sessions.
pub fn evaluate(history: &[SessionResult], range: RepRange, window: usize) -> Option<Flag> {
    let window = window.max(2);
    let sessions: Vec<&SessionResult> = history.iter().filter(|s| !s.sets.is_empty()).collect();
    if sessions.len() < window {
        return None;
    }
    let recent = &sessions[sessions.len() - window..];
    let count = u32::try_from(window).unwrap_or(u32::MAX);

    let e1rms: Vec<f64> = recent.iter().map(|s| s.best_e1rm()).collect();
    let never_rose = e1rms.windows(2).all(|w| w[1] <= w[0] + 1e-9);
    let (first, last) = (e1rms[0], e1rms[e1rms.len() - 1]);
    // Fewer reps right after moving up in weight is expected, not slipping.
    let weight_went_up = match (
        recent[0].working_weight(),
        recent[recent.len() - 1].working_weight(),
    ) {
        (Some(from), Some(to)) => to > from + 0.01,
        _ => false,
    };
    if never_rose && last < first - 1e-9 && !weight_went_up {
        return Some(Flag::Regressing {
            from_e1rm: round_tenth(first),
            to_e1rm: round_tenth(last),
            sessions: count,
        });
    }

    let weight = recent[0].working_weight()?;
    let same = recent
        .iter()
        .all(|s| s.working_weight().is_some_and(|w| same_weight(w, weight)));
    if !same {
        return None;
    }

    let all_at_top = |s: &&SessionResult| s.working_sets().all(|set| set.reps >= range.hi);
    if recent.iter().all(all_at_top) {
        return Some(Flag::Coasting {
            weight,
            sessions: count,
        });
    }

    let first_reps = recent[0].working_reps();
    let improved = recent[1..].iter().any(|s| s.working_reps() > first_reps);
    if !improved && !all_at_top(&recent[recent.len() - 1]) {
        return Some(Flag::Stalled {
            weight,
            sessions: count,
        });
    }
    None
}

/// A set well under the bottom of the target range: three or more reps short.
pub fn too_heavy(reps: u32, range: RepRange) -> bool {
    reps + 3 <= range.lo
}

fn same_weight(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.01
}

fn round_tenth(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

#[cfg(test)]
mod tests {
    use super::*;

    const RANGE: RepRange = RepRange { lo: 6, hi: 10 };

    fn session(weight: f64, reps: &[u32]) -> SessionResult {
        SessionResult {
            sets: reps
                .iter()
                .map(|&reps| SetResult { weight, reps })
                .collect(),
        }
    }

    #[test]
    fn e1rm_epley() {
        assert_eq!(e1rm(100.0, 1), 100.0);
        assert!((e1rm(150.0, 10) - 200.0).abs() < 1e-9);
        assert_eq!(e1rm(100.0, 0), 0.0);
    }

    #[test]
    fn coasting_when_top_of_range_every_session() {
        let h = vec![
            session(135.0, &[10, 10, 10]),
            session(135.0, &[10, 10, 10]),
            session(135.0, &[10, 10, 10]),
        ];
        assert_eq!(
            evaluate(&h, RANGE, 3),
            Some(Flag::Coasting {
                weight: 135.0,
                sessions: 3
            })
        );
    }

    #[test]
    fn not_coasting_if_a_set_missed_the_top() {
        let h = vec![
            session(135.0, &[10, 10, 10]),
            session(135.0, &[10, 10, 9]),
            session(135.0, &[10, 10, 10]),
        ];
        assert_eq!(evaluate(&h, RANGE, 3), None);
    }

    #[test]
    fn stalled_when_reps_stop_rising_under_the_top() {
        let h = vec![
            session(120.0, &[9, 8, 8]),
            session(120.0, &[9, 8, 8]),
            session(120.0, &[9, 8, 8]),
        ];
        assert_eq!(
            evaluate(&h, RepRange { lo: 8, hi: 12 }, 3),
            Some(Flag::Stalled {
                weight: 120.0,
                sessions: 3
            })
        );
    }

    #[test]
    fn progress_in_reps_is_not_a_stall() {
        let h = vec![
            session(120.0, &[8, 8, 8]),
            session(120.0, &[9, 8, 8]),
            session(120.0, &[9, 9, 8]),
        ];
        assert_eq!(evaluate(&h, RepRange { lo: 8, hi: 12 }, 3), None);
    }

    #[test]
    fn regressing_when_strength_drops() {
        let h = vec![
            session(95.0, &[8, 8, 7]),
            session(95.0, &[7, 7, 6]),
            session(95.0, &[7, 6, 6]),
        ];
        match evaluate(&h, RANGE, 3) {
            Some(Flag::Regressing { sessions: 3, .. }) => {}
            other => panic!("expected regressing, got {other:?}"),
        }
    }

    #[test]
    fn a_weight_change_resets_the_window() {
        let h = vec![
            session(135.0, &[10, 10, 10]),
            session(135.0, &[10, 10, 10]),
            session(140.0, &[8, 8, 7]),
        ];
        assert_eq!(evaluate(&h, RANGE, 3), None);
    }

    #[test]
    fn needs_enough_sessions_and_respects_window() {
        let h = vec![session(135.0, &[10, 10, 10]), session(135.0, &[10, 10, 10])];
        assert_eq!(evaluate(&h, RANGE, 3), None);
        assert!(matches!(
            evaluate(&h, RANGE, 2),
            Some(Flag::Coasting { sessions: 2, .. })
        ));
    }

    #[test]
    fn empty_sessions_are_ignored() {
        let h = vec![
            session(135.0, &[10, 10, 10]),
            SessionResult::default(),
            session(135.0, &[10, 10, 10]),
            session(135.0, &[10, 10, 10]),
        ];
        assert!(matches!(
            evaluate(&h, RANGE, 3),
            Some(Flag::Coasting { .. })
        ));
    }

    #[test]
    fn too_heavy_threshold() {
        assert!(too_heavy(3, RANGE));
        assert!(!too_heavy(4, RANGE));
        assert!(!too_heavy(0, RepRange { lo: 2, hi: 5 }));
    }
}
