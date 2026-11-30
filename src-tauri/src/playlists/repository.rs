use std::collections::HashSet;

use rusqlite::{params, OptionalExtension};
use uuid::Uuid;

use crate::database::Database;
use crate::domain::{
    PlaylistSummary, PlaylistTrackEntry, PopularTrackSummary, SmartPlaylistSummary,
    TrackPlaylistMembership,
};
use crate::errors::AppError;
use crate::library::artwork::CachedArtwork;
use crate::library::repository::map_track_row;

pub const MOST_PLAYED_ARTWORK_SETTING_KEY: &str = "smart_playlist:most_played:artwork";

/// SQLite repository for custom playlists, exclusive track memberships, and smart playlists.
#[derive(Clone)]
pub struct PlaylistRepository {
    db: Database,
}

impl PlaylistRepository {
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    /// Creates a new custom playlist appended to the manual display order.
    pub fn create_playlist(
        &self,
        name: &str,
        artwork_path: Option<&str>,
    ) -> Result<PlaylistSummary, AppError> {
        let trimmed_name = name.trim();
        if trimmed_name.is_empty() {
            return Err(AppError::InvalidInput(
                "Playlist name must not be empty.".into(),
            ));
        }

        let clean_artwork = artwork_path
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);

        let id = Uuid::new_v4().to_string();
        {
            let conn = self.db.lock()?;
            ensure_unique_playlist_name(&conn, trimmed_name, None)?;
            let next_order: i64 = conn
                .query_row(
                    "SELECT COALESCE(MAX(sort_order), -1) + 1 FROM playlists",
                    [],
                    |row| row.get(0),
                )
                .map_err(|err| {
                    AppError::Database(format!("Failed to compute playlist sort_order: {err}"))
                })?;

            conn.execute(
                "INSERT INTO playlists (id, name, sort_order, artwork_path)
                 VALUES (?1, ?2, ?3, ?4)",
                params![id, trimmed_name, next_order, clean_artwork],
            )
            .map_err(|err| AppError::Database(format!("Failed to create playlist: {err}")))?;
        }

