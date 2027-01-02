//! What the tap readout shows for one point of a habit's history: the display
//! fields only, so the Overview charts can feed it from their own points.

use crate::{Habit, HistoryPoint, Level, Period, PeriodState, Target};

/// A version a check-in was made with, as it reads now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadoutVersion {
    pub text: String,
    /// The version was archived since; the text is still its current one.
    pub archived: bool,
    /// The log-value version: the app shows it in the user's language
    /// rather than its stored text.
    pub log_value: bool,
}

/// A recorded value with its unit.
#[derive(Debug, Clone, PartialEq)]
pub struct ReadoutValue {
    pub value: f64,
    pub unit: String,
}

/// The target in effect for the period, and whether the value hit it.
#[derive(Debug, Clone, PartialEq)]
pub struct ReadoutTarget {
    pub target: Target,
    /// `None` when there is no value to judge.
    pub hit: Option<bool>,
    /// The tracker's unit, so the target reads without a value too.
    pub unit: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Readout {
    pub period: Period,
    /// `None` for a missed period.
    pub level: Option<Level>,
    /// The versions the check-in used, in the order of the habit's versions;
    /// empty for a missed period.
    pub versions: Vec<ReadoutVersion>,
    pub value: Option<ReadoutValue>,
    pub target: Option<ReadoutTarget>,
}

impl Readout {
    pub fn missed(&self) -> bool {
        self.level.is_none()
    }
}

/// The readout of `point`, a point of `habit`'s history. A missed period
/// carries only its period.
pub fn readout(habit: &Habit, point: &HistoryPoint) -> Readout {
    let PeriodState::Done(level) = point.state else {
        return Readout {
            period: point.period,
            level: None,
            versions: Vec::new(),
            value: None,
            target: None,
        };
    };
    let unit = || {
        habit
            .tracker
            .as_ref()
            .map_or_else(String::new, |t| t.unit.clone())
    };
    Readout {
        period: point.period,
        level: Some(level),
        versions: point
            .versions
            .iter()
            .filter_map(|id| habit.versions.iter().find(|v| v.id == *id))
            .map(|v| ReadoutVersion {
                text: v.text.clone(),
                archived: v.archived,
                log_value: v.log_value,
            })
            .collect(),
        value: point.value.map(|value| ReadoutValue {
            value,
            unit: unit(),
        }),
        target: habit.target_in(point.period).map(|target| ReadoutTarget {
            target,
            hit: point.hit,
            unit: unit(),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    use crate::{Cadence, Direction, HabitId, Status, StatusChange, Tracker, Version, VersionId};
    use chrono::NaiveDate;

    fn d(m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, m, day).unwrap()
    }

    fn per(c: Cadence, m: u32, day: u32) -> Period {
        Period::containing(c, d(m, day))
    }

    fn habit(cadence: Cadence) -> Habit {
        let created = per(cadence, 9, 1);
        Habit {
            id: HabitId(Uuid::from_u128(1)),
            title: "Weigh".into(),
            why: String::new(),
            what: String::new(),
            if_not: String::new(),
            cadence,
            created,
            tracker: Some(Tracker {
                name: "Weight".into(),
                unit: "kg".into(),
            }),
            targets: vec![],
            versions: vec![
                Version {
                    id: VersionId(Uuid::from_u128(1)),
                    level: Level::Mini,
                    text: "Step on the scale".into(),
                    archived: false,
                    log_value: false,
                },
                Version {
                    id: VersionId(Uuid::from_u128(2)),
                    level: Level::Plus,
                    text: "Old routine".into(),
                    archived: true,
                    log_value: false,
                },
            ],
            history: vec![StatusChange {
                status: Status::Active,
                from: created,
            }],
        }
    }

    fn done(period: Period, version: i64, value: Option<f64>, hit: Option<bool>) -> HistoryPoint {
        HistoryPoint {
            period,
            state: PeriodState::Done(Level::Mini),
            versions: vec![VersionId(Uuid::from_u128(version as u128))],
            value,
            hit,
        }
    }

    #[test]
    fn a_missed_period_shows_only_its_period() {
        let mut h = habit(Cadence::Daily);
        h.targets.push(Target {
            direction: Direction::AtMost,
            value: 80.0,
            from: h.created,
        });
        let p = HistoryPoint {
            period: per(Cadence::Daily, 11, 3),
            state: PeriodState::Missed,
            versions: Vec::new(),
            value: None,
            hit: None,
        };
        let r = readout(&h, &p);
        assert!(r.missed());
        assert_eq!(
            r,
            Readout {
                period: p.period,
                level: None,
                versions: Vec::new(),
                value: None,
                target: None,
            }
        );
    }

    #[test]
    fn a_done_point_shows_level_version_and_value_with_unit() {
        let h = habit(Cadence::Daily);
        let p = done(per(Cadence::Daily, 11, 3), 1, Some(79.5), None);
        let r = readout(&h, &p);
        assert_eq!(r.level, Some(Level::Mini));
        assert_eq!(
            r.versions,
            vec![ReadoutVersion {
                text: "Step on the scale".into(),
                archived: false,
                log_value: false,
            }]
        );
        assert_eq!(
            r.value,
            Some(ReadoutValue {
                value: 79.5,
                unit: "kg".into()
            })
        );
    }

    #[test]
    fn without_a_value_or_a_target_those_fields_are_absent() {
        let h = habit(Cadence::Daily);
        let r = readout(&h, &done(per(Cadence::Daily, 11, 3), 1, None, None));
        assert_eq!(r.value, None);
        assert_eq!(r.target, None);
        assert!(!r.missed());
    }

    #[test]
    fn a_target_without_a_value_is_shown_unjudged() {
        let mut h = habit(Cadence::Daily);
        let t = Target {
            direction: Direction::AtMost,
            value: 80.0,
            from: h.created,
        };
        h.targets.push(t);
        let r = readout(&h, &done(per(Cadence::Daily, 11, 3), 1, None, None));
        assert_eq!(
            r.target,
            Some(ReadoutTarget {
                target: t,
                hit: None,
                unit: "kg".into()
            })
        );
    }

    #[test]
    fn the_target_in_effect_follows_the_ladder_at_that_period() {
        let mut h = habit(Cadence::Weekly);
        let first = Target {
            direction: Direction::AtMost,
            value: 85.0,
            from: h.created,
        };
        let second = Target {
            direction: Direction::AtMost,
            value: 80.0,
            from: per(Cadence::Weekly, 10, 5),
        };
        h.targets = vec![first, second];
        let before = done(per(Cadence::Weekly, 9, 28), 1, Some(82.0), Some(true));
        let after = done(per(Cadence::Weekly, 10, 5), 1, Some(82.0), Some(false));
        assert_eq!(
            readout(&h, &before).target,
            Some(ReadoutTarget {
                target: first,
                hit: Some(true),
                unit: "kg".into()
            })
        );
        assert_eq!(
            readout(&h, &after).target,
            Some(ReadoutTarget {
                target: second,
                hit: Some(false),
                unit: "kg".into()
            })
        );
    }

    #[test]
    fn an_archived_version_keeps_its_text_and_is_marked() {
        let h = habit(Cadence::Daily);
        let r = readout(&h, &done(per(Cadence::Daily, 11, 3), 2, None, None));
        assert_eq!(
            r.versions,
            vec![ReadoutVersion {
                text: "Old routine".into(),
                archived: true,
                log_value: false,
            }]
        );
    }

    #[test]
    fn weekly_and_monthly_readouts_carry_their_period() {
        let w = readout(
            &habit(Cadence::Weekly),
            &done(per(Cadence::Weekly, 11, 18), 1, None, None),
        );
        assert_eq!(w.period.start(), d(11, 16));
        let m = readout(
            &habit(Cadence::Monthly),
            &done(per(Cadence::Monthly, 10, 20), 1, None, None),
        );
        assert_eq!(m.period.start(), d(10, 1));
    }
}
