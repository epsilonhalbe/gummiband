//! A realistic data set for device QA, written through the public facade as
//! if the user had used the app day by day for [`SPAN_DAYS`] days.

use chrono::{Duration, NaiveDate};
use gummiband_core::{
    Cadence, Direction, Habit, HabitDraft, HabitEdit, Habits, Level, Period, Persistence, Status,
    TargetChange, TargetDraft, Tracker, VersionEdit,
};

/// How far back the seeded history reaches.
pub const SPAN_DAYS: i64 = 540;

#[derive(Debug)]
pub enum SeedError {
    /// The database already holds habits; seeding is for a fresh install.
    NotEmpty,
    Habits(gummiband_core::Error),
}

impl From<gummiband_core::Error> for SeedError {
    fn from(e: gummiband_core::Error) -> Self {
        SeedError::Habits(e)
    }
}

impl std::fmt::Display for SeedError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SeedError::NotEmpty => {
                f.write_str("The database already has habits; seed a fresh install.")
            }
            SeedError::Habits(e) => e.fmt(f),
        }
    }
}

/// What [`seed`] wrote.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Summary {
    pub habits: usize,
    pub check_ins: usize,
}

/// How often a check-in of a tracked habit logs the value (with the
/// log-value version) rather than picking another version without one.
const LOGGED_PERCENT: u64 = 60;

const CADENCES: [Cadence; 3] = [Cadence::Daily, Cadence::Weekly, Cadence::Monthly];

/// Something that happens to a habit on one day, `days` before today.
enum Event {
    Status(Status),
    /// A new target step from that period on.
    Target(f64),
    /// A new version of `level` replaces the one with text `old`, which is archived.
    Replace {
        level: Level,
        old: &'static str,
        new: &'static str,
    },
}

/// A tracker value drifting linearly from `from` (at creation) to `to`
/// (today), with up to `noise` either way.
struct Drift {
    from: f64,
    to: f64,
    noise: f64,
}

/// One seeded habit: how it was created, how often it was done, and what
/// happened to it on the way.
struct Plan {
    draft: HabitDraft,
    /// Days before today it was created.
    age: i64,
    /// Percentage of periods done outside lapses.
    rate: u64,
    /// Day ranges before today (`from` days ago to `to` days ago) with no check-ins.
    lapses: &'static [(i64, i64)],
    /// `(days ago, event)`, any order.
    events: Vec<(i64, Event)>,
    value: Option<Drift>,
}

fn draft(title: &str, cadence: Cadence, why: &str, [mini, plus, elite]: [&str; 3]) -> HabitDraft {
    HabitDraft {
        title: title.into(),
        why: why.into(),
        what: String::new(),
        if_not: String::new(),
        cadence,
        tracker: None,
        target: None,
        versions: vec![
            (Level::Mini, mini.into()),
            (Level::Plus, plus.into()),
            (Level::Elite, elite.into()),
        ],
    }
}

fn tracked(
    mut d: HabitDraft,
    name: &str,
    unit: &str,
    direction: Direction,
    target: f64,
) -> HabitDraft {
    d.tracker = Some(Tracker {
        name: name.into(),
        unit: unit.into(),
    });
    d.target = Some(TargetDraft {
        direction,
        value: Some(target),
    });
    d
}

