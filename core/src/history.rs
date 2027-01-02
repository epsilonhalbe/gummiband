//! A habit's per-period history from creation to now: the one reading of
//! "done" and "missed" that the progress chart and the export share.

use chrono::NaiveDate;

use crate::{CheckIn, Habit, Period, PeriodState, Streak, VersionId, streak};

/// One finished period of a habit, or the current one once it is done.
#[derive(Debug, Clone, PartialEq)]
pub struct HistoryPoint {
    pub period: Period,
    /// Always `Done(_)` or `Missed`; gaps, pending and future periods are not points.
    pub state: PeriodState,
    /// The versions the check-in used; empty when missed.
    pub versions: Vec<VersionId>,
    pub value: Option<f64>,
    /// Whether `value` hit the target in effect then; `None` without either.
    pub hit: Option<bool>,
}

/// An active habit with its history, oldest period first.
#[derive(Debug, Clone, PartialEq)]
pub struct HabitHistory {
    pub habit: Habit,
    pub points: Vec<HistoryPoint>,
    pub streak: Streak,
}

/// The points of `habit` as of `today`. `check_in` looks up a period's check-in.
pub(crate) fn points<'a>(
    habit: &Habit,
    today: NaiveDate,
    check_in: impl Fn(Period) -> Option<&'a CheckIn>,
) -> Vec<HistoryPoint> {
    let current = Period::containing(habit.cadence, today);
    let mut out = Vec::new();
    let mut period = habit.created;
    while period <= current {
        let found = check_in(period);
        // The versions decide the level, so the two never disagree.
        let level = found.map(|c| {
            c.versions
                .iter()
                .find_map(|id| habit.versions.iter().find(|v| v.id == *id))
                .map_or(c.level, |v| v.level)
        });
        let state = habit.state_with(period, current, level);
        if matches!(state, PeriodState::Done(_) | PeriodState::Missed) {
            let done = found.filter(|_| matches!(state, PeriodState::Done(_)));
            out.push(HistoryPoint {
                period,
                state,
                versions: done.map(|c| c.versions.clone()).unwrap_or_default(),
                value: done.and_then(|c| c.value),
                hit: done
                    .and_then(|c| c.value)
                    .and_then(|v| habit.hit(period, v)),
            });
        }
        period = period.offset(1);
    }
    out
}

pub(crate) fn history_of(habit: Habit, points: Vec<HistoryPoint>) -> HabitHistory {
    let streak = streak(points.iter().map(|p| p.state));
    HabitHistory {
        habit,
        points,
        streak,
    }
}

#[cfg(test)]
mod tests {
    use crate::test_support::MemoryPersistence;
    use crate::*;
    use chrono::NaiveDate;

    fn d(m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, m, day).unwrap()
    }

    fn draft(title: &str, cadence: Cadence) -> HabitDraft {
        HabitDraft {
            title: title.into(),
            why: String::new(),
            what: String::new(),
            if_not: String::new(),
            cadence,
            tracker: None,
            target: None,
            versions: vec![
                (Level::Mini, "a".into()),
                (Level::Plus, "b".into()),
                (Level::Elite, "c".into()),
            ],
        }
    }

    fn version(h: &Habit, level: Level) -> VersionId {
        h.versions.iter().find(|v| v.level == level).unwrap().id
    }

    fn day(m: u32, n: u32) -> Period {
        Period::containing(Cadence::Daily, d(m, n))
    }

    #[tokio::test]
    async fn history_runs_from_creation_with_done_and_missed_periods() {
        let h = Habits::new(MemoryPersistence::default());
        let read = h
            .save_habit(draft("Read", Cadence::Daily), d(11, 10))
            .await
            .unwrap();
        let plus = version(&read, Level::Plus);
        h.check_in(read.id, day(11, 11), Level::Plus, plus, d(11, 11))
            .await
            .unwrap();
        // The 20th is current and pending: not a point.
        let all = h.history(d(11, 20)).await.unwrap();
        assert_eq!(all.len(), 1);
        let states: Vec<_> = all[0].points.iter().map(|p| p.state).collect();
        assert_eq!(states.len(), 10);
        assert_eq!(states[0], PeriodState::Missed);
        assert_eq!(states[1], PeriodState::Done(Level::Plus));
        assert!(states[2..].iter().all(|s| *s == PeriodState::Missed));
        assert_eq!(all[0].points[0].period.start(), d(11, 10));
    }

    #[tokio::test]
    async fn history_lists_active_habits_only_across_cadences() {
        let h = Habits::new(MemoryPersistence::default());
        let a = h
            .save_habit(draft("A", Cadence::Daily), d(11, 10))
            .await
            .unwrap();
        let w = h
            .save_habit(draft("W", Cadence::Weekly), d(11, 10))
            .await
            .unwrap();
        let old = h
            .save_habit(draft("Old", Cadence::Monthly), d(11, 10))
            .await
            .unwrap();
        h.set_status(old.id, Status::Abandoned, d(11, 10))
            .await
            .unwrap();
        let ids: Vec<_> = h
            .history(d(11, 12))
            .await
            .unwrap()
            .iter()
            .map(|x| x.habit.id)
            .collect();
        assert_eq!(ids, [a.id, w.id]);
    }

    #[tokio::test]
    async fn the_streak_and_version_come_with_the_points() {
        let h = Habits::new(MemoryPersistence::default());
        let read = h
            .save_habit(draft("Read", Cadence::Daily), d(11, 10))
            .await
            .unwrap();
        let mini = version(&read, Level::Mini);
        for n in [10, 11, 12] {
            h.check_in(read.id, day(11, n), Level::Mini, mini, d(11, n))
                .await
                .unwrap();
        }
        let all = h.history(d(11, 13)).await.unwrap();
        assert_eq!(
            all[0].streak,
            Streak {
                count: 3,
                at_risk: false,
                broken: false
            }
        );
        assert_eq!(all[0].points[2].versions, vec![mini]);
    }
}
