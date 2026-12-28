use uuid::Uuid;

use crate::period::{Cadence, Period};
use crate::target::{Target, TargetChange, TargetDraft, target_in_effect};

/// The stable identity of a habit, also its id in the export. Minted by the
/// persistence adapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct HabitId(pub Uuid);

/// The stable identity of a version, also its id in the export.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct VersionId(pub Uuid);

/// How far the user went in a period.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Level {
    Mini,
    Plus,
    Elite,
}

impl Level {
    pub const ALL: [Level; 3] = [Level::Mini, Level::Plus, Level::Elite];

    pub fn as_str(self) -> &'static str {
        match self {
            Level::Mini => "mini",
            Level::Plus => "plus",
            Level::Elite => "elite",
        }
    }

    pub fn parse(s: &str) -> Option<Level> {
        Level::ALL.into_iter().find(|l| l.as_str() == s)
    }

    /// Progress weight.
    pub fn weight(self) -> u32 {
        match self {
            Level::Mini => 5,
            Level::Plus => 8,
            Level::Elite => 13,
        }
    }
}

/// A concrete way of doing a habit, belonging to one level.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    pub id: VersionId,
    pub level: Level,
    pub text: String,
    pub archived: bool,
    /// The log-value version of a tracked habit: the mini version "Log
    /// <tracker name>". Its text follows the tracker name, a check-in with it
    /// needs a value, and it is archived while the habit has no tracker.
    pub log_value: bool,
}

/// The text of the log-value version for a tracker named `name`.
pub fn log_value_text(name: &str) -> String {
    format!("Log {name}")
}

/// The tracker name inside a log-value version's stored text, the inverse of
/// [`log_value_text`]. The stored text stays English (it is data, and goes
/// into the export as is); the app shows the version in the user's language
/// from this name. An archived log-value version has no tracker left to ask,
/// so the name has to come from its text.
pub fn log_value_name(text: &str) -> &str {
    text.strip_prefix("Log ").unwrap_or(text)
}

#[cfg(test)]
mod log_value_tests {
    use super::*;

    #[test]
    fn the_name_comes_back_out_of_the_text() {
        assert_eq!(log_value_name(&log_value_text("Weight")), "Weight");
        assert_eq!(log_value_name("Something else"), "Something else");
    }
}

/// What a habit records alongside check-ins, such as "Weight" in "kg".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tracker {
    pub name: String,
    pub unit: String,
}

/// What the user fills in to create a habit.
#[derive(Debug, Clone, PartialEq)]
pub struct HabitDraft {
    pub title: String,
    pub why: String,
    pub what: String,
    pub if_not: String,
    pub cadence: Cadence,
    pub tracker: Option<Tracker>,
    /// A first target, starting in the creation period.
    pub target: Option<TargetDraft>,
    /// Version texts; every level needs at least one.
    pub versions: Vec<(Level, String)>,
}

/// One version row in an edit. `id` is `None` for a version added in this edit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionEdit {
    pub id: Option<VersionId>,
    pub level: Level,
    pub text: String,
}

/// What the user submits when editing an existing habit. The cadence is only
/// here so the facade can reject a change.
#[derive(Debug, Clone, PartialEq)]
pub struct HabitEdit {
    pub id: HabitId,
    pub title: String,
    pub why: String,
    pub what: String,
    pub if_not: String,
    pub cadence: Cadence,
    pub tracker: Option<Tracker>,
    pub target: TargetChange,
    pub versions: Vec<VersionEdit>,
}

impl HabitEdit {
    /// The form's starting point for editing `habit`: active versions only,
    /// without the log-value version, which follows the tracker instead.
    pub fn from_habit(habit: &Habit) -> HabitEdit {
        HabitEdit {
            id: habit.id,
            title: habit.title.clone(),
            why: habit.why.clone(),
            what: habit.what.clone(),
            if_not: habit.if_not.clone(),
            cadence: habit.cadence,
            tracker: habit.tracker.clone(),
            target: TargetChange::Keep,
            versions: habit
                .versions
                .iter()
                .filter(|v| !v.archived && !v.log_value)
                .map(|v| VersionEdit {
                    id: Some(v.id),
                    level: v.level,
                    text: v.text.clone(),
                })
                .collect(),
        }
    }
}

/// A validated change ready to be stored. Versions are matched by id, so
/// editing text never changes identity.
#[derive(Debug, Clone, PartialEq)]
pub struct HabitUpdate {
    pub id: HabitId,
    pub title: String,
    pub why: String,
    pub what: String,
    pub if_not: String,
    /// The tracker after the update; `None` removes it.
    pub tracker: Option<Tracker>,
    /// The ladder after the update, oldest step first.
    pub targets: Vec<Target>,
    pub edited: Vec<(VersionId, String)>,
    pub added: Vec<(Level, String)>,
    /// What happens to the log-value version. Its new text, if any, comes
    /// through `edited` like any other text change.
    pub log_value: LogValueChange,
}

