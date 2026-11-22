use crate::{Cadence, Habit, NewHabit};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StorageError(pub String);

impl std::fmt::Display for StorageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "storage error: {}", self.0)
    }
}

impl std::error::Error for StorageError {}

/// The storage seam. Adapters only store and fetch; every rule lives in
/// [`crate::Habits`]. Adapters: the in-memory fake (`test_support`) and the
/// sqlx adapter in the app crate, both held to `test_support::contract`.
#[allow(async_fn_in_trait)]
pub trait Persistence {
    /// Store a new habit with its versions; assigns ids.
    async fn insert_habit(&self, habit: NewHabit) -> Result<Habit, StorageError>;
    /// All habits of a cadence, oldest first.
    async fn habits(&self, cadence: Cadence) -> Result<Vec<Habit>, StorageError>;
}
