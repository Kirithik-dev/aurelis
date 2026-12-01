pub mod migrations;

use std::ops::{Deref, DerefMut};
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};

use rusqlite::Connection;

use crate::errors::AppError;

/// Guard holding an active SQLite connection mutex.
pub struct DatabaseGuard<'a> {
    guard: MutexGuard<'a, Option<Connection>>,
}

impl Deref for DatabaseGuard<'_> {
    type Target = Connection;
    fn deref(&self) -> &Self::Target {
        self.guard
            .as_ref()
            .expect("DatabaseGuard only constructed when Connection is Some")
    }
}

impl DerefMut for DatabaseGuard<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.guard
            .as_mut()
            .expect("DatabaseGuard only constructed when Connection is Some")
    }
}

/// Shared SQLite database handle with WAL mode, foreign keys, and numbered migrations.
#[derive(Clone)]
pub struct Database {
    conn: Arc<Mutex<Option<Connection>>>,
}

impl Database {
    /// Opens or creates `library.db` at `db_path`, configures PRAGMAs, checks integrity,
    /// and applies pending schema migrations.
    pub fn open(db_path: &Path) -> Result<Self, AppError> {
        let mut conn = Connection::open(db_path).map_err(|err| {
            AppError::Database(format!(
                "Failed to open SQLite database at {}: {err}",
                db_path.display()
            ))
        })?;

        Self::configure_and_migrate(&mut conn, true)?;
        Ok(Self {
            conn: Arc::new(Mutex::new(Some(conn))),
        })
    }

    /// Opens an in-memory SQLite database for isolated unit tests.
    #[cfg(test)]
    pub fn open_in_memory() -> Result<Self, AppError> {
        let mut conn = Connection::open_in_memory()
            .map_err(|err| AppError::Database(format!("Failed to open in-memory DB: {err}")))?;
        Self::configure_and_migrate(&mut conn, false)?;
        Ok(Self {
            conn: Arc::new(Mutex::new(Some(conn))),
        })
    }

    fn configure_and_migrate(conn: &mut Connection, enable_wal: bool) -> Result<(), AppError> {
        conn.pragma_update(None, "foreign_keys", "ON")
            .map_err(|err| AppError::Database(format!("Failed to enable foreign_keys: {err}")))?;

        if enable_wal {
            let mode: String = conn
                .pragma_query_value(None, "journal_mode", |row| row.get(0))
                .map_err(|err| {
                    AppError::Database(format!("Failed to query journal_mode: {err}"))
                })?;
            if !mode.eq_ignore_ascii_case("wal") {
                conn.pragma_update(None, "journal_mode", "WAL")
                    .map_err(|err| {
                        AppError::Database(format!("Failed to enable WAL mode: {err}"))
                    })?;
            }
            conn.pragma_update(None, "synchronous", "NORMAL")
                .map_err(|err| AppError::Database(format!("Failed to set synchronous: {err}")))?;
        }

        conn.pragma_update(None, "busy_timeout", 5_000_i64)
            .map_err(|err| AppError::Database(format!("Failed to set busy_timeout: {err}")))?;

        let integrity: String = conn
            .query_row("PRAGMA quick_check(1)", [], |row| row.get(0))
            .map_err(|err| AppError::Database(format!("Database integrity check failed: {err}")))?;
        if !integrity.eq_ignore_ascii_case("ok") {
            return Err(AppError::Database(format!(
                "Database integrity check reported corruption: {integrity}"
            )));
        }

        migrations::run_migrations(conn)?;
        Ok(())
    }

