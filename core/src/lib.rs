//! Pure domain logic for gummiband: no IO, no Dioxus.
//!
//! The UI talks to [`Habits`] only. Storage hides behind [`Persistence`].

pub mod chart;
mod export;
mod form;
mod habit;
mod habits;
mod history;
mod import;
mod period;
mod persistence;
mod readout;
mod streak;
mod target;
pub mod value_chart;

#[cfg(any(test, feature = "test-support"))]
pub mod test_support;

pub use export::export_json;
pub use form::{FormError, FormField, FormRule, Step, earliest_step};
pub use habit::{
    Habit, HabitDraft, HabitEdit, HabitId, HabitUpdate, Level, LogValueChange, NewHabit,
    PeriodState, Status, StatusChange, Tracker, Version, VersionEdit, VersionId, log_value_name,
    log_value_text,
};
pub use habits::{
    ArchiveError, Cell, CheckIn, CheckInError, Error, HabitWindow, Habits, TargetError,
    TrackerError,
};
pub use history::{HabitHistory, HistoryPoint};
pub use import::{Import, ImportError, parse_export, report as import_report};
pub use period::{Cadence, Period, WINDOW_FUTURE, WINDOW_PAST};
pub use persistence::{Persistence, StorageError};
pub use readout::{Readout, ReadoutTarget, ReadoutValue, ReadoutVersion, readout};
pub use streak::{Streak, streak};
pub use target::{
    Direction, Target, TargetChange, TargetDraft, latest_removable, target_in_effect,
};
