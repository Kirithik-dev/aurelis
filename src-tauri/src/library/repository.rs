use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use rusqlite::{params, OptionalExtension};
use uuid::Uuid;

use crate::database::Database;
use crate::domain::{
    AlbumDetail, AlbumSummary, ArtistDetail, ArtistSummary, ImportAction, ImportCandidate,
    ImportDecision, LibraryFolder, PopularTrackSummary, TrackSummary,
};
use crate::errors::AppError;
use crate::library::artwork::CachedArtwork;

/// Lightweight stamp used to avoid re-reading unchanged audio files during scans.
#[derive(Debug, Clone)]
pub struct ExistingTrackStamp {
    pub id: String,
    pub file_size: u64,
    pub modified_ms: i64,
    pub available: bool,
}

/// Result of committing an Import Review batch.
#[derive(Debug, Clone, Default)]
pub struct ImportCommitResult {
    pub imported_count: usize,
    pub replaced_count: usize,
    pub skipped_count: usize,
}

/// Result of reconciling tracked library files against disk existence.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IntegrityCheckResult {
    pub missing_ids: Vec<String>,
    pub restored_ids: Vec<String>,
}

/// Track record resolved from SQLite for validated permanent deletion.
#[derive(Debug, Clone)]
pub struct TrackDeleteCandidate {
    pub id: String,
    pub title: String,
    pub file_path: String,
    pub artwork_hash: Option<String>,
}