        self.get_playlist(&id)?.ok_or_else(|| {
            AppError::Internal("Created playlist could not be reloaded from SQLite.".into())
        })
    }

    /// Returns all custom playlists ordered deterministically by `sort_order ASC, created_at ASC`.
    pub fn list_playlists(&self) -> Result<Vec<PlaylistSummary>, AppError> {
        let conn = self.db.lock()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, name, created_at, updated_at, sort_order, artwork_path
                 FROM playlists
                 ORDER BY sort_order ASC, created_at ASC, rowid ASC",
            )
            .map_err(|err| {
                AppError::Database(format!("Failed to prepare list_playlists: {err}"))
            })?;

        let rows = stmt
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, i64>(4)?,
                    row.get::<_, Option<String>>(5)?,
                ))
            })
            .map_err(|err| AppError::Database(format!("Failed to query playlists: {err}")))?;

        let mut raw = Vec::new();
        for row in rows {
            raw.push(
                row.map_err(|err| AppError::Database(format!("Invalid playlist row: {err}")))?,
            );
        }
        drop(stmt);

        let mut playlists = Vec::with_capacity(raw.len());
        for (id, name, created_at, updated_at, sort_order, artwork_path) in raw {
            let (track_count, total_duration_ms, artwork_hashes) =
                query_playlist_aggregates(&conn, &id)?;
            playlists.push(PlaylistSummary {
                id,
                name,
                created_at,
                updated_at,
                sort_order,
                artwork_path,
                track_count,
                total_duration_ms,
                artwork_hashes,
            });
        }
        Ok(playlists)
    }

    /// Returns a custom playlist summary by ID if it exists.
    pub fn get_playlist(&self, playlist_id: &str) -> Result<Option<PlaylistSummary>, AppError> {
        let trimmed = playlist_id.trim();
        if trimmed.is_empty() {
            return Err(AppError::InvalidInput(
                "Playlist ID must not be empty.".into(),
            ));
        }

        let conn = self.db.lock()?;
        let row = conn
            .query_row(
                "SELECT id, name, created_at, updated_at, sort_order, artwork_path
                 FROM playlists WHERE id = ?1",
                [trimmed],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, String>(3)?,
                        r.get::<_, i64>(4)?,
                        r.get::<_, Option<String>>(5)?,
                    ))
                },
            )
            .optional()
            .map_err(|err| AppError::Database(format!("Failed to fetch playlist: {err}")))?;

        let Some((id, name, created_at, updated_at, sort_order, artwork_path)) = row else {
            return Ok(None);
        };
        let (track_count, total_duration_ms, artwork_hashes) =
            query_playlist_aggregates(&conn, &id)?;
        Ok(Some(PlaylistSummary {
            id,
            name,
            created_at,
            updated_at,
            sort_order,
            artwork_path,
            track_count,
            total_duration_ms,
            artwork_hashes,
        }))
    }

    /// Renames an existing custom playlist.
    pub fn rename_playlist(
        &self,
        playlist_id: &str,
        new_name: &str,
    ) -> Result<PlaylistSummary, AppError> {
        let trimmed_id = playlist_id.trim();
        if trimmed_id.is_empty() {
            return Err(AppError::InvalidInput(
                "Playlist ID must not be empty.".into(),
            ));
        }
        let trimmed_name = new_name.trim();
        if trimmed_name.is_empty() {
            return Err(AppError::InvalidInput(
                "Playlist name must not be empty.".into(),
            ));
        }

        {
            let conn = self.db.lock()?;
            ensure_unique_playlist_name(&conn, trimmed_name, Some(trimmed_id))?;
            let updated = conn
                .execute(
                    "UPDATE playlists
                     SET name = ?1, updated_at = datetime('now')
                     WHERE id = ?2",
                    params![trimmed_name, trimmed_id],
                )
                .map_err(|err| AppError::Database(format!("Failed to rename playlist: {err}")))?;
            if updated == 0 {
                return Err(AppError::FileNotFound(format!(
                    "Playlist not found: {trimmed_id}"
                )));
            }
        }

        self.get_playlist(trimmed_id)?
            .ok_or_else(|| AppError::FileNotFound(format!("Playlist not found: {trimmed_id}")))
    }

    /// Updates a custom playlist's name and optional custom cover artwork (`artwork_path`),
    /// returning the updated summary and any orphaned cached artwork filenames safe to delete.
    pub fn update_playlist_customization(
        &self,
        playlist_id: &str,
        new_name: &str,
        next_cover: Option<Option<&CachedArtwork>>,
    ) -> Result<(PlaylistSummary, Vec<String>), AppError> {
        let trimmed_id = playlist_id.trim();
        if trimmed_id.is_empty() {
            return Err(AppError::InvalidInput(
                "Playlist ID must not be empty.".into(),
            ));
        }
        let trimmed_name = new_name.trim();
        if trimmed_name.is_empty() {
            return Err(AppError::InvalidInput(
                "Playlist name must not be empty.".into(),
            ));
        }

        let mut orphaned_files = Vec::new();
        {
            let mut conn = self.db.lock()?;
            let tx = conn.transaction().map_err(|err| {
                AppError::Database(format!(
                    "Failed to begin playlist customize transaction: {err}"
                ))
            })?;

            let existing_artwork: Option<String> = tx
                .query_row(
                    "SELECT artwork_path FROM playlists WHERE id = ?1",
                    [trimmed_id],
                    |row| row.get(0),
                )
                .optional()
                .map_err(|err| AppError::Database(format!("Failed to fetch playlist: {err}")))?
                .ok_or_else(|| {
                    AppError::FileNotFound(format!("Playlist not found: {trimmed_id}"))
                })?;

            ensure_unique_playlist_name(&tx, trimmed_name, Some(trimmed_id))?;

            let mut removed_hash: Option<String> = None;
            match next_cover {
                None => {
                    tx.execute(
                        "UPDATE playlists
                         SET name = ?1, updated_at = datetime('now')
                         WHERE id = ?2",
                        params![trimmed_name, trimmed_id],
                    )
                    .map_err(|err| {
                        AppError::Database(format!("Failed to update playlist name: {err}"))
                    })?;
                }
                Some(None) => {
                    removed_hash = existing_artwork;
                    tx.execute(
                        "UPDATE playlists
                         SET name = ?1, artwork_path = NULL, updated_at = datetime('now')
                         WHERE id = ?2",
                        params![trimmed_name, trimmed_id],
                    )
                    .map_err(|err| {
                        AppError::Database(format!("Failed to remove playlist cover: {err}"))
                    })?;
                }
                Some(Some(cached)) => {
                    tx.execute(
                        "INSERT OR IGNORE INTO artwork_cache (hash, file_name, mime_type, byte_size)
                         VALUES (?1, ?2, ?3, ?4)",
                        params![
                            cached.hash,
                            cached.file_name,
                            cached.mime_type,
                            cached.byte_size as i64
                        ],
                    )
                    .map_err(|err| {
                        AppError::Database(format!("Failed to index playlist cover artwork: {err}"))
                    })?;

                    if existing_artwork.as_deref() != Some(cached.hash.as_str()) {
                        removed_hash = existing_artwork;
                    }

                    tx.execute(
                        "UPDATE playlists
                         SET name = ?1, artwork_path = ?2, updated_at = datetime('now')
                         WHERE id = ?3",
                        params![trimmed_name, cached.hash, trimmed_id],
                    )
                    .map_err(|err| {
                        AppError::Database(format!("Failed to save playlist cover: {err}"))
                    })?;
                }
            }

            if let Some(old_hash) = removed_hash {
                cleanup_orphan_artwork_in_tx(&tx, &old_hash, &mut orphaned_files)?;
            }

            tx.commit().map_err(|err| {
                AppError::Database(format!("Failed to commit playlist customization: {err}"))
            })?;
        }

        let summary = self
            .get_playlist(trimmed_id)?
            .ok_or_else(|| AppError::FileNotFound(format!("Playlist not found: {trimmed_id}")))?;
        Ok((summary, orphaned_files))
    }

    /// Deletes a custom playlist and returns any orphaned cover artwork filenames to remove from cache.
    pub fn delete_playlist_with_artwork(&self, playlist_id: &str) -> Result<Vec<String>, AppError> {
        let trimmed_id = playlist_id.trim();
        if trimmed_id.is_empty() {
            return Err(AppError::InvalidInput(
                "Playlist ID must not be empty.".into(),
            ));
        }

        let mut conn = self.db.lock()?;
        let tx = conn.transaction().map_err(|err| {
            AppError::Database(format!(
                "Failed to begin delete playlist transaction: {err}"
            ))
        })?;

        let existing_artwork: Option<String> = tx
            .query_row(
                "SELECT artwork_path FROM playlists WHERE id = ?1",
                [trimmed_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(|err| AppError::Database(format!("Failed to fetch playlist: {err}")))?
            .ok_or_else(|| AppError::FileNotFound(format!("Playlist not found: {trimmed_id}")))?;

        tx.execute("DELETE FROM playlists WHERE id = ?1", [trimmed_id])
            .map_err(|err| AppError::Database(format!("Failed to delete playlist: {err}")))?;

        let mut orphaned_files = Vec::new();
        if let Some(old_hash) = existing_artwork {
            cleanup_orphan_artwork_in_tx(&tx, &old_hash, &mut orphaned_files)?;
        }

        tx.commit().map_err(|err| {
            AppError::Database(format!("Failed to commit playlist deletion: {err}"))
        })?;
        Ok(orphaned_files)
    }

    /// Deletes a custom playlist and cascades its `playlist_tracks` memberships.
    /// Original audio files and library track rows remain untouched.
    pub fn delete_playlist(&self, playlist_id: &str) -> Result<(), AppError> {
        self.delete_playlist_with_artwork(playlist_id).map(|_| ())
    }

    /// Atomically adds one or more library tracks to `playlist_id`.
    ///
    /// Enforces exclusive custom playlist membership inside the transaction: if any
    /// track does not exist or already belongs to a custom playlist, the entire batch
    /// is rolled back with an actionable error naming the owning playlist.
    pub fn add_tracks_to_playlist(
        &self,
        playlist_id: &str,
        track_ids: &[String],
    ) -> Result<Vec<PlaylistTrackEntry>, AppError> {
        let trimmed_playlist = playlist_id.trim();
        if trimmed_playlist.is_empty() {
            return Err(AppError::InvalidInput(
                "Playlist ID must not be empty.".into(),
            ));
        }
        if track_ids.is_empty() {
            return Err(AppError::InvalidInput(
                "At least one track ID must be provided.".into(),
            ));
        }

        let mut seen_batch = HashSet::new();
        let mut normalized_ids = Vec::with_capacity(track_ids.len());
        for raw_id in track_ids {
            let trimmed = raw_id.trim();
            if trimmed.is_empty() {
                return Err(AppError::InvalidInput("Track ID must not be empty.".into()));
            }
            if !seen_batch.insert(trimmed.to_string()) {
                return Err(AppError::InvalidInput(format!(
                    "Duplicate track ID in batch: {trimmed}"
                )));
            }
            normalized_ids.push(trimmed.to_string());
        }

        {
            let mut conn = self.db.lock()?;
            let tx = conn.transaction().map_err(|err| {
                AppError::Database(format!(
                    "Failed to begin playlist insert transaction: {err}"
                ))
            })?;

            let target_exists: bool = tx
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM playlists WHERE id = ?1)",
                    [trimmed_playlist],
                    |row| row.get(0),
                )
                .map_err(|err| {
                    AppError::Database(format!("Failed to verify target playlist: {err}"))
                })?;
            if !target_exists {
                return Err(AppError::FileNotFound(format!(
                    "Playlist not found: {trimmed_playlist}"
                )));
            }

            for track_id in &normalized_ids {
                let track_title: Option<String> = tx
                    .query_row(
                        "SELECT COALESCE(o.title, t.title)
                         FROM tracks t
                         LEFT JOIN track_overrides o ON o.track_id = t.id
                         WHERE t.id = ?1",
                        [track_id],
                        |row| row.get(0),
                    )
                    .optional()
                    .map_err(|err| {
                        AppError::Database(format!("Failed to verify track {track_id}: {err}"))
                    })?;

                let Some(title) = track_title else {
                    return Err(AppError::FileNotFound(format!(
                        "Track not found in library: {track_id}"
                    )));
                };

                if let Some((owner_id, owner_name)) = tx
                    .query_row(
                        "SELECT p.id, p.name
                         FROM playlist_tracks pt
                         INNER JOIN playlists p ON p.id = pt.playlist_id
                         WHERE pt.track_id = ?1",
                        [track_id],
                        |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
                    )
                    .optional()
                    .map_err(|err| {
                        AppError::Database(format!(
                            "Failed to verify playlist membership for {track_id}: {err}"
                        ))
                    })?
                {
                    if owner_id == trimmed_playlist {
                        return Err(AppError::InvalidInput(format!(
                            "Track \"{title}\" is already in playlist \"{owner_name}\"."
                        )));
                    }
                    return Err(AppError::InvalidInput(format!(
                        "Track \"{title}\" already belongs to playlist \"{owner_name}\"."
                    )));
                }
            }

            let base_pos: i64 = tx
                .query_row(
                    "SELECT COALESCE(MAX(position), -1) + 1
                     FROM playlist_tracks
                     WHERE playlist_id = ?1",
                    [trimmed_playlist],
                    |row| row.get(0),
                )
                .map_err(|err| {
                    AppError::Database(format!("Failed to compute next track position: {err}"))
                })?;

            for (offset, track_id) in normalized_ids.iter().enumerate() {
                tx.execute(
                    "INSERT INTO playlist_tracks (playlist_id, track_id, position)
                     VALUES (?1, ?2, ?3)",
                    params![trimmed_playlist, track_id, base_pos + (offset as i64)],
                )
                .map_err(|err| {
                    AppError::Database(format!(
                        "Failed to insert track {track_id} into playlist: {err}"
                    ))
                })?;
            }

            tx.execute(
                "UPDATE playlists SET updated_at = datetime('now') WHERE id = ?1",
                [trimmed_playlist],
            )
            .map_err(|err| {
                AppError::Database(format!("Failed to update playlist timestamp: {err}"))
            })?;

            tx.commit().map_err(|err| {
                AppError::Database(format!("Failed to commit playlist additions: {err}"))
            })?;
        }

        self.get_playlist_tracks(trimmed_playlist)
    }

    /// Removes a track association from `playlist_id` and compacts positions cleanly.
    /// The original track row and audio file are never touched.
    pub fn remove_track_from_playlist(
        &self,
        playlist_id: &str,
        track_id: &str,
    ) -> Result<Vec<PlaylistTrackEntry>, AppError> {
        let trimmed_playlist = playlist_id.trim();
        let trimmed_track = track_id.trim();
        if trimmed_playlist.is_empty() || trimmed_track.is_empty() {
            return Err(AppError::InvalidInput(
                "Playlist ID and track ID must not be empty.".into(),
            ));
        }

        {
            let mut conn = self.db.lock()?;
            let tx = conn.transaction().map_err(|err| {
                AppError::Database(format!("Failed to begin remove-track transaction: {err}"))
            })?;

            let playlist_exists: bool = tx
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM playlists WHERE id = ?1)",
                    [trimmed_playlist],
                    |row| row.get(0),
                )
                .map_err(|err| AppError::Database(format!("Failed to check playlist: {err}")))?;
            if !playlist_exists {
                return Err(AppError::FileNotFound(format!(
                    "Playlist not found: {trimmed_playlist}"
                )));
            }

            let removed = tx
                .execute(
                    "DELETE FROM playlist_tracks WHERE playlist_id = ?1 AND track_id = ?2",
                    params![trimmed_playlist, trimmed_track],
                )
                .map_err(|err| {
                    AppError::Database(format!("Failed to remove track from playlist: {err}"))
                })?;
            if removed == 0 {
                return Err(AppError::FileNotFound(format!(
                    "Track {trimmed_track} is not in playlist {trimmed_playlist}."
                )));
            }

            let remaining_ids = query_ordered_playlist_track_ids(&tx, trimmed_playlist)?;
            reassign_positions_in_tx(&tx, trimmed_playlist, &remaining_ids)?;

            tx.execute(
                "UPDATE playlists SET updated_at = datetime('now') WHERE id = ?1",
                [trimmed_playlist],
            )
            .map_err(|err| {
                AppError::Database(format!("Failed to update playlist timestamp: {err}"))
            })?;

            tx.commit().map_err(|err| {
                AppError::Database(format!("Failed to commit playlist track removal: {err}"))
            })?;
        }

        self.get_playlist_tracks(trimmed_playlist)
    }

    /// Persists an explicit track ordering for `playlist_id` after verifying an exact permutation.
    pub fn reorder_playlist_tracks(
        &self,
        playlist_id: &str,
        ordered_track_ids: &[String],
    ) -> Result<Vec<PlaylistTrackEntry>, AppError> {
        let trimmed_playlist = playlist_id.trim();
        if trimmed_playlist.is_empty() {
            return Err(AppError::InvalidInput(
                "Playlist ID must not be empty.".into(),
            ));
        }

        let clean_order = validate_unique_id_list(ordered_track_ids, "track")?;

        {
            let mut conn = self.db.lock()?;
            let tx = conn.transaction().map_err(|err| {
                AppError::Database(format!("Failed to begin reorder-tracks transaction: {err}"))
            })?;

            let playlist_exists: bool = tx
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM playlists WHERE id = ?1)",
                    [trimmed_playlist],
                    |row| row.get(0),
                )
                .map_err(|err| AppError::Database(format!("Failed to check playlist: {err}")))?;
            if !playlist_exists {
                return Err(AppError::FileNotFound(format!(
                    "Playlist not found: {trimmed_playlist}"
                )));
            }

            let existing_ids = query_ordered_playlist_track_ids(&tx, trimmed_playlist)?;
            let existing_set: HashSet<&str> = existing_ids.iter().map(String::as_str).collect();
            let incoming_set: HashSet<&str> = clean_order.iter().map(String::as_str).collect();
            if existing_set != incoming_set {
                return Err(AppError::InvalidInput(
                    "Reordered track IDs must exactly match the tracks currently in the playlist."
                        .into(),
                ));
            }

            reassign_positions_in_tx(&tx, trimmed_playlist, &clean_order)?;

            tx.execute(
                "UPDATE playlists SET updated_at = datetime('now') WHERE id = ?1",
                [trimmed_playlist],
            )
            .map_err(|err| {
                AppError::Database(format!("Failed to update playlist timestamp: {err}"))
            })?;

            tx.commit().map_err(|err| {
                AppError::Database(format!("Failed to commit track reorder: {err}"))
            })?;
        }

        self.get_playlist_tracks(trimmed_playlist)
    }

    /// Reorders all custom playlists deterministically after verifying an exact permutation.
    pub fn reorder_playlists(
        &self,
        ordered_playlist_ids: &[String],
    ) -> Result<Vec<PlaylistSummary>, AppError> {
        let clean_order = validate_unique_id_list(ordered_playlist_ids, "playlist")?;

        {
            let mut conn = self.db.lock()?;
            let tx = conn.transaction().map_err(|err| {
                AppError::Database(format!(
                    "Failed to begin reorder-playlists transaction: {err}"
                ))
            })?;

            let existing_ids: Vec<String> = {
                let mut stmt = tx.prepare("SELECT id FROM playlists").map_err(|err| {
                    AppError::Database(format!("Failed to query playlists: {err}"))
                })?;
                let rows = stmt
                    .query_map([], |row| row.get::<_, String>(0))
                    .map_err(|err| {
                        AppError::Database(format!("Failed to read playlist IDs: {err}"))
                    })?;
                let mut ids = Vec::new();
                for row in rows {
                    ids.push(row.map_err(|err| {
                        AppError::Database(format!("Invalid playlist ID: {err}"))
                    })?);
                }
                ids
            };

            let existing_set: HashSet<&str> = existing_ids.iter().map(String::as_str).collect();
            let incoming_set: HashSet<&str> = clean_order.iter().map(String::as_str).collect();
            if existing_set != incoming_set {
                return Err(AppError::InvalidInput(
                    "Reordered playlist IDs must exactly match all existing custom playlists."
                        .into(),
                ));
            }

            for (idx, playlist_id) in clean_order.iter().enumerate() {
                tx.execute(
                    "UPDATE playlists SET sort_order = ?1 WHERE id = ?2",
                    params![idx as i64, playlist_id],
                )
                .map_err(|err| {
                    AppError::Database(format!("Failed to update playlist sort_order: {err}"))
                })?;
            }

            tx.commit().map_err(|err| {
                AppError::Database(format!("Failed to commit playlist reorder: {err}"))
            })?;
        }

        self.list_playlists()
    }

    /// Returns tracks belonging to `playlist_id` ordered deterministically by `position ASC`.
    pub fn get_playlist_tracks(
        &self,
        playlist_id: &str,
    ) -> Result<Vec<PlaylistTrackEntry>, AppError> {
        let trimmed = playlist_id.trim();
        if trimmed.is_empty() {
            return Err(AppError::InvalidInput(
                "Playlist ID must not be empty.".into(),
            ));
        }

        let conn = self.db.lock()?;
        let exists: bool = conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM playlists WHERE id = ?1)",
                [trimmed],
                |row| row.get(0),
            )
            .map_err(|err| AppError::Database(format!("Failed to check playlist: {err}")))?;
        if !exists {
            return Err(AppError::FileNotFound(format!(
                "Playlist not found: {trimmed}"
            )));
        }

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
                    pt.position,
                    pt.added_at
                 FROM playlist_tracks pt
                 INNER JOIN tracks t ON t.id = pt.track_id
                 LEFT JOIN track_overrides o ON o.track_id = t.id
                 WHERE pt.playlist_id = ?1
                 ORDER BY pt.position ASC",
            )
            .map_err(|err| {
                AppError::Database(format!("Failed to prepare get_playlist_tracks: {err}"))
            })?;

        let rows = stmt
            .query_map([trimmed], |row| {
                let track = map_track_row(row)?;
                let pos_i64: i64 = row.get(18)?;
                let added_at: String = row.get(19)?;
                Ok(PlaylistTrackEntry {
                    playlist_id: trimmed.to_string(),
                    position: pos_i64.max(0) as usize,
                    added_at,
                    track,
                })
            })
            .map_err(|err| AppError::Database(format!("Failed to query playlist tracks: {err}")))?;

        let mut entries = Vec::new();
        for row in rows {
            entries.push(
                row.map_err(|err| {
                    AppError::Database(format!("Invalid playlist track row: {err}"))
                })?,
            );
        }
        Ok(entries)
    }

    /// Checks whether `track_id` currently belongs to a custom playlist.
    pub fn get_track_playlist_membership(
        &self,
        track_id: &str,
    ) -> Result<Option<TrackPlaylistMembership>, AppError> {
        let trimmed = track_id.trim();
        if trimmed.is_empty() {
            return Err(AppError::InvalidInput("Track ID must not be empty.".into()));
        }

        let conn = self.db.lock()?;
        conn.query_row(
            "SELECT pt.track_id, p.id, p.name
             FROM playlist_tracks pt
             INNER JOIN playlists p ON p.id = pt.playlist_id
             WHERE pt.track_id = ?1",
            [trimmed],
            |row| {
                Ok(TrackPlaylistMembership {
                    track_id: row.get(0)?,
                    playlist_id: row.get(1)?,
                    playlist_name: row.get(2)?,
                })
            },
        )
        .optional()
        .map_err(|err| {
            AppError::Database(format!("Failed to check track playlist membership: {err}"))
        })
    }

    /// Dynamically generates the read-only **Most Played** Smart Playlist
    /// from the existing SQLite `play_counts` table (never creates an editable playlist row
    /// and never participates in exclusive custom playlist membership).
    pub fn get_most_played_smart_playlist(
        &self,
        limit: usize,
    ) -> Result<SmartPlaylistSummary, AppError> {
        let clamped_limit = limit.clamp(1, 100);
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
                 ORDER BY pc.play_count DESC, pc.last_played_at DESC, t.title COLLATE NOCASE ASC
                 LIMIT ?1",
            )
            .map_err(|err| {
                AppError::Database(format!(
                    "Failed to prepare most-played smart playlist: {err}"
                ))
            })?;

        let rows = stmt
            .query_map([clamped_limit as i64], |row| {
                let track = map_track_row(row)?;
                let count_i64: i64 = row.get(18)?;
                Ok(PopularTrackSummary {
                    track,
                    play_count: count_i64.max(0) as u64,
                })
            })
            .map_err(|err| {
                AppError::Database(format!("Failed to query most-played smart playlist: {err}"))
            })?;

        let mut tracks = Vec::new();
        for row in rows {
            tracks.push(row.map_err(|err| {
                AppError::Database(format!("Invalid smart playlist track row: {err}"))
            })?);
        }

        let artwork_path = read_most_played_artwork_in_conn(&conn)?.map(|(hash, _)| hash);

        Ok(SmartPlaylistSummary {
            id: "smart:most-played".into(),
            name: "Most Played".into(),
            description: "Automatically ranked from your local listening counts.".into(),
            artwork_path,
            tracks,
        })
    }

    /// Returns the persisted custom cover `(hash, file_name)` for Most Played, if indexed in `artwork_cache`.
    pub fn get_most_played_artwork_file(&self) -> Result<Option<(String, String)>, AppError> {
        let conn = self.db.lock()?;
        read_most_played_artwork_in_conn(&conn)
    }

    /// Updates or resets the persisted custom cover artwork hash for Most Played (`app_settings`),
    /// returning any orphaned cached filenames that should be removed from disk.
    pub fn set_most_played_artwork(
        &self,
        next_cover: Option<&CachedArtwork>,
    ) -> Result<Vec<String>, AppError> {
        let mut orphaned_files = Vec::new();
        let mut conn = self.db.lock()?;
        let tx = conn.transaction().map_err(|err| {
            AppError::Database(format!(
                "Failed to begin Most Played cover transaction: {err}"
            ))
        })?;

        let existing_hash = read_most_played_artwork_hash_raw(&tx)?;
        let mut removed_hash: Option<String> = None;

        match next_cover {
            None => {
                removed_hash = existing_hash;
                tx.execute(
                    "DELETE FROM app_settings WHERE key = ?1",
                    [MOST_PLAYED_ARTWORK_SETTING_KEY],
                )
                .map_err(|err| {
                    AppError::Database(format!("Failed to reset Most Played cover: {err}"))
                })?;
            }
            Some(cached) => {
                tx.execute(
                    "INSERT OR IGNORE INTO artwork_cache (hash, file_name, mime_type, byte_size)
                     VALUES (?1, ?2, ?3, ?4)",
                    params![
                        cached.hash,
                        cached.file_name,
                        cached.mime_type,
                        cached.byte_size as i64
                    ],
                )
                .map_err(|err| {
                    AppError::Database(format!("Failed to index Most Played cover artwork: {err}"))
                })?;

                if existing_hash.as_deref() != Some(cached.hash.as_str()) {
                    removed_hash = existing_hash;
                }

                let json = serde_json::to_string(&cached.hash).map_err(|err| {
                    AppError::Internal(format!("Failed to serialize artwork hash: {err}"))
                })?;
                tx.execute(
                    "INSERT INTO app_settings (key, value_json, updated_at)
                     VALUES (?1, ?2, datetime('now'))
                     ON CONFLICT(key) DO UPDATE SET
                       value_json = excluded.value_json,
                       updated_at = datetime('now')",
                    params![MOST_PLAYED_ARTWORK_SETTING_KEY, json],
                )
                .map_err(|err| {
                    AppError::Database(format!("Failed to persist Most Played cover: {err}"))
                })?;
            }
        }

        if let Some(old_hash) = removed_hash {
            cleanup_orphan_artwork_in_tx(&tx, &old_hash, &mut orphaned_files)?;
        }

        tx.commit().map_err(|err| {
            AppError::Database(format!(
                "Failed to commit Most Played cover transaction: {err}"
            ))
        })?;
        Ok(orphaned_files)
    }
}

