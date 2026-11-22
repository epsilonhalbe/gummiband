//! Storage: sqlx + bundled SQLite behind the core `Persistence` seam.

use std::path::{Path, PathBuf};

use gummiband_core::{
    Cadence, Habit, HabitId, Level, NewHabit, Period, Persistence, StorageError, Version, VersionId,
};
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use sqlx::{Row, SqlitePool};

pub const DB_FILE: &str = "gummiband.db";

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

pub async fn open(path: &Path) -> Result<SqlitePool, sqlx::Error> {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let opts = SqliteConnectOptions::new()
        .filename(path)
        .create_if_missing(true)
        .foreign_keys(true);
    migrated(SqlitePoolOptions::new().connect_with(opts).await?).await
}

#[cfg(test)]
/// In-memory database (single connection: each memory connection is its own db).
pub async fn open_memory() -> Result<SqlitePool, sqlx::Error> {
    let opts = SqliteConnectOptions::new()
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

fn storage(e: sqlx::Error) -> StorageError {
    StorageError(e.to_string())
}

fn corrupt(what: &str, value: &str) -> StorageError {
    StorageError(format!("unreadable {what} in database: {value:?}"))
}

impl Persistence for SqlitePersistence {
    async fn insert_habit(&self, new: NewHabit) -> Result<Habit, StorageError> {
        let mut tx = self.pool.begin().await.map_err(storage)?;
        let habit_id =
            sqlx::query("INSERT INTO habit (title, cadence, created_period) VALUES (?, ?, ?)")
                .bind(&new.title)
                .bind(new.cadence.as_str())
                .bind(new.created.key())
                .execute(&mut *tx)
                .await
                .map_err(storage)?
                .last_insert_rowid();
        let mut versions = Vec::new();
        for (level, text) in new.versions {
            let id = sqlx::query("INSERT INTO version (habit_id, level, text) VALUES (?, ?, ?)")
                .bind(habit_id)
                .bind(level.as_str())
                .bind(&text)
                .execute(&mut *tx)
                .await
                .map_err(storage)?
                .last_insert_rowid();
            versions.push(Version {
                id: VersionId(id),
                level,
                text,
                archived: false,
            });
        }
        tx.commit().await.map_err(storage)?;
        Ok(Habit {
            id: HabitId(habit_id),
            title: new.title,
            cadence: new.cadence,
            created: new.created,
            versions,
        })
    }

    async fn habits(&self, cadence: Cadence) -> Result<Vec<Habit>, StorageError> {
        let rows = sqlx::query(
            "SELECT id, title, created_period FROM habit WHERE cadence = ? ORDER BY id",
        )
        .bind(cadence.as_str())
        .fetch_all(&self.pool)
        .await
        .map_err(storage)?;
        let mut habits = Vec::new();
        for row in rows {
            let id: i64 = row.get("id");
            let key: String = row.get("created_period");
            let created = Period::from_key(cadence, &key).ok_or_else(|| corrupt("period", &key))?;
            let version_rows = sqlx::query(
                "SELECT id, level, text, archived FROM version WHERE habit_id = ? ORDER BY id",
            )
            .bind(id)
            .fetch_all(&self.pool)
            .await
            .map_err(storage)?;
            let mut versions = Vec::new();
            for v in version_rows {
                let level: String = v.get("level");
                versions.push(Version {
                    id: VersionId(v.get("id")),
                    level: Level::parse(&level).ok_or_else(|| corrupt("level", &level))?,
                    text: v.get("text"),
                    archived: v.get::<i64, _>("archived") != 0,
                });
            }
            habits.push(Habit {
                id: HabitId(id),
                title: row.get("title"),
                cadence,
                created,
                versions,
            });
        }
        Ok(habits)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gummiband_core::Habits;
    use gummiband_core::test_support::contract;

    #[test]
    fn path_is_inside_data_dir() {
        assert_eq!(
            db_path_in(Path::new("/data/files")),
            Path::new("/data/files/gummiband.db")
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
        assert_eq!(n, 1);
    }

    #[tokio::test]
    async fn sqlx_adapter_satisfies_the_contract() {
        contract::run_all(|| async { SqlitePersistence::new(open_memory().await.unwrap()) }).await;
    }

    #[tokio::test]
    async fn habits_survive_reopening_a_file() {
        let dir = std::env::temp_dir().join(format!("gb-test-{}", std::process::id()));
        let path = db_path_in(&dir);
        let today = chrono::NaiveDate::from_ymd_opt(2026, 11, 22).unwrap();
        let first = Habits::new(SqlitePersistence::new(open(&path).await.unwrap()));
        first
            .save_habit(contract::draft("Read"), today)
            .await
            .unwrap();
        let again = Habits::new(SqlitePersistence::new(open(&path).await.unwrap()));
        let w = again.window(Cadence::Daily, today).await.unwrap();
        assert_eq!(w.len(), 1);
        assert_eq!(w[0].habit.title, "Read");
        let _ = std::fs::remove_dir_all(dir);
    }
}
