//! A `Persistence` wrapper that counts the calls made through it, and the
//! query-cost scenarios (#50) built on it: one refresh of the Habits or the
//! Overview screen must cost a fixed number of store calls, however many
//! habits and check-ins there are.

use std::future::Future;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use chrono::{Days, NaiveDate};

use crate::{
    ArchiveError, Cadence, CheckIn, Habit, HabitId, HabitUpdate, Habits, ImportError, Level,
    NewHabit, Period, Persistence, StatusChange, StorageError, VersionId,
};

/// Wraps a store and counts every call to it.
pub struct CountingPersistence<P> {
    inner: P,
    calls: Arc<AtomicUsize>,
}

/// A handle on the count of a [`CountingPersistence`], kept after the store
/// moves into [`Habits`].
#[derive(Clone)]
pub struct Calls(Arc<AtomicUsize>);

impl Calls {
    /// The calls made so far.
    pub fn get(&self) -> usize {
        self.0.load(Ordering::SeqCst)
    }

    /// The calls `run` makes.
    pub async fn during<T>(&self, run: impl Future<Output = T>) -> (usize, T) {
        let before = self.get();
        let out = run.await;
        (self.get() - before, out)
    }
}

impl<P: Persistence> CountingPersistence<P> {
    pub fn new(inner: P) -> (Self, Calls) {
        let calls = Arc::new(AtomicUsize::new(0));
        (
            CountingPersistence {
                inner,
                calls: calls.clone(),
            },
            Calls(calls),
        )
    }

    fn count(&self) {
        self.calls.fetch_add(1, Ordering::SeqCst);
    }
}

impl<P: Persistence> Persistence for CountingPersistence<P> {
    async fn insert_habit(&self, habit: NewHabit) -> Result<Habit, StorageError> {
        self.count();
        self.inner.insert_habit(habit).await
    }
    async fn import(
        &self,
        habits: Vec<Habit>,
        check_ins: Vec<CheckIn>,
    ) -> Result<Result<(), ImportError>, StorageError> {
        self.count();
        self.inner.import(habits, check_ins).await
    }
    async fn habits(&self, cadence: Cadence) -> Result<Vec<Habit>, StorageError> {
        self.count();
        self.inner.habits(cadence).await
    }
    async fn all_habits(&self) -> Result<Vec<Habit>, StorageError> {
        self.count();
        self.inner.all_habits().await
    }
    async fn habit(&self, id: HabitId) -> Result<Option<Habit>, StorageError> {
        self.count();
        self.inner.habit(id).await
    }
    async fn set_check_in(&self, check_in: CheckIn) -> Result<(), StorageError> {
        self.count();
        self.inner.set_check_in(check_in).await
    }
    async fn clear_check_in(&self, habit: HabitId, period: Period) -> Result<(), StorageError> {
        self.count();
        self.inner.clear_check_in(habit, period).await
    }
    async fn check_ins(&self, cadence: Cadence) -> Result<Vec<CheckIn>, StorageError> {
        self.count();
        self.inner.check_ins(cadence).await
    }
    async fn update_habit(&self, update: HabitUpdate) -> Result<Habit, StorageError> {
        self.count();
        self.inner.update_habit(update).await
    }
    async fn set_status_history(
        &self,
        habit: HabitId,
        history: Vec<StatusChange>,
    ) -> Result<Habit, StorageError> {
        self.count();
        self.inner.set_status_history(habit, history).await
    }
    async fn archive_version(
        &self,
        habit: HabitId,
        version: VersionId,
    ) -> Result<Result<Habit, ArchiveError>, StorageError> {
        self.count();
        self.inner.archive_version(habit, version).await
    }
}