/// Normalizes a local filesystem path for stable Windows comparison without `\\?\` prefixes.
pub fn normalize_path(path: &Path) -> String {
    let resolved = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let s = resolved.to_string_lossy();
    s.strip_prefix(r"\\?\").unwrap_or(&s).to_string()
}

pub(crate) fn normalize_comparable_path(raw: &str) -> String {
    let stripped = raw.strip_prefix(r"\\?\").unwrap_or(raw);
    #[cfg(windows)]
    {
        stripped.replace('/', "\\").to_ascii_lowercase()
    }
    #[cfg(not(windows))]
    {
        stripped.to_string()
    }
}

fn path_matches_any(track_path: &str, changed_normalized: &[String]) -> bool {
    let track_norm = normalize_comparable_path(track_path);
    changed_normalized.iter().any(|target| {
        if track_norm == *target {
            return true;
        }
        let sep = std::path::MAIN_SEPARATOR;
        let prefix = if target.ends_with(sep) {
            target.clone()
        } else {
            format!("{target}{sep}")
        };
        track_norm.starts_with(&prefix)
    })
}

/// SQLite repository for music folders, indexed tracks, overrides, and artwork metadata.
#[derive(Clone)]
pub struct LibraryRepository {
    db: Database,
}

impl LibraryRepository {
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    pub fn list_folders(&self) -> Result<Vec<LibraryFolder>, AppError> {
        let conn = self.db.lock()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, path, name, added_at, last_scanned_at
                 FROM library_folders
                 ORDER BY added_at ASC",
            )
            .map_err(|err| AppError::Database(format!("Failed to prepare list_folders: {err}")))?;

        let rows = stmt
            .query_map([], |row| {
                Ok(LibraryFolder {
                    id: row.get(0)?,
                    path: row.get(1)?,
                    name: row.get(2)?,
                    added_at: row.get(3)?,
                    last_scanned_at: row.get(4)?,
                })
            })
            .map_err(|err| AppError::Database(format!("Failed to query library_folders: {err}")))?;

        let mut folders = Vec::new();
        for row in rows {
            folders
                .push(row.map_err(|err| AppError::Database(format!("Invalid folder row: {err}")))?);
        }
        Ok(folders)
    }

    /// Registers a local folder in `library_folders` (idempotent if already registered).
    pub fn register_folder(&self, path: &Path) -> Result<LibraryFolder, AppError> {
        if !path.exists() {
            return Err(AppError::FileNotFound(path.display().to_string()));
        }
        if !path.is_dir() {
            return Err(AppError::InvalidInput(format!(
                "Selected path is not a folder: {}",
                path.display()
            )));
        }

        let normalized = normalize_path(path);
        let folder_name = Path::new(&normalized)
            .file_name()
            .and_then(|n| n.to_str())
            .filter(|s| !s.is_empty())
            .unwrap_or(&normalized)
            .to_string();

        let conn = self.db.lock()?;
        if let Some(existing) = conn
            .query_row(
                "SELECT id, path, name, added_at, last_scanned_at
                 FROM library_folders WHERE path = ?1",
                [&normalized],
                |row| {
                    Ok(LibraryFolder {
                        id: row.get(0)?,
                        path: row.get(1)?,
                        name: row.get(2)?,
                        added_at: row.get(3)?,
                        last_scanned_at: row.get(4)?,
                    })
                },
            )
            .optional()
            .map_err(|err| AppError::Database(format!("Failed to check existing folder: {err}")))?
        {
            return Ok(existing);
        }

        let id = Uuid::new_v4().to_string();
        conn.execute(
            "INSERT INTO library_folders (id, path, name) VALUES (?1, ?2, ?3)",
            params![id, normalized, folder_name],
        )
        .map_err(|err| AppError::Database(format!("Failed to register folder: {err}")))?;

        conn.query_row(
            "SELECT id, path, name, added_at, last_scanned_at
             FROM library_folders WHERE id = ?1",
            [&id],
            |row| {
                Ok(LibraryFolder {
                    id: row.get(0)?,
                    path: row.get(1)?,
                    name: row.get(2)?,
                    added_at: row.get(3)?,
                    last_scanned_at: row.get(4)?,
                })
            },
        )
        .map_err(|err| AppError::Database(format!("Failed to fetch registered folder: {err}")))
    }

    /// Removes a folder from the library index without deleting any files on disk.
    pub fn remove_folder(&self, folder_id: &str) -> Result<(), AppError> {
        let mut conn = self.db.lock()?;
        let tx = conn.transaction().map_err(|err| {
            AppError::Database(format!("Failed to start remove_folder transaction: {err}"))
        })?;

        tx.execute("DELETE FROM tracks WHERE folder_id = ?1", [folder_id])
            .map_err(|err| AppError::Database(format!("Failed to remove folder tracks: {err}")))?;

        let deleted = tx
            .execute("DELETE FROM library_folders WHERE id = ?1", [folder_id])
            .map_err(|err| AppError::Database(format!("Failed to remove folder: {err}")))?;

        if deleted == 0 {
            return Err(AppError::InvalidInput(
                "Folder not found in library.".into(),
            ));
        }

        tx.commit()
            .map_err(|err| AppError::Database(format!("Failed to commit remove_folder: {err}")))?;
        Ok(())
    }

    pub fn touch_folder_scanned(&self, folder_id: &str) -> Result<(), AppError> {
        let conn = self.db.lock()?;
        conn.execute(
            "UPDATE library_folders SET last_scanned_at = datetime('now') WHERE id = ?1",
            [folder_id],
        )
        .map_err(|err| AppError::Database(format!("Failed to update last_scanned_at: {err}")))?;
        Ok(())
    }

    pub fn list_tracks(&self) -> Result<Vec<TrackSummary>, AppError> {
        let conn = self.db.lock()?;
        let mut stmt = conn
            .prepare(
                "SELECT
                    t.id,
                    t.folder_id,
                    t.file_path,
                    t.file_name,
                    COALESCE(o.title, t.title) AS display_title,
                    COALESCE(o.artist, t.artist) AS display_artist,
                    COALESCE(o.album, t.album) AS display_album,
                    t.album_artist,
                    t.track_number,
                    t.duration_ms,
                    t.format,
                    t.sample_rate,
                    t.channels,
                    t.file_size,
                    COALESCE(o.artwork_hash, t.artwork_hash) AS display_artwork,
                    t.available,
                    t.date_added,
                    t.release_year
                 FROM tracks t
                 LEFT JOIN track_overrides o ON o.track_id = t.id
                 WHERE t.available = 1
                 ORDER BY display_title COLLATE NOCASE ASC, t.file_name COLLATE NOCASE ASC",
            )
            .map_err(|err| AppError::Database(format!("Failed to prepare list_tracks: {err}")))?;

        let rows = stmt
            .query_map([], map_track_row)
            .map_err(|err| AppError::Database(format!("Failed to query tracks: {err}")))?;

        let mut tracks = Vec::new();
        for row in rows {
            tracks
                .push(row.map_err(|err| AppError::Database(format!("Invalid track row: {err}")))?);
        }
        Ok(tracks)
    }

    /// Returns all registered tracks regardless of availability (for diagnostics and admin).
    pub fn list_all_tracks(&self) -> Result<Vec<TrackSummary>, AppError> {
        let conn = self.db.lock()?;
        let mut stmt = conn
            .prepare(
                "SELECT
                    t.id,
                    t.folder_id,
                    t.file_path,
                    t.file_name,
                    COALESCE(o.title, t.title) AS display_title,
                    COALESCE(o.artist, t.artist) AS display_artist,
                    COALESCE(o.album, t.album) AS display_album,
                    t.album_artist,
                    t.track_number,
                    t.duration_ms,
                    t.format,
                    t.sample_rate,
                    t.channels,
                    t.file_size,
                    COALESCE(o.artwork_hash, t.artwork_hash) AS display_artwork,
                    t.available,
                    t.date_added,
                    t.release_year
                 FROM tracks t
                 LEFT JOIN track_overrides o ON o.track_id = t.id
                 ORDER BY display_title COLLATE NOCASE ASC, t.file_name COLLATE NOCASE ASC",
            )
            .map_err(|err| {
                AppError::Database(format!("Failed to prepare list_all_tracks: {err}"))
            })?;

        let rows = stmt
            .query_map([], map_track_row)
            .map_err(|err| AppError::Database(format!("Failed to query all tracks: {err}")))?;

        let mut tracks = Vec::new();
        for row in rows {
            tracks
                .push(row.map_err(|err| AppError::Database(format!("Invalid track row: {err}")))?);
        }
        Ok(tracks)
    }

    pub fn get_track(&self, track_id: &str) -> Result<Option<TrackSummary>, AppError> {
        let conn = self.db.lock()?;
        conn.query_row(
            "SELECT
                t.id,
                t.folder_id,
                t.file_path,
                t.file_name,
                COALESCE(o.title, t.title),
                COALESCE(o.artist, t.artist),
                COALESCE(o.album, t.album),
                t.album_artist,
                t.track_number,
                t.duration_ms,
                t.format,
                t.sample_rate,
                t.channels,
                t.file_size,
                COALESCE(o.artwork_hash, t.artwork_hash),
                t.available,
                t.date_added,
                t.release_year
             FROM tracks t
             LEFT JOIN track_overrides o ON o.track_id = t.id
             WHERE t.id = ?1",
            [track_id],
            map_track_row,
        )
        .optional()
        .map_err(|err| AppError::Database(format!("Failed to fetch track: {err}")))
    }

    pub fn find_by_path(&self, file_path: &str) -> Result<Option<ExistingTrackStamp>, AppError> {
        let conn = self.db.lock()?;
        conn.query_row(
            "SELECT id, file_size, modified_ms, available FROM tracks WHERE file_path = ?1",
            [file_path],
            |row| {
                let size_i64: i64 = row.get(1)?;
                let avail_i64: i64 = row.get(3)?;
                Ok(ExistingTrackStamp {
                    id: row.get(0)?,
                    file_size: size_i64.max(0) as u64,
                    modified_ms: row.get(2)?,
                    available: avail_i64 != 0,
                })
            },
        )
        .optional()
        .map_err(|err| AppError::Database(format!("Failed to look up track by path: {err}")))
    }

    pub fn set_track_availability(&self, track_id: &str, available: bool) -> Result<(), AppError> {
        let conn = self.db.lock()?;
        conn.execute(
            "UPDATE tracks SET available = ?1, last_scanned_at = datetime('now') WHERE id = ?2",
            params![i64::from(available), track_id],
        )
        .map_err(|err| AppError::Database(format!("Failed to update availability: {err}")))?;
        Ok(())
    }

    /// Verifies that all registered track files physically exist on disk.
    /// Marks missing files as `available = 0`, and restored files as `available = 1`.
    /// Returns the count of missing files detected.
    pub fn verify_files_integrity(&self) -> Result<usize, AppError> {
        Ok(self.verify_files_integrity_detailed()?.missing_ids.len())
    }

    /// Verifies all registered tracks against disk existence and returns changed track IDs.
    pub fn verify_files_integrity_detailed(&self) -> Result<IntegrityCheckResult, AppError> {
        let candidates = self.load_integrity_candidates()?;
        self.reconcile_integrity_candidates(candidates)
    }

    /// Reconciles availability ONLY for tracked files matching `changed_paths` (or inside
    /// a changed directory path), avoiding full-library scans on filesystem events.
    pub fn verify_paths_integrity(
        &self,
        changed_paths: &[PathBuf],
    ) -> Result<IntegrityCheckResult, AppError> {
        if changed_paths.is_empty() {
            return Ok(IntegrityCheckResult::default());
        }
        let changed_norm: Vec<String> = changed_paths
            .iter()
            .map(|p| normalize_comparable_path(&p.to_string_lossy()))
            .collect();
        let candidates: Vec<(String, String, bool)> = self
            .load_integrity_candidates()?
            .into_iter()
            .filter(|(_, path, _)| path_matches_any(path, &changed_norm))
            .collect();
        if candidates.is_empty() {
            return Ok(IntegrityCheckResult::default());
        }
        self.reconcile_integrity_candidates(candidates)
    }

    /// Returns `(recursive_folders, non_recursive_parent_dirs)` covering all registered folders
    /// and individually imported tracks.
    pub fn list_watch_targets(&self) -> Result<(Vec<PathBuf>, Vec<PathBuf>), AppError> {
        let folders = self.list_folders()?;
        let mut recursive_roots: Vec<PathBuf> = Vec::new();
        let mut recursive_norm: Vec<String> = Vec::new();
        for f in folders {
            let pb = PathBuf::from(&f.path);
            if pb.is_dir() {
                recursive_norm.push(normalize_comparable_path(&f.path));
                recursive_roots.push(pb);
            }
        }

        let conn = self.db.lock()?;
        let mut stmt = conn
            .prepare("SELECT DISTINCT file_path FROM tracks")
            .map_err(|err| AppError::Database(format!("Failed to prepare watch targets: {err}")))?;
        let rows = stmt
            .query_map([], |row| row.get::<_, String>(0))
            .map_err(|err| AppError::Database(format!("Failed to query track paths: {err}")))?;

        let mut seen_parents = HashSet::new();
        let mut parent_dirs = Vec::new();
        for row in rows {
            let file_path =
                row.map_err(|err| AppError::Database(format!("Invalid track path row: {err}")))?;
            if path_matches_any(&file_path, &recursive_norm) {
                continue;
            }
            if let Some(parent) = Path::new(&file_path).parent() {
                if parent.is_dir() {
                    let key = normalize_comparable_path(&parent.to_string_lossy());
                    if seen_parents.insert(key) {
                        parent_dirs.push(parent.to_path_buf());
                    }
                }
            }
        }

        Ok((recursive_roots, parent_dirs))
    }

    fn load_integrity_candidates(&self) -> Result<Vec<(String, String, bool)>, AppError> {
        let conn = self.db.lock()?;
        let mut stmt = conn
            .prepare("SELECT id, file_path, available FROM tracks")
            .map_err(|err| {
                AppError::Database(format!("Failed to prepare integrity check: {err}"))
            })?;

        let rows = stmt
            .query_map([], |row| {
                let id: String = row.get(0)?;
                let path: String = row.get(1)?;
                let avail_i64: i64 = row.get(2)?;
                Ok((id, path, avail_i64 != 0))
            })
            .map_err(|err| {
                AppError::Database(format!("Failed to query tracks for integrity: {err}"))
            })?;

        let mut candidates = Vec::new();
        for row in rows {
            candidates
                .push(row.map_err(|err| AppError::Database(format!("Invalid track row: {err}")))?);
        }
        Ok(candidates)
    }

    fn reconcile_integrity_candidates(
        &self,
        candidates: Vec<(String, String, bool)>,
    ) -> Result<IntegrityCheckResult, AppError> {
        let mut to_mark_unavailable = Vec::new();
        let mut to_mark_available = Vec::new();

        for (id, path, available) in candidates {
            let exists = std::path::Path::new(&path).is_file();
            if !exists && available {
                to_mark_unavailable.push(id);
            } else if exists && !available {
                to_mark_available.push(id);
            }
        }

        if !to_mark_unavailable.is_empty() || !to_mark_available.is_empty() {
            let conn = self.db.lock()?;
            let tx = conn
                .unchecked_transaction()
                .map_err(|err| AppError::Database(format!("Failed to begin transaction: {err}")))?;
            for id in &to_mark_unavailable {
                tx.execute(
                    "UPDATE tracks SET available = 0, last_scanned_at = datetime('now') WHERE id = ?1",
                    [id],
                )
                .map_err(|err| AppError::Database(format!("Failed to mark missing: {err}")))?;
            }
            for id in &to_mark_available {
                tx.execute(
                    "UPDATE tracks SET available = 1, last_scanned_at = datetime('now') WHERE id = ?1",
                    [id],
                )
                .map_err(|err| AppError::Database(format!("Failed to restore available: {err}")))?;
            }
            tx.commit().map_err(|err| {
                AppError::Database(format!("Failed to commit integrity updates: {err}"))
            })?;
            tracing::info!(
                missing = to_mark_unavailable.len(),
                restored = to_mark_available.len(),
                "Filesystem integrity check completed"
            );
        }

        Ok(IntegrityCheckResult {
            missing_ids: to_mark_unavailable,
            restored_ids: to_mark_available,
        })
    }

    /// Permanently removes library entries whose files are marked unavailable (`available = 0`).
    pub fn remove_unavailable_tracks(&self) -> Result<usize, AppError> {
        let conn = self.db.lock()?;
        let count = conn
            .execute("DELETE FROM tracks WHERE available = 0", [])
            .map_err(|err| {
                AppError::Database(format!("Failed to remove unavailable tracks: {err}"))
            })?;
        Ok(count)
    }

    /// Permanently removes a single track by ID from the library database.
    pub fn remove_track(&self, track_id: &str) -> Result<(), AppError> {
        let conn = self.db.lock()?;
        conn.execute("DELETE FROM tracks WHERE id = ?1", [track_id])
            .map_err(|err| {
                AppError::Database(format!("Failed to delete track {track_id}: {err}"))
            })?;
        Ok(())
    }

    /// Resolves registered library tracks from SQLite for validated permanent deletion.
    pub fn get_tracks_for_deletion(
        &self,
        track_ids: &[String],
    ) -> Result<Vec<TrackDeleteCandidate>, AppError> {
        let conn = self.db.lock()?;
        let mut stmt = conn
            .prepare(
                "SELECT t.id, COALESCE(o.title, t.title), t.file_path, COALESCE(o.artwork_hash, t.artwork_hash)
                 FROM tracks t
                 LEFT JOIN track_overrides o ON o.track_id = t.id
                 WHERE t.id = ?1",
            )
            .map_err(|err| {
                AppError::Database(format!("Failed to prepare get_tracks_for_deletion: {err}"))
            })?;

        let mut seen = HashSet::new();
        let mut result = Vec::new();
        for id in track_ids {
            let trimmed = id.trim();
            if trimmed.is_empty() || !seen.insert(trimmed.to_string()) {
                continue;
            }
            if let Some(item) = stmt
                .query_row([trimmed], |row| {
                    Ok(TrackDeleteCandidate {
                        id: row.get(0)?,
                        title: row.get(1)?,
                        file_path: row.get(2)?,
                        artwork_hash: row.get(3)?,
                    })
                })
                .optional()
                .map_err(|err| {
                    AppError::Database(format!("Failed to resolve track {trimmed}: {err}"))
                })?
            {
                result.push(item);
            }
        }
        Ok(result)
    }

    /// Deletes validated track IDs from SQLite and removes any unreferenced `artwork_cache`
    /// records, returning cached artwork filenames eligible for safe disk removal.
    pub fn delete_tracks_and_cleanup_artwork(
        &self,
        track_ids: &[String],
    ) -> Result<Vec<String>, AppError> {
        if track_ids.is_empty() {
            return Ok(Vec::new());
        }

        let mut conn = self.db.lock()?;
        let tx = conn.transaction().map_err(|err| {
            AppError::Database(format!("Failed to begin track delete transaction: {err}"))
        })?;

        let mut candidate_hashes = HashSet::new();
        for id in track_ids {
            if let Some((t_hash, o_hash)) = tx
                .query_row(
                    "SELECT t.artwork_hash, o.artwork_hash
                     FROM tracks t
                     LEFT JOIN track_overrides o ON o.track_id = t.id
                     WHERE t.id = ?1",
                    [id],
                    |row| {
                        Ok((
                            row.get::<_, Option<String>>(0)?,
                            row.get::<_, Option<String>>(1)?,
                        ))
                    },
                )
                .optional()
                .map_err(|err| {
                    AppError::Database(format!(
                        "Failed to query track artwork before delete: {err}"
                    ))
                })?
            {
                if let Some(h) = t_hash {
                    candidate_hashes.insert(h);
                }
                if let Some(h) = o_hash {
                    candidate_hashes.insert(h);
                }
            }

            tx.execute("DELETE FROM tracks WHERE id = ?1", [id])
                .map_err(|err| AppError::Database(format!("Failed to delete track {id}: {err}")))?;
        }

        let mut orphaned_files = Vec::new();
        for hash in candidate_hashes {
            let in_tracks: bool = tx
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM tracks WHERE artwork_hash = ?1)",
                    [&hash],
                    |row| row.get(0),
                )
                .map_err(|err| {
                    AppError::Database(format!("Failed to check tracks artwork ref: {err}"))
                })?;
            let in_overrides: bool = tx
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM track_overrides WHERE artwork_hash = ?1)",
                    [&hash],
                    |row| row.get(0),
                )
                .map_err(|err| {
                    AppError::Database(format!("Failed to check overrides artwork ref: {err}"))
                })?;
            let in_playlists: bool = tx
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM playlists WHERE artwork_path = ?1)",
                    [&hash],
                    |row| row.get(0),
                )
                .map_err(|err| {
                    AppError::Database(format!("Failed to check playlist artwork ref: {err}"))
                })?;
            let most_played_raw: Option<String> = tx
                .query_row(
                    "SELECT value_json FROM app_settings WHERE key = 'smart_playlist:most_played:artwork'",
                    [],
                    |row| row.get(0),
                )
                .optional()
                .map_err(|err| {
                    AppError::Database(format!("Failed to check Most Played artwork ref: {err}"))
                })?;
            let in_most_played = most_played_raw
                .and_then(|json| serde_json::from_str::<String>(&json).ok())
                .as_deref()
                .is_some_and(|stored| stored == hash);

            if !in_tracks && !in_overrides && !in_playlists && !in_most_played {
                if let Some(file_name) = tx
                    .query_row(
                        "SELECT file_name FROM artwork_cache WHERE hash = ?1",
                        [&hash],
                        |row| row.get::<_, String>(0),
                    )
                    .optional()
                    .map_err(|err| {
                        AppError::Database(format!("Failed to query artwork_cache: {err}"))
                    })?
                {
                    tx.execute("DELETE FROM artwork_cache WHERE hash = ?1", [&hash])
                        .map_err(|err| {
                            AppError::Database(format!("Failed to clean artwork_cache: {err}"))
                        })?;
                    orphaned_files.push(file_name);
                }
            }
        }

        tx.commit()
            .map_err(|err| AppError::Database(format!("Failed to commit track deletion: {err}")))?;
        Ok(orphaned_files)
    }

    /// Updates an existing track whose file size or modification time changed on disk.
    pub fn refresh_existing_track(
        &self,
        track_id: &str,
        file_size: u64,
        modified_ms: i64,
        meta: &crate::metadata::ExtractedMetadata,
        artwork_hash: Option<&str>,
    ) -> Result<(), AppError> {
        let conn = self.db.lock()?;
        conn.execute(
            "UPDATE tracks SET
                file_size = ?1,
                modified_ms = ?2,
                duration_ms = ?3,
                sample_rate = ?4,
                channels = ?5,
                title = ?6,
                artist = ?7,
                album = ?8,
                album_artist = ?9,
                track_number = ?10,
                release_year = ?11,
                artwork_hash = COALESCE(?12, artwork_hash),
                available = 1,
                last_scanned_at = datetime('now')
             WHERE id = ?13",
            params![
                file_size as i64,
                modified_ms,
                meta.duration_ms.map(|d| d as i64),
                meta.sample_rate.map(i64::from),
                meta.channels.map(i64::from),
                meta.title,
                meta.artist,
                meta.album,
                meta.album_artist,
                meta.track_number.map(i64::from),
                meta.release_year.map(i64::from),
                artwork_hash,
                track_id,
            ],
        )
        .map_err(|err| AppError::Database(format!("Failed to refresh track: {err}")))?;
        Ok(())
    }

    /// Marks tracks in `folder_ids` missing from `seen_paths` as unavailable (`available = 0`).
    pub fn mark_missing_in_folders(
        &self,
        folder_ids: &[String],
        seen_paths: &HashSet<String>,
    ) -> Result<usize, AppError> {
        if folder_ids.is_empty() {
            return Ok(0);
        }

        let mut conn = self.db.lock()?;
        let tx = conn.transaction().map_err(|err| {
            AppError::Database(format!("Failed to start missing-check transaction: {err}"))
        })?;

        let mut marked = 0_usize;
        for folder_id in folder_ids {
            let mut to_mark = Vec::new();
            {
                let mut stmt = tx
                    .prepare(
                        "SELECT id, file_path FROM tracks WHERE folder_id = ?1 AND available = 1",
                    )
                    .map_err(|err| {
                        AppError::Database(format!("Failed to query folder tracks: {err}"))
                    })?;
                let rows = stmt
                    .query_map([folder_id], |row| {
                        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
                    })
                    .map_err(|err| {
                        AppError::Database(format!("Failed to iterate folder tracks: {err}"))
                    })?;
                for row in rows {
                    let (id, path) = row.map_err(|err| {
                        AppError::Database(format!("Invalid missing-check row: {err}"))
                    })?;
                    if !seen_paths.contains(&path) {
                        to_mark.push(id);
                    }
                }
            }

            for id in to_mark {
                tx.execute("UPDATE tracks SET available = 0 WHERE id = ?1", [&id])
                    .map_err(|err| {
                        AppError::Database(format!("Failed to mark track missing: {err}"))
                    })?;
                marked += 1;
            }
        }

        tx.commit()
            .map_err(|err| AppError::Database(format!("Failed to commit missing-check: {err}")))?;
        Ok(marked)
    }

    /// Checks whether a newly discovered file resembles an existing indexed track
    /// without relying on title alone.
    pub fn find_potential_duplicate(
        &self,
        file_size: u64,
        duration_ms: Option<u64>,
        title: &str,
        artist: &str,
    ) -> Result<Option<(String, String)>, AppError> {
        let conn = self.db.lock()?;

        if let Some(dur) = duration_ms {
            if let Some(existing_id) = conn
                .query_row(
                    "SELECT id FROM tracks
                     WHERE file_size = ?1 AND duration_ms = ?2
                     LIMIT 1",
                    params![file_size as i64, dur as i64],
                    |row| row.get::<_, String>(0),
                )
                .optional()
                .map_err(|err| AppError::Database(format!("Duplicate check failed: {err}")))?
            {
                return Ok(Some((
                    existing_id,
                    "Matches file size and duration of an existing track".into(),
                )));
            }

            if let Some(existing_id) = conn
                .query_row(
                    "SELECT id FROM tracks
                     WHERE title = ?1 COLLATE NOCASE
                       AND artist = ?2 COLLATE NOCASE
                       AND ABS(COALESCE(duration_ms, 0) - ?3) <= 1000
                     LIMIT 1",
                    params![title, artist, dur as i64],
                    |row| row.get::<_, String>(0),
                )
                .optional()
                .map_err(|err| AppError::Database(format!("Duplicate check failed: {err}")))?
            {
                return Ok(Some((
                    existing_id,
                    "Matches title, artist, and duration of an existing track".into(),
                )));
            }
        }

        Ok(None)
    }

    pub fn record_artwork(&self, art: &CachedArtwork) -> Result<(), AppError> {
        let conn = self.db.lock()?;
        conn.execute(
            "INSERT OR IGNORE INTO artwork_cache (hash, file_name, mime_type, byte_size)
             VALUES (?1, ?2, ?3, ?4)",
            params![art.hash, art.file_name, art.mime_type, art.byte_size as i64],
        )
        .map_err(|err| AppError::Database(format!("Failed to record artwork_cache: {err}")))?;
        Ok(())
    }

    pub fn get_artwork_record(&self, hash: &str) -> Result<Option<(String, String)>, AppError> {
        let conn = self.db.lock()?;
        conn.query_row(
            "SELECT file_name, mime_type FROM artwork_cache WHERE hash = ?1",
            [hash],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(|err| AppError::Database(format!("Failed to read artwork_cache: {err}")))
    }

    /// Commits user-approved import candidates and optional title overrides in one transaction.
    pub fn commit_import(
        &self,
        candidates: &[ImportCandidate],
        decisions: &[ImportDecision],
    ) -> Result<ImportCommitResult, AppError> {
        let mut conn = self.db.lock()?;
        let tx = conn.transaction().map_err(|err| {
            AppError::Database(format!("Failed to begin import transaction: {err}"))
        })?;

        let mut result = ImportCommitResult::default();

        for decision in decisions {
            let Some(candidate) = candidates
                .iter()
                .find(|c| c.candidate_id == decision.candidate_id)
            else {
                continue;
            };

            match decision.action {
                ImportAction::Skip => {
                    result.skipped_count += 1;
                }
                ImportAction::Import | ImportAction::ReplaceExisting => {
                    let track_id = if decision.action == ImportAction::ReplaceExisting {
                        if let Some(existing_id) = &candidate.possible_duplicate_of {
                            tx.execute("DELETE FROM tracks WHERE id = ?1", [existing_id])
                                .map_err(|err| {
                                    AppError::Database(format!(
                                        "Failed to replace existing track: {err}"
                                    ))
                                })?;
                            result.replaced_count += 1;
                            existing_id.clone()
                        } else {
                            result.imported_count += 1;
                            Uuid::new_v4().to_string()
                        }
                    } else {
                        result.imported_count += 1;
                        Uuid::new_v4().to_string()
                    };

                    tx.execute(
                        "INSERT INTO tracks (
                            id, folder_id, file_path, file_name, file_size, modified_ms,
                            format, duration_ms, sample_rate, channels,
                            title, artist, album, album_artist, track_number, release_year, artwork_hash, available
                         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, 1)
                         ON CONFLICT(file_path) DO UPDATE SET
                            folder_id = excluded.folder_id,
                            file_size = excluded.file_size,
                            modified_ms = excluded.modified_ms,
                            duration_ms = excluded.duration_ms,
                            sample_rate = excluded.sample_rate,
                            channels = excluded.channels,
                            title = excluded.title,
                            artist = excluded.artist,
                            album = excluded.album,
                            album_artist = excluded.album_artist,
                            track_number = excluded.track_number,
                            release_year = excluded.release_year,
                            artwork_hash = COALESCE(excluded.artwork_hash, tracks.artwork_hash),
                            available = 1,
                            last_scanned_at = datetime('now')",
                        params![
                            track_id,
                            candidate.folder_id,
                            candidate.file_path,
                            candidate.file_name,
                            candidate.file_size as i64,
                            candidate.modified_ms,
                            candidate.format,
                            candidate.duration_ms.map(|d| d as i64),
                            candidate.sample_rate.map(i64::from),
                            candidate.channels.map(i64::from),
                            candidate.title,
                            candidate.artist,
                            candidate.album,
                            candidate.album_artist,
                            candidate.track_number.map(i64::from),
                            candidate.release_year.map(i64::from),
                            candidate.artwork_hash,
                        ],
                    )
                    .map_err(|err| {
                        AppError::Database(format!("Failed to insert track: {err}"))
                    })?;

                    if let Some(custom_title) = decision
                        .title_override
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty() && *s != candidate.title)
                    {
                        tx.execute(
                            "INSERT INTO track_overrides (track_id, title, updated_at)
                             VALUES (?1, ?2, datetime('now'))
                             ON CONFLICT(track_id) DO UPDATE SET
                                title = excluded.title,
                                updated_at = datetime('now')",
                            params![track_id, custom_title],
                        )
                        .map_err(|err| {
                            AppError::Database(format!("Failed to save title override: {err}"))
                        })?;
                    }
                }
            }
        }

        tx.commit().map_err(|err| {
            AppError::Database(format!("Failed to commit import transaction: {err}"))
        })?;
        Ok(result)
    }

    /// Records a real playback event in `playback_history` and increments `play_counts`.
    pub fn record_play(&self, track_id: &str) -> Result<(), AppError> {
        let mut conn = self.db.lock()?;
        let tx = conn.transaction().map_err(|err| {
            AppError::Database(format!("Failed to begin play-history transaction: {err}"))
        })?;

        let event_id = Uuid::new_v4().to_string();
        tx.execute(
            "INSERT INTO playback_history (id, track_id) VALUES (?1, ?2)",
            params![event_id, track_id],
        )
        .map_err(|err| AppError::Database(format!("Failed to insert playback_history: {err}")))?;

        tx.execute(
            "INSERT INTO play_counts (track_id, play_count, last_played_at)
             VALUES (?1, 1, datetime('now'))
             ON CONFLICT(track_id) DO UPDATE SET
               play_count = play_counts.play_count + 1,
               last_played_at = datetime('now')",
            [track_id],
        )
        .map_err(|err| AppError::Database(format!("Failed to update play_counts: {err}")))?;

        tx.commit().map_err(|err| {
            AppError::Database(format!("Failed to commit play-history transaction: {err}"))
        })?;
        Ok(())
    }

    /// Returns newest indexed tracks ordered by `date_added DESC, rowid DESC`.
    pub fn list_recently_added(&self, limit: usize) -> Result<Vec<TrackSummary>, AppError> {
        let conn = self.db.lock()?;
        let mut stmt = conn
            .prepare(
                "SELECT
                    t.id,
                    t.folder_id,
                    t.file_path,
                    t.file_name,
                    COALESCE(o.title, t.title),
                    COALESCE(o.artist, t.artist),
                    COALESCE(o.album, t.album),
                    t.album_artist,
                    t.track_number,
                    t.duration_ms,
                    t.format,
                    t.sample_rate,
                    t.channels,
                    t.file_size,
                    COALESCE(o.artwork_hash, t.artwork_hash),
                    t.available,
                    t.date_added,
                    t.release_year
                 FROM tracks t
                 LEFT JOIN track_overrides o ON o.track_id = t.id
                 WHERE t.available = 1
                 ORDER BY t.date_added DESC, t.rowid DESC
                 LIMIT ?1",
            )
            .map_err(|err| {
                AppError::Database(format!("Failed to prepare list_recently_added: {err}"))
            })?;

        let rows = stmt
            .query_map([limit as i64], map_track_row)
            .map_err(|err| AppError::Database(format!("Failed to query recently added: {err}")))?;

        let mut tracks = Vec::new();
        for row in rows {
            tracks.push(
                row.map_err(|err| AppError::Database(format!("Invalid recent-added row: {err}")))?,
            );
        }
        Ok(tracks)
    }

    /// Returns distinct recently played tracks ordered by most recent play timestamp.
    pub fn list_recently_played(&self, limit: usize) -> Result<Vec<TrackSummary>, AppError> {
        let conn = self.db.lock()?;
        let mut stmt = conn
            .prepare(
                "SELECT
                    t.id,
                    t.folder_id,
                    t.file_path,
                    t.file_name,
                    COALESCE(o.title, t.title),
                    COALESCE(o.artist, t.artist),
                    COALESCE(o.album, t.album),
                    t.album_artist,
                    t.track_number,
                    t.duration_ms,
                    t.format,
                    t.sample_rate,
                    t.channels,
                    t.file_size,
                    COALESCE(o.artwork_hash, t.artwork_hash),
                    t.available,
                    t.date_added,
                    t.release_year
                 FROM tracks t
                 LEFT JOIN track_overrides o ON o.track_id = t.id
                 INNER JOIN (
                    SELECT track_id, MAX(played_at) AS last_played
                    FROM playback_history
                    GROUP BY track_id
                 ) h ON h.track_id = t.id
                 WHERE t.available = 1
                 ORDER BY h.last_played DESC
                 LIMIT ?1",
            )
            .map_err(|err| {
                AppError::Database(format!("Failed to prepare list_recently_played: {err}"))
            })?;

        let rows = stmt
            .query_map([limit as i64], map_track_row)
            .map_err(|err| AppError::Database(format!("Failed to query recently played: {err}")))?;

        let mut tracks = Vec::new();
        for row in rows {
            tracks.push(
                row.map_err(|err| AppError::Database(format!("Invalid recent track row: {err}")))?,
            );
        }
        Ok(tracks)
    }

    /// Returns tracks with recorded plays ordered by play count descending.
    pub fn list_popular_tracks(&self, limit: usize) -> Result<Vec<PopularTrackSummary>, AppError> {
        let conn = self.db.lock()?;
        let mut stmt = conn
            .prepare(
                "SELECT
                    t.id,
                    t.folder_id,
                    t.file_path,
                    t.file_name,
                    COALESCE(o.title, t.title),
                    COALESCE(o.artist, t.artist),
                    COALESCE(o.album, t.album),
                    t.album_artist,
                    t.track_number,
                    t.duration_ms,
                    t.format,
                    t.sample_rate,
                    t.channels,
                    t.file_size,
                    COALESCE(o.artwork_hash, t.artwork_hash),
                    t.available,
                    t.date_added,
                    t.release_year,
                    pc.play_count
                 FROM play_counts pc
                 INNER JOIN tracks t ON t.id = pc.track_id
                 LEFT JOIN track_overrides o ON o.track_id = t.id
                 WHERE pc.play_count > 0 AND t.available = 1
                 ORDER BY pc.play_count DESC, pc.last_played_at DESC
                 LIMIT ?1",
            )
            .map_err(|err| {
                AppError::Database(format!("Failed to prepare list_popular_tracks: {err}"))
            })?;

        let rows = stmt
            .query_map([limit as i64], |row| {
                let track = map_track_row(row)?;
                let count_i64: i64 = row.get(18)?;
                Ok(PopularTrackSummary {
                    track,
                    play_count: count_i64.max(0) as u64,
                })
            })
            .map_err(|err| AppError::Database(format!("Failed to query popular tracks: {err}")))?;

        let mut items = Vec::new();
        for row in rows {
            items.push(
                row.map_err(|err| AppError::Database(format!("Invalid popular track row: {err}")))?,
            );
        }
        Ok(items)
    }

    /// Searches indexed tracks across title, artist, and album metadata.
    pub fn search_tracks(&self, query: &str, limit: usize) -> Result<Vec<TrackSummary>, AppError> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return Ok(Vec::new());
        }
        let pattern = format!("%{trimmed}%");
        let conn = self.db.lock()?;
        let mut stmt = conn
            .prepare(
                "SELECT
                    t.id,
                    t.folder_id,
                    t.file_path,
                    t.file_name,
                    COALESCE(o.title, t.title) AS display_title,
                    COALESCE(o.artist, t.artist) AS display_artist,
                    COALESCE(o.album, t.album) AS display_album,
                    t.album_artist,
                    t.track_number,
                    t.duration_ms,
                    t.format,
                    t.sample_rate,
                    t.channels,
                    t.file_size,
                    COALESCE(o.artwork_hash, t.artwork_hash),
                    t.available,
                    t.date_added,
                    t.release_year
                 FROM tracks t
                 LEFT JOIN track_overrides o ON o.track_id = t.id
                 WHERE t.available = 1
                   AND (display_title LIKE ?1 COLLATE NOCASE
                     OR display_artist LIKE ?1 COLLATE NOCASE
                     OR display_album LIKE ?1 COLLATE NOCASE)
                 ORDER BY
                    CASE WHEN display_title = ?2 COLLATE NOCASE THEN 0
                         WHEN display_title LIKE ?3 COLLATE NOCASE THEN 1
                         ELSE 2 END,
                    display_title COLLATE NOCASE ASC
                 LIMIT ?4",
            )
            .map_err(|err| AppError::Database(format!("Failed to prepare search_tracks: {err}")))?;

        let prefix_pattern = format!("{trimmed}%");
        let rows = stmt
            .query_map(
                params![pattern, trimmed, prefix_pattern, limit as i64],
                map_track_row,
            )
            .map_err(|err| AppError::Database(format!("Failed to execute search: {err}")))?;

        let mut tracks = Vec::new();
        for row in rows {
            tracks
                .push(row.map_err(|err| AppError::Database(format!("Invalid search row: {err}")))?);
        }
        Ok(tracks)
    }

    pub fn record_scan_result(
        &self,
        scan_id: &str,
        status: &str,
        discovered: usize,
        imported: usize,
        skipped: usize,
        errors: usize,
    ) -> Result<(), AppError> {
        let conn = self.db.lock()?;
        conn.execute(
            "INSERT INTO library_scans (
                id, finished_at, status, discovered_count, imported_count, skipped_count, error_count
             ) VALUES (?1, datetime('now'), ?2, ?3, ?4, ?5, ?6)",
            params![
                scan_id,
                status,
                discovered as i64,
                imported as i64,
                skipped as i64,
                errors as i64,
            ],
        )
        .map_err(|err| AppError::Database(format!("Failed to record library scan: {err}")))?;
        Ok(())
    }

    /// Returns up to `count` unique random tracks from the entire local library.
    /// Does not filter by playlist membership and never mutates the database.
    pub fn list_random_tracks(&self, count: usize) -> Result<Vec<TrackSummary>, AppError> {
        let all = self.list_tracks()?;
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9E37_79B9_7F4A_7C15);
        let mut state = seed | 1;
        let mut next_u64 = move || -> u64 {
            state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = state;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^ (z >> 31)
        };
        Ok(select_random_tracks_with_rng(all, count, &mut next_u64))
    }

    /// Toggles `track_id` in the persisted `favorites` table without altering playlist memberships.
    pub fn toggle_favorite(&self, track_id: &str) -> Result<bool, AppError> {
        let trimmed = track_id.trim();
        if trimmed.is_empty() {
            return Err(AppError::InvalidInput("Track ID must not be empty.".into()));
        }
        let mut conn = self.db.lock()?;
        let exists: bool = conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM tracks WHERE id = ?1)",
                [trimmed],
                |row| row.get(0),
            )
            .map_err(|err| {
                AppError::Database(format!("Failed to verify track for favorite: {err}"))
            })?;
        if !exists {
            return Err(AppError::FileNotFound("Track not found in library.".into()));
        }

        let tx = conn.transaction().map_err(|err| {
            AppError::Database(format!(
                "Failed to begin favorite toggle transaction: {err}"
            ))
        })?;
        let currently_fav: bool = tx
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM favorites WHERE track_id = ?1)",
                [trimmed],
                |row| row.get(0),
            )
            .map_err(|err| AppError::Database(format!("Failed to check favorite state: {err}")))?;

        let now_fav = if currently_fav {
            tx.execute("DELETE FROM favorites WHERE track_id = ?1", [trimmed])
                .map_err(|err| AppError::Database(format!("Failed to remove favorite: {err}")))?;
            false
        } else {
            tx.execute(
                "INSERT INTO favorites (track_id, added_at) VALUES (?1, datetime('now'))",
                [trimmed],
            )
            .map_err(|err| AppError::Database(format!("Failed to save favorite: {err}")))?;
            true
        };

        tx.commit().map_err(|err| {
            AppError::Database(format!("Failed to commit favorite toggle: {err}"))
        })?;
        Ok(now_fav)
    }

    /// Returns persisted favorite track IDs for available tracks, newest-favorited first.
    pub fn list_favorite_ids(&self) -> Result<Vec<String>, AppError> {
        let conn = self.db.lock()?;
        let mut stmt = conn
            .prepare(
                "SELECT f.track_id
                 FROM favorites f
                 INNER JOIN tracks t ON t.id = f.track_id
                 WHERE t.available = 1
                 ORDER BY f.added_at DESC",
            )
            .map_err(|err| {
                AppError::Database(format!("Failed to prepare list_favorite_ids: {err}"))
            })?;
        let rows = stmt
            .query_map([], |row| row.get::<_, String>(0))
            .map_err(|err| AppError::Database(format!("Failed to query favorite IDs: {err}")))?;
        let mut ids = Vec::new();
        for row in rows {
            ids.push(row.map_err(|err| AppError::Database(format!("Invalid favorite ID: {err}")))?);
        }
        Ok(ids)
    }

    /// Returns all persisted favorite tracks ordered by most recently favorited.
    pub fn list_favorites(&self) -> Result<Vec<TrackSummary>, AppError> {
        let conn = self.db.lock()?;
        let mut stmt = conn
            .prepare(
                "SELECT
                    t.id,
                    t.folder_id,
                    t.file_path,
                    t.file_name,
                    COALESCE(o.title, t.title),
                    COALESCE(o.artist, t.artist),
                    COALESCE(o.album, t.album),
                    t.album_artist,
                    t.track_number,
                    t.duration_ms,
                    t.format,
                    t.sample_rate,
                    t.channels,
                    t.file_size,
                    COALESCE(o.artwork_hash, t.artwork_hash),
                    t.available,
                    t.date_added,
                    t.release_year
                 FROM favorites f
                 INNER JOIN tracks t ON t.id = f.track_id
                 LEFT JOIN track_overrides o ON o.track_id = t.id
                 WHERE t.available = 1
                 ORDER BY f.added_at DESC, t.title COLLATE NOCASE ASC",
            )
            .map_err(|err| {
                AppError::Database(format!("Failed to prepare list_favorites: {err}"))
            })?;

        let rows = stmt
            .query_map([], map_track_row)
            .map_err(|err| AppError::Database(format!("Failed to query favorites: {err}")))?;
        let mut tracks = Vec::new();
        for row in rows {
            tracks.push(
                row.map_err(|err| AppError::Database(format!("Invalid favorite row: {err}")))?,
            );
        }
        Ok(tracks)
    }

    /// Returns normalized artist summaries aggregated from indexed available tracks.
    pub fn list_artists(&self) -> Result<Vec<ArtistSummary>, AppError> {
        let tracks = self.list_tracks()?;
        Ok(aggregate_artists(&tracks))
    }

    /// Returns full detail (albums + tracks) for a normalized `artist_key`.
    pub fn get_artist_detail(&self, artist_key: &str) -> Result<ArtistDetail, AppError> {
        let trimmed = artist_key.trim().to_lowercase();
        if trimmed.is_empty() {
            return Err(AppError::InvalidInput(
                "Artist key must not be empty.".into(),
            ));
        }
        let tracks = self.list_tracks()?;
        let artists = aggregate_artists(&tracks);
        let artist = artists
            .into_iter()
            .find(|a| a.artist_key == trimmed)
            .ok_or_else(|| AppError::FileNotFound("Artist not found in local library.".into()))?;

        let mut matching_tracks: Vec<TrackSummary> = tracks
            .iter()
            .filter(|t| normalize_group_key(&t.artist, "Unknown Artist") == trimmed)
            .cloned()
            .collect();
        matching_tracks.sort_by(|a, b| {
            normalize_display_label(&a.album, "Unknown Album")
                .to_lowercase()
                .cmp(&normalize_display_label(&b.album, "Unknown Album").to_lowercase())
                .then_with(|| {
                    a.track_number
                        .unwrap_or(u32::MAX)
                        .cmp(&b.track_number.unwrap_or(u32::MAX))
                })
                .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
        });

        let matching_track_ids: HashSet<&str> =
            matching_tracks.iter().map(|t| t.id.as_str()).collect();
        let all_albums = aggregate_albums(&tracks);
        let mut artist_albums: Vec<AlbumSummary> = all_albums
            .into_iter()
            .filter(|alb| {
                alb.artist_key == trimmed
                    || tracks.iter().any(|t| {
                        matching_track_ids.contains(t.id.as_str())
                            && build_album_key(t) == alb.album_key
                    })
            })
            .collect();
        artist_albums.sort_by(|a, b| {
            b.release_year
                .unwrap_or(0)
                .cmp(&a.release_year.unwrap_or(0))
                .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
        });

        Ok(ArtistDetail {
            artist,
            albums: artist_albums,
            tracks: matching_tracks,
        })
    }

    /// Returns normalized album summaries aggregated from indexed available tracks.
    pub fn list_albums(&self) -> Result<Vec<AlbumSummary>, AppError> {
        let tracks = self.list_tracks()?;
        Ok(aggregate_albums(&tracks))
    }

    /// Returns full detail and ordered tracks for a normalized `album_key`.
    pub fn get_album_detail(&self, album_key: &str) -> Result<AlbumDetail, AppError> {
        let trimmed = album_key.trim().to_lowercase();
        if trimmed.is_empty() {
            return Err(AppError::InvalidInput(
                "Album key must not be empty.".into(),
            ));
        }
        let tracks = self.list_tracks()?;
        let albums = aggregate_albums(&tracks);
        let album = albums
            .into_iter()
            .find(|a| a.album_key == trimmed)
            .ok_or_else(|| AppError::FileNotFound("Album not found in local library.".into()))?;

        let mut album_tracks: Vec<TrackSummary> = tracks
            .into_iter()
            .filter(|t| build_album_key(t) == trimmed)
            .collect();
        album_tracks.sort_by(|a, b| {
            a.track_number
                .unwrap_or(u32::MAX)
                .cmp(&b.track_number.unwrap_or(u32::MAX))
                .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
                .then_with(|| a.file_name.to_lowercase().cmp(&b.file_name.to_lowercase()))
        });

        Ok(AlbumDetail {
            album,
            tracks: album_tracks,
        })
    }
}

