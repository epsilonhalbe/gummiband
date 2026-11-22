use std::sync::Mutex;

use crate::{
    Cadence, CheckIn, Habit, HabitId, NewHabit, Period, Persistence, StorageError, Version,
    VersionId,
};

#[derive(Default)]
pub struct MemoryPersistence {
    habits: Mutex<Vec<Habit>>,
    check_ins: Mutex<Vec<CheckIn>>,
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
}