fn query_playlist_aggregates(
    conn: &rusqlite::Connection,
    playlist_id: &str,
) -> Result<(usize, u64, Vec<String>), AppError> {
    let mut stmt = conn
        .prepare(
            "SELECT t.duration_ms, COALESCE(o.artwork_hash, t.artwork_hash)
             FROM playlist_tracks pt
             INNER JOIN tracks t ON t.id = pt.track_id
             LEFT JOIN track_overrides o ON o.track_id = t.id
             WHERE pt.playlist_id = ?1
             ORDER BY pt.position ASC",
        )
        .map_err(|err| AppError::Database(format!("Failed to query playlist aggregates: {err}")))?;

    let rows = stmt
        .query_map([playlist_id], |row| {
            Ok((
                row.get::<_, Option<i64>>(0)?,
                row.get::<_, Option<String>>(1)?,
            ))
        })
        .map_err(|err| {
            AppError::Database(format!("Failed to iterate playlist aggregates: {err}"))
        })?;

    let mut track_count = 0_usize;
    let mut total_duration_ms = 0_u64;
    let mut artwork_hashes = Vec::new();
    let mut seen_hashes = HashSet::new();

    for row in rows {
        let (dur, hash) = row
            .map_err(|err| AppError::Database(format!("Invalid playlist aggregate row: {err}")))?;
        track_count += 1;
        if let Some(d) = dur {
            total_duration_ms = total_duration_ms.saturating_add(d.max(0) as u64);
        }
        if let Some(h) = hash {
            if artwork_hashes.len() < 4 && seen_hashes.insert(h.clone()) {
                artwork_hashes.push(h);
            }
        }
    }

    Ok((track_count, total_duration_ms, artwork_hashes))
}