/// What an update does to the habit's log-value version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LogValueChange {
    /// Nothing besides a possible text change in `edited`.
    Keep,
    /// A tracker was added: store a new log-value mini version with this
    /// text, listed first.
    Add(String),
    /// The tracker was removed: archive this version.
    Archive(VersionId),
    /// A tracker was added again: un-archive this version (its new text
    /// comes through `edited`).
    Restore(VersionId),
}

/// A validated habit ready to be stored, with its creation period fixed.
#[derive(Debug, Clone, PartialEq)]
pub struct NewHabit {
    pub title: String,
    pub why: String,
    pub what: String,
    pub if_not: String,
    pub cadence: Cadence,
    pub created: Period,
    pub tracker: Option<Tracker>,
    pub targets: Vec<Target>,
    /// The text of the log-value version, stored first, when the habit has a tracker.
    pub log_value: Option<String>,
    pub versions: Vec<(Level, String)>,
}

/// Where a habit stands in its lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Status {
    Active,
    Achieved,
    Abandoned,
}

impl Status {
    pub const ALL: [Status; 3] = [Status::Active, Status::Achieved, Status::Abandoned];

    pub fn as_str(self) -> &'static str {
        match self {
            Status::Active => "active",
            Status::Achieved => "achieved",
            Status::Abandoned => "abandoned",
        }
    }

    pub fn parse(s: &str) -> Option<Status> {
        Status::ALL.into_iter().find(|v| v.as_str() == s)
    }

    pub fn is_ended(self) -> bool {
        self != Status::Active
    }
}

/// The habit has `status` from the period `from` on, until the next entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StatusChange {
    pub status: Status,
    pub from: Period,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Habit {
    pub id: HabitId,
    pub title: String,
    pub why: String,
    pub what: String,
    pub if_not: String,
    pub cadence: Cadence,
    /// The period the habit starts in; earlier periods are gaps.
    pub created: Period,
    pub tracker: Option<Tracker>,
    /// The target ladder, oldest step first; empty without a target.
    pub targets: Vec<Target>,
    pub versions: Vec<Version>,
    /// Status entries, oldest first. The first is `Active` from `created`;
    /// later ones are in force from their period on.
    pub history: Vec<StatusChange>,
}

/// What a period looks like for one habit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeriodState {
    /// A check-in at this level exists.
    Done(Level),
    Missed,
    Pending,
    Future,
    Gap,
}

impl Habit {
    /// The target in effect for `period`; `None` before the first step.
    pub fn target_in(&self, period: Period) -> Option<Target> {
        target_in_effect(&self.targets, period)
    }

    /// Whether `value` in `period` hit the target in effect then; `None` when
    /// no target applies.
    pub fn hit(&self, period: Period, value: f64) -> Option<bool> {
        self.target_in(period).map(|t| t.hit(value))
    }

    /// The current status; a change is in force from its period on.
    pub fn status(&self) -> Status {
        self.history.last().map_or(Status::Active, |c| c.status)
    }

    /// The first period of the ongoing ended stretch, if the habit is ended.
    pub fn ended_from(&self) -> Option<Period> {
        self.history
            .last()
            .filter(|c| c.status.is_ended())
            .map(|c| c.from)
    }

    /// Whether the habit is active in `period`; otherwise the period is a gap.
    pub fn is_active(&self, period: Period) -> bool {
        period >= self.created && active_in(&self.history, period)
    }

    /// State of `period` given the `current` period. The check-in lookup joins
    /// here once check-ins exist.
    pub fn state(&self, period: Period, current: Period) -> PeriodState {
        self.state_with(period, current, None)
    }

    /// Like [`Habit::state`], given the level of the period's check-in, if any.
    pub fn state_with(&self, period: Period, current: Period, done: Option<Level>) -> PeriodState {
        let active = self.is_active(period);
        if let (Some(level), true) = (done, active && period <= current) {
            PeriodState::Done(level)
        } else if !active {
            PeriodState::Gap
        } else if period > current {
            PeriodState::Future
        } else if period == current {
            PeriodState::Pending
        } else {
            PeriodState::Missed
        }
    }
}

/// Whether the last change in force at `period` is `Active`; `history` goes
/// forward in time. Does not look at the habit's first period.
pub(crate) fn active_in(history: &[StatusChange], period: Period) -> bool {
    history
        .iter()
        .rev()
        .find(|c| c.from <= period)
        .is_none_or(|c| c.status == Status::Active)
}
