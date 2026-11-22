use std::sync::Mutex;

use crate::{
    ArchiveError, Cadence, CheckIn, Habit, HabitId, HabitUpdate, NewHabit, Period, Persistence,
    Status, StatusChange, StorageError, Version, VersionId,
};

/// A deterministic id in UUID v4 shape: `kind` 1 for habits, 2 for versions.
/// The sqlx adapter mints random ones; the fake stays reproducible.
fn fake_uuid(kind: u32, n: i64) -> String {
    format!("{kind:08x}-0000-4000-8000-{n:012x}")
}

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
            uuid: fake_uuid(1, id.0),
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
            versions: new
                .versions
                .into_iter()
                .enumerate()
                .map(|(i, (level, text))| Version {
                    id: VersionId(first_version + i as i64 + 1),
                    uuid: fake_uuid(2, first_version + i as i64 + 1),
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

    async fn update_habit(&self, update: HabitUpdate) -> Result<Habit, StorageError> {
        let mut habits = self.habits.lock().unwrap();
        let mut next_version = habits.iter().map(|h| h.versions.len()).sum::<usize>() as i64;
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
                id: VersionId(next_version),
                uuid: fake_uuid(2, next_version),
                level,
                text,
                archived: false,
            });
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