fn query_ordered_playlist_track_ids(
    conn: &rusqlite::Connection,
    playlist_id: &str,
) -> Result<Vec<String>, AppError> {
    let mut stmt = conn
        .prepare(
            "SELECT track_id FROM playlist_tracks
             WHERE playlist_id = ?1
             ORDER BY position ASC",
        )
        .map_err(|err| {
            AppError::Database(format!("Failed to prepare playlist track IDs query: {err}"))
        })?;
    let rows = stmt
        .query_map([playlist_id], |row| row.get::<_, String>(0))
        .map_err(|err| AppError::Database(format!("Failed to query playlist track IDs: {err}")))?;

    let mut ids = Vec::new();
    for row in rows {
        ids.push(row.map_err(|err| AppError::Database(format!("Invalid track ID row: {err}")))?);
    }
    Ok(ids)
}

fn reassign_positions_in_tx(
    tx: &rusqlite::Transaction<'_>,
    playlist_id: &str,
    ordered_track_ids: &[String],
) -> Result<(), AppError> {
    if ordered_track_ids.is_empty() {
        return Ok(());
    }
    // Two-pass shift avoids transient UNIQUE(playlist_id, position) collisions.
    for (idx, track_id) in ordered_track_ids.iter().enumerate() {
        tx.execute(
            "UPDATE playlist_tracks SET position = ?1
             WHERE playlist_id = ?2 AND track_id = ?3",
            params![-((idx as i64) + 1), playlist_id, track_id],
        )
        .map_err(|err| AppError::Database(format!("Failed to stage track positions: {err}")))?;
    }
    for (idx, track_id) in ordered_track_ids.iter().enumerate() {
        tx.execute(
            "UPDATE playlist_tracks SET position = ?1
             WHERE playlist_id = ?2 AND track_id = ?3",
            params![idx as i64, playlist_id, track_id],
        )
        .map_err(|err| AppError::Database(format!("Failed to finalize track positions: {err}")))?;
    }
    Ok(())
}

