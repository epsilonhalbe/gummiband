//! Pure domain logic for gummiband: no IO, no Dioxus.
//!
//! The UI talks to [`Habits`] only. Storage hides behind [`Persistence`].

mod habit;
mod habits;
mod period;
mod persistence;

#[cfg(any(test, feature = "test-support"))]
pub mod test_support;

pub use habit::{Habit, HabitDraft, HabitId, Level, NewHabit, PeriodState, Version, VersionId};
pub use habits::{Cell, CheckIn, CheckInError, Error, HabitWindow, Habits};
pub use period::{Cadence, Period, WINDOW_FUTURE, WINDOW_PAST};
pub use persistence::{Persistence, StorageError};
