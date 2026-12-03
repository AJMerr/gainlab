//! Equipment kinds and a gym's profile: what it has and which loads it can make.

use serde::{Deserialize, Serialize};

use crate::plates;

/// A kind of equipment. The names follow the exercise library's categories.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Equipment {
    Barbell,
    EzBar,
    Dumbbell,
    Kettlebell,
    Cable,
    Machine,
    Bands,
    BodyOnly,
    MedicineBall,
    ExerciseBall,
    Other,
}

impl Equipment {
    pub const ALL: [Equipment; 11] = [
        Equipment::Barbell,
        Equipment::EzBar,
        Equipment::Dumbbell,
        Equipment::Kettlebell,
        Equipment::Cable,
        Equipment::Machine,
        Equipment::Bands,
        Equipment::BodyOnly,
        Equipment::MedicineBall,
        Equipment::ExerciseBall,
        Equipment::Other,
    ];

    /// Maps the exercise library's equipment names (free-exercise-db) onto ours.
    pub fn from_library(name: Option<&str>) -> Equipment {
        match name.unwrap_or("") {
            "barbell" => Equipment::Barbell,
            "e-z curl bar" => Equipment::EzBar,
            "dumbbell" => Equipment::Dumbbell,
            "kettlebells" => Equipment::Kettlebell,
            "cable" => Equipment::Cable,
            "machine" => Equipment::Machine,
            "bands" => Equipment::Bands,
            "body only" | "" => Equipment::BodyOnly,
            "medicine ball" => Equipment::MedicineBall,
            "exercise ball" => Equipment::ExerciseBall,
            _ => Equipment::Other,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Equipment::Barbell => "Barbell",
            Equipment::EzBar => "EZ bar",
            Equipment::Dumbbell => "Dumbbells",
            Equipment::Kettlebell => "Kettlebells",
            Equipment::Cable => "Cable",
            Equipment::Machine => "Machine",
            Equipment::Bands => "Bands",
            Equipment::BodyOnly => "Bodyweight",
            Equipment::MedicineBall => "Medicine ball",
            Equipment::ExerciseBall => "Exercise ball",
            Equipment::Other => "Other",
        }
    }
}

/// One gym's equipment and how finely it can change load. Weights are in pounds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Gym {
    pub id: String,
    pub name: String,
    pub bar_lb: f64,
    pub ez_bar_lb: f64,
    /// Plate sizes available, one entry per size (pairs are assumed).
    pub plates_lb: Vec<f64>,
    pub dumbbell_step_lb: f64,
    pub kettlebell_step_lb: f64,
    pub machine_step_lb: f64,
    pub equipment: Vec<Equipment>,
}

impl Gym {
    /// A typical commercial gym: 45 lb bar, 45/35/25/10/5/2.5 plates, dumbbells in 5 lb steps.
    pub fn standard(id: impl Into<String>, name: impl Into<String>) -> Gym {
        Gym {
            id: id.into(),
            name: name.into(),
            bar_lb: 45.0,
            ez_bar_lb: 25.0,
            plates_lb: vec![45.0, 35.0, 25.0, 10.0, 5.0, 2.5],
            dumbbell_step_lb: 5.0,
            kettlebell_step_lb: 9.0,
            machine_step_lb: 10.0,
            equipment: vec![
                Equipment::Barbell,
                Equipment::EzBar,
                Equipment::Dumbbell,
                Equipment::Kettlebell,
                Equipment::Cable,
                Equipment::Machine,
                Equipment::Bands,
                Equipment::BodyOnly,
                Equipment::MedicineBall,
                Equipment::ExerciseBall,
                Equipment::Other,
            ],
        }
    }

    /// Bodyweight work is possible anywhere.
    pub fn has(&self, kind: Equipment) -> bool {
        kind == Equipment::BodyOnly || self.equipment.contains(&kind)
    }

    fn bar_for(&self, kind: Equipment) -> Option<f64> {
        match kind {
            Equipment::Barbell => Some(self.bar_lb),
            Equipment::EzBar => Some(self.ez_bar_lb),
            _ => None,
        }
    }

    /// The step between loads for stack- or rack-based equipment.
    fn step_for(&self, kind: Equipment) -> Option<f64> {
        match kind {
            Equipment::Dumbbell => Some(self.dumbbell_step_lb),
            Equipment::Kettlebell => Some(self.kettlebell_step_lb),
            Equipment::Cable | Equipment::Machine => Some(self.machine_step_lb),
            _ => None,
        }
    }

