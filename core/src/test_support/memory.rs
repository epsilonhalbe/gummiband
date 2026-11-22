use std::sync::Mutex;

use crate::{Cadence, Habit, HabitId, NewHabit, Persistence, StorageError, Version, VersionId};

#[derive(Default)]
pub struct MemoryPersistence {
    habits: Mutex<Vec<Habit>>,
}

impl Persistence for MemoryPersistence {
    async fn insert_habit(&self, new: NewHabit) -> Result<Habit, StorageError> {
        let mut habits = self.habits.lock().unwrap();
        let id = HabitId(habits.len() as i64 + 1);
        let first_version = habits.iter().map(|h| h.versions.len()).sum::<usize>() as i64;
        let habit = Habit {
            id,
            title: new.title,
            cadence: new.cadence,
            created: new.created,
            versions: new
                .versions
                .into_iter()
                .enumerate()
                .map(|(i, (level, text))| Version {
                    id: VersionId(first_version + i as i64 + 1),
                    level,
                    text,
                    archived: false,
                })
                .collect(),
        };
        habits.push(habit.clone());
        Ok(habit)
    }

    async fn habits(&self, cadence: Cadence) -> Result<Vec<Habit>, StorageError> {
        let habits = self.habits.lock().unwrap();
        Ok(habits
            .iter()
            .filter(|h| h.cadence == cadence)
            .cloned()
            .collect())
    }
}