fn validate_unique_id_list(ids: &[String], label: &str) -> Result<Vec<String>, AppError> {
    let mut seen = HashSet::new();
    let mut clean = Vec::with_capacity(ids.len());
    for raw in ids {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(AppError::InvalidInput(format!(
                "Empty {label} ID in order list."
            )));
        }
        if !seen.insert(trimmed.to_string()) {
            return Err(AppError::InvalidInput(format!(
                "Duplicate {label} ID in order list: {trimmed}"
            )));
        }
        clean.push(trimmed.to_string());
    }
    Ok(clean)
}

fn ensure_unique_playlist_name(
    conn: &rusqlite::Connection,
    name: &str,
    exclude_playlist_id: Option<&str>,
) -> Result<(), AppError> {
    let conflict: bool = match exclude_playlist_id {
        Some(excluded_id) => conn
            .query_row(
                "SELECT EXISTS(
                    SELECT 1 FROM playlists
                    WHERE id != ?1 AND LOWER(TRIM(name)) = LOWER(?2)
                )",
                params![excluded_id, name],
                |row| row.get(0),
            )
            .map_err(|err| AppError::Database(format!("Failed to check playlist name: {err}")))?,
        None => conn
            .query_row(
                "SELECT EXISTS(
                    SELECT 1 FROM playlists
                    WHERE LOWER(TRIM(name)) = LOWER(?1)
                )",
                [name],
                |row| row.get(0),
            )
            .map_err(|err| AppError::Database(format!("Failed to check playlist name: {err}")))?,
    };

    if conflict {
        return Err(AppError::InvalidInput(format!(
            "A playlist named \"{name}\" already exists."
        )));
    }
    Ok(())
}