/// Store `habits` daily habits created `days` days before `today`, each
/// checked in on every day but every seventh, straight through the store
/// (the facade only takes check-ins inside the window).
pub async fn seed<P: Persistence>(store: &P, habits: usize, days: u64, today: NaiveDate) {
    let first = today - Days::new(days);
    for n in 0..habits {
        let habit = store
            .insert_habit(NewHabit {
                title: format!("Habit {n}"),
                why: String::new(),
                what: String::new(),
                if_not: String::new(),
                cadence: Cadence::Daily,
                created: Period::containing(Cadence::Daily, first),
                tracker: None,
                targets: Vec::new(),
                log_value: None,
                versions: vec![
                    (Level::Mini, "a".into()),
                    (Level::Plus, "b".into()),
                    (Level::Elite, "c".into()),
                ],
            })
            .await
            .unwrap();
        let mini = habit.versions[0].id;
        // Habit n skips a different day of the week, so streaks differ.
        for d in (0..days).filter(|d| !(d + n as u64).is_multiple_of(7)) {
            store
                .set_check_in(CheckIn {
                    habit: habit.id,
                    period: Period::containing(Cadence::Daily, first + Days::new(d)),
                    level: Level::Mini,
                    versions: vec![mini],
                    value: None,
                })
                .await
                .unwrap();
        }
    }
}

/// The store calls of one refresh of each screen.
#[derive(Debug, PartialEq, Eq)]
pub struct Cost {
    /// The Habits screen: its window (cells and streaks) and its ended list.
    pub habits_screen: usize,
    /// The Overview: the history of every habit, streaks included.
    pub overview: usize,
}

/// Seed `fresh()` with `habits` habits and `days` days of check-ins, then
/// count the store calls of one refresh of each screen.
pub async fn cost<P, F, Fut>(fresh: F, habits: usize, days: u64) -> Cost
where
    P: Persistence,
    F: Fn() -> Fut,
    Fut: Future<Output = P>,
{
    let today = NaiveDate::from_ymd_opt(2026, 11, 22).unwrap();
    let store = fresh().await;
    seed(&store, habits, days, today).await;
    let (store, calls) = CountingPersistence::new(store);
    let h = Habits::new(store);
    let (habits_screen, windows) = calls
        .during(async {
            let windows = h.window(Cadence::Daily, today).await.unwrap();
            h.ended(Cadence::Daily).await.unwrap();
            windows
        })
        .await;
    assert_eq!(windows.len(), habits);
    let (overview, history) = calls.during(h.history(today)).await;
    let history = history.unwrap();
    assert_eq!(history.len(), habits);
    // The window's streaks are the ones the single-habit reading gives.
    for w in &windows {
        assert_eq!(w.streak, h.streak(w.habit.id, today).await.unwrap());
    }
    Cost {
        habits_screen,
        overview,
    }
}

/// Two years, the data set of #50.
pub const TWO_YEARS: u64 = 730;

/// The cost of a refresh does not grow with the number of habits: 5 habits
/// and 50 habits, each with `days` days of daily check-ins, cost the same.
pub async fn refresh_cost_is_constant_in_the_number_of_habits<P, F, Fut>(fresh: F, days: u64)
where
    P: Persistence,
    F: Fn() -> Fut,
    Fut: Future<Output = P>,
{
    let few = cost(&fresh, 5, days).await;
    let many = cost(&fresh, 50, days).await;
    assert_eq!(few, many);
    // Habits screen: check-ins and habits for the window, habits for the
    // ended list. Overview: every habit and the check-ins of each cadence.
    assert_eq!(
        many,
        Cost {
            habits_screen: 3,
            overview: 4
        }
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::MemoryPersistence;

    #[tokio::test]
    async fn memory_refresh_cost_is_constant_in_the_number_of_habits() {
        refresh_cost_is_constant_in_the_number_of_habits(
            || async { MemoryPersistence::default() },
            TWO_YEARS,
        )
        .await;
    }

    #[tokio::test]
    async fn calls_are_counted() {
        let (store, calls) = CountingPersistence::new(MemoryPersistence::default());
        let h = Habits::new(store);
        let today = NaiveDate::from_ymd_opt(2026, 11, 22).unwrap();
        h.window(Cadence::Daily, today).await.unwrap();
        assert_eq!(calls.get(), 2, "check-ins and habits");
    }
}