    /// The smallest load this gym can make that is heavier than `weight`, or `None` when the
    /// equipment has no meaningful load (bodyweight, bands).
    pub fn next_load(&self, kind: Equipment, weight: f64) -> Option<f64> {
        if let Some(bar) = self.bar_for(kind) {
            let smallest = self.plates_lb.iter().copied().fold(f64::INFINITY, f64::min);
            if !smallest.is_finite() || smallest <= 0.0 {
                return None;
            }
            let pair = smallest * 2.0;
            let above_bar = (weight - bar).max(0.0);
            let pairs = (above_bar / pair + 1e-9).floor() + 1.0;
            return Some(round_tenth(bar + pairs * pair));
        }
        let step = self.step_for(kind)?;
        if step <= 0.0 {
            return None;
        }
        let steps = (weight / step + 1e-9).floor() + 1.0;
        Some(round_tenth(steps * step))
    }

    /// The smallest change in load this gym can make with the equipment: a pair of the
    /// smallest plates on a bar, or one step of a dumbbell rack or weight stack.
    pub fn step(&self, kind: Equipment) -> Option<f64> {
        if self.bar_for(kind).is_some() {
            let smallest = self.plates_lb.iter().copied().fold(f64::INFINITY, f64::min);
            return (smallest.is_finite() && smallest > 0.0).then_some(smallest * 2.0);
        }
        self.step_for(kind).filter(|s| *s > 0.0)
    }

    /// The heaviest load this gym can make that is no heavier than `weight` (never below an
    /// empty bar or one step), or `None` for equipment without meaningful load.
    pub fn load_at_most(&self, kind: Equipment, weight: f64) -> Option<f64> {
        if let Some(bar) = self.bar_for(kind) {
            let smallest = self.plates_lb.iter().copied().fold(f64::INFINITY, f64::min);
            if !smallest.is_finite() || smallest <= 0.0 {
                return Some(bar);
            }
            let pair = smallest * 2.0;
            let pairs = ((weight - bar).max(0.0) / pair + 1e-9).floor();
            return Some(round_tenth(bar + pairs * pair));
        }
        let step = self.step_for(kind)?;
        if step <= 0.0 {
            return None;
        }
        let steps = (weight / step + 1e-9).floor().max(1.0);
        Some(round_tenth(steps * step))
    }

    /// The plates to put on each side of the bar for `total`, when it is bar-loaded and
    /// the gym's plates can make it.
    pub fn plates_for(&self, kind: Equipment, total: f64) -> Option<plates::Load> {
        let bar = self.bar_for(kind)?;
        plates::per_side(total, bar, &self.plates_lb).map(|per_side| plates::Load { bar, per_side })
    }
}

fn round_tenth(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn load_at_most_rounds_down_to_a_makeable_load() {
        let gym = Gym::standard("g", "Gym");
        assert_eq!(gym.load_at_most(Equipment::Barbell, 121.5), Some(120.0));
        assert_eq!(gym.load_at_most(Equipment::Barbell, 30.0), Some(45.0));
        assert_eq!(gym.load_at_most(Equipment::Dumbbell, 27.0), Some(25.0));
        assert_eq!(gym.load_at_most(Equipment::Cable, 4.0), Some(10.0));
        assert_eq!(gym.load_at_most(Equipment::Bands, 4.0), None);
    }

    #[test]
    fn maps_library_names() {
        assert_eq!(
            Equipment::from_library(Some("e-z curl bar")),
            Equipment::EzBar
        );
        assert_eq!(Equipment::from_library(None), Equipment::BodyOnly);
        assert_eq!(Equipment::from_library(Some("foam roll")), Equipment::Other);
    }

    #[test]
    fn next_barbell_load_uses_the_smallest_plate_pair() {
        let gym = Gym::standard("g", "Gym");
        assert_eq!(gym.next_load(Equipment::Barbell, 135.0), Some(140.0));
        assert_eq!(gym.next_load(Equipment::Barbell, 137.0), Some(140.0));
        assert_eq!(gym.next_load(Equipment::Barbell, 20.0), Some(50.0));
    }

    #[test]
    fn next_barbell_load_without_small_plates() {
        let mut gym = Gym::standard("g", "Hotel");
        gym.plates_lb = vec![45.0, 25.0, 10.0];
        // 10s are the smallest plate, so loads go up 20 at a time: 145 is 25 + 25 a side.
        assert_eq!(gym.next_load(Equipment::Barbell, 135.0), Some(145.0));
    }

    #[test]
    fn next_stack_and_dumbbell_loads() {
        let gym = Gym::standard("g", "Gym");
        assert_eq!(gym.next_load(Equipment::Dumbbell, 30.0), Some(35.0));
        assert_eq!(gym.next_load(Equipment::Cable, 120.0), Some(130.0));
        assert_eq!(gym.next_load(Equipment::Cable, 115.0), Some(120.0));
        assert_eq!(gym.next_load(Equipment::BodyOnly, 0.0), None);
    }

    #[test]
    fn bodyweight_is_always_available() {
        let mut gym = Gym::standard("g", "Gym");
        gym.equipment.clear();
        assert!(gym.has(Equipment::BodyOnly));
        assert!(!gym.has(Equipment::Barbell));
    }
}
