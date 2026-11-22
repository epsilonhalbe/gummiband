//! Storage spike (#13): sqlx + bundled SQLite. Not the Persistence trait.

use std::path::{Path, PathBuf};

use sqlx::SqlitePool;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};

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

/// Write one row and read it back; returns (id, text, sqlite_version).
pub async fn round_trip(
    pool: &SqlitePool,
    text: &str,
) -> Result<(i64, String, String), sqlx::Error> {
    let id = sqlx::query("INSERT INTO spike_note (text) VALUES (?)")
        .bind(text)
        .execute(pool)
        .await?
        .last_insert_rowid();
    let back: String = sqlx::query_scalar("SELECT text FROM spike_note WHERE id = ?")
        .bind(id)
        .fetch_one(pool)
        .await?;
    let ver: String = sqlx::query_scalar("SELECT sqlite_version()")
        .fetch_one(pool)
        .await?;
    Ok((id, back, ver))
}

#[cfg(test)]
mod tests {
    use super::*;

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
    async fn migration_applies_and_row_round_trips() {
        let pool = open_memory().await.unwrap();
        let (_, back, _) = round_trip(&pool, "hello").await.unwrap();
        assert_eq!(back, "hello");
        let n: i64 = sqlx::query_scalar("SELECT count(*) FROM _sqlx_migrations")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(n, 1);
    }

    #[tokio::test]
    async fn migrations_are_idempotent_on_a_file() {
        let dir = std::env::temp_dir().join(format!("gb-test-{}", std::process::id()));
        let path = db_path_in(&dir);
        open(&path).await.unwrap().close().await;
        let pool = open(&path).await.unwrap();
        round_trip(&pool, "x").await.unwrap();
        let _ = std::fs::remove_dir_all(dir);
    }
}