fn normalize_display_label(raw: &str, fallback: &str) -> String {
    let collapsed: String = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.is_empty() {
        fallback.to_string()
    } else {
        collapsed
    }
}

fn normalize_group_key(raw: &str, fallback: &str) -> String {
    normalize_display_label(raw, fallback).to_lowercase()
}

fn pick_canonical_label(counts: &HashMap<String, usize>, fallback: &str) -> String {
    counts
        .iter()
        .max_by(|(a_str, a_cnt), (b_str, b_cnt)| a_cnt.cmp(b_cnt).then_with(|| b_str.cmp(a_str)))
        .map(|(label, _)| label.clone())
        .unwrap_or_else(|| fallback.to_string())
}

fn build_album_artist_label(track: &TrackSummary) -> String {
    if let Some(aa) = track.album_artist.as_deref() {
        let normalized = normalize_display_label(aa, "");
        if !normalized.is_empty() {
            return normalized;
        }
    }
    normalize_display_label(&track.artist, "Unknown Artist")
}

fn build_album_key(track: &TrackSummary) -> String {
    let album_key = normalize_group_key(&track.album, "Unknown Album");
    let artist_label = build_album_artist_label(track);
    format!("{}::{}", album_key, artist_label.to_lowercase())
}

fn aggregate_artists(tracks: &[TrackSummary]) -> Vec<ArtistSummary> {
    struct Acc {
        name_counts: HashMap<String, usize>,
        album_keys: HashSet<String>,
        track_count: usize,
        total_duration_ms: u64,
        artwork_hash: Option<String>,
    }

    let mut groups: HashMap<String, Acc> = HashMap::new();
    for track in tracks {
        let display = normalize_display_label(&track.artist, "Unknown Artist");
        let key = display.to_lowercase();
        let entry = groups.entry(key).or_insert_with(|| Acc {
            name_counts: HashMap::new(),
            album_keys: HashSet::new(),
            track_count: 0,
            total_duration_ms: 0,
            artwork_hash: None,
        });
        *entry.name_counts.entry(display).or_insert(0) += 1;
        entry.album_keys.insert(build_album_key(track));
        entry.track_count += 1;
        entry.total_duration_ms += track.duration_ms.unwrap_or(0);
        if entry.artwork_hash.is_none() {
            entry.artwork_hash = track.artwork_hash.clone();
        }
    }

    let mut list: Vec<ArtistSummary> = groups
        .into_iter()
        .map(|(artist_key, acc)| ArtistSummary {
            name: pick_canonical_label(&acc.name_counts, "Unknown Artist"),
            artist_key,
            album_count: acc.album_keys.len(),
            track_count: acc.track_count,
            total_duration_ms: acc.total_duration_ms,
            artwork_hash: acc.artwork_hash,
        })
        .collect();

    list.sort_by(|a, b| {
        let a_unknown = a.artist_key == "unknown artist";
        let b_unknown = b.artist_key == "unknown artist";
        a_unknown
            .cmp(&b_unknown)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    list
}

fn aggregate_albums(tracks: &[TrackSummary]) -> Vec<AlbumSummary> {
    struct Acc {
        title_counts: HashMap<String, usize>,
        artist_counts: HashMap<String, usize>,
        artist_key: String,
        release_year: Option<u32>,
        track_count: usize,
        total_duration_ms: u64,
        artwork_hash: Option<String>,
    }

    let mut groups: HashMap<String, Acc> = HashMap::new();
    for track in tracks {
        let album_title = normalize_display_label(&track.album, "Unknown Album");
        let artist_label = build_album_artist_label(track);
        let artist_key = artist_label.to_lowercase();
        let album_key = format!("{}::{}", album_title.to_lowercase(), artist_key);

        let entry = groups.entry(album_key).or_insert_with(|| Acc {
            title_counts: HashMap::new(),
            artist_counts: HashMap::new(),
            artist_key,
            release_year: None,
            track_count: 0,
            total_duration_ms: 0,
            artwork_hash: None,
        });
        *entry.title_counts.entry(album_title).or_insert(0) += 1;
        *entry.artist_counts.entry(artist_label).or_insert(0) += 1;
        if entry.release_year.is_none() {
            entry.release_year = track.release_year;
        }
        entry.track_count += 1;
        entry.total_duration_ms += track.duration_ms.unwrap_or(0);
        if entry.artwork_hash.is_none() {
            entry.artwork_hash = track.artwork_hash.clone();
        }
    }

    let mut list: Vec<AlbumSummary> = groups
        .into_iter()
        .map(|(album_key, acc)| AlbumSummary {
            album_key,
            title: pick_canonical_label(&acc.title_counts, "Unknown Album"),
            artist: pick_canonical_label(&acc.artist_counts, "Unknown Artist"),
            artist_key: acc.artist_key,
            release_year: acc.release_year,
            track_count: acc.track_count,
            total_duration_ms: acc.total_duration_ms,
            artwork_hash: acc.artwork_hash,
        })
        .collect();

    list.sort_by(|a, b| {
        let a_unknown = a.album_key.starts_with("unknown album::");
        let b_unknown = b.album_key.starts_with("unknown album::");
        a_unknown
            .cmp(&b_unknown)
            .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
    });
    list
}

/// Deterministic, injectable Fisher-Yates partial shuffle for random track discovery.
pub fn select_random_tracks_with_rng<F>(
    mut tracks: Vec<TrackSummary>,
    count: usize,
    mut next_u64: F,
) -> Vec<TrackSummary>
where
    F: FnMut() -> u64,
{
    let target = count.min(tracks.len());
    for i in 0..target {
        let remaining = tracks.len() - i;
        let j = i + ((next_u64() as usize) % remaining);
        tracks.swap(i, j);
    }
    tracks.truncate(target);
    tracks
}

pub(crate) fn map_track_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<TrackSummary> {
    let duration_i64: Option<i64> = row.get(9)?;
    let sample_rate_i64: Option<i64> = row.get(11)?;
    let channels_i64: Option<i64> = row.get(12)?;
    let file_size_i64: i64 = row.get(13)?;
    let track_number_i64: Option<i64> = row.get(8)?;
    let avail_i64: i64 = row.get(15)?;
    let release_year_i64: Option<i64> = row.get(17)?;

    Ok(TrackSummary {
        id: row.get(0)?,
        folder_id: row.get(1)?,
        file_path: row.get(2)?,
        file_name: row.get(3)?,
        title: row.get(4)?,
        artist: row.get(5)?,
        album: row.get(6)?,
        album_artist: row.get(7)?,
        track_number: track_number_i64.map(|v| v.max(0) as u32),
        release_year: release_year_i64.filter(|&v| v > 0).map(|v| v as u32),
        duration_ms: duration_i64.map(|v| v.max(0) as u64),
        format: row.get(10)?,
        sample_rate: sample_rate_i64.map(|v| v.max(0) as u32),
        channels: channels_i64.map(|v| v.max(0) as u16),
        file_size: file_size_i64.max(0) as u64,
        artwork_hash: row.get(14)?,
        available: avail_i64 != 0,
        date_added: row.get(16)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::decoder::tests::write_test_mp3;
    use crate::metadata::extract_metadata;
    use std::path::PathBuf;

    fn temp_root(name: &str) -> PathBuf {
        let mut dir = std::env::temp_dir();
        dir.push(format!("aurelis_repo_test_{}_{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn registers_and_removes_folders_without_deleting_files() {
        let root = temp_root("folders");
        let music_dir = root.join("music");
        std::fs::create_dir_all(&music_dir).unwrap();
        let mp3_path = music_dir.join("song.mp3");
        write_test_mp3(&mp3_path, 15);

        let db = Database::open(&root.join("library.db")).unwrap();
        let repo = LibraryRepository::new(db);

        let folder = repo.register_folder(&music_dir).unwrap();
        assert_eq!(repo.list_folders().unwrap().len(), 1);

        // Removing folder from library must preserve the file on disk.
        repo.remove_folder(&folder.id).unwrap();
        assert!(repo.list_folders().unwrap().is_empty());
        assert!(mp3_path.is_file());

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn commits_import_persists_across_reopen_and_detects_duplicates() {
        let root = temp_root("persist");
        let music_dir = root.join("music");
        std::fs::create_dir_all(&music_dir).unwrap();
        let mp3_a = music_dir.join("Track A.mp3");
        let mp3_b = music_dir.join("Track B Copy.mp3");
        write_test_mp3(&mp3_a, 20);
        write_test_mp3(&mp3_b, 20);

        let db_path = root.join("library.db");
        {
            let db = Database::open(&db_path).unwrap();
            let repo = LibraryRepository::new(db.clone());
            let folder = repo.register_folder(&music_dir).unwrap();

            let meta_a = extract_metadata(&mp3_a).unwrap();
            let cand_a = ImportCandidate {
                candidate_id: "c1".into(),
                folder_id: Some(folder.id.clone()),
                file_path: normalize_path(&mp3_a),
                file_name: "Track A.mp3".into(),
                file_size: std::fs::metadata(&mp3_a).unwrap().len(),
                modified_ms: 1_000,
                format: meta_a.format,
                title: meta_a.title,
                artist: meta_a.artist,
                album: meta_a.album,
                album_artist: meta_a.album_artist,
                track_number: meta_a.track_number,
                release_year: meta_a.release_year,
                duration_ms: meta_a.duration_ms,
                sample_rate: meta_a.sample_rate,
                channels: meta_a.channels,
                artwork_hash: None,
                possible_duplicate_of: None,
                duplicate_reason: None,
            };

            let res = repo
                .commit_import(
                    &[cand_a],
                    &[ImportDecision {
                        candidate_id: "c1".into(),
                        action: ImportAction::Import,
                        title_override: Some("Custom Title A".into()),
                    }],
                )
                .unwrap();
            assert_eq!(res.imported_count, 1);

            // Duplicate check on identical size + duration.
            let meta_b = extract_metadata(&mp3_b).unwrap();
            let dup = repo
                .find_potential_duplicate(
                    std::fs::metadata(&mp3_b).unwrap().len(),
                    meta_b.duration_ms,
                    &meta_b.title,
                    &meta_b.artist,
                )
                .unwrap();
            assert!(dup.is_some());
            db.shutdown();
        }

        {
            let db2 = Database::open(&db_path).unwrap();
            let repo2 = LibraryRepository::new(db2.clone());
            let tracks = repo2.list_tracks().unwrap();
            assert_eq!(tracks.len(), 1);
            assert_eq!(tracks[0].title, "Custom Title A");

            // Test listening history, play counts, and search.
            repo2.record_play(&tracks[0].id).unwrap();
            repo2.record_play(&tracks[0].id).unwrap();
            let recent = repo2.list_recently_played(10).unwrap();
            assert_eq!(recent.len(), 1);
            assert_eq!(recent[0].id, tracks[0].id);

            let popular = repo2.list_popular_tracks(10).unwrap();
            assert_eq!(popular.len(), 1);
            assert_eq!(popular[0].play_count, 2);

            let added = repo2.list_recently_added(10).unwrap();
            assert_eq!(added.len(), 1);
            assert_eq!(added[0].id, tracks[0].id);

            let random_pick = repo2.list_random_tracks(10).unwrap();
            assert_eq!(random_pick.len(), 1);
            assert_eq!(random_pick[0].id, tracks[0].id);

            let hits = repo2.search_tracks("Custom", 10).unwrap();
            assert_eq!(hits.len(), 1);
            assert!(repo2
                .search_tracks("NonexistentXYZ", 10)
                .unwrap()
                .is_empty());

            // Filesystem integrity check detects missing physical files and excludes from all queries.
            std::fs::remove_file(&mp3_a).unwrap();
            let missing_count = repo2.verify_files_integrity().unwrap();
            assert_eq!(missing_count, 1);

            assert_eq!(repo2.list_tracks().unwrap().len(), 0);
            assert_eq!(repo2.list_recently_added(10).unwrap().len(), 0);
            assert_eq!(repo2.list_recently_played(10).unwrap().len(), 0);
            assert_eq!(repo2.list_popular_tracks(10).unwrap().len(), 0);
            assert_eq!(repo2.search_tracks("Custom", 10).unwrap().len(), 0);
            assert_eq!(repo2.list_random_tracks(10).unwrap().len(), 0);

            // Removing unavailable tracks permanently purges the stale DB entry.
            let removed = repo2.remove_unavailable_tracks().unwrap();
            assert_eq!(removed, 1);
            assert_eq!(repo2.list_all_tracks().unwrap().len(), 0);

            db2.shutdown();
        }

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn random_selection_returns_unique_existing_tracks_and_handles_small_libraries() {
        let make_track = |id: &str| TrackSummary {
            id: id.to_string(),
            folder_id: None,
            file_path: format!("C:/music/{id}.mp3"),
            file_name: format!("{id}.mp3"),
            title: id.to_string(),
            artist: "Artist".into(),
            album: "Album".into(),
            album_artist: None,
            track_number: None,
            release_year: None,
            duration_ms: Some(180_000),
            format: "MP3".into(),
            sample_rate: Some(44_100),
            channels: Some(2),
            file_size: 1_024,
            artwork_hash: None,
            available: true,
            date_added: "2026-11-29 00:00:00".into(),
        };

        let empty: Vec<TrackSummary> = Vec::new();
        assert!(select_random_tracks_with_rng(empty, 6, || 42).is_empty());

        let library = vec![
            make_track("t1"),
            make_track("t2"),
            make_track("t3"),
            make_track("t4"),
            make_track("t5"),
        ];

        let mut s = 12345_u64;
        let selected = select_random_tracks_with_rng(library.clone(), 4, || {
            s = s.wrapping_mul(6364136223846793005).wrapping_add(1);
            s >> 32
        });
        assert_eq!(selected.len(), 4);
        let unique_ids: HashSet<&str> = selected.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(unique_ids.len(), 4);
        for t in &selected {
            assert!(library.iter().any(|orig| orig.id == t.id));
        }

        let all_capped = select_random_tracks_with_rng(library, 20, || 7);
        assert_eq!(all_capped.len(), 5);
    }

    #[test]
    fn favorites_toggle_and_persist_without_touching_tracks_or_playlists() {
        let mut dir = std::env::temp_dir();
        dir.push(format!("aurelis_fav_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let db_path = dir.join("library.db");

        {
            let db = Database::open(&db_path).unwrap();
            let repo = LibraryRepository::new(db.clone());
            let conn = db.lock().unwrap();
            conn.execute(
                "INSERT INTO tracks (id, file_path, file_name, file_size, modified_ms, format, title, artist, album, available)
                 VALUES ('tr1', 'C:/music/a.mp3', 'a.mp3', 1000, 1, 'MP3', 'Midnight', 'Synth', 'Night', 1)",
                [],
            )
            .unwrap();
            drop(conn);

            assert!(repo.toggle_favorite("tr1").unwrap());
            assert_eq!(repo.list_favorite_ids().unwrap(), vec!["tr1".to_string()]);
            assert_eq!(repo.list_favorites().unwrap().len(), 1);
            assert!(repo.toggle_favorite("nonexistent").is_err());
        }

        // Reopen DB to confirm persistence
        {
            let db = Database::open(&db_path).unwrap();
            let repo = LibraryRepository::new(db);
            assert_eq!(repo.list_favorite_ids().unwrap(), vec!["tr1".to_string()]);
            assert!(!repo.toggle_favorite("tr1").unwrap());
            assert!(repo.list_favorite_ids().unwrap().is_empty());
        }

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn artists_and_albums_normalize_casing_whitespace_and_unknown_metadata() {
        let mut dir = std::env::temp_dir();
        dir.push(format!("aurelis_browse_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let db_path = dir.join("library.db");

        let db = Database::open(&db_path).unwrap();
        let repo = LibraryRepository::new(db.clone());
        {
            let conn = db.lock().unwrap();
            conn.execute(
                "INSERT INTO tracks (id, file_path, file_name, file_size, modified_ms, format, title, artist, album, track_number, release_year, duration_ms, available)
                 VALUES
                 ('t1', 'C:/m/1.mp3', '1.mp3', 100, 1, 'MP3', 'Track Two', 'The Echoes', 'Dream Waves', 2, 2022, 120000, 1),
                 ('t2', 'C:/m/2.mp3', '2.mp3', 100, 1, 'MP3', 'Track One', '  the   echoes ', 'dream  waves', 1, 2022, 100000, 1),
                 ('t3', 'C:/m/3.mp3', '3.mp3', 100, 1, 'MP3', 'Loose', '', '', NULL, NULL, 90000, 1)",
                [],
            )
            .unwrap();
        }

        let artists = repo.list_artists().unwrap();
        assert_eq!(artists.len(), 2);
        assert_eq!(artists[0].name, "The Echoes");
        assert_eq!(artists[0].track_count, 2);
        assert_eq!(artists[0].album_count, 1);
        assert_eq!(artists[1].name, "Unknown Artist");

        let albums = repo.list_albums().unwrap();
        assert_eq!(albums.len(), 2);
        assert_eq!(albums[0].title, "Dream Waves");
        assert_eq!(albums[0].release_year, Some(2022));
        assert_eq!(albums[0].total_duration_ms, 220_000);

        let detail = repo.get_album_detail(&albums[0].album_key).unwrap();
        assert_eq!(
            detail
                .tracks
                .iter()
                .map(|t| t.id.as_str())
                .collect::<Vec<_>>(),
            vec!["t2", "t1"]
        );

        let artist_detail = repo.get_artist_detail(&artists[0].artist_key).unwrap();
        assert_eq!(artist_detail.albums.len(), 1);
        assert_eq!(artist_detail.tracks.len(), 2);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
