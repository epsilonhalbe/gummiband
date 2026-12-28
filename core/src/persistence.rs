use crate::{
    ArchiveError, Cadence, CheckIn, Habit, HabitId, HabitUpdate, ImportError, NewHabit, Period,
    StatusChange, VersionId,
};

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
    /// All habits of every cadence, oldest first.
    async fn all_habits(&self) -> Result<Vec<Habit>, StorageError>;
    /// One habit by id, whatever its cadence.
    async fn habit(&self, id: HabitId) -> Result<Option<Habit>, StorageError>;
    /// Store a check-in, replacing any existing one for its habit and period.
    async fn set_check_in(&self, check_in: CheckIn) -> Result<(), StorageError>;
    /// Remove the check-in of a habit and period, if there is one.
    async fn clear_check_in(&self, habit: HabitId, period: Period) -> Result<(), StorageError>;
    /// Every check-in of every habit of a cadence.
    async fn check_ins(&self, cadence: Cadence) -> Result<Vec<CheckIn>, StorageError>;
    /// Apply a validated update: new text on existing versions (matched by id,
    /// so identity is kept) and new versions. Returns the stored habit.
    async fn update_habit(&self, update: HabitUpdate) -> Result<Habit, StorageError>;
    /// Replace the whole status history of a habit. Returns the stored habit.
    async fn set_status_history(
        &self,
        habit: HabitId,
        history: Vec<StatusChange>,
    ) -> Result<Habit, StorageError>;
    /// Store habits and check-ins exactly as given, ids included (a restored
    /// export, #95), all or nothing. The emptiness check and the writes are
    /// one atomic step: a store that holds habits returns
    /// `Ok(Err(ImportError::NotEmpty))` and is left as it was. The caller has
    /// validated that the data is consistent.
    async fn import(
        &self,
        habits: Vec<Habit>,
        check_ins: Vec<CheckIn>,
    ) -> Result<Result<(), ImportError>, StorageError>;
    /// Mark a version of a habit archived and return the stored habit, unless
    /// it is the only active version of its level: then nothing changes and
    /// `Ok(Err(ArchiveError::LastActive(_)))` comes back. The check and the
    /// update must be one atomic step, since two quick Deletes may race.
    async fn archive_version(
        &self,
        habit: HabitId,
        version: VersionId,
    ) -> Result<Result<Habit, ArchiveError>, StorageError>;
}
