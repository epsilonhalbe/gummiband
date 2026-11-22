//! Targets: a ladder of dated steps on a tracker. A target marks whether a
//! value hit it; it never decides the level.

use crate::Period;

/// Which side of the target value counts as a hit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Direction {
    AtLeast,
    AtMost,
}

impl Direction {
    pub const ALL: [Direction; 2] = [Direction::AtLeast, Direction::AtMost];

    pub fn as_str(self) -> &'static str {
        match self {
            Direction::AtLeast => "atLeast",
            Direction::AtMost => "atMost",
        }
    }

    pub fn parse(s: &str) -> Option<Direction> {
        Direction::ALL.into_iter().find(|d| d.as_str() == s)
    }

    /// The comparison sign shown to the user.
    pub fn symbol(self) -> &'static str {
        match self {
            Direction::AtLeast => "\u{2265}",
            Direction::AtMost => "\u{2264}",
        }
    }
}

/// One step of the ladder: from `from` on (until the next step) values are
/// judged against `direction` and `value`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Target {
    pub direction: Direction,
    pub value: f64,
    pub from: Period,
}

impl Target {
    /// Whether `value` hits this target.
    pub fn hit(&self, value: f64) -> bool {
        match self.direction {
            Direction::AtLeast => value >= self.value,
            Direction::AtMost => value <= self.value,
        }
    }
}

/// The target a form submits. `value` is `None` when the field holds no
/// number, which the facade rejects.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TargetDraft {
    pub direction: Direction,
    pub value: Option<f64>,
}

/// What an edit does to the ladder.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum TargetChange {
    #[default]
    Keep,
    /// Start a new step in the current period (replacing a step that already
    /// starts in it).
    Set(TargetDraft),
    /// Drop the latest step.
    Remove,
}

/// The step of `ladder` (oldest first) in effect for `period`, if any.
pub fn target_in_effect(ladder: &[Target], period: Period) -> Option<Target> {
    ladder.iter().rev().find(|t| t.from <= period).copied()
}

/// Whether the latest step of `ladder` may be removed in `current`: only a
/// step that starts in the current period, so past hit markers never change.
pub fn latest_removable(ladder: &[Target], current: Period) -> bool {
    ladder.last().is_some_and(|t| t.from >= current)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Cadence;
    use chrono::NaiveDate;

    fn week(d: u32) -> Period {
        Period::containing(
            Cadence::Weekly,
            NaiveDate::from_ymd_opt(2026, 11, d).unwrap(),
        )
    }

    #[test]
    fn the_target_value_itself_is_a_hit_in_both_directions() {
        let least = Target {
            direction: Direction::AtLeast,
            value: 80.0,
            from: week(2),
        };
        let most = Target {
            direction: Direction::AtMost,
            value: 80.0,
            from: week(2),
        };
        assert!(least.hit(80.0) && least.hit(80.5) && !least.hit(79.5));
        assert!(most.hit(80.0) && most.hit(79.5) && !most.hit(80.5));
    }

    #[test]
    fn the_latest_step_starting_at_or_before_the_period_is_in_effect() {
        let a = Target {
            direction: Direction::AtLeast,
            value: 85.0,
            from: week(9),
        };
        let b = Target {
            direction: Direction::AtMost,
            value: 80.0,
            from: week(23),
        };
        assert_eq!(target_in_effect(&[a, b], week(2)), None);
        assert_eq!(target_in_effect(&[a, b], week(9)), Some(a));
        assert_eq!(target_in_effect(&[a, b], week(16)), Some(a));
        assert_eq!(target_in_effect(&[a, b], week(23)), Some(b));
        assert_eq!(target_in_effect(&[], week(23)), None);
    }

    #[test]
    fn only_a_step_starting_this_period_can_be_removed() {
        let step = |d| Target {
            direction: Direction::AtMost,
            value: 80.0,
            from: week(d),
        };
        assert!(!latest_removable(&[], week(9)));
        assert!(latest_removable(&[step(2), step(9)], week(9)));
        assert!(!latest_removable(&[step(2), step(9)], week(16)));
    }
}
