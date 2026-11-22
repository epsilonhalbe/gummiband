use chrono::NaiveDate;

use crate::{
    Cadence, Habit, HabitDraft, HabitId, Level, NewHabit, Period, PeriodState, Persistence,
    StorageError, VersionId, WINDOW_FUTURE, WINDOW_PAST,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The input breaks a rule; the message is fit to show the user.
    Invalid(String),
    /// A check-in or clear was refused; see [`CheckInError`].
    CheckIn(CheckInError),
    Storage(StorageError),
}

/// Why a check-in or clear was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckInError {
    UnknownHabit,
    /// The period is after the current one.
    Future,
    /// The period is before the habit was created.
    Gap,
    /// The period is not within 7 periods of the current one.
    OutsideWindow,
    UnknownVersion,
    /// The version belongs to a different level than the one chosen.
    VersionLevelMismatch,
    VersionArchived,
}

impl std::fmt::Display for CheckInError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            CheckInError::UnknownHabit => "That habit no longer exists.",
            CheckInError::Future => "You can't check in for the future.",
            CheckInError::Gap => "This habit didn't exist yet.",
            CheckInError::OutsideWindow => "That day is too far back to change.",
            CheckInError::UnknownVersion => "That version doesn't belong to this habit.",
            CheckInError::VersionLevelMismatch => "That version belongs to another level.",
            CheckInError::VersionArchived => "That version is archived.",
        })
    }
}

impl From<CheckInError> for Error {
    fn from(e: CheckInError) -> Self {
        Error::CheckIn(e)
    }
}

/// One period of one habit done at a level with one of that level's versions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CheckIn {
    pub habit: HabitId,
    pub period: Period,
    pub level: Level,
    pub version: VersionId,
}