    /// Acquires the database connection mutex if the database is still open.
    pub fn lock(&self) -> Result<DatabaseGuard<'_>, AppError> {
        let guard = self
            .conn
            .lock()
            .map_err(|_| AppError::Database("Database connection lock poisoned.".into()))?;
        if guard.is_none() {
            return Err(AppError::Database("Database connection is closed.".into()));
        }
        Ok(DatabaseGuard { guard })
    }

    /// Returns the highest applied schema migration version.
    pub fn schema_version(&self) -> Result<i64, AppError> {
        let conn = self.lock()?;
        conn.query_row(
            "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
            [],
            |row| row.get(0),
        )
        .map_err(|err| AppError::Database(format!("Failed to read schema version: {err}")))
    }

    /// Flushes WAL frames cleanly during application shutdown.
    pub fn shutdown(&self) {
        if let Ok(mut guard) = self.conn.lock() {
            if let Some(conn) = guard.as_mut() {
                let _ = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
            }
        }
    }

    /// Atomically clears all AURELIS-managed user data tables, truncates WAL,
    /// and closes the shared SQLite connection across all services so database,
    /// WAL, and SHM files can be safely removed on Windows.
    pub fn close_for_reset(&self) -> Result<(), AppError> {
        let mut guard = self
            .conn
            .lock()
            .map_err(|_| AppError::Database("Database connection lock poisoned.".into()))?;
        if let Some(conn) = guard.as_mut() {
            conn.execute_batch(
                "BEGIN IMMEDIATE;
                DELETE FROM playlist_tracks;
                DELETE FROM playlists;
                DELETE FROM favorites;
                DELETE FROM playback_history;
                DELETE FROM play_counts;
                DELETE FROM library_scans;
                DELETE FROM track_overrides;
                DELETE FROM tracks;
                DELETE FROM artwork_cache;
                DELETE FROM library_folders;
                DELETE FROM air_paired_devices;
                DELETE FROM app_settings;
                COMMIT;
                PRAGMA wal_checkpoint(TRUNCATE);",
            )
            .map_err(|e| AppError::Database(format!("Failed to clear database tables: {e}")))?;
        }
        // Drop the Connection while holding the lock so all cloned Database handles see None.
        let _closed = guard.take();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn temp_db_path(name: &str) -> PathBuf {
        let mut dir = std::env::temp_dir();
        dir.push(format!("aurelis_db_test_{}_{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp db dir");
        dir.join("library.db")
    }

    #[test]
    fn initializes_wal_mode_and_runs_migrations_idempotently() {
        let db_path = temp_db_path("wal");

        let db = Database::open(&db_path).expect("initial open");
        assert_eq!(db.schema_version().expect("version"), 6);

        {
            let conn = db.lock().expect("lock");
            let mode: String = conn
                .pragma_query_value(None, "journal_mode", |row| row.get(0))
                .expect("journal_mode");
            assert_eq!(mode.to_ascii_lowercase(), "wal");
        }
        db.shutdown();
        drop(db);

        // Repeat initialization preserves schema version without errors.
        let db2 = Database::open(&db_path).expect("repeat open");
        assert_eq!(db2.schema_version().expect("version after reopen"), 6);
        db2.shutdown();
        drop(db2);

        if let Some(parent) = db_path.parent() {
            let _ = std::fs::remove_dir_all(parent);
        }
    }

    #[test]
    fn rejects_corrupt_database_file_without_destroying_it() {
        let db_path = temp_db_path("corrupt");
        let corrupt_bytes = b"not a valid sqlite database header at all";
        std::fs::write(&db_path, corrupt_bytes).expect("write corrupt bytes");

        let result = Database::open(&db_path);
        assert!(matches!(result, Err(AppError::Database(_))));
        assert_eq!(std::fs::read(&db_path).unwrap(), corrupt_bytes);

        if let Some(parent) = db_path.parent() {
            let _ = std::fs::remove_dir_all(parent);
        }
    }

    #[test]
    fn close_for_reset_clears_data_closes_handles_and_preserves_music_files() {
        let root = std::env::temp_dir().join(format!("aurelis_stage2_{}", uuid::Uuid::new_v4()));
        let app_data_dir = root.join("app_data");
        let music_dir = root.join("user_music");
        std::fs::create_dir_all(&app_data_dir).unwrap();
        std::fs::create_dir_all(&music_dir).unwrap();

        let mp3_path = music_dir.join("song.mp3");
        let mp3_bytes = b"ID3-test-audio-bytes-preserved";
        std::fs::write(&mp3_path, mp3_bytes).unwrap();

        let db_path = app_data_dir.join("library.db");
        let db = Database::open(&db_path).expect("open db");
        let cloned_handle = db.clone();

        {
            let conn = db.lock().unwrap();
            conn.execute(
                "INSERT INTO app_settings (key, value_json, updated_at) VALUES ('app_settings', '{\"displayName\":\"Kirithik\"}', datetime('now'))",
                [],
            )
            .unwrap();
        }

        // Close for reset must clear tables and drop the underlying Connection across all clones.
        db.close_for_reset().expect("close_for_reset");
        assert!(matches!(cloned_handle.lock(), Err(AppError::Database(_))));

        // Deleting app_data_dir (including library.db, -wal, -shm) must succeed on Windows.
        std::fs::remove_dir_all(&app_data_dir).expect("remove app_data_dir after close");
        assert!(!db_path.exists());

        // Original music file in user_music must remain untouched.
        assert!(mp3_path.exists());
        assert_eq!(std::fs::read(&mp3_path).unwrap(), mp3_bytes);

        // Fresh reopen has no saved identity.
        std::fs::create_dir_all(&app_data_dir).unwrap();
        let fresh_db = Database::open(&db_path).expect("reopen fresh db");
        {
            let conn = fresh_db.lock().unwrap();
            let count: i64 = conn
                .query_row("SELECT COUNT(*) FROM app_settings", [], |r| r.get(0))
                .unwrap();
            assert_eq!(count, 0);
        }
        fresh_db.shutdown();
        drop(fresh_db);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn air_paired_devices_table_preserved_for_backward_compatibility() {
        let db = Database::open_in_memory().expect("open in-memory");
        {
            let conn = db.lock().unwrap();
            let exists: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='air_paired_devices'",
                    [],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(exists, 1);
        }
        db.close_for_reset().expect("close_for_reset");
    }
}