fn cleanup_orphan_artwork_in_tx(
    tx: &rusqlite::Transaction<'_>,
    hash: &str,
    orphaned_files: &mut Vec<String>,
) -> Result<(), AppError> {
    if hash.trim().is_empty() {
        return Ok(());
    }
    let in_tracks: bool = tx
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM tracks WHERE artwork_hash = ?1)",
            [hash],
            |row| row.get(0),
        )
        .map_err(|err| AppError::Database(format!("Failed to check tracks artwork ref: {err}")))?;
    let in_overrides: bool = tx
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM track_overrides WHERE artwork_hash = ?1)",
            [hash],
            |row| row.get(0),
        )
        .map_err(|err| {
            AppError::Database(format!("Failed to check overrides artwork ref: {err}"))
        })?;
    let in_playlists: bool = tx
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM playlists WHERE artwork_path = ?1)",
            [hash],
            |row| row.get(0),
        )
        .map_err(|err| {
            AppError::Database(format!("Failed to check playlist artwork ref: {err}"))
        })?;
    let in_most_played = read_most_played_artwork_hash_raw(tx)?
        .as_deref()
        .is_some_and(|stored| stored == hash);

    if !in_tracks && !in_overrides && !in_playlists && !in_most_played {
        if let Some(file_name) = tx
            .query_row(
                "SELECT file_name FROM artwork_cache WHERE hash = ?1",
                [hash],
                |row| row.get::<_, String>(0),
            )
            .optional()
            .map_err(|err| AppError::Database(format!("Failed to query artwork_cache: {err}")))?
        {
            tx.execute("DELETE FROM artwork_cache WHERE hash = ?1", [hash])
                .map_err(|err| {
                    AppError::Database(format!("Failed to clean artwork_cache: {err}"))
                })?;
            orphaned_files.push(file_name);
        }
    }
    Ok(())
}

