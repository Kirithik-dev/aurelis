pub mod migrations;

use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};

use rusqlite::Connection;

use crate::errors::AppError;

/// Shared SQLite database handle with WAL mode, foreign keys, and numbered migrations.
#[derive(Clone)]
pub struct Database {
    conn: Arc<Mutex<Connection>>,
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
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    /// Opens an in-memory SQLite database for isolated unit tests.
    #[cfg(test)]
    pub fn open_in_memory() -> Result<Self, AppError> {
        let mut conn = Connection::open_in_memory()
            .map_err(|err| AppError::Database(format!("Failed to open in-memory DB: {err}")))?;
        Self::configure_and_migrate(&mut conn, false)?;
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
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

    /// Acquires the database connection mutex.
    pub fn lock(&self) -> Result<MutexGuard<'_, Connection>, AppError> {
        self.conn
            .lock()
            .map_err(|_| AppError::Database("Database connection lock poisoned.".into()))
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
        if let Ok(conn) = self.conn.lock() {
            let _ = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
        }
    }

    /// Atomically clears all AURELIS-managed user data tables while keeping
    /// the database connection and schema intact, then truncates the WAL file.
    pub fn reset_all_user_data(&self) -> Result<(), AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Internal("Database lock poisoned.".into()))?;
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
        .map_err(|e| AppError::Internal(e.to_string()))?;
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
}
