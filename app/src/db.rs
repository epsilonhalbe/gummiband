//! Storage: sqlx + bundled SQLCipher behind the core `Persistence` seam. The
//! database is encrypted at rest with the key from `db_key` (#79).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use gummiband_core::{
    ArchiveError, Cadence, CheckIn, Direction, Habit, HabitId, HabitUpdate, ImportError, Level,
    LogValueChange, NewHabit, Period, Persistence, Status, StatusChange, StorageError, Target,
    Tracker, Version, VersionId,
};
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions, SqliteRow};
use sqlx::{ConnectOptions, Row, SqlitePool};
use uuid::Uuid;

use crate::db_key::DbKey;

/// The encrypted database (#79). A new name: SQLCipher cannot open the
/// plain `gummiband.db` of v1.0.0 with a key, and that file is left alone.
#[cfg(not(feature = "qa"))]
pub const DB_FILE: &str = "gummiband-enc.db";
/// A QA build keeps its own database: seed data never mixes with real data,
/// and the first QA launch always starts from a fresh one. Encrypted the same
/// way, with its own key file.
#[cfg(feature = "qa")]
pub const DB_FILE: &str = "gummiband-qa-enc.db";

/// Pure: where the database file lives inside an app data directory.
pub fn db_path_in(data_dir: &Path) -> PathBuf {
    data_dir.join(DB_FILE)
}

/// The app-private files directory (`getFilesDir()`) on Android, via
/// robius-directories (JNI through robius-android-env / ndk-context).
#[cfg(target_os = "android")]
pub fn db_path() -> Option<PathBuf> {
    let dirs = robius_directories::ProjectDirs::from("dev", "gummiband", "gummiband")?;
    Some(db_path_in(dirs.data_dir()))
}

/// On the host, a temp-dir path so tests need no Android.
#[cfg(not(target_os = "android"))]
pub fn db_path() -> Option<PathBuf> {
    Some(db_path_in(&std::env::temp_dir().join("gummiband-host")))
}

/// Open (or create) the encrypted database at `path` and migrate it.
pub async fn open(path: &Path, key: &DbKey) -> Result<SqlitePool, sqlx::Error> {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let opts = keyed(SqliteConnectOptions::new(), key)
        .filename(path)
        .create_if_missing(true)
        .foreign_keys(true);
    migrated(SqlitePoolOptions::new().connect_with(opts).await?).await
}

/// sqlx runs `PRAGMA key` first on every new connection of the pool (its
/// pragma list puts `key` ahead of all others), so every connection is
/// keyed before it touches the file. Statement logging is off: sqlx would
/// log that pragma, key included, at debug level.
fn keyed(opts: SqliteConnectOptions, key: &DbKey) -> SqliteConnectOptions {
    opts.pragma("key", key.pragma_value())
        .log_statements(log::LevelFilter::Off)
        .log_slow_statements(log::LevelFilter::Off, std::time::Duration::MAX)
}

#[cfg(test)]
/// In-memory database (single connection: each memory connection is its own db).
pub async fn open_memory() -> Result<SqlitePool, sqlx::Error> {
    let key = DbKey::from_bytes(crate::db_key::HOST_KEY);
    let opts = keyed(SqliteConnectOptions::new(), &key)
        .in_memory(true)
        .foreign_keys(true);
    migrated(
        SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(opts)
            .await?,
    )
    .await
}

async fn migrated(pool: SqlitePool) -> Result<SqlitePool, sqlx::Error> {
    sqlx::migrate!("./migrations").run(&pool).await?;
    Ok(pool)
}

/// The sqlx adapter for the core `Persistence` seam.
#[derive(Clone)]
pub struct SqlitePersistence {
    pool: SqlitePool,
}

impl SqlitePersistence {
    pub fn new(pool: SqlitePool) -> Self {
        SqlitePersistence { pool }
    }
}

/// A fresh random (version 4) uuid. Ids are minted here, at the persistence
/// boundary, so the core stays free of IO and randomness.
fn new_uuid() -> Uuid {
    Uuid::new_v4()
}

fn parse_uuid(s: &str) -> Result<Uuid, StorageError> {
    Uuid::parse_str(s).map_err(|_| corrupt("uuid", s))
}

/// The private SQLite row id behind a habit's uuid. The integer ids stay
/// inside this adapter as foreign keys; the core only sees uuids.
async fn habit_row(conn: &mut sqlx::SqliteConnection, id: HabitId) -> Result<i64, StorageError> {
    sqlx::query_scalar("SELECT id FROM habit WHERE uuid = ?")
        .bind(id.0.to_string())
        .fetch_optional(&mut *conn)
        .await
        .map_err(storage)?
        .ok_or_else(|| StorageError("no such habit".into()))
}

fn storage(e: sqlx::Error) -> StorageError {
    StorageError(e.to_string())
}

fn corrupt(what: &str, value: &str) -> StorageError {
    StorageError(format!("unreadable {what} in database: {value:?}"))
}

