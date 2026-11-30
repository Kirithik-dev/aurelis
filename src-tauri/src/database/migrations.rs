use rusqlite::Connection;

use crate::errors::AppError;

struct Migration {
    version: i64,
    name: &'static str,
    sql: &'static str,
}

const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 1,
        name: "001_initial_foundation",
        sql: r#"
            CREATE TABLE IF NOT EXISTS app_settings (
                key TEXT PRIMARY KEY NOT NULL,
                value_json TEXT NOT NULL,
                updated_at TEXT NOT NULL DEFAULT (datetime('now'))
            );
        "#,
    },
    Migration {
        version: 2,
        name: "002_music_library",
        sql: r#"
            CREATE TABLE IF NOT EXISTS library_folders (
                id TEXT PRIMARY KEY NOT NULL,
                path TEXT UNIQUE NOT NULL,
                name TEXT NOT NULL,
                added_at TEXT NOT NULL DEFAULT (datetime('now')),
                last_scanned_at TEXT
            );

            CREATE TABLE IF NOT EXISTS artwork_cache (
                hash TEXT PRIMARY KEY NOT NULL,
                file_name TEXT NOT NULL,
                mime_type TEXT NOT NULL,
                byte_size INTEGER NOT NULL,
                created_at TEXT NOT NULL DEFAULT (datetime('now'))
            );

            CREATE TABLE IF NOT EXISTS tracks (
                id TEXT PRIMARY KEY NOT NULL,
                folder_id TEXT REFERENCES library_folders(id) ON DELETE SET NULL,
                file_path TEXT UNIQUE NOT NULL,
                file_name TEXT NOT NULL,
                file_size INTEGER NOT NULL,
                modified_ms INTEGER NOT NULL,
                format TEXT NOT NULL,
                duration_ms INTEGER,
                sample_rate INTEGER,
                channels INTEGER,
                title TEXT NOT NULL,
                artist TEXT NOT NULL,
                album TEXT NOT NULL,
                album_artist TEXT,
                track_number INTEGER,
                artwork_hash TEXT REFERENCES artwork_cache(hash) ON DELETE SET NULL,
                available INTEGER NOT NULL DEFAULT 1,
                date_added TEXT NOT NULL DEFAULT (datetime('now')),
                last_scanned_at TEXT NOT NULL DEFAULT (datetime('now'))
            );

            CREATE TABLE IF NOT EXISTS track_overrides (
                track_id TEXT PRIMARY KEY NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
                title TEXT,
                artist TEXT,
                album TEXT,
                artwork_hash TEXT,
                updated_at TEXT NOT NULL DEFAULT (datetime('now'))
            );

            CREATE TABLE IF NOT EXISTS library_scans (
                id TEXT PRIMARY KEY NOT NULL,
                started_at TEXT NOT NULL DEFAULT (datetime('now')),
                finished_at TEXT,
                status TEXT NOT NULL,
                discovered_count INTEGER NOT NULL DEFAULT 0,
                imported_count INTEGER NOT NULL DEFAULT 0,
                skipped_count INTEGER NOT NULL DEFAULT 0,
                error_count INTEGER NOT NULL DEFAULT 0
            );

            CREATE INDEX IF NOT EXISTS idx_tracks_title ON tracks(title);
            CREATE INDEX IF NOT EXISTS idx_tracks_artist ON tracks(artist);
            CREATE INDEX IF NOT EXISTS idx_tracks_album ON tracks(album);
            CREATE INDEX IF NOT EXISTS idx_tracks_folder_id ON tracks(folder_id);
            CREATE INDEX IF NOT EXISTS idx_tracks_available ON tracks(available);
            CREATE INDEX IF NOT EXISTS idx_tracks_size_duration ON tracks(file_size, duration_ms);
        "#,
    },
    Migration {
        version: 3,
        name: "003_listening_history",
        sql: r#"
            CREATE TABLE IF NOT EXISTS playback_history (
                id TEXT PRIMARY KEY NOT NULL,
                track_id TEXT NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
                played_at TEXT NOT NULL DEFAULT (datetime('now'))
            );

            CREATE TABLE IF NOT EXISTS play_counts (
                track_id TEXT PRIMARY KEY NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
                play_count INTEGER NOT NULL DEFAULT 0,
                last_played_at TEXT NOT NULL DEFAULT (datetime('now'))
            );

            CREATE INDEX IF NOT EXISTS idx_playback_history_played_at
                ON playback_history(played_at DESC);
            CREATE INDEX IF NOT EXISTS idx_play_counts_count
                ON play_counts(play_count DESC, last_played_at DESC);
        "#,
    },
    Migration {
        version: 4,
        name: "004_playlists",
        sql: r#"
            CREATE TABLE IF NOT EXISTS playlists (
                id TEXT PRIMARY KEY NOT NULL,
                name TEXT NOT NULL,
                created_at TEXT NOT NULL DEFAULT (datetime('now')),
                updated_at TEXT NOT NULL DEFAULT (datetime('now')),
                sort_order INTEGER NOT NULL DEFAULT 0,
                artwork_path TEXT
            );

            CREATE TABLE IF NOT EXISTS playlist_tracks (
                playlist_id TEXT NOT NULL REFERENCES playlists(id) ON DELETE CASCADE,
                track_id TEXT NOT NULL UNIQUE REFERENCES tracks(id) ON DELETE CASCADE,
                position INTEGER NOT NULL,
                added_at TEXT NOT NULL DEFAULT (datetime('now')),
                PRIMARY KEY (playlist_id, track_id),
                UNIQUE (playlist_id, position)
            );

            CREATE INDEX IF NOT EXISTS idx_playlists_sort_order
                ON playlists(sort_order ASC, created_at ASC);
            CREATE INDEX IF NOT EXISTS idx_playlist_tracks_playlist_pos
                ON playlist_tracks(playlist_id, position ASC);
            CREATE INDEX IF NOT EXISTS idx_playlist_tracks_track_id
                ON playlist_tracks(track_id);
        "#,
    },
    Migration {
        version: 5,
        name: "005_milestone5_listening_experience",
        sql: r#"
            ALTER TABLE tracks ADD COLUMN release_year INTEGER;

            CREATE TABLE IF NOT EXISTS favorites (
                track_id TEXT PRIMARY KEY NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
                added_at TEXT NOT NULL DEFAULT (datetime('now'))
            );

            CREATE INDEX IF NOT EXISTS idx_favorites_added_at
                ON favorites(added_at DESC);
            CREATE INDEX IF NOT EXISTS idx_tracks_artist
                ON tracks(artist COLLATE NOCASE);
            CREATE INDEX IF NOT EXISTS idx_tracks_album
                ON tracks(album COLLATE NOCASE);
        "#,
    },
    Migration {
        version: 6,
        name: "006_aurelis_air",
        sql: r#"
            CREATE TABLE IF NOT EXISTS air_paired_devices (
                device_id TEXT PRIMARY KEY NOT NULL,
                device_name TEXT NOT NULL,
                token_hash TEXT NOT NULL,
                last_seq INTEGER NOT NULL DEFAULT 0,
                created_at TEXT NOT NULL DEFAULT (datetime('now')),
                last_seen_at TEXT NOT NULL DEFAULT (datetime('now'))
            );
        "#,
    },
];

