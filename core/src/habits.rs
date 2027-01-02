use std::collections::HashMap;

use chrono::NaiveDate;

use crate::history::{self, HabitHistory};
use crate::streak::streak;
use crate::target::latest_removable;
use crate::{
    Cadence, Direction, FormError, FormField, FormRule, Habit, HabitDraft, HabitEdit, HabitId,
    HabitUpdate, ImportError, Level, LogValueChange, NewHabit, Period, PeriodState, Persistence,
    Status, StatusChange, StorageError, Streak, Target, TargetChange, TargetDraft, Tracker,
    VersionId, WINDOW_FUTURE, WINDOW_PAST, log_value_text,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The input breaks a rule; the message is fit to show the user.
    Invalid(String),
    /// A check-in or clear was refused; see [`CheckInError`].
    CheckIn(CheckInError),
    /// Archiving a version was refused; see [`ArchiveError`].
    Archive(ArchiveError),
    /// A form save broke one or more rules; every one is listed, in step order.
    Validation(Vec<FormError>),
    /// A tracker change was refused; see [`TrackerError`].
    Tracker(TrackerError),
    /// A target removal was refused; see [`TargetError`].
    Target(TargetError),
    Import(Vec<ImportError>),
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
    /// The habit is achieved or abandoned from this period on.
    Ended,
    /// The period is not within 7 periods of the current one.
    OutsideWindow,
    UnknownVersion,
    /// The version belongs to a different level than the one chosen.
    VersionLevelMismatch,
    VersionArchived,
    /// A value was given for a habit without a tracker.
    NoTracker,
    /// The value is not a finite number.
    InvalidValue,
    /// The log-value version was picked without a value: the value is the check-in.
    ValueRequired,
    /// A value was given with a version other than the log-value version:
    /// only logging the value records one.
    ValueOnlyWithLogValue,
}

/// Why removing the latest target step was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetError {
    /// The tracker has no target to remove.
    NothingToRemove,
    /// The latest step started in an earlier period; removing it would change
    /// how past values were judged. Set a new target instead.
    StepLocked,
}

impl std::fmt::Display for TargetError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            TargetError::NothingToRemove => "There is no target to remove.",
            TargetError::StepLocked => {
                "This target started in an earlier period and can't be removed; set a new one instead."
            }
        })
    }
}

impl From<TargetError> for Error {
    fn from(e: TargetError) -> Self {
        Error::Target(e)
    }
}

/// Why a tracker change was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackerError {
    /// Values exist, so the unit stays as it is.
    UnitLocked,
    /// Values exist, so the tracker cannot be removed (v1 rule: removing it
    /// would orphan them; clear the check-ins first).
    HasValues,
}

impl std::fmt::Display for TrackerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            TrackerError::UnitLocked => "The unit can't change once a value is recorded.",
            TrackerError::HasValues => "A tracker with recorded values can't be removed.",
        })
    }
}

impl From<TrackerError> for Error {
    fn from(e: TrackerError) -> Self {
        Error::Tracker(e)
    }
}

impl std::fmt::Display for CheckInError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            CheckInError::UnknownHabit => "That habit no longer exists.",
            CheckInError::Future => "You can't check in for the future.",
            CheckInError::Gap => "This habit wasn't active then.",
            CheckInError::Ended => "This habit has ended: reactivate it to check in.",
            CheckInError::OutsideWindow => "That day is too far back to change.",
            CheckInError::UnknownVersion => "That version doesn't belong to this habit.",
            CheckInError::VersionLevelMismatch => "That version belongs to another level.",
            CheckInError::VersionArchived => "That version is archived.",
            CheckInError::NoTracker => "This habit has no tracker to record a value in.",
            CheckInError::InvalidValue => "The value must be a number.",
            CheckInError::ValueRequired => "Enter the value: logging it is the check-in.",
            CheckInError::ValueOnlyWithLogValue => "Only the log-value version records a value.",
        })
    }
}

