//! Exercise swaps: alternatives that train the same movement and muscles with what a gym has.

use serde::{Deserialize, Serialize};

use crate::equipment::{Equipment, Gym};

/// What the swap logic needs to know about an exercise.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExerciseMeta {
    pub id: String,
    pub name: String,
    pub equipment: Equipment,
    pub primary: Vec<String>,
    pub secondary: Vec<String>,
    /// "push", "pull" or "static".
    pub force: Option<String>,
    /// "compound" or "isolation".
    pub mechanic: Option<String>,
}

/// A coarse movement pattern, derived from the library's muscle and force tags.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind", content = "muscle")]
pub enum Pattern {
    Squat,
    Hinge,
    HorizontalPush,
    VerticalPush,
    HorizontalPull,
    VerticalPull,
    /// Single-joint work for one muscle (curls, raises, extensions).
    Isolation(String),
    Other(String),
}

impl ExerciseMeta {
    pub fn pattern(&self) -> Pattern {
        let muscle = self.primary.first().map(String::as_str).unwrap_or("");
        let force = self.force.as_deref().unwrap_or("");
        if self.mechanic.as_deref() == Some("isolation") {
            return Pattern::Isolation(muscle.to_string());
        }
        match (muscle, force) {
            ("quadriceps", _) => Pattern::Squat,
            ("hamstrings" | "glutes" | "lower back", _) => Pattern::Hinge,
            ("chest", _) | ("triceps", "push") => Pattern::HorizontalPush,
            ("shoulders", "push") => Pattern::VerticalPush,
            ("lats", _) => Pattern::VerticalPull,
            ("middle back", _) => Pattern::HorizontalPull,
            _ => Pattern::Other(muscle.to_string()),
        }
    }
}

/// A ranked swap candidate.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Alternative {
    pub id: String,
    pub name: String,
    pub equipment: Equipment,
    /// Whether the gym has the equipment for it.
    pub available: bool,
    pub score: u32,
}

/// Exercises that share at least one primary muscle with `target`, best match first, with
/// the ones this gym can do ahead of the ones it can't.
pub fn alternatives(
    target: &ExerciseMeta,
    library: &[ExerciseMeta],
    gym: &Gym,
    limit: usize,
) -> Vec<Alternative> {
    let pattern = target.pattern();
    let mut out: Vec<Alternative> = library
        .iter()
        .filter(|e| e.id != target.id)
        .filter_map(|e| {
            let primary_overlap = overlap(&target.primary, &e.primary);
            if primary_overlap == 0 {
                return None;
            }
            let mut score = primary_overlap * 20;
            score += overlap(&target.secondary, &e.secondary) * 5;
            if e.pattern() == pattern {
                score += 50;
            }
            if e.force == target.force {
                score += 5;
            }
            if e.mechanic == target.mechanic {
                score += 5;
            }
            Some(Alternative {
                id: e.id.clone(),
                name: e.name.clone(),
                equipment: e.equipment,
                available: gym.has(e.equipment),
                score,
            })
        })
        .collect();
    out.sort_by(|a, b| {
        b.available
            .cmp(&a.available)
            .then(b.score.cmp(&a.score))
            .then(a.name.cmp(&b.name))
    });
    out.truncate(limit);
    out
}

fn overlap(a: &[String], b: &[String]) -> u32 {
    let n = a.iter().filter(|m| b.contains(m)).count();
    u32::try_from(n).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ex(
        id: &str,
        equipment: Equipment,
        primary: &[&str],
        force: &str,
        mechanic: &str,
    ) -> ExerciseMeta {
        ExerciseMeta {
            id: id.into(),
            name: id.replace('_', " "),
            equipment,
            primary: primary.iter().map(|s| s.to_string()).collect(),
            secondary: vec![],
            force: Some(force.into()),
            mechanic: Some(mechanic.into()),
        }
    }

    fn library() -> Vec<ExerciseMeta> {
        vec![
            ex(
                "Barbell_Row",
                Equipment::Barbell,
                &["middle back"],
                "pull",
                "compound",
            ),
            ex(
                "Seated_Cable_Row",
                Equipment::Cable,
                &["middle back"],
                "pull",
                "compound",
            ),
            ex(
                "Dumbbell_Row",
                Equipment::Dumbbell,
                &["middle back"],
                "pull",
                "compound",
            ),
            ex(
                "Reverse_Fly",
                Equipment::Dumbbell,
                &["middle back"],
                "pull",
                "isolation",
            ),
            ex(
                "Lat_Pulldown",
                Equipment::Cable,
                &["lats"],
                "pull",
                "compound",
            ),
            ex(
                "Bench_Press",
                Equipment::Barbell,
                &["chest"],
                "push",
                "compound",
            ),
        ]
    }

    #[test]
    fn patterns() {
        let lib = library();
        assert_eq!(lib[0].pattern(), Pattern::HorizontalPull);
        assert_eq!(lib[3].pattern(), Pattern::Isolation("middle back".into()));
        assert_eq!(lib[4].pattern(), Pattern::VerticalPull);
        assert_eq!(lib[5].pattern(), Pattern::HorizontalPush);
    }

    #[test]
    fn same_pattern_ranks_first_and_unrelated_is_excluded() {
        let lib = library();
        let gym = Gym::standard("g", "Gym");
        let alts = alternatives(&lib[0], &lib, &gym, 10);
        let ids: Vec<&str> = alts.iter().map(|a| a.id.as_str()).collect();
        assert_eq!(ids, ["Dumbbell_Row", "Seated_Cable_Row", "Reverse_Fly"]);
    }

    #[test]
    fn unavailable_equipment_goes_last() {
        let lib = library();
        let mut gym = Gym::standard("g", "Hotel");
        gym.equipment = vec![Equipment::Dumbbell];
        let alts = alternatives(&lib[0], &lib, &gym, 10);
        assert_eq!(alts[0].id, "Dumbbell_Row");
        assert!(alts[0].available);
        assert_eq!(alts.last().map(|a| a.available), Some(false));
    }
}
