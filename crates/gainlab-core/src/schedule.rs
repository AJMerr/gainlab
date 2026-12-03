//! The weekly schedule: missed training days and the on-plan streak.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use time::{Date, Duration, Weekday};

/// How one day went against the plan.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DayOutcome {
    /// A workout was logged.
    Trained,
    /// A planned rest day.
    Rest,
    /// A training day that was missed but made up on a later day.
    MadeUp,
    /// A training day with no workout and no make-up.
    Missed,
    /// Today, before its workout is done. Neither counts nor breaks the streak.
    Pending,
    /// No program was active.
    NoPlan,
}

/// Days on plan in a row, counting back from today (`newest_first[0]`). Planned rest days
/// count; a missed training day ends the streak unless it was made up.
pub fn streak(newest_first: &[DayOutcome]) -> u32 {
    let mut count = 0;
    for (i, day) in newest_first.iter().enumerate() {
        match day {
            DayOutcome::Pending if i == 0 => continue,
            DayOutcome::Trained | DayOutcome::Rest | DayOutcome::MadeUp => count += 1,
            _ => break,
        }
    }
    count
}

/// Training days earlier this week (Monday through yesterday) that have no workout and
/// haven't been made up or skipped. Oldest first.
pub fn missed_this_week(
    today: Date,
    training_days: &[Weekday],
    trained_on: &HashSet<Date>,
    resolved: &HashSet<Date>,
) -> Vec<Date> {
    let since_monday = i64::from(today.weekday().number_days_from_monday());
    (1..=since_monday)
        .rev()
        .map(|back| today - Duration::days(back))
        .filter(|day| training_days.contains(&day.weekday()))
        .filter(|day| !trained_on.contains(day) && !resolved.contains(day))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use DayOutcome::*;
    use time::Month;

    fn date(day: u8) -> Date {
        // December 2026: the 1st is a Tuesday.
        Date::from_calendar_date(2026, Month::December, day).unwrap()
    }

    #[test]
    fn rest_days_keep_the_streak() {
        assert_eq!(streak(&[Trained, Rest, Trained, Rest, Rest, Trained]), 6);
    }

    #[test]
    fn missed_day_breaks_it_unless_made_up() {
        assert_eq!(streak(&[Trained, Rest, Missed, Trained]), 2);
        assert_eq!(streak(&[Trained, Rest, MadeUp, Trained]), 4);
    }

    #[test]
    fn pending_today_does_not_break_it() {
        assert_eq!(streak(&[Pending, Rest, Trained]), 2);
        assert_eq!(streak(&[Trained, Pending, Trained]), 1);
    }

    #[test]
    fn streak_stops_before_the_program() {
        assert_eq!(streak(&[Trained, Rest, NoPlan, Trained]), 2);
    }

    #[test]
    fn finds_missed_days_this_week() {
        // Wednesday Dec 2; Mon Nov 30 was a training day with no workout.
        let training = [Weekday::Monday, Weekday::Wednesday, Weekday::Friday];
        let missed = missed_this_week(date(2), &training, &HashSet::new(), &HashSet::new());
        assert_eq!(missed, vec![date(2) - Duration::days(2)]);
    }

    #[test]
    fn trained_or_resolved_days_are_not_missed() {
        let training = [Weekday::Monday, Weekday::Tuesday];
        let monday = date(2) - Duration::days(2);
        let trained = HashSet::from([monday]);
        let resolved = HashSet::from([date(1)]);
        assert!(missed_this_week(date(2), &training, &trained, &resolved).is_empty());
    }

    #[test]
    fn nothing_missed_on_monday() {
        let monday = date(7);
        assert_eq!(monday.weekday(), Weekday::Monday);
        let missed = missed_this_week(monday, &[Weekday::Monday], &HashSet::new(), &HashSet::new());
        assert!(missed.is_empty());
    }
}