/// Store a new version of the habit with row id `habit`; mints its uuid.
async fn insert_version(
    conn: &mut sqlx::SqliteConnection,
    habit: i64,
    level: Level,
    text: String,
    log_value: bool,
) -> Result<Version, StorageError> {
    let uuid = new_uuid();
    sqlx::query(
        "INSERT INTO version (uuid, habit_id, level, text, log_value) VALUES (?, ?, ?, ?, ?)",
    )
    .bind(uuid.to_string())
    .bind(habit)
    .bind(level.as_str())
    .bind(&text)
    .bind(log_value)
    .execute(&mut *conn)
    .await
    .map_err(storage)?;
    Ok(Version {
        id: VersionId(uuid),
        level,
        text,
        archived: false,
        log_value,
    })
}

/// Replace the whole ladder of a habit.
/// Store the versions of `c`, which has a `check_in` row already.
async fn write_check_in_versions(
    tx: &mut sqlx::SqliteConnection,
    c: &CheckIn,
) -> Result<(), StorageError> {
    for version in &c.versions {
        sqlx::query(
            "INSERT INTO check_in_version (habit_id, period, version_id) \
             VALUES ((SELECT id FROM habit WHERE uuid = ?), ?, \
                     (SELECT id FROM version WHERE uuid = ?))",
        )
        .bind(c.habit.0.to_string())
        .bind(c.period.key())
        .bind(version.0.to_string())
        .execute(&mut *tx)
        .await
        .map_err(storage)?;
    }
    Ok(())
}

async fn write_targets(
    conn: &mut sqlx::SqliteConnection,
    habit: i64,
    targets: &[Target],
) -> Result<(), StorageError> {
    sqlx::query("DELETE FROM target WHERE habit_id = ?")
        .bind(habit)
        .execute(&mut *conn)
        .await
        .map_err(storage)?;
    for t in targets {
        sqlx::query(
            "INSERT INTO target (habit_id, direction, value, from_period) VALUES (?, ?, ?, ?)",
        )
        .bind(habit)
        .bind(t.direction.as_str())
        .bind(t.value)
        .bind(t.from.key())
        .execute(&mut *conn)
        .await
        .map_err(storage)?;
    }
    Ok(())
}

/// A load statement: `select` (with the habit table as `h`), the filter on
/// which habits are read (`?1` the cadence, `?2` the uuid, either NULL), then
/// `ORDER BY order`. A macro, so the SQL stays the `&'static str` sqlx wants.
macro_rules! load_sql {
    ($select:literal, $order:literal) => {
        concat!(
            $select,
            " WHERE (?1 IS NULL OR h.cadence = ?1) AND (?2 IS NULL OR h.uuid = ?2) ORDER BY ",
            $order
        )
    };
}

/// The rows of one child table (versions, status changes, targets) for every
/// habit a load reads, grouped by the habit's row id in the order `sql`
/// gives: one statement, however many habits.
async fn rows_by_habit(
    conn: &mut sqlx::SqliteConnection,
    sql: &'static str,
    cadence: Option<Cadence>,
    id: Option<HabitId>,
) -> Result<HashMap<i64, Vec<SqliteRow>>, StorageError> {
    let rows = sqlx::query(sql)
        .bind(cadence.map(Cadence::as_str))
        .bind(id.map(|id| id.0.to_string()))
        .fetch_all(&mut *conn)
        .await
        .map_err(storage)?;
    let mut grouped: HashMap<i64, Vec<SqliteRow>> = HashMap::new();
    for row in rows {
        grouped.entry(row.get("habit_id")).or_default().push(row);
    }
    Ok(grouped)
}