/// Why archiving a version was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArchiveError {
    UnknownHabit,
    /// The version is not one of this habit's.
    UnknownVersion,
    /// It is the only active version of its level.
    LastActive(Level),
    /// It is the log-value version, which stays while the habit has a tracker.
    LogValue,
}

impl std::fmt::Display for ArchiveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ArchiveError::UnknownHabit => f.write_str("That habit no longer exists."),
            ArchiveError::UnknownVersion => {
                f.write_str("That version doesn't belong to this habit.")
            }
            ArchiveError::LastActive(level) => write!(
                f,
                "A {} version is needed: add another before deleting this one.",
                level.as_str()
            ),
            ArchiveError::LogValue => f.write_str(
                "This version logs the tracked value and stays while the habit has a tracker.",
            ),
        }
    }
}

impl From<ArchiveError> for Error {
    fn from(e: ArchiveError) -> Self {
        Error::Archive(e)
    }
}

impl From<CheckInError> for Error {
    fn from(e: CheckInError) -> Self {
        Error::CheckIn(e)
    }
}

/// One period of one habit done at a level with one or more of that level's
/// versions (#97). The level alone decides what counts: one mini or thirty are
/// both a mini.
#[derive(Debug, Clone, PartialEq)]
pub struct CheckIn {
    pub habit: HabitId,
    pub period: Period,
    pub level: Level,
    /// At least one, all of `level`, in the order of the habit's versions.
    pub versions: Vec<VersionId>,
    /// The tracker value recorded with this check-in. `f64`: values are
    /// user-typed decimals that are only displayed and compared, never summed.
    pub value: Option<f64>,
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
            Error::Archive(e) => e.fmt(f),
            Error::Tracker(e) => e.fmt(f),
            Error::Target(e) => e.fmt(f),
            Error::Import(errors) => f.write_str(&crate::import::report(errors)),
            Error::Validation(errors) => {
                let messages: Vec<String> = errors.iter().map(FormError::to_string).collect();
                f.write_str(&messages.join(" "))
            }
            Error::Storage(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for Error {}

#[derive(Debug, Clone, PartialEq)]
pub struct Cell {
    pub period: Period,
    pub state: PeriodState,
    /// The versions the check-in used, when the period is done (else empty).
    pub versions: Vec<VersionId>,
    /// The value recorded with the check-in, when the period is done.
    pub value: Option<f64>,
    /// The target in effect for this period, if the habit has one by then.
    pub target: Option<Target>,
    /// Whether the recorded value hit `target`; `None` without a value or target.
    pub hit: Option<bool>,
}

/// One habit with its 15 cells and its streak over the whole history.
#[derive(Debug, Clone, PartialEq)]
pub struct HabitWindow {
    pub habit: Habit,
    pub cells: Vec<Cell>,
    /// The same streak [`Habits::streak`] gives, read in the same pass.
    pub streak: Streak,
}

/// Check-ins by habit and period, so each lookup is constant time.
fn by_period(check_ins: &[CheckIn]) -> HashMap<(HabitId, Period), &CheckIn> {
    check_ins.iter().map(|c| ((c.habit, c.period), c)).collect()
}

/// The streak of `habit` as of `today`: the same reading of done and missed
/// as the chart and the export.
fn streak_of(
    habit: &Habit,
    today: NaiveDate,
    done: &HashMap<(HabitId, Period), &CheckIn>,
) -> Streak {
    let points = history::points(habit, today, |p| done.get(&(habit.id, p)).copied());
    streak(points.iter().map(|p| p.state))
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
        let tracker = checked_tracker(draft.tracker, &mut errors);
        let created = Period::containing(draft.cadence, today);
        let targets = match draft.target {
            Some(t) => checked_target(t, tracker.is_some(), &mut errors)
                .map(|(direction, value)| Target {
                    direction,
                    value,
                    from: created,
                })
                .into_iter()
                .collect(),
            None => Vec::new(),
        };
        let versions: Vec<(Level, String)> = draft
            .versions
            .into_iter()
            .map(|(l, t)| (l, t.trim().to_string()))
            .filter(|(_, t)| !t.is_empty())
            .collect();
        for level in Level::ALL {
            // A tracker brings the log-value version, which fills the mini level.
            let logged = level == Level::Mini && tracker.is_some();
            if !logged && !versions.iter().any(|(l, _)| *l == level) {
                errors.push(missing_version(level));
            }
        }
        if !errors.is_empty() {
            errors.sort_by_key(|e| e.field.step());
            return Err(Error::Validation(errors));
        }
        let log_value = tracker.as_ref().map(|t| log_value_text(&t.name));
        let habit = NewHabit {
            log_value,
            title,
            why: draft.why.trim().to_string(),
            what: draft.what.trim().to_string(),
            if_not: draft.if_not.trim().to_string(),
            cadence: draft.cadence,
            created,
            tracker,
            targets,
            versions,
        };
        Ok(self.store.insert_habit(habit).await?)
    }

    /// Edit an existing habit. Text changes; versions keep their ids; the
    /// cadence cannot change. Versions the edit leaves out are untouched.
    pub async fn update_habit(&self, edit: HabitEdit, today: NaiveDate) -> Result<Habit, Error> {
        let habit = self
            .store
            .habit(edit.id)
            .await?
            .ok_or_else(|| Error::Invalid("That habit no longer exists.".into()))?;
        let mut errors = Vec::new();
        let title = checked_title(&edit.title, &mut errors);
        let tracker = checked_tracker(edit.tracker, &mut errors);
        if edit.cadence != habit.cadence {
            errors.push(FormError::new(FormField::Cadence, FormRule::CadenceFixed));
        }
        let mut edited: Vec<(VersionId, String)> = Vec::new();
        let mut added: Vec<(Level, String)> = Vec::new();
        let log = habit.versions.iter().find(|v| v.log_value);
        for v in &edit.versions {
            let text = v.text.trim().to_string();
            // The log-value version follows the tracker: sent unchanged it is
            // ignored, any other text is refused.
            if let Some(log) = log.filter(|l| v.id == Some(l.id)) {
                if text != log.text {
                    return Err(Error::Invalid(
                        "The log version follows the tracker name and can't be edited.".into(),
                    ));
                }
                continue;
            }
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
                            FormRule::VersionNeedsText,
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
                e.level == level
                    && !e.archived
                    && !e.log_value
                    && !edit.versions.iter().any(|v| v.id == Some(e.id))
            });
            // The log-value version fills the mini level while there is a tracker.
            let logged = level == Level::Mini && tracker.is_some();
            let has_text = edited
                .iter()
                .any(|(id, _)| level_of(&habit, *id) == Some(level))
                || added.iter().any(|(l, _)| *l == level);
            let blank_existing = errors.iter().any(|e| e.field == FormField::Versions(level));
            if !untouched && !has_text && !blank_existing && !logged {
                errors.push(missing_version(level));
            }
        }
        // A new target is validated in the same pass, so every error is listed.
        let new_target = match &edit.target {
            TargetChange::Set(draft) => checked_target(*draft, tracker.is_some(), &mut errors),
            _ => None,
        };
        if !errors.is_empty() {
            errors.sort_by_key(|e| e.field.step());
            return Err(Error::Validation(errors));
        }
        if tracker != habit.tracker && habit.tracker.is_some() && self.has_values(&habit).await? {
            match &tracker {
                None => return Err(TrackerError::HasValues.into()),
                Some(t) if Some(&t.unit) != habit.tracker.as_ref().map(|o| &o.unit) => {
                    return Err(TrackerError::UnitLocked.into());
                }
                Some(_) => {}
            }
        }
        let mut targets = habit.targets.clone();
        if tracker.is_none() {
            targets.clear();
        }
        let current = Period::containing(habit.cadence, today);
        match edit.target {
            TargetChange::Keep => {}
            TargetChange::Remove => {
                if targets.is_empty() {
                    return Err(TargetError::NothingToRemove.into());
                }
                // Past hit markers never change: only a step that starts in
                // the current period may go.
                if !latest_removable(&targets, current) {
                    return Err(TargetError::StepLocked.into());
                }
                targets.pop();
            }
            TargetChange::Set(_) => {
                let (direction, value) = new_target.expect("validated above");
                // At most one step starts in a period: the latest is replaced.
                if targets.last().is_some_and(|t| t.from >= current) {
                    targets.pop();
                }
                targets.push(Target {
                    direction,
                    value,
                    from: current,
                });
            }
        }
        let log_value = match (&tracker, log) {
            (Some(t), log) => {
                let text = log_value_text(&t.name);
                match log {
                    None => LogValueChange::Add(text),
                    Some(l) => {
                        if l.text != text {
                            edited.push((l.id, text));
                        }
                        if l.archived {
                            LogValueChange::Restore(l.id)
                        } else {
                            LogValueChange::Keep
                        }
                    }
                }
            }
            (None, Some(l)) if !l.archived => LogValueChange::Archive(l.id),
            (None, _) => LogValueChange::Keep,
        };
        let update = HabitUpdate {
            log_value,
            id: habit.id,
            title,
            tracker,
            targets,
            why: edit.why.trim().to_string(),
            what: edit.what.trim().to_string(),
            if_not: edit.if_not.trim().to_string(),
            edited,
            added,
        };
        Ok(self.store.update_habit(update).await?)
    }

    /// Archive a version: it stays in history but can no longer be chosen.
    /// The last active version of a level cannot be archived. Archiving an
    /// already archived version changes nothing.
    pub async fn archive_version(
        &self,
        habit: HabitId,
        version: VersionId,
    ) -> Result<Habit, Error> {
        let habit = self
            .store
            .habit(habit)
            .await?
            .ok_or(ArchiveError::UnknownHabit)?;
        let v = habit
            .versions
            .iter()
            .find(|v| v.id == version)
            .ok_or(ArchiveError::UnknownVersion)?;
        if v.archived {
            return Ok(habit);
        }
        if v.log_value && habit.tracker.is_some() {
            return Err(ArchiveError::LogValue.into());
        }
        // The last-active guard runs inside the store, atomically with the update.
        Ok(self.store.archive_version(habit.id, version).await??)
    }

    /// Set the status of a habit. It takes effect immediately: from the
    /// current period on, an ended habit takes no check-ins, and a
    /// reactivated one takes them again. The periods in between stay gaps.
    /// Any status may follow any other. Setting the status the habit already
    /// has changes nothing; changing it twice in one period keeps the last.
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
        let current = Period::containing(habit.cadence, today);
        // A change made earlier in this period is replaced (an undo leaves no
        // gap); the creation entry always stays.
        let mut history: Vec<StatusChange> = habit
            .history
            .iter()
            .copied()
            .enumerate()
            .filter(|(i, c)| *i == 0 || c.from < current)
            .map(|(_, c)| c)
            .collect();
        if history.last().map(|c| c.status) != Some(status) {
            history.push(StatusChange {
                status,
                from: current,
            });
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

    /// Every active habit of `cadence` with the 15-period rolling window
    /// around `today` and its streak. Two store calls, however many habits.
    pub async fn window(
        &self,
        cadence: Cadence,
        today: NaiveDate,
    ) -> Result<Vec<HabitWindow>, Error> {
        let current = Period::containing(cadence, today);
        let periods = Period::window(cadence, today);
        let check_ins = self.store.check_ins(cadence).await?;
        let by_period = by_period(&check_ins);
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
                        let done = by_period.get(&(habit.id, period)).copied();
                        let state = habit.state_with(period, current, done.map(|c| c.level));
                        Cell {
                            period,
                            state,
                            versions: done
                                .filter(|_| matches!(state, PeriodState::Done(_)))
                                .map(|c| c.versions.clone())
                                .unwrap_or_default(),
                            value: done
                                .filter(|_| matches!(state, PeriodState::Done(_)))
                                .and_then(|c| c.value),
                            target: habit.target_in(period),
                            hit: done
                                .filter(|_| matches!(state, PeriodState::Done(_)))
                                .and_then(|c| c.value)
                                .and_then(|v| habit.hit(period, v)),
                        }
                    })
                    .collect();
                let streak = streak_of(&habit, today, &by_period);
                HabitWindow {
                    habit,
                    cells,
                    streak,
                }
            })
            .collect())
    }

    /// The whole history as the JSON export document (PRD section 5).
    pub async fn export(&self, today: NaiveDate, app_version: &str) -> Result<String, Error> {
        let habits = self.store.all_habits().await?;
        let mut check_ins = Vec::new();
        for cadence in [Cadence::Daily, Cadence::Weekly, Cadence::Monthly] {
            check_ins.extend(self.store.check_ins(cadence).await?);
        }
        Ok(crate::export_json(today, app_version, &habits, &check_ins))
    }

    /// Restore an export document (PRD section 5) into an empty database, all
    /// or nothing; returns how many habits came back.
    pub async fn import(&self, json: &str) -> Result<usize, Error> {
        let import = crate::parse_export(json).map_err(Error::Import)?;
        let count = import.habits.len();
        self.store
            .import(import.habits, import.check_ins)
            .await?
            .map_err(|e| Error::Import(vec![e]))?;
        Ok(count)
    }

    /// Every active habit (oldest first) with its done and missed periods from
    /// creation to `today`, for the progress chart.
    pub async fn history(&self, today: NaiveDate) -> Result<Vec<HabitHistory>, Error> {
        let habits = self.store.all_habits().await?;
        let mut check_ins = Vec::new();
        for cadence in [Cadence::Daily, Cadence::Weekly, Cadence::Monthly] {
            check_ins.extend(self.store.check_ins(cadence).await?);
        }
        let done = by_period(&check_ins);
        Ok(habits
            .into_iter()
            .filter(|h| !h.status().is_ended())
            .map(|habit| {
                let pts = history::points(&habit, today, |p| done.get(&(habit.id, p)).copied());
                history::history_of(habit, pts)
            })
            .collect())
    }

    /// The current streak of `habit` as of `today`, over its whole history.
    /// [`Habits::window`] gives every habit's streak at once.
    pub async fn streak(&self, habit: HabitId, today: NaiveDate) -> Result<Streak, Error> {
        let habit = self
            .store
            .habit(habit)
            .await?
            .ok_or(CheckInError::UnknownHabit)?;
        let check_ins = self.store.check_ins(habit.cadence).await?;
        Ok(streak_of(&habit, today, &by_period(&check_ins)))
    }

    /// Whether any check-in of `habit` carries a value, which locks the unit.
    pub async fn unit_locked(&self, habit: HabitId) -> Result<bool, Error> {
        let habit = self
            .store
            .habit(habit)
            .await?
            .ok_or(CheckInError::UnknownHabit)?;
        self.has_values(&habit).await
    }

    async fn has_values(&self, habit: &Habit) -> Result<bool, Error> {
        Ok(self
            .store
            .check_ins(habit.cadence)
            .await?
            .iter()
            .any(|c| c.habit == habit.id && c.value.is_some()))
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
        self.check_in_valued(habit, period, level, version, None, today)
            .await
    }

    /// Like [`Habits::check_in`], also recording the tracker `value`. Logging
    /// again replaces the value; `None` drops it. Only habits with a tracker
    /// take a value, it must be finite, and only the log-value version
    /// carries one (#71).
    pub async fn check_in_valued(
        &self,
        habit: HabitId,
        period: Period,
        level: Level,
        version: VersionId,
        value: Option<f64>,
        today: NaiveDate,
    ) -> Result<CheckIn, Error> {
        self.check_in_versions(habit, period, level, &[version], value, today)
            .await
    }

    /// Log `period` as done at `level` with several of that level's versions
    /// at once (#97), replacing any earlier check-in for that period. Every
    /// version must be one of the habit's at `level`; a repeated one counts
    /// once, and they are stored in the order of the habit's versions. An
    /// archived version can only stay where the stored check-in already has
    /// it. The `value` goes with the log-value version: required when it is
    /// among `versions`, refused when it is not.
    pub async fn check_in_versions(
        &self,
        habit: HabitId,
        period: Period,
        level: Level,
        versions: &[VersionId],
        value: Option<f64>,
        today: NaiveDate,
    ) -> Result<CheckIn, Error> {
        let habit = self.editable(habit, period, today).await?;
        if versions.is_empty() {
            return Err(CheckInError::UnknownVersion.into());
        }
        let mut chosen = Vec::new();
        for id in versions {
            let v = habit
                .versions
                .iter()
                .find(|v| v.id == *id)
                .ok_or(CheckInError::UnknownVersion)?;
            if v.level != level {
                return Err(CheckInError::VersionLevelMismatch.into());
            }
            chosen.push(v);
        }
        chosen.sort_by_key(|c| habit.versions.iter().position(|v| v.id == c.id));
        chosen.dedup_by_key(|v| v.id);
        // An archived version cannot be newly chosen, but the check-in that
        // already uses it may be corrected (value, same versions).
        let stored: Vec<VersionId> = self
            .store
            .check_ins(habit.cadence)
            .await?
            .into_iter()
            .find(|c| c.habit == habit.id && c.period == period)
            .map(|c| c.versions)
            .unwrap_or_default();
        if chosen.iter().any(|v| v.archived && !stored.contains(&v.id)) {
            return Err(CheckInError::VersionArchived.into());
        }
        let logs = chosen.iter().any(|v| v.log_value);
        // Picking the log-value version means logging the value.
        if logs && value.is_none() {
            return Err(CheckInError::ValueRequired.into());
        }
        if let Some(value) = value {
            if habit.tracker.is_none() {
                return Err(CheckInError::NoTracker.into());
            }
            if !value.is_finite() {
                return Err(CheckInError::InvalidValue.into());
            }
            if !logs {
                return Err(CheckInError::ValueOnlyWithLogValue.into());
            }
        }
        let check_in = CheckIn {
            habit: habit.id,
            period,
            level,
            versions: chosen.iter().map(|v| v.id).collect(),
            value,
        };
        self.store.set_check_in(check_in.clone()).await?;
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
            return Err(match habit.ended_from() {
                Some(from) if period >= from => CheckInError::Ended,
                _ => CheckInError::Gap,
            }
            .into());
        }
        Ok(habit)
    }
}