impl From<StorageError> for Error {
    fn from(e: StorageError) -> Self {
        Error::Storage(e)
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Invalid(m) => f.write_str(m),
            Error::CheckIn(e) => e.fmt(f),
            Error::Storage(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for Error {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cell {
    pub period: Period,
    pub state: PeriodState,
    /// The version the check-in used, when the period is done.
    pub version: Option<VersionId>,
}

/// One habit with its 15 cells.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HabitWindow {
    pub habit: Habit,
    pub cells: Vec<Cell>,
}

/// The only thing the UI calls. `today` is always passed in.
pub struct Habits<P: Persistence> {
    store: P,
}

impl<P: Persistence> Habits<P> {
    pub fn new(store: P) -> Self {
        Habits { store }
    }

    /// Create a habit. It starts in the period containing `today`.
    pub async fn save_habit(&self, draft: HabitDraft, today: NaiveDate) -> Result<Habit, Error> {
        let title = draft.title.trim().to_string();
        if title.is_empty() {
            return Err(Error::Invalid("A habit needs a title.".into()));
        }
        let versions: Vec<(Level, String)> = draft
            .versions
            .into_iter()
            .map(|(l, t)| (l, t.trim().to_string()))
            .filter(|(_, t)| !t.is_empty())
            .collect();
        for level in Level::ALL {
            if !versions.iter().any(|(l, _)| *l == level) {
                return Err(Error::Invalid(format!(
                    "Add at least one {} version.",
                    level.as_str()
                )));
            }
        }
        let habit = NewHabit {
            title,
            cadence: draft.cadence,
            created: Period::containing(draft.cadence, today),
            versions,
        };
        Ok(self.store.insert_habit(habit).await?)
    }

    /// Every habit of `cadence` with the 15-period rolling window around `today`.
    pub async fn window(
        &self,
        cadence: Cadence,
        today: NaiveDate,
    ) -> Result<Vec<HabitWindow>, Error> {
        let current = Period::containing(cadence, today);
        let periods = Period::window(cadence, today);
        let check_ins = self.store.check_ins(cadence).await?;
        Ok(self
            .store
            .habits(cadence)
            .await?
            .into_iter()
            .map(|habit| {
                let cells = periods
                    .iter()
                    .map(|&period| {
                        let done = check_ins
                            .iter()
                            .find(|c| c.habit == habit.id && c.period == period);
                        let state = habit.state_with(period, current, done.map(|c| c.level));
                        Cell {
                            period,
                            state,
                            version: done
                                .filter(|_| matches!(state, PeriodState::Done(_)))
                                .map(|c| c.version),
                        }
                    })
                    .collect();
                HabitWindow { habit, cells }
            })
            .collect())
    }

    /// Log `period` as done at `level` with `version`, replacing any earlier
    /// check-in for that period.
    pub async fn check_in(
        &self,
        habit: HabitId,
        period: Period,
        level: Level,
        version: VersionId,
        today: NaiveDate,
    ) -> Result<CheckIn, Error> {
        let habit = self.editable(habit, period, today).await?;
        let v = habit
            .versions
            .iter()
            .find(|v| v.id == version)
            .ok_or(CheckInError::UnknownVersion)?;
        if v.level != level {
            return Err(CheckInError::VersionLevelMismatch.into());
        }
        if v.archived {
            return Err(CheckInError::VersionArchived.into());
        }
        let check_in = CheckIn {
            habit: habit.id,
            period,
            level,
            version,
        };
        self.store.set_check_in(check_in).await?;
        Ok(check_in)
    }

    /// Remove the check-in of `period`: it is missed again, or pending if current.
    pub async fn clear(
        &self,
        habit: HabitId,
        period: Period,
        today: NaiveDate,
    ) -> Result<(), Error> {
        let habit = self.editable(habit, period, today).await?;
        Ok(self.store.clear_check_in(habit.id, period).await?)
    }

    /// The habit, if `period` may be changed: inside the rolling window,
    /// not in the future, not before the habit was created.
    async fn editable(
        &self,
        habit: HabitId,
        period: Period,
        today: NaiveDate,
    ) -> Result<Habit, Error> {
        let habit = self
            .store
            .habit(habit)
            .await?
            .ok_or(CheckInError::UnknownHabit)?;
        let current = Period::containing(habit.cadence, today);
        if period.cadence() != habit.cadence
            || period < current.offset(-WINDOW_PAST)
            || period > current.offset(WINDOW_FUTURE)
        {
            return Err(CheckInError::OutsideWindow.into());
        }
        if period > current {
            return Err(CheckInError::Future.into());
        }
        if period < habit.created {
            return Err(CheckInError::Gap.into());
        }
        Ok(habit)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{MemoryPersistence, contract::draft};

    /// Memory store that reports every version as archived (archiving itself
    /// arrives with the versions slice).
    struct AllArchived(MemoryPersistence);

    impl Persistence for AllArchived {
        async fn insert_habit(&self, h: NewHabit) -> Result<Habit, StorageError> {
            self.0.insert_habit(h).await
        }
        async fn habits(&self, c: Cadence) -> Result<Vec<Habit>, StorageError> {
            self.0.habits(c).await
        }
        async fn habit(&self, id: HabitId) -> Result<Option<Habit>, StorageError> {
            let mut habit = self.0.habit(id).await?;
            for v in habit.iter_mut().flat_map(|h| h.versions.iter_mut()) {
                v.archived = true;
            }
            Ok(habit)
        }
        async fn set_check_in(&self, c: CheckIn) -> Result<(), StorageError> {
            self.0.set_check_in(c).await
        }
        async fn clear_check_in(&self, h: HabitId, p: Period) -> Result<(), StorageError> {
            self.0.clear_check_in(h, p).await
        }
        async fn check_ins(&self, c: Cadence) -> Result<Vec<CheckIn>, StorageError> {
            self.0.check_ins(c).await
        }
    }

    #[tokio::test]
    async fn archived_versions_cannot_be_chosen() {
        let today = NaiveDate::from_ymd_opt(2026, 11, 22).unwrap();
        let h = Habits::new(AllArchived(MemoryPersistence::default()));
        let habit = h.save_habit(draft("Read"), today).await.unwrap();
        let v = habit.versions[0].id;
        let period = Period::containing(Cadence::Daily, today);
        let r = h.check_in(habit.id, period, Level::Mini, v, today).await;
        assert_eq!(
            r.unwrap_err(),
            Error::CheckIn(CheckInError::VersionArchived)
        );
    }
}
