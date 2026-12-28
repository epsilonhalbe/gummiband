use std::sync::Mutex;

use uuid::Uuid;

use crate::{
    ArchiveError, Cadence, CheckIn, Habit, HabitId, HabitUpdate, ImportError, Level,
    LogValueChange, NewHabit, Period, Persistence, Status, StatusChange, StorageError, Version,
    VersionId,
};

/// A deterministic id in UUID v4 shape: `kind` 1 for habits, 2 for versions.
/// The sqlx adapter mints random ones; the fake stays reproducible.
fn fake_uuid(kind: u32, n: usize) -> Uuid {
    Uuid::from_u128((u128::from(kind) << 96) | (0x4000 << 64) | (0x8000 << 48) | n as u128)
}

#[derive(Default)]
pub struct MemoryPersistence {
    habits: Mutex<Vec<Habit>>,
    check_ins: Mutex<Vec<CheckIn>>,
}

impl Persistence for MemoryPersistence {
    async fn insert_habit(&self, new: NewHabit) -> Result<Habit, StorageError> {
        let mut habits = self.habits.lock().unwrap();
        let id = HabitId(fake_uuid(1, habits.len() + 1));
        let mut next_version = habits.iter().map(|h| h.versions.len()).sum::<usize>();
        let mut mint = || {
            next_version += 1;
            VersionId(fake_uuid(2, next_version))
        };
        // The log-value version comes first.
        let log = new.log_value.map(|text| Version {
            id: mint(),
            level: Level::Mini,
            text,
            archived: false,
            log_value: true,
        });
        let versions = log
            .into_iter()
            .chain(new.versions.into_iter().map(|(level, text)| Version {
                id: mint(),
                level,
                text,
                archived: false,
                log_value: false,
            }))
            .collect();
        let habit = Habit {
            id,
            title: new.title,
            why: new.why,
            what: new.what,
            if_not: new.if_not,
            cadence: new.cadence,
            tracker: new.tracker,
            targets: new.targets,
            created: new.created,
            history: vec![StatusChange {
                status: Status::Active,
                from: new.created,
            }],
            versions,
        };
        habits.push(habit.clone());
        Ok(habit)
    }

    async fn import(
        &self,
        habits: Vec<Habit>,
        check_ins: Vec<CheckIn>,
    ) -> Result<Result<(), ImportError>, StorageError> {
        let mut stored = self.habits.lock().unwrap();
        if !stored.is_empty() {
            return Ok(Err(ImportError::NotEmpty));
        }
        stored.extend(habits);
        self.check_ins.lock().unwrap().extend(check_ins);
        Ok(Ok(()))
    }

    async fn habits(&self, cadence: Cadence) -> Result<Vec<Habit>, StorageError> {
        let habits = self.habits.lock().unwrap();
        Ok(habits
            .iter()
            .filter(|h| h.cadence == cadence)
            .cloned()
            .collect())
    }

    async fn all_habits(&self) -> Result<Vec<Habit>, StorageError> {
        Ok(self.habits.lock().unwrap().clone())
    }

    async fn habit(&self, id: HabitId) -> Result<Option<Habit>, StorageError> {
        let habits = self.habits.lock().unwrap();
        Ok(habits.iter().find(|h| h.id == id).cloned())
    }

    async fn set_check_in(&self, check_in: CheckIn) -> Result<(), StorageError> {
        let mut all = self.check_ins.lock().unwrap();
        all.retain(|c| !(c.habit == check_in.habit && c.period == check_in.period));
        all.push(check_in);
        Ok(())
    }

    async fn clear_check_in(&self, habit: HabitId, period: Period) -> Result<(), StorageError> {
        let mut all = self.check_ins.lock().unwrap();
        all.retain(|c| !(c.habit == habit && c.period == period));
        Ok(())
    }

    async fn check_ins(&self, cadence: Cadence) -> Result<Vec<CheckIn>, StorageError> {
        let all = self.check_ins.lock().unwrap();
        Ok(all
            .iter()
            .filter(|c| c.period.cadence() == cadence)
            .cloned()
            .collect())
    }

    async fn update_habit(&self, update: HabitUpdate) -> Result<Habit, StorageError> {
        let mut habits = self.habits.lock().unwrap();
        let mut next_version = habits.iter().map(|h| h.versions.len()).sum::<usize>();
        let habit = habits
            .iter_mut()
            .find(|h| h.id == update.id)
            .ok_or_else(|| StorageError("no such habit".into()))?;
        habit.title = update.title;
        habit.why = update.why;
        habit.what = update.what;
        habit.if_not = update.if_not;
        habit.tracker = update.tracker;
        habit.targets = update.targets;
        for (id, text) in update.edited {
            if let Some(v) = habit.versions.iter_mut().find(|v| v.id == id) {
                v.text = text;
            }
        }
        for (level, text) in update.added {
            next_version += 1;
            habit.versions.push(Version {
                id: VersionId(fake_uuid(2, next_version)),
                level,
                text,
                archived: false,
                log_value: false,
            });
        }
        match update.log_value {
            LogValueChange::Keep => {}
            LogValueChange::Add(text) => {
                next_version += 1;
                // Listed first, like the sqlx adapter's ordering.
                habit.versions.insert(
                    0,
                    Version {
                        id: VersionId(fake_uuid(2, next_version)),
                        level: Level::Mini,
                        text,
                        archived: false,
                        log_value: true,
                    },
                );
            }
            LogValueChange::Archive(id) | LogValueChange::Restore(id) => {
                let archive = matches!(update.log_value, LogValueChange::Archive(_));
                if let Some(v) = habit.versions.iter_mut().find(|v| v.id == id) {
                    v.archived = archive;
                }
            }
        }
        Ok(habit.clone())
    }

    async fn set_status_history(
        &self,
        id: HabitId,
        history: Vec<StatusChange>,
    ) -> Result<Habit, StorageError> {
        let mut habits = self.habits.lock().unwrap();
        let habit = habits
            .iter_mut()
            .find(|h| h.id == id)
            .ok_or_else(|| StorageError("no such habit".into()))?;
        habit.history = history;
        Ok(habit.clone())
    }

    async fn archive_version(
        &self,
        habit: HabitId,
        version: VersionId,
    ) -> Result<Result<Habit, ArchiveError>, StorageError> {
        // One lock for the guard and the update: atomic.
        let mut habits = self.habits.lock().unwrap();
        let habit = habits
            .iter_mut()
            .find(|h| h.id == habit)
            .ok_or_else(|| StorageError("no such habit".into()))?;
        let level = habit
            .versions
            .iter()
            .find(|v| v.id == version)
            .ok_or_else(|| StorageError("no such version".into()))?
            .level;
        let others = habit
            .versions
            .iter()
            .filter(|o| o.level == level && !o.archived && o.id != version)
            .count();
        if others == 0 {
            return Ok(Err(ArchiveError::LastActive(level)));
        }
        if let Some(v) = habit.versions.iter_mut().find(|v| v.id == version) {
            v.archived = true;
        }
        Ok(Ok(habit.clone()))
    }
}
