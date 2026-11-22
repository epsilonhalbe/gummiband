use chrono::NaiveDate;

use crate::{
    Cadence, Habit, HabitDraft, Level, NewHabit, Period, PeriodState, Persistence, StorageError,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The input breaks a rule; the message is fit to show the user.
    Invalid(String),
    Storage(StorageError),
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
            Error::Storage(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for Error {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cell {
    pub period: Period,
    pub state: PeriodState,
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
        Ok(self
            .store
            .habits(cadence)
            .await?
            .into_iter()
            .map(|habit| {
                let cells = periods
                    .iter()
                    .map(|&period| Cell {
                        period,
                        state: habit.state(period, current),
                    })
                    .collect();
                HabitWindow { habit, cells }
            })
            .collect())
    }
}