impl SqlitePersistence {
    /// Habits in creation order, optionally of one cadence or only the one
    /// with this id. Row ids are used for ordering and joins, never returned.
    /// Four reads in one transaction, however many habits: the habits, then
    /// all their versions, status changes and targets (#50).
    async fn load(
        &self,
        cadence: Option<Cadence>,
        id: Option<HabitId>,
    ) -> Result<Vec<Habit>, StorageError> {
        let mut tx = self.pool.begin().await.map_err(storage)?;
        let rows = sqlx::query(load_sql!(
            "SELECT h.id, h.uuid, h.cadence, h.title, h.why, h.what, h.if_not, \
             h.created_period, h.tracker_name, h.tracker_unit FROM habit h",
            "h.id"
        ))
        .bind(cadence.map(Cadence::as_str))
        .bind(id.map(|id| id.0.to_string()))
        .fetch_all(&mut *tx)
        .await
        .map_err(storage)?;
        let mut version_rows = rows_by_habit(
            &mut tx,
            load_sql!(
                "SELECT v.habit_id, v.uuid, v.level, v.text, v.archived, v.log_value \
                 FROM version v JOIN habit h ON h.id = v.habit_id",
                "v.log_value DESC, v.id"
            ),
            cadence,
            id,
        )
        .await?;
        let mut history_rows = rows_by_habit(
            &mut tx,
            load_sql!(
                "SELECT s.habit_id, s.status, s.from_period \
                 FROM status_change s JOIN habit h ON h.id = s.habit_id",
                "s.id"
            ),
            cadence,
            id,
        )
        .await?;
        let mut target_rows = rows_by_habit(
            &mut tx,
            load_sql!(
                "SELECT t.habit_id, t.direction, t.value, t.from_period \
                 FROM target t JOIN habit h ON h.id = t.habit_id",
                "t.id"
            ),
            cadence,
            id,
        )
        .await?;
        tx.commit().await.map_err(storage)?;
        let mut habits = Vec::new();
        for row in rows {
            let cadence_key: String = row.get("cadence");
            let cadence =
                Cadence::parse(&cadence_key).ok_or_else(|| corrupt("cadence", &cadence_key))?;
            let id: i64 = row.get("id");
            let habit_uuid: String = row.get("uuid");
            let key: String = row.get("created_period");
            let created = Period::from_key(cadence, &key).ok_or_else(|| corrupt("period", &key))?;
            let mut versions = Vec::new();
            for v in version_rows.remove(&id).unwrap_or_default() {
                let level: String = v.get("level");
                versions.push(Version {
                    id: VersionId(parse_uuid(&v.get::<String, _>("uuid"))?),
                    level: Level::parse(&level).ok_or_else(|| corrupt("level", &level))?,
                    text: v.get("text"),
                    archived: v.get::<i64, _>("archived") != 0,
                    log_value: v.get::<i64, _>("log_value") != 0,
                });
            }
            let mut history = Vec::new();
            for r in history_rows.remove(&id).unwrap_or_default() {
                let status: String = r.get("status");
                let from: String = r.get("from_period");
                history.push(StatusChange {
                    status: Status::parse(&status).ok_or_else(|| corrupt("status", &status))?,
                    from: Period::from_key(cadence, &from)
                        .ok_or_else(|| corrupt("period", &from))?,
                });
            }
            let mut targets = Vec::new();
            for r in target_rows.remove(&id).unwrap_or_default() {
                let direction: String = r.get("direction");
                let from: String = r.get("from_period");
                targets.push(Target {
                    direction: Direction::parse(&direction)
                        .ok_or_else(|| corrupt("direction", &direction))?,
                    value: r.get("value"),
                    from: Period::from_key(cadence, &from)
                        .ok_or_else(|| corrupt("period", &from))?,
                });
            }
            habits.push(Habit {
                id: HabitId(parse_uuid(&habit_uuid)?),
                title: row.get("title"),
                why: row.get("why"),
                what: row.get("what"),
                if_not: row.get("if_not"),
                cadence,
                created,
                tracker: match (row.get("tracker_name"), row.get("tracker_unit")) {
                    (Some(name), Some(unit)) => Some(Tracker { name, unit }),
                    _ => None,
                },
                targets,
                versions,
                history,
            });
        }
        Ok(habits)
    }
}