fn checked_title(raw: &str, errors: &mut Vec<FormError>) -> String {
    let title = raw.trim().to_string();
    if title.is_empty() {
        errors.push(FormError::new(FormField::Title, FormRule::TitleMissing));
    }
    title
}

/// Trimmed tracker; a half-filled one reports what is missing.
fn checked_tracker(raw: Option<Tracker>, errors: &mut Vec<FormError>) -> Option<Tracker> {
    let t = raw?;
    let (name, unit) = (t.name.trim().to_string(), t.unit.trim().to_string());
    if name.is_empty() {
        errors.push(FormError::new(
            FormField::TrackerName,
            FormRule::TrackerNameMissing,
        ));
    }
    if unit.is_empty() {
        errors.push(FormError::new(
            FormField::TrackerUnit,
            FormRule::TrackerUnitMissing,
        ));
    }
    Some(Tracker { name, unit })
}

/// Direction and value of a target, or why it is not valid.
fn checked_target(
    raw: TargetDraft,
    has_tracker: bool,
    errors: &mut Vec<FormError>,
) -> Option<(Direction, f64)> {
    if !has_tracker {
        errors.push(FormError::new(
            FormField::TargetValue,
            FormRule::TargetNeedsTracker,
        ));
        return None;
    }
    match raw.value.filter(|v| v.is_finite()) {
        Some(value) => Some((raw.direction, value)),
        None => {
            errors.push(FormError::new(
                FormField::TargetValue,
                FormRule::TargetNeedsNumber,
            ));
            None
        }
    }
}

fn missing_version(level: Level) -> FormError {
    FormError::new(FormField::Versions(level), FormRule::VersionMissing)
}

fn level_of(habit: &Habit, id: VersionId) -> Option<Level> {
    habit.versions.iter().find(|v| v.id == id).map(|v| v.level)
}