/// Applies all pending numbered migrations inside individual transactions.
pub fn run_migrations(conn: &mut Connection) -> Result<i64, AppError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
            version INTEGER PRIMARY KEY NOT NULL,
            name TEXT NOT NULL,
            applied_at TEXT NOT NULL DEFAULT (datetime('now'))
        );",
    )
    .map_err(|err| {
        AppError::Database(format!("Failed to ensure schema_migrations table: {err}"))
    })?;

    let current_version: i64 = conn
        .query_row(
            "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
            [],
            |row| row.get(0),
        )
        .map_err(|err| AppError::Database(format!("Failed to query schema version: {err}")))?;

    for migration in MIGRATIONS {
        if migration.version <= current_version {
            continue;
        }

        let tx = conn.transaction().map_err(|err| {
            AppError::Database(format!(
                "Failed to begin transaction for migration {}: {err}",
                migration.name
            ))
        })?;

        tx.execute_batch(migration.sql).map_err(|err| {
            AppError::Database(format!("Migration {} failed: {err}", migration.name))
        })?;

        tx.execute(
            "INSERT INTO schema_migrations (version, name) VALUES (?1, ?2)",
            rusqlite::params![migration.version, migration.name],
        )
        .map_err(|err| {
            AppError::Database(format!(
                "Failed to record migration {} in schema_migrations: {err}",
                migration.name
            ))
        })?;

        tx.commit().map_err(|err| {
            AppError::Database(format!(
                "Failed to commit migration {}: {err}",
                migration.name
            ))
        })?;

        tracing::info!(
            version = migration.version,
            name = migration.name,
            "Applied SQLite schema migration"
        );
    }

    conn.query_row(
        "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
        [],
        |row| row.get(0),
    )
    .map_err(|err| AppError::Database(format!("Failed to verify final schema version: {err}")))
}