impl Persistence for SqlitePersistence {
    async fn insert_habit(&self, new: NewHabit) -> Result<Habit, StorageError> {
        let mut tx = self.pool.begin().await.map_err(storage)?;
        let habit_uuid = new_uuid();
        let habit_row = sqlx::query(
            "INSERT INTO habit (uuid, title, why, what, if_not, cadence, created_period, \
                 tracker_name, tracker_unit) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(habit_uuid.to_string())
        .bind(&new.title)
        .bind(&new.why)
        .bind(&new.what)
        .bind(&new.if_not)
        .bind(new.cadence.as_str())
        .bind(new.created.key())
        .bind(new.tracker.as_ref().map(|t| &t.name))
        .bind(new.tracker.as_ref().map(|t| &t.unit))
        .execute(&mut *tx)
        .await
        .map_err(storage)?
        .last_insert_rowid();
        let mut versions = Vec::new();
        // The log-value version first, so it also comes first by row id.
        let log = new.log_value.map(|text| (Level::Mini, text, true));
        let own = new.versions.into_iter().map(|(l, t)| (l, t, false));
        for (level, text, log_value) in log.into_iter().chain(own) {
            versions.push(insert_version(&mut tx, habit_row, level, text, log_value).await?);
        }
        write_targets(&mut tx, habit_row, &new.targets).await?;
        sqlx::query(
            "INSERT INTO status_change (habit_id, status, from_period) VALUES (?, 'active', ?)",
        )
        .bind(habit_row)
        .bind(new.created.key())
        .execute(&mut *tx)
        .await
        .map_err(storage)?;
        tx.commit().await.map_err(storage)?;
        Ok(Habit {
            id: HabitId(habit_uuid),
            title: new.title,
            why: new.why,
            what: new.what,
            if_not: new.if_not,
            cadence: new.cadence,
            created: new.created,
            tracker: new.tracker,
            targets: new.targets,
            versions,
            history: vec![StatusChange {
                status: Status::Active,
                from: new.created,
            }],
        })
    }

    async fn import(
        &self,
        habits: Vec<Habit>,
        check_ins: Vec<CheckIn>,
    ) -> Result<Result<(), ImportError>, StorageError> {
        // One transaction: a failure anywhere leaves the database as it was.
        let mut tx = self.pool.begin().await.map_err(storage)?;
        let existing: i64 = sqlx::query_scalar("SELECT count(*) FROM habit")
            .fetch_one(&mut *tx)
            .await
            .map_err(storage)?;
        if existing > 0 {
            return Ok(Err(ImportError::NotEmpty));
        }
        for habit in &habits {
            let row = sqlx::query(
                "INSERT INTO habit (uuid, title, why, what, if_not, cadence, created_period, \
                     tracker_name, tracker_unit) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(habit.id.0.to_string())
            .bind(&habit.title)
            .bind(&habit.why)
            .bind(&habit.what)
            .bind(&habit.if_not)
            .bind(habit.cadence.as_str())
            .bind(habit.created.key())
            .bind(habit.tracker.as_ref().map(|t| &t.name))
            .bind(habit.tracker.as_ref().map(|t| &t.unit))
            .execute(&mut *tx)
            .await
            .map_err(storage)?
            .last_insert_rowid();
            // In the order given, so the log-value version stays first by row id.
            for v in &habit.versions {
                sqlx::query(
                    "INSERT INTO version (uuid, habit_id, level, text, archived, log_value) \
                     VALUES (?, ?, ?, ?, ?, ?)",
                )
                .bind(v.id.0.to_string())
                .bind(row)
                .bind(v.level.as_str())
                .bind(&v.text)
                .bind(v.archived)
                .bind(v.log_value)
                .execute(&mut *tx)
                .await
                .map_err(storage)?;
            }
            write_targets(&mut tx, row, &habit.targets).await?;
            for change in &habit.history {
                sqlx::query(
                    "INSERT INTO status_change (habit_id, status, from_period) VALUES (?, ?, ?)",
                )
                .bind(row)
                .bind(change.status.as_str())
                .bind(change.from.key())
                .execute(&mut *tx)
                .await
                .map_err(storage)?;
            }
        }
        for c in &check_ins {
            sqlx::query(
                "INSERT INTO check_in (habit_id, period, level, value) \
                 VALUES ((SELECT id FROM habit WHERE uuid = ?), ?, ?, ?)",
            )
            .bind(c.habit.0.to_string())
            .bind(c.period.key())
            .bind(c.level.as_str())
            .bind(c.value)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
            write_check_in_versions(&mut tx, c).await?;
        }
        tx.commit().await.map_err(storage)?;
        Ok(Ok(()))
    }

    async fn habits(&self, cadence: Cadence) -> Result<Vec<Habit>, StorageError> {
        self.load(Some(cadence), None).await
    }

    async fn all_habits(&self) -> Result<Vec<Habit>, StorageError> {
        self.load(None, None).await
    }

    async fn habit(&self, id: HabitId) -> Result<Option<Habit>, StorageError> {
        Ok(self.load(None, Some(id)).await?.into_iter().next())
    }

    async fn set_check_in(&self, c: CheckIn) -> Result<(), StorageError> {
        // One transaction: the check-in and its versions change together.
        let mut tx = self.pool.begin().await.map_err(storage)?;
        sqlx::query(
            "INSERT INTO check_in (habit_id, period, level, value) \
             VALUES ((SELECT id FROM habit WHERE uuid = ?), ?, ?, ?) \
             ON CONFLICT (habit_id, period) DO UPDATE SET \
             level = excluded.level, value = excluded.value",
        )
        .bind(c.habit.0.to_string())
        .bind(c.period.key())
        .bind(c.level.as_str())
        .bind(c.value)
        .execute(&mut *tx)
        .await
        .map_err(storage)?;
        sqlx::query(
            "DELETE FROM check_in_version \
             WHERE habit_id = (SELECT id FROM habit WHERE uuid = ?) AND period = ?",
        )
        .bind(c.habit.0.to_string())
        .bind(c.period.key())
        .execute(&mut *tx)
        .await
        .map_err(storage)?;
        write_check_in_versions(&mut tx, &c).await?;
        tx.commit().await.map_err(storage)?;
        Ok(())
    }

    async fn clear_check_in(&self, habit: HabitId, period: Period) -> Result<(), StorageError> {
        let mut tx = self.pool.begin().await.map_err(storage)?;
        sqlx::query(
            "DELETE FROM check_in_version \
             WHERE habit_id = (SELECT id FROM habit WHERE uuid = ?) AND period = ?",
        )
        .bind(habit.0.to_string())
        .bind(period.key())
        .execute(&mut *tx)
        .await
        .map_err(storage)?;
        sqlx::query(
            "DELETE FROM check_in \
             WHERE habit_id = (SELECT id FROM habit WHERE uuid = ?) AND period = ?",
        )
        .bind(habit.0.to_string())
        .bind(period.key())
        .execute(&mut *tx)
        .await
        .map_err(storage)?;
        tx.commit().await.map_err(storage)?;
        Ok(())
    }

    async fn check_ins(&self, cadence: Cadence) -> Result<Vec<CheckIn>, StorageError> {
        let rows = sqlx::query(
            "SELECT h.uuid AS habit_uuid, c.period, c.level, c.value \
             FROM check_in c JOIN habit h ON h.id = c.habit_id WHERE h.cadence = ?",
        )
        .bind(cadence.as_str())
        .fetch_all(&self.pool)
        .await
        .map_err(storage)?;
        // The versions in the order of the habit's (row ids), one read for all.
        let version_rows = sqlx::query(
            "SELECT h.uuid AS habit_uuid, cv.period, v.uuid AS version_uuid \
             FROM check_in_version cv JOIN habit h ON h.id = cv.habit_id \
             JOIN version v ON v.id = cv.version_id WHERE h.cadence = ? ORDER BY v.id",
        )
        .bind(cadence.as_str())
        .fetch_all(&self.pool)
        .await
        .map_err(storage)?;
        let mut versions: HashMap<(String, String), Vec<VersionId>> = HashMap::new();
        for r in version_rows {
            versions
                .entry((r.get("habit_uuid"), r.get("period")))
                .or_default()
                .push(VersionId(parse_uuid(&r.get::<String, _>("version_uuid"))?));
        }
        let mut out = Vec::new();
        for r in rows {
            let key: String = r.get("period");
            let level: String = r.get("level");
            let habit_uuid: String = r.get("habit_uuid");
            let versions = versions
                .remove(&(habit_uuid.clone(), key.clone()))
                .unwrap_or_default();
            out.push(CheckIn {
                habit: HabitId(parse_uuid(&habit_uuid)?),
                period: Period::from_key(cadence, &key).ok_or_else(|| corrupt("period", &key))?,
                level: Level::parse(&level).ok_or_else(|| corrupt("level", &level))?,
                versions,
                value: r.get("value"),
            });
        }
        Ok(out)
    }

    async fn update_habit(&self, update: HabitUpdate) -> Result<Habit, StorageError> {
        let mut tx = self.pool.begin().await.map_err(storage)?;
        let row = habit_row(&mut tx, update.id).await?;
        sqlx::query(
            "UPDATE habit SET title = ?, why = ?, what = ?, if_not = ?, \
             tracker_name = ?, tracker_unit = ? WHERE id = ?",
        )
        .bind(&update.title)
        .bind(&update.why)
        .bind(&update.what)
        .bind(&update.if_not)
        .bind(update.tracker.as_ref().map(|t| &t.name))
        .bind(update.tracker.as_ref().map(|t| &t.unit))
        .bind(row)
        .execute(&mut *tx)
        .await
        .map_err(storage)?;
        write_targets(&mut tx, row, &update.targets).await?;
        for (id, text) in &update.edited {
            sqlx::query("UPDATE version SET text = ? WHERE uuid = ? AND habit_id = ?")
                .bind(text)
                .bind(id.0.to_string())
                .bind(row)
                .execute(&mut *tx)
                .await
                .map_err(storage)?;
        }
        for (level, text) in update.added {
            insert_version(&mut tx, row, level, text, false).await?;
        }
        match update.log_value {
            LogValueChange::Keep => {}
            LogValueChange::Add(text) => {
                insert_version(&mut tx, row, Level::Mini, text, true).await?;
            }
            LogValueChange::Archive(id) | LogValueChange::Restore(id) => {
                let archived = matches!(update.log_value, LogValueChange::Archive(_));
                sqlx::query(
                    "UPDATE version SET archived = ? WHERE uuid = ? AND habit_id = ? \
                     AND log_value = 1",
                )
                .bind(archived)
                .bind(id.0.to_string())
                .bind(row)
                .execute(&mut *tx)
                .await
                .map_err(storage)?;
            }
        }
        tx.commit().await.map_err(storage)?;
        self.habit(update.id)
            .await?
            .ok_or_else(|| StorageError("habit vanished during update".into()))
    }

    async fn set_status_history(
        &self,
        habit: HabitId,
        history: Vec<StatusChange>,
    ) -> Result<Habit, StorageError> {
        let mut tx = self.pool.begin().await.map_err(storage)?;
        let row = habit_row(&mut tx, habit).await?;
        sqlx::query("DELETE FROM status_change WHERE habit_id = ?")
            .bind(row)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        for change in &history {
            sqlx::query(
                "INSERT INTO status_change (habit_id, status, from_period) VALUES (?, ?, ?)",
            )
            .bind(row)
            .bind(change.status.as_str())
            .bind(change.from.key())
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        }
        tx.commit().await.map_err(storage)?;
        self.habit(habit)
            .await?
            .ok_or_else(|| StorageError("habit vanished during status change".into()))
    }

    async fn archive_version(
        &self,
        habit: HabitId,
        version: VersionId,
    ) -> Result<Result<Habit, ArchiveError>, StorageError> {
        // One statement, so the guard and the update cannot be interleaved by
        // a second Delete: the version is archived only if another active
        // version of its level remains.
        let done = sqlx::query(
            "UPDATE version SET archived = 1 WHERE uuid = ?1 \
               AND habit_id = (SELECT id FROM habit WHERE uuid = ?2) AND EXISTS ( \
               SELECT 1 FROM version o WHERE o.habit_id = version.habit_id \
                 AND o.level = version.level AND o.archived = 0 AND o.id <> version.id)",
        )
        .bind(version.0.to_string())
        .bind(habit.0.to_string())
        .execute(&self.pool)
        .await
        .map_err(storage)?;
        let stored = self
            .habit(habit)
            .await?
            .ok_or_else(|| StorageError("habit vanished during archive".into()))?;
        if done.rows_affected() == 1 {
            return Ok(Ok(stored));
        }
        match stored.versions.iter().find(|v| v.id == version) {
            None => Err(StorageError("no such version".into())),
            Some(v) if v.archived => Ok(Ok(stored)),
            Some(v) => Ok(Err(ArchiveError::LastActive(v.level))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gummiband_core::Habits;
    use gummiband_core::test_support::{contract, counting};

    #[test]
    fn path_is_inside_data_dir() {
        assert_eq!(
            db_path_in(Path::new("/data/files")),
            Path::new("/data/files").join(DB_FILE)
        );
    }

    #[test]
    fn host_db_path_resolves() {
        assert!(db_path().unwrap().ends_with(DB_FILE));
    }

    #[tokio::test]
    async fn migration_applies_once() {
        let pool = open_memory().await.unwrap();
        let n: i64 = sqlx::query_scalar("SELECT count(*) FROM _sqlx_migrations")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(n, sqlx::migrate!("./migrations").iter().count() as i64);
    }

    /// A database from before #97 (one `version_id` per check-in) keeps every
    /// check-in, its value and its version when the second migration runs.
    #[tokio::test]
    async fn the_multi_version_migration_keeps_existing_check_ins() {
        let key = DbKey::from_bytes(crate::db_key::HOST_KEY);
        let opts = keyed(SqliteConnectOptions::new(), &key)
            .in_memory(true)
            .foreign_keys(true);
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(opts)
            .await
            .unwrap();
        let run = |sql: &'static str| {
            let pool = pool.clone();
            async move { sqlx::raw_sql(sql).execute(&pool).await.unwrap() }
        };
        run(include_str!("../migrations/0001_init.sql")).await;
        run("INSERT INTO habit (uuid, title, cadence, created_period) \
                 VALUES ('h1', 'Weigh', 'daily', '2026-11-20'); \
             INSERT INTO version (uuid, habit_id, level, text) VALUES ('v1', 1, 'mini', 'a'); \
             INSERT INTO version (uuid, habit_id, level, text) VALUES ('v2', 1, 'plus', 'b'); \
             INSERT INTO check_in VALUES (1, '2026-11-21', 'mini', 1, 82.5); \
             INSERT INTO check_in VALUES (1, '2026-11-22', 'plus', 2, NULL);")
        .await;
        run(include_str!(
            "../migrations/0002_multi_version_check_in.sql"
        ))
        .await;
        let rows: Vec<(String, String, Option<f64>, i64)> = sqlx::query_as(
            "SELECT c.period, c.level, c.value, cv.version_id FROM check_in c \
             JOIN check_in_version cv ON cv.habit_id = c.habit_id AND cv.period = c.period \
             ORDER BY c.period",
        )
        .fetch_all(&pool)
        .await
        .unwrap();
        assert_eq!(
            rows,
            [
                ("2026-11-21".into(), "mini".into(), Some(82.5), 1),
                ("2026-11-22".into(), "plus".into(), None, 2),
            ]
        );
        // Clearing a check-in takes its versions with it.
        run("DELETE FROM check_in WHERE period = '2026-11-21'").await;
        let left: i64 = sqlx::query_scalar("SELECT count(*) FROM check_in_version")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(left, 1);
    }

    #[tokio::test]
    async fn sqlx_adapter_satisfies_the_contract() {
        contract::run_all(|| async { SqlitePersistence::new(open_memory().await.unwrap()) }).await;
    }

    /// #79: the same contract, export scenarios included, on encrypted files
    /// (SQLCipher does not encrypt an in-memory database).
    #[tokio::test]
    async fn sqlx_adapter_satisfies_the_contract_on_an_encrypted_file() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let dir = std::env::temp_dir().join(format!("gb-contract-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let n = AtomicUsize::new(0);
        contract::run_all(|| async {
            let path = dir.join(format!("{}.db", n.fetch_add(1, Ordering::Relaxed)));
            let key = DbKey::from_bytes(crate::db_key::HOST_KEY);
            SqlitePersistence::new(open(&path, &key).await.unwrap())
        })
        .await;
        let _ = std::fs::remove_dir_all(dir);
    }

    /// #50: one refresh of either screen costs the same store calls with 5
    /// habits as with 50. Two months of check-ins, not the two years the
    /// fake runs with: seeding goes one insert at a time and the count does
    /// not depend on the history's length.
    #[tokio::test]
    async fn sqlx_refresh_cost_is_constant_in_the_number_of_habits() {
        counting::refresh_cost_is_constant_in_the_number_of_habits(
            || async { SqlitePersistence::new(open_memory().await.unwrap()) },
            60,
        )
        .await;
    }

    /// #95 and the coding standards: hostile text in every imported field is
    /// stored as plain data, and nothing else changes.
    #[tokio::test]
    async fn imported_text_cannot_inject_sql() {
        let dir = std::env::temp_dir().join(format!("gb-inject-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let key = DbKey::from_bytes(crate::db_key::HOST_KEY);
        let pool = open(&dir.join("inject.db"), &key).await.unwrap();
        let store = SqlitePersistence::new(pool.clone());
        let habits = Habits::new(SqlitePersistence::new(pool.clone()));

        let hostile = [
            "'; DROP TABLE habit; --",
            "x'); DROP TABLE version; --",
            "\" OR 1=1; DELETE FROM check_in; --",
            "Robert'); DROP TABLE status_change;--",
            "'; DROP TABLE target; --",
            "%' OR '1'='1",
            "'; DROP TABLE habit; --",
        ];
        let [title, why, what, if_not, tracker, unit, text] = hostile;
        let q = |s: &str| format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""));
        let version = |n: u8, level: &str, extra: &str| {
            format!(
                r#"{{"id": "00000000-0000-4000-8000-0000000000{n}", "level": "{level}", "text": {}{extra}}}"#,
                q(text)
            )
        };
        let doc = format!(
            r#"{{"schemaVersion": 1, "habits": [{{
                "id": "00000000-0000-4000-8000-000000000001",
                "title": {}, "why": {}, "what": {}, "ifNot": {}, "cadence": "daily",
                "tracker": {{"name": {}, "unit": {}, "targets": []}},
                "versions": [{}, {}, {}, {}],
                "statusHistory": [{{"status": "active", "from": "2026-11-21"}}],
                "tracked": []}}]}}"#,
            q(title),
            q(why),
            q(what),
            q(if_not),
            q(tracker),
            q(unit),
            version(11, "mini", r#", "logValue": true"#),
            version(12, "mini", ""),
            version(13, "plus", ""),
            version(14, "elite", ""),
        );
        assert_eq!(habits.import(&doc).await, Ok(1));

        let stored = store.all_habits().await.unwrap();
        assert_eq!(stored.len(), 1);
        let h = &stored[0];
        assert_eq!(
            (&*h.title, &*h.why, &*h.what, &*h.if_not),
            (title, why, what, if_not)
        );
        let t = h.tracker.as_ref().unwrap();
        assert_eq!((&*t.name, &*t.unit), (tracker, unit));
        assert_eq!(h.versions.len(), 4);
        assert!(h.versions.iter().all(|v| v.text == text));
        let tables: Vec<String> =
            sqlx::query_scalar("SELECT name FROM sqlite_master WHERE type = 'table'")
                .fetch_all(&pool)
                .await
                .unwrap();
        for table in ["habit", "version", "check_in", "status_change", "target"] {
            assert!(tables.iter().any(|t| t == table), "table {table} is gone");
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The uuid is the stable identity: required, and never shared by two rows.
    #[tokio::test]
    async fn uuids_are_required_and_unique() {
        let pool = open_memory().await.unwrap();
        let insert = |uuid: Option<&'static str>| {
            let pool = pool.clone();
            async move {
                sqlx::query(
                    "INSERT INTO habit (uuid, title, cadence, created_period) \
                     VALUES (?, 'x', 'daily', 'k')",
                )
                .bind(uuid)
                .execute(&pool)
                .await
            }
        };
        assert!(insert(None).await.is_err(), "a uuid is required");
        assert!(insert(Some("a")).await.is_ok());
        assert!(insert(Some("a")).await.is_err(), "a uuid is unique");
    }

    /// The schema keeps the marker honest: one log-value version per habit,
    /// and only at the mini level.
    #[tokio::test]
    async fn a_habit_has_at_most_one_log_value_version_and_it_is_a_mini() {
        let pool = open_memory().await.unwrap();
        sqlx::query(
            "INSERT INTO habit (id, uuid, title, cadence, created_period) \
             VALUES (1, 'h', 'x', 'daily', 'k')",
        )
        .execute(&pool)
        .await
        .unwrap();
        let insert = |uuid: &'static str, level: &'static str| {
            let pool = pool.clone();
            async move {
                sqlx::query(
                    "INSERT INTO version (uuid, habit_id, level, text, log_value) \
                     VALUES (?, 1, ?, 'Log x', 1)",
                )
                .bind(uuid)
                .bind(level)
                .execute(&pool)
                .await
            }
        };
        assert!(insert("a", "plus").await.is_err(), "only a mini");
        assert!(insert("b", "mini").await.is_ok());
        assert!(insert("c", "mini").await.is_err(), "only one per habit");
    }

    /// The wizard spawns one task per Delete; two quick Deletes of the two
    /// minis must leave exactly one active.
    #[tokio::test]
    async fn two_concurrent_archives_cannot_empty_a_level() {
        let today = chrono::NaiveDate::from_ymd_opt(2026, 11, 22).unwrap();
        let h = Habits::new(SqlitePersistence::new(open_memory().await.unwrap()));
        let saved = h.save_habit(contract::draft("Read"), today).await.unwrap();
        let mut edit = gummiband_core::HabitEdit::from_habit(&saved);
        edit.versions.push(gummiband_core::VersionEdit {
            id: None,
            level: Level::Mini,
            text: "one page".into(),
        });
        let habit = h.update_habit(edit, today).await.unwrap();
        let minis: Vec<VersionId> = habit
            .versions
            .iter()
            .filter(|v| v.level == Level::Mini)
            .map(|v| v.id)
            .collect();
        let (a, b) = tokio::join!(
            h.archive_version(habit.id, minis[0]),
            h.archive_version(habit.id, minis[1])
        );
        assert_eq!(
            [a.is_ok(), b.is_ok()].iter().filter(|ok| **ok).count(),
            1,
            "{a:?} / {b:?}"
        );
        let stored = h.window(Cadence::Daily, today).await.unwrap();
        let active = stored[0]
            .habit
            .versions
            .iter()
            .filter(|v| v.level == Level::Mini && !v.archived)
            .count();
        assert_eq!(active, 1);
    }

    #[tokio::test]
    async fn habits_survive_reopening_a_file() {
        let dir = std::env::temp_dir().join(format!("gb-test-{}", std::process::id()));
        let path = db_path_in(&dir);
        let today = chrono::NaiveDate::from_ymd_opt(2026, 11, 22).unwrap();
        let key = DbKey::from_bytes(crate::db_key::HOST_KEY);
        let first = Habits::new(SqlitePersistence::new(open(&path, &key).await.unwrap()));
        first
            .save_habit(contract::draft("Read"), today)
            .await
            .unwrap();
        let again = Habits::new(SqlitePersistence::new(open(&path, &key).await.unwrap()));
        let w = again.window(Cadence::Daily, today).await.unwrap();
        assert_eq!(w.len(), 1);
        assert_eq!(w[0].habit.title, "Read");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The engine is SQLCipher, not plain SQLite: the feature unification in
    /// Cargo.toml took effect.
    #[tokio::test]
    async fn the_engine_is_sqlcipher() {
        let pool = open_memory().await.unwrap();
        let v: Option<String> = sqlx::query_scalar("PRAGMA cipher_version")
            .fetch_optional(&pool)
            .await
            .unwrap();
        assert!(v.is_some_and(|v| !v.is_empty()), "no SQLCipher");
    }

    /// #79: the file, and its journal, hold no plaintext, and only the right
    /// key opens it.
    #[tokio::test]
    async fn the_file_is_encrypted_at_rest() {
        let dir = std::env::temp_dir().join(format!("gb-enc-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = db_path_in(&dir);
        let today = chrono::NaiveDate::from_ymd_opt(2026, 11, 22).unwrap();
        let key = DbKey::from_bytes(crate::db_key::HOST_KEY);
        let pool = open(&path, &key).await.unwrap();
        Habits::new(SqlitePersistence::new(pool.clone()))
            .save_habit(contract::draft("Zebrastreifen"), today)
            .await
            .unwrap();
        // Read every file while the pool is open, so a WAL or journal counts.
        for entry in std::fs::read_dir(&dir).unwrap() {
            let bytes = std::fs::read(entry.unwrap().path()).unwrap();
            assert!(!bytes.windows(13).any(|w| w == b"Zebrastreifen"));
            assert!(!bytes.starts_with(b"SQLite format 3"));
        }
        pool.close().await;

        let wrong = DbKey::from_bytes([1; crate::db_key::KEY_LEN]);
        assert!(open(&path, &wrong).await.is_err(), "a wrong key opens it");
        let plain = SqliteConnectOptions::new().filename(&path);
        let unkeyed = async {
            let pool = SqlitePoolOptions::new().connect_with(plain).await?;
            sqlx::query("SELECT count(*) FROM habit")
                .execute(&pool)
                .await
        };
        assert!(unkeyed.await.is_err(), "no key opens it");
        let _ = std::fs::remove_dir_all(dir);
    }
}
