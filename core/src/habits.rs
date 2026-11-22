use std::collections::HashMap;

use chrono::NaiveDate;

use crate::streak::streak;
use crate::{
    Cadence, FormError, FormField, Habit, HabitDraft, HabitEdit, HabitId, HabitUpdate, Level,
    NewHabit, Period, PeriodState, Persistence, Status, StatusChange, StorageError, Streak,
    VersionId, WINDOW_FUTURE, WINDOW_PAST,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The input breaks a rule; the message is fit to show the user.
    Invalid(String),
    /// A check-in or clear was refused; see [`CheckInError`].
    CheckIn(CheckInError),
    /// A form save broke one or more rules; every one is listed, in step order.
    Validation(Vec<FormError>),
    Storage(StorageError),
}

/// Why a check-in or clear was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckInError {
    UnknownHabit,
    /// The period is after the current one.
    Future,
    /// The habit was not active in the period: before it was created, or
    /// between an end and a reactivation.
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
            CheckInError::Gap => "This habit wasn't active then.",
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
            Error::Validation(errors) => {
                let messages: Vec<&str> = errors.iter().map(|e| e.message.as_str()).collect();
                f.write_str(&messages.join(" "))
            }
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

    /// Create a habit. It starts in the period containing `today`. All rule
    /// violations come back together as [`Error::Validation`].
    pub async fn save_habit(&self, draft: HabitDraft, today: NaiveDate) -> Result<Habit, Error> {
        let mut errors = Vec::new();
        let title = checked_title(&draft.title, &mut errors);
        if draft.cadence != Cadence::Daily {
            errors.push(FormError::new(
                FormField::Cadence,
                "Only daily habits are available yet.",
            ));
        }
        let versions: Vec<(Level, String)> = draft
            .versions
            .into_iter()
            .map(|(l, t)| (l, t.trim().to_string()))
            .filter(|(_, t)| !t.is_empty())
            .collect();
        for level in Level::ALL {
            if !versions.iter().any(|(l, _)| *l == level) {
                errors.push(missing_version(level));
            }
        }
        if !errors.is_empty() {
            errors.sort_by_key(|e| e.field.step());
            return Err(Error::Validation(errors));
        }
        let habit = NewHabit {
            title,
            why: draft.why.trim().to_string(),
            what: draft.what.trim().to_string(),
            if_not: draft.if_not.trim().to_string(),
            cadence: draft.cadence,
            created: Period::containing(draft.cadence, today),
            versions,
        };
        Ok(self.store.insert_habit(habit).await?)
    }

    /// Edit an existing habit. Text changes; versions keep their ids; the
    /// cadence cannot change. Versions the edit leaves out are untouched.
    pub async fn update_habit(&self, edit: HabitEdit) -> Result<Habit, Error> {
        let habit = self
            .store
            .habit(edit.id)
            .await?
            .ok_or_else(|| Error::Invalid("That habit no longer exists.".into()))?;
        let mut errors = Vec::new();
        let title = checked_title(&edit.title, &mut errors);
        if edit.cadence != habit.cadence {
            errors.push(FormError::new(
                FormField::Cadence,
                "The cadence of an existing habit cannot be changed.",
            ));
        }
        let mut edited: Vec<(VersionId, String)> = Vec::new();
        let mut added: Vec<(Level, String)> = Vec::new();
        for v in &edit.versions {
            let text = v.text.trim().to_string();
            match v.id {
                Some(id) => {
                    let known = habit
                        .versions
                        .iter()
                        .any(|e| e.id == id && e.level == v.level && !e.archived);
                    if !known {
                        return Err(Error::Invalid(
                            "That version does not belong to this habit.".into(),
                        ));
                    }
                    if text.is_empty() {
                        errors.push(FormError::new(
                            FormField::Versions(v.level),
                            format!("A {} version needs text.", v.level.as_str()),
                        ));
                    } else {
                        edited.push((id, text));
                    }
                }
                None if !text.is_empty() => added.push((v.level, text)),
                None => {}
            }
        }
        for level in Level::ALL {
            let untouched = habit.versions.iter().any(|e| {
                e.level == level && !e.archived && !edit.versions.iter().any(|v| v.id == Some(e.id))
            });
            let has_text = edited
                .iter()
                .any(|(id, _)| level_of(&habit, *id) == Some(level))
                || added.iter().any(|(l, _)| *l == level);
            let blank_existing = errors.iter().any(|e| e.field == FormField::Versions(level));
            if !untouched && !has_text && !blank_existing {
                errors.push(missing_version(level));
            }
        }
        if !errors.is_empty() {
            errors.sort_by_key(|e| e.field.step());
            return Err(Error::Validation(errors));
        }
        let update = HabitUpdate {
            id: habit.id,
            title,
            why: edit.why.trim().to_string(),
            what: edit.what.trim().to_string(),
            if_not: edit.if_not.trim().to_string(),
            edited,
            added,
        };
        Ok(self.store.update_habit(update).await?)
    }

    /// Set the status of a habit. It takes effect from the next period; the
    /// current one still accepts check-ins. Any status may follow any other,
    /// so ended habits can be reactivated. Setting the status the habit
    /// already has (or is about to have) changes nothing.
    pub async fn set_status(
        &self,
        habit: HabitId,
        status: Status,
        today: NaiveDate,
    ) -> Result<Habit, Error> {
        let habit = self
            .store
            .habit(habit)
            .await?
            .ok_or(CheckInError::UnknownHabit)?;
        let next = Period::containing(habit.cadence, today).offset(1);
        // A change decided earlier this period and not yet in force is replaced.
        let mut history: Vec<StatusChange> = habit
            .history
            .iter()
            .copied()
            .filter(|c| c.from < next)
            .collect();
        if history.last().map(|c| c.status) != Some(status) {
            history.push(StatusChange { status, from: next });
        }
        if history == habit.history {
            return Ok(habit);
        }
        Ok(self.store.set_status_history(habit.id, history).await?)
    }

    /// Habits of `cadence` that were achieved or abandoned, oldest first.
    pub async fn ended(&self, cadence: Cadence) -> Result<Vec<Habit>, Error> {
        Ok(self
            .store
            .habits(cadence)
            .await?
            .into_iter()
            .filter(|h| h.status().is_ended())
            .collect())
    }

    /// Every active habit of `cadence` with the 15-period rolling window around `today`.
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
            .filter(|h| !h.status().is_ended())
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

    /// The current streak of `habit` as of `today`, over its whole history.
    pub async fn streak(&self, habit: HabitId, today: NaiveDate) -> Result<Streak, Error> {
        let habit = self
            .store
            .habit(habit)
            .await?
            .ok_or(CheckInError::UnknownHabit)?;
        let current = Period::containing(habit.cadence, today);
        let check_ins = self.store.check_ins(habit.cadence).await?;
        let done: HashMap<Period, Level> = check_ins
            .iter()
            .filter(|c| c.habit == habit.id)
            .map(|c| (c.period, c.level))
            .collect();
        let states = std::iter::successors(Some(habit.created), |p| Some(p.offset(1)))
            .take_while(|p| *p <= current)
            .map(|p| habit.state_with(p, current, done.get(&p).copied()));
        Ok(streak(states))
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
        if !habit.is_active(period) {
            return Err(CheckInError::Gap.into());
        }
        Ok(habit)
    }
}

fn checked_title(raw: &str, errors: &mut Vec<FormError>) -> String {
    let title = raw.trim().to_string();
    if title.is_empty() {
        errors.push(FormError::new(FormField::Title, "A habit needs a title."));
    }
    title
}

fn missing_version(level: Level) -> FormError {
    FormError::new(
        FormField::Versions(level),
        format!("Add at least one {} version.", level.as_str()),
    )
}

fn level_of(habit: &Habit, id: VersionId) -> Option<Level> {
    habit.versions.iter().find(|v| v.id == id).map(|v| v.level)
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
        async fn update_habit(&self, u: HabitUpdate) -> Result<Habit, StorageError> {
            self.0.update_habit(u).await
        }
        async fn set_status_history(
            &self,
            h: HabitId,
            history: Vec<StatusChange>,
        ) -> Result<Habit, StorageError> {
            self.0.set_status_history(h, history).await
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