/// The data set: every cadence, two target ladders (at least / at most), an
/// abandoned and an achieved habit, a reactivated one, an archived version.
fn plans() -> Vec<Plan> {
    vec![
        Plan {
            draft: draft(
                "Read",
                Cadence::Daily,
                "Finish the books I buy",
                ["1 page", "10 pages", "a chapter"],
            ),
            age: SPAN_DAYS,
            rate: 82,
            // A holiday without books, and a busy week.
            lapses: &[(95, 76), (31, 27)],
            events: vec![(
                200,
                Event::Replace {
                    level: Level::Mini,
                    old: "1 page",
                    new: "2 pages",
                },
            )],
            value: None,
        },
        Plan {
            draft: tracked(
                draft(
                    "Weigh in",
                    Cadence::Daily,
                    "Back to my hiking weight",
                    [
                        "step on the scale",
                        "scale + log meals",
                        "scale + no sweets",
                    ],
                ),
                "Weight",
                "kg",
                Direction::AtMost,
                84.0,
            ),
            age: 420,
            rate: 70,
            lapses: &[(60, 50)],
            events: vec![(300, Event::Target(81.0)), (150, Event::Target(79.0))],
            value: Some(Drift {
                from: 85.5,
                to: 78.0,
                noise: 1.2,
            }),
        },
        Plan {
            draft: draft(
                "Meditate",
                Cadence::Daily,
                "Calmer mornings",
                ["3 breaths", "10 minutes", "20 minutes"],
            ),
            age: 380,
            rate: 55,
            lapses: &[],
            events: vec![(120, Event::Status(Status::Abandoned))],
            value: None,
        },
        Plan {
            draft: tracked(
                draft(
                    "Long run",
                    Cadence::Weekly,
                    "Run a half marathon",
                    ["shoes on, 1 km", "an easy 5 km", "a long run"],
                ),
                "Distance",
                "km",
                Direction::AtLeast,
                5.0,
            ),
            age: SPAN_DAYS - 30,
            rate: 85,
            lapses: &[(230, 200)],
            events: vec![(330, Event::Target(8.0)), (120, Event::Target(12.0))],
            value: Some(Drift {
                from: 4.0,
                to: 14.0,
                noise: 2.5,
            }),
        },
        Plan {
            draft: draft(
                "Call parents",
                Cadence::Weekly,
                "Stay close",
                ["a message", "a call", "a visit"],
            ),
            age: 500,
            rate: 75,
            lapses: &[],
            events: vec![
                (260, Event::Status(Status::Abandoned)),
                (170, Event::Status(Status::Active)),
            ],
            value: None,
        },
        Plan {
            draft: draft(
                "Budget review",
                Cadence::Monthly,
                "Know where the money goes",
                ["check the balance", "sort the receipts", "full review"],
            ),
            age: SPAN_DAYS,
            rate: 80,
            lapses: &[],
            events: vec![],
            value: None,
        },
        Plan {
            draft: draft(
                "Declutter a room",
                Cadence::Monthly,
                "A flat that is easy to clean",
                ["one drawer", "one shelf", "a whole room"],
            ),
            age: 400,
            rate: 90,
            lapses: &[],
            events: vec![(60, Event::Status(Status::Achieved))],
            value: None,
        },
    ]
}

/// A small deterministic generator (xorshift64*), so every seed is the same.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Rng {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// Uniform in `0..n`.
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }

    /// Uniform in `-1.0..1.0`.
    fn signed_unit(&mut self) -> f64 {
        (self.below(2001) as f64 - 1000.0) / 1000.0
    }
}

/// Plus is the usual level; mini on a bad day, elite on a good one.
fn level(rng: &mut Rng) -> Level {
    match rng.below(100) {
        0..30 => Level::Mini,
        30..75 => Level::Plus,
        _ => Level::Elite,
    }
}

fn is_last_day(cadence: Cadence, day: NaiveDate) -> bool {
    Period::containing(cadence, day) != Period::containing(cadence, day + Duration::days(1))
}

/// Fill an empty database with the QA data set as of `today`. Every write
/// goes through the facade with the date it would have happened on, so the
/// data obeys the same rules as data entered by hand. Current periods stay
/// pending.
pub async fn seed<P: Persistence>(
    habits: &Habits<P>,
    today: NaiveDate,
) -> Result<Summary, SeedError> {
    for cadence in CADENCES {
        if !habits.window(cadence, today).await?.is_empty()
            || !habits.ended(cadence).await?.is_empty()
        {
            return Err(SeedError::NotEmpty);
        }
    }
    let plans = plans();
    let mut rngs: Vec<Rng> = (0..plans.len() as u64).map(Rng::new).collect();
    let mut stored: Vec<Option<Habit>> = vec![None; plans.len()];
    let mut check_ins = 0;
    for ago in (1..=SPAN_DAYS).rev() {
        let day = today - Duration::days(ago);
        for (i, plan) in plans.iter().enumerate() {
            if ago == plan.age {
                stored[i] = Some(habits.save_habit(plan.draft.clone(), day).await?);
            }
            let Some(habit) = stored[i].take() else {
                continue;
            };
            let mut habit = habit;
            for (_, event) in plan.events.iter().filter(|(d, _)| *d == ago) {
                habit = apply(habits, habit, event, day).await?;
            }
            let period = Period::containing(habit.cadence, day);
            let rng = &mut rngs[i];
            let roll = rng.below(100);
            let lapsed = plan
                .lapses
                .iter()
                .any(|&(from, to)| (to..=from).contains(&ago));
            if is_last_day(habit.cadence, day)
                && habit.is_active(period)
                && !lapsed
                && roll < plan.rate
            {
                let value = plan.value.as_ref().map(|d| {
                    let t = 1.0 - ago as f64 / plan.age as f64;
                    let v = d.from + (d.to - d.from) * t + d.noise * rng.signed_unit();
                    (v * 10.0).round() / 10.0
                });
                // Only the log-value version carries a value (#71): most
                // check-ins of a tracked habit log it, the rest pick a random
                // level and version without one.
                let log = habit.versions.iter().find(|v| v.log_value && !v.archived);
                let (level, version, value) = match (log, value) {
                    (Some(log), Some(value)) if rng.below(100) < LOGGED_PERCENT => {
                        (log.level, log.id, Some(value))
                    }
                    _ => {
                        let level = level(rng);
                        let versions: Vec<_> = habit
                            .versions
                            .iter()
                            .filter(|v| v.level == level && !v.archived && !v.log_value)
                            .collect();
                        match (versions.is_empty(), log, value) {
                            // A tracked mini may hold only the log-value version.
                            (true, Some(log), Some(value)) => (log.level, log.id, Some(value)),
                            _ => {
                                let i = rng.below(versions.len() as u64) as usize;
                                (level, versions[i].id, None)
                            }
                        }
                    }
                };
                habits
                    .check_in_valued(habit.id, period, level, version, value, day)
                    .await?;
                check_ins += 1;
            }
            stored[i] = Some(habit);
        }
    }
    Ok(Summary {
        habits: stored.iter().flatten().count(),
        check_ins,
    })
}