fn read_most_played_artwork_hash_raw(
    conn: &rusqlite::Connection,
) -> Result<Option<String>, AppError> {
    let raw: Option<String> = conn
        .query_row(
            "SELECT value_json FROM app_settings WHERE key = ?1",
            [MOST_PLAYED_ARTWORK_SETTING_KEY],
            |row| row.get(0),
        )
        .optional()
        .map_err(|err| {
            AppError::Database(format!("Failed to read Most Played cover setting: {err}"))
        })?;

    Ok(raw
        .and_then(|json| serde_json::from_str::<String>(&json).ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty()))
}

fn read_most_played_artwork_in_conn(
    conn: &rusqlite::Connection,
) -> Result<Option<(String, String)>, AppError> {
    let Some(hash) = read_most_played_artwork_hash_raw(conn)? else {
        return Ok(None);
    };
    let file_name: Option<String> = conn
        .query_row(
            "SELECT file_name FROM artwork_cache WHERE hash = ?1",
            [&hash],
            |row| row.get(0),
        )
        .optional()
        .map_err(|err| {
            AppError::Database(format!(
                "Failed to verify Most Played cover in artwork_cache: {err}"
            ))
        })?;
    Ok(file_name.map(|name| (hash, name)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::decoder::tests::write_test_mp3;
    use crate::domain::{ImportAction, ImportCandidate, ImportDecision};
    use crate::library::repository::{normalize_path, LibraryRepository};
    use crate::metadata::extract_metadata;

    fn seed_library_tracks(db: &Database, dir: &std::path::Path, names: &[&str]) -> Vec<String> {
        let lib_repo = LibraryRepository::new(db.clone());
        let mut candidates = Vec::new();
        let mut decisions = Vec::new();

        for (idx, name) in names.iter().enumerate() {
            let file_path = dir.join(format!("{name}.mp3"));
            write_test_mp3(&file_path, 20);
            let meta = extract_metadata(&file_path).unwrap();
            let cid = format!("cand-{idx}");
            candidates.push(ImportCandidate {
                candidate_id: cid.clone(),
                folder_id: None,
                file_path: normalize_path(&file_path),
                file_name: format!("{name}.mp3"),
                file_size: std::fs::metadata(&file_path).unwrap().len(),
                modified_ms: 1_000,
                format: meta.format,
                title: (*name).to_string(),
                artist: "Test Artist".into(),
                album: "Test Album".into(),
                album_artist: None,
                track_number: None,
                release_year: None,
                duration_ms: meta.duration_ms,
                sample_rate: meta.sample_rate,
                channels: meta.channels,
                artwork_hash: None,
                possible_duplicate_of: None,
                duplicate_reason: None,
            });
            decisions.push(ImportDecision {
                candidate_id: cid,
                action: ImportAction::Import,
                title_override: None,
            });
        }

        lib_repo.commit_import(&candidates, &decisions).unwrap();
        let tracks = lib_repo.list_tracks().unwrap();
        names
            .iter()
            .map(|n| {
                tracks
                    .iter()
                    .find(|t| t.title == *n)
                    .expect("seeded track")
                    .id
                    .clone()
            })
            .collect()
    }

    #[test]
    fn playlist_crud_exclusive_membership_atomic_add_reorder_and_smart_playlist() {
        let mut root = std::env::temp_dir();
        root.push(format!("aurelis_playlist_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();

        let db = Database::open_in_memory().unwrap();
        let lib_repo = LibraryRepository::new(db.clone());
        let pl_repo = PlaylistRepository::new(db.clone());
        let track_ids = seed_library_tracks(&db, &root, &["Alpha", "Beta", "Gamma"]);
        let t1 = track_ids[0].clone();
        let t2 = track_ids[1].clone();
        let t3 = track_ids[2].clone();

        // 1. Creating playlists (rejects blank name).
        assert!(pl_repo.create_playlist("   ", None).is_err());
        let p1 = pl_repo.create_playlist("Late Night", None).unwrap();
        let p2 = pl_repo.create_playlist("Morning Focus", None).unwrap();
        assert_eq!(p1.name, "Late Night");
        assert_eq!(p1.sort_order, 0);
        assert_eq!(p2.sort_order, 1);

        // 2. Renaming playlist (rejects blank name and missing ID).
        let p1_renamed = pl_repo.rename_playlist(&p1.id, "Midnight Drive").unwrap();
        assert_eq!(p1_renamed.name, "Midnight Drive");
        assert!(pl_repo.rename_playlist(&p1.id, "").is_err());
        assert!(matches!(
            pl_repo.rename_playlist("missing-id", "Valid"),
            Err(AppError::FileNotFound(_))
        ));

        // 4. Adding a single track successfully & 11. retrieving tracks in order.
        let entries = pl_repo
            .add_tracks_to_playlist(&p1.id, std::slice::from_ref(&t1))
            .unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].track.id, t1);
        assert_eq!(entries[0].position, 0);

        let owner = pl_repo
            .get_track_playlist_membership(&t1)
            .unwrap()
            .expect("membership exists");
        assert_eq!(owner.playlist_id, p1.id);
        assert_eq!(owner.playlist_name, "Midnight Drive");

        // 5. Rejecting a track already assigned to another playlist (names owning playlist).
        let err = pl_repo
            .add_tracks_to_playlist(&p2.id, std::slice::from_ref(&t1))
            .unwrap_err();
        let err_msg = err.to_string();
        assert!(
            err_msg.contains("Midnight Drive"),
            "expected owning playlist name in error, got: {err_msg}"
        );

        // 8. Atomic multi-track insertion: t2 is free, t1 is owned -> zero partial inserts in p2.
        let atomic_err = pl_repo
            .add_tracks_to_playlist(&p2.id, &[t2.clone(), t1.clone()])
            .unwrap_err();
        assert!(atomic_err.to_string().contains("Midnight Drive"));
        assert!(pl_repo.get_playlist_tracks(&p2.id).unwrap().is_empty());
        assert!(pl_repo
            .get_track_playlist_membership(&t2)
            .unwrap()
            .is_none());

        // Add t2 and t3 atomically into p1.
        let added_p1 = pl_repo
            .add_tracks_to_playlist(&p1.id, &[t2.clone(), t3.clone()])
            .unwrap();
        assert_eq!(
            added_p1
                .iter()
                .map(|e| e.track.id.clone())
                .collect::<Vec<_>>(),
            vec![t1.clone(), t2.clone(), t3.clone()]
        );

        // 9. Reordering tracks inside a playlist (and rejecting invalid/duplicate track sets).
        assert!(pl_repo
            .reorder_playlist_tracks(&p1.id, &[t1.clone(), t1.clone(), t2.clone()])
            .is_err());
        assert!(pl_repo
            .reorder_playlist_tracks(&p1.id, &[t1.clone(), t2.clone()])
            .is_err());
        let reordered_tracks = pl_repo
            .reorder_playlist_tracks(&p1.id, &[t3.clone(), t1.clone(), t2.clone()])
            .unwrap();
        assert_eq!(
            reordered_tracks
                .iter()
                .map(|e| (e.position, e.track.id.clone()))
                .collect::<Vec<_>>(),
            vec![(0, t3.clone()), (1, t1.clone()), (2, t2.clone())]
        );

        // 6. Allowing a track to be reassigned after removal (and compacting remaining positions).
        let after_remove = pl_repo.remove_track_from_playlist(&p1.id, &t1).unwrap();
        assert_eq!(
            after_remove
                .iter()
                .map(|e| (e.position, e.track.id.clone()))
                .collect::<Vec<_>>(),
            vec![(0, t3.clone()), (1, t2.clone())]
        );
        assert!(pl_repo
            .get_track_playlist_membership(&t1)
            .unwrap()
            .is_none());

        // Now t1 can join p2!
        let p2_tracks = pl_repo
            .add_tracks_to_playlist(&p2.id, std::slice::from_ref(&t1))
            .unwrap();
        assert_eq!(p2_tracks.len(), 1);
        assert_eq!(p2_tracks[0].track.id, t1);

        // 10. Reordering custom playlists.
        assert!(pl_repo
            .reorder_playlists(&[p1.id.clone(), p1.id.clone()])
            .is_err());
        let reordered_pls = pl_repo
            .reorder_playlists(&[p2.id.clone(), p1.id.clone()])
            .unwrap();
        assert_eq!(
            reordered_pls
                .iter()
                .map(|p| p.id.clone())
                .collect::<Vec<_>>(),
            vec![p2.id.clone(), p1.id.clone()]
        );

        // 3 & 7. Deleting playlist releases all its tracks without deleting library tracks.
        pl_repo.delete_playlist(&p1.id).unwrap();
        assert!(pl_repo.get_playlist(&p1.id).unwrap().is_none());
        assert_eq!(lib_repo.list_tracks().unwrap().len(), 3);
        assert!(pl_repo
            .get_track_playlist_membership(&t2)
            .unwrap()
            .is_none());
        assert!(pl_repo
            .get_track_playlist_membership(&t3)
            .unwrap()
            .is_none());
        // Released tracks t2 & t3 can now be added to p2.
        let p2_after_release = pl_repo
            .add_tracks_to_playlist(&p2.id, &[t2.clone(), t3.clone()])
            .unwrap();
        assert_eq!(p2_after_release.len(), 3);

        // 12. Missing playlists and missing tracks are handled cleanly.
        assert!(matches!(
            pl_repo.delete_playlist("no-such-playlist"),
            Err(AppError::FileNotFound(_))
        ));
        assert!(matches!(
            pl_repo.get_playlist_tracks("no-such-playlist"),
            Err(AppError::FileNotFound(_))
        ));
        assert!(matches!(
            pl_repo.add_tracks_to_playlist(&p2.id, &["no-such-track".into()]),
            Err(AppError::FileNotFound(_))
        ));
        assert!(matches!(
            pl_repo.add_tracks_to_playlist("no-such-playlist", std::slice::from_ref(&t1)),
            Err(AppError::FileNotFound(_))
        ));

        // Removing a track from the library cascades cleanly out of playlist_tracks.
        lib_repo.remove_track(&t2).unwrap();
        let remaining_p2 = pl_repo.get_playlist_tracks(&p2.id).unwrap();
        assert_eq!(remaining_p2.len(), 2);

        // Smart Playlist (Most Played) works independently of custom playlist ownership.
        lib_repo.record_play(&t1).unwrap();
        lib_repo.record_play(&t1).unwrap();
        lib_repo.record_play(&t3).unwrap();
        let smart = pl_repo.get_most_played_smart_playlist(10).unwrap();
        assert_eq!(smart.name, "Most Played");
        assert_eq!(smart.tracks.len(), 2);
        assert_eq!(smart.tracks[0].track.id, t1);
        assert_eq!(smart.tracks[0].play_count, 2);
        assert_eq!(smart.tracks[1].track.id, t3);
        assert_eq!(smart.tracks[1].play_count, 1);

        db.shutdown();
        let _ = std::fs::remove_dir_all(&root);
    }
}