async fn apply<P: Persistence>(
    habits: &Habits<P>,
    habit: Habit,
    event: &Event,
    day: NaiveDate,
) -> Result<Habit, SeedError> {
    Ok(match *event {
        Event::Status(status) => habits.set_status(habit.id, status, day).await?,
        Event::Target(value) => {
            let mut edit = HabitEdit::from_habit(&habit);
            let direction = habit
                .targets
                .last()
                .map_or(Direction::AtLeast, |t| t.direction);
            edit.target = TargetChange::Set(TargetDraft {
                direction,
                value: Some(value),
            });
            habits.update_habit(edit, day).await?
        }
        Event::Replace { level, old, new } => {
            let mut edit = HabitEdit::from_habit(&habit);
            edit.versions.push(VersionEdit {
                id: None,
                level,
                text: new.into(),
            });
            let habit = habits.update_habit(edit, day).await?;
            let old = habit
                .versions
                .iter()
                .find(|v| v.level == level && v.text == old && !v.archived)
                .map(|v| v.id);
            match old {
                Some(id) => habits.archive_version(habit.id, id).await?,
                None => habit,
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{SqlitePersistence, open_memory};
    use gummiband_core::{
        Cadence, Direction, HabitHistory, HistoryPoint, Level, Period, PeriodState, Status,
    };

    fn today() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, 6).unwrap()
    }

    /// The schedule holds whatever day it is seeded on (a leap day, the
    /// first of a year), e.g. with a QA clock offset.
    #[tokio::test]
    async fn seeds_on_awkward_dates() {
        for date in [(2028, 2, 29), (2027, 1, 1)] {
            let (y, m, d) = date;
            let today = NaiveDate::from_ymd_opt(y, m, d).unwrap();
            let h = Habits::new(SqlitePersistence::new(open_memory().await.unwrap()));
            let summary = seed(&h, today).await.unwrap();
            assert_eq!(summary.habits, 7, "{today}");
        }
    }

    /// Seeding walks 540 days through the facade, so one seeded database
    /// serves every check (the refusal comes last: it must not write).
    #[tokio::test]
    async fn seeds_the_qa_data_set_on_a_fresh_database() {
        let h = Habits::new(SqlitePersistence::new(open_memory().await.unwrap()));
        let summary = seed(&h, today()).await.unwrap();
        every_cadence_has_active_habits(&h).await;
        history_spans_one_to_two_years_with_misses(&h).await;
        a_tracked_habit_has_a_target_ladder_and_values(&h).await;
        one_habit_ended_and_one_reactivated(&h).await;
        an_archived_version_is_kept_in_history(&h).await;
        the_summary_counts_what_was_written(&h, summary).await;
        a_second_seed_is_refused(&h).await;
        the_summary_counts_what_was_written(&h, summary).await;
    }

    async fn history(h: &Habits<SqlitePersistence>) -> Vec<HabitHistory> {
        h.history(today()).await.unwrap()
    }

    fn by_title<'a>(list: &'a [HabitHistory], title: &str) -> &'a HabitHistory {
        list.iter()
            .find(|x| x.habit.title == title)
            .unwrap_or_else(|| panic!("no active habit {title}"))
    }

    async fn every_cadence_has_active_habits(h: &Habits<SqlitePersistence>) {
        for cadence in [Cadence::Daily, Cadence::Weekly, Cadence::Monthly] {
            let w = h.window(cadence, today()).await.unwrap();
            assert!(!w.is_empty(), "no active {cadence:?} habit");
        }
    }

    async fn history_spans_one_to_two_years_with_misses(h: &Habits<SqlitePersistence>) {
        let list = history(h).await;
        let first = list.iter().map(|x| x.habit.created.start()).min().unwrap();
        let span = (today() - first).num_days();
        assert!((365..=730).contains(&span), "span {span} days");
        let points = list.iter().flat_map(|x| x.points.iter());
        let (done, missed): (Vec<&HistoryPoint>, Vec<&HistoryPoint>) =
            points.partition(|p| matches!(p.state, PeriodState::Done(_)));
        assert!(done.len() > 400, "{} done", done.len());
        assert!(!missed.is_empty());
        // Misses come in a run too (a holiday), not only scattered.
        let daily = by_title(&list, "Read");
        let longest = daily
            .points
            .split(|p| p.state != PeriodState::Missed)
            .map(<[_]>::len)
            .max()
            .unwrap();
        assert!(longest >= 7, "longest miss run {longest}");
        // Every level shows up.
        for level in Level::ALL {
            assert!(done.iter().any(|p| p.state == PeriodState::Done(level)));
        }
    }

    async fn a_tracked_habit_has_a_target_ladder_and_values(h: &Habits<SqlitePersistence>) {
        let list = history(h).await;
        let tracked: Vec<_> = list.iter().filter(|x| x.habit.targets.len() >= 3).collect();
        assert!(!tracked.is_empty(), "no habit with a 3-step ladder");
        for x in &tracked {
            assert!(x.habit.tracker.is_some());
            let values = x.points.iter().filter(|p| p.value.is_some()).count();
            assert!(values > 20, "{}: {values} values", x.habit.title);
            assert!(x.points.iter().any(|p| p.hit == Some(true)));
            assert!(x.points.iter().any(|p| p.hit == Some(false)));
        }
        let directions: Vec<Direction> = tracked
            .iter()
            .map(|x| x.habit.targets[0].direction)
            .collect();
        assert!(directions.contains(&Direction::AtLeast));
        assert!(directions.contains(&Direction::AtMost));
    }

    async fn one_habit_ended_and_one_reactivated(h: &Habits<SqlitePersistence>) {
        let mut ended = Vec::new();
        for cadence in [Cadence::Daily, Cadence::Weekly, Cadence::Monthly] {
            ended.extend(h.ended(cadence).await.unwrap());
        }
        assert!(ended.iter().any(|x| x.status() == Status::Abandoned));
        assert!(ended.iter().any(|x| x.status() == Status::Achieved));
        let list = history(h).await;
        let back = list
            .iter()
            .find(|x| x.habit.history.iter().any(|c| c.status.is_ended()))
            .expect("a reactivated habit");
        assert_eq!(back.habit.status(), Status::Active);
        let current = Period::containing(back.habit.cadence, today());
        let mut p = back.habit.created;
        let mut gaps = 0;
        while p <= current {
            gaps += usize::from(!back.habit.is_active(p));
            p = p.offset(1);
        }
        assert!(gaps > 0, "the ended stretch shows as a gap");
    }

    async fn an_archived_version_is_kept_in_history(h: &Habits<SqlitePersistence>) {
        let list = history(h).await;
        let (habit, archived) = list
            .iter()
            .find_map(|x| {
                x.habit
                    .versions
                    .iter()
                    .find(|v| v.archived)
                    .map(|v| (x, v.id))
            })
            .expect("an archived version");
        assert!(
            habit.points.iter().any(|p| p.versions.contains(&archived)),
            "check-ins still use the archived version"
        );
    }

    async fn a_second_seed_is_refused(h: &Habits<SqlitePersistence>) {
        assert!(matches!(seed(h, today()).await, Err(SeedError::NotEmpty)));
    }

    async fn the_summary_counts_what_was_written(h: &Habits<SqlitePersistence>, summary: Summary) {
        let mut habits = 0;
        for cadence in [Cadence::Daily, Cadence::Weekly, Cadence::Monthly] {
            habits += h.window(cadence, today()).await.unwrap().len();
            habits += h.ended(cadence).await.unwrap().len();
        }
        assert_eq!(summary.habits, habits);
        assert!(summary.check_ins > 400);
    }
}
