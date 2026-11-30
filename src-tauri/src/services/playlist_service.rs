use std::path::{Path, PathBuf};

use crate::database::Database;
use crate::domain::{
    PlaylistSummary, PlaylistTrackEntry, SmartPlaylistSummary, TrackPlaylistMembership,
};
use crate::errors::AppError;
use crate::library::artwork::{read_validated_cover_image, ArtworkCache};
use crate::playlists::PlaylistRepository;

/// Application service coordinating custom playlist management and Smart Playlists.
pub struct PlaylistService {
    repo: PlaylistRepository,
    artwork_cache: ArtworkCache,
}

impl PlaylistService {
    pub fn new(db: Database, artwork_cache_dir: PathBuf) -> Self {
        Self {
            repo: PlaylistRepository::new(db),
            artwork_cache: ArtworkCache::new(artwork_cache_dir),
        }
    }

    pub fn create_playlist(
        &self,
        name: String,
        artwork_path: Option<String>,
    ) -> Result<PlaylistSummary, AppError> {
        self.repo.create_playlist(&name, artwork_path.as_deref())
    }

    pub fn list_playlists(&self) -> Result<Vec<PlaylistSummary>, AppError> {
        self.repo.list_playlists()
    }

    pub fn get_playlist(&self, playlist_id: &str) -> Result<Option<PlaylistSummary>, AppError> {
        self.repo.get_playlist(playlist_id)
    }

    pub fn rename_playlist(
        &self,
        playlist_id: &str,
        new_name: String,
    ) -> Result<PlaylistSummary, AppError> {
        self.repo.rename_playlist(playlist_id, &new_name)
    }

    /// Updates a custom playlist's name and cover artwork (`"keep"`, `"replace"`, or `"remove"`),
    /// copying newly selected user images into AURELIS-managed cache storage without modifying
    /// or deleting original user files, and cleaning up orphaned cached cover files.
    pub fn customize_playlist(
        &self,
        playlist_id: &str,
        name: String,
        cover_mode: &str,
        source_path: Option<String>,
    ) -> Result<PlaylistSummary, AppError> {
        let mode = cover_mode.trim().to_ascii_lowercase();
        let (summary, orphans) = match mode.as_str() {
            "keep" => self
                .repo
                .update_playlist_customization(playlist_id, &name, None)?,
            "remove" => self
                .repo
                .update_playlist_customization(playlist_id, &name, Some(None))?,
            "replace" => {
                let raw_path = source_path.ok_or_else(|| {
                    AppError::InvalidInput("Cover image path is required.".into())
                })?;
                let trimmed = raw_path.trim();
                if trimmed.is_empty() {
                    return Err(AppError::InvalidInput(
                        "Cover image path must not be empty.".into(),
                    ));
                }
                let (bytes, mime, _) = read_validated_cover_image(Path::new(trimmed))?;
                let cached = self.artwork_cache.store(&bytes, mime)?;
                match self.repo.update_playlist_customization(
                    playlist_id,
                    &name,
                    Some(Some(&cached)),
                ) {
                    Ok(res) => res,
                    Err(err) => {
                        let still_referenced = self
                            .repo
                            .list_playlists()
                            .map(|list| {
                                list.iter()
                                    .any(|p| p.artwork_path.as_deref() == Some(&cached.hash))
                            })
                            .unwrap_or(true);
                        if !still_referenced {
                            self.artwork_cache.remove_file(&cached.file_name);
                        }
                        return Err(err);
                    }
                }
            }
            _ => {
                return Err(AppError::InvalidInput(format!(
                    "Invalid playlist cover mode: {cover_mode}"
                )));
            }
        };

        for file_name in orphans {
            self.artwork_cache.remove_file(&file_name);
        }
        Ok(summary)
    }

    pub fn delete_playlist(&self, playlist_id: &str) -> Result<(), AppError> {
        let orphans = self.repo.delete_playlist_with_artwork(playlist_id)?;
        for file_name in orphans {
            self.artwork_cache.remove_file(&file_name);
        }
        Ok(())
    }

    pub fn add_tracks_to_playlist(
        &self,
        playlist_id: &str,
        track_ids: Vec<String>,
    ) -> Result<Vec<PlaylistTrackEntry>, AppError> {
        self.repo.add_tracks_to_playlist(playlist_id, &track_ids)
    }

    pub fn remove_track_from_playlist(
        &self,
        playlist_id: &str,
        track_id: &str,
    ) -> Result<Vec<PlaylistTrackEntry>, AppError> {
        self.repo.remove_track_from_playlist(playlist_id, track_id)
    }

    pub fn reorder_playlist_tracks(
        &self,
        playlist_id: &str,
        ordered_track_ids: Vec<String>,
    ) -> Result<Vec<PlaylistTrackEntry>, AppError> {
        self.repo
            .reorder_playlist_tracks(playlist_id, &ordered_track_ids)
    }

    pub fn reorder_playlists(
        &self,
        ordered_playlist_ids: Vec<String>,
    ) -> Result<Vec<PlaylistSummary>, AppError> {
        self.repo.reorder_playlists(&ordered_playlist_ids)
    }

    pub fn get_playlist_tracks(
        &self,
        playlist_id: &str,
    ) -> Result<Vec<PlaylistTrackEntry>, AppError> {
        self.repo.get_playlist_tracks(playlist_id)
    }

    pub fn get_track_playlist_membership(
        &self,
        track_id: &str,
    ) -> Result<Option<TrackPlaylistMembership>, AppError> {
        self.repo.get_track_playlist_membership(track_id)
    }

    pub fn get_most_played_smart_playlist(
        &self,
        limit: usize,
    ) -> Result<SmartPlaylistSummary, AppError> {
        let mut summary = self.repo.get_most_played_smart_playlist(limit)?;
        if summary.artwork_path.is_some() {
            let file_exists =
                self.repo
                    .get_most_played_artwork_file()?
                    .is_some_and(|(_, file_name)| {
                        self.artwork_cache.cache_dir().join(file_name).is_file()
                    });
            if !file_exists {
                summary.artwork_path = None;
            }
        }
        Ok(summary)
    }

    /// Updates or resets the custom cover artwork for the **Most Played** Smart Playlist
    /// (`"replace"` or `"remove"`), keeping ranking/track membership strictly read-only.
    pub fn set_most_played_cover(
        &self,
        cover_mode: &str,
        source_path: Option<String>,
        limit: usize,
    ) -> Result<SmartPlaylistSummary, AppError> {
        let mode = cover_mode.trim().to_ascii_lowercase();
        let orphans = match mode.as_str() {
            "remove" => self.repo.set_most_played_artwork(None)?,
            "replace" => {
                let raw_path = source_path.ok_or_else(|| {
                    AppError::InvalidInput("Cover image path is required.".into())
                })?;
                let trimmed = raw_path.trim();
                if trimmed.is_empty() {
                    return Err(AppError::InvalidInput(
                        "Cover image path must not be empty.".into(),
                    ));
                }
                let (bytes, mime, _) = read_validated_cover_image(Path::new(trimmed))?;
                let cached = self.artwork_cache.store(&bytes, mime)?;
                match self.repo.set_most_played_artwork(Some(&cached)) {
                    Ok(orphans) => orphans,
                    Err(err) => {
                        let still_referenced = self
                            .repo
                            .list_playlists()
                            .map(|list| {
                                list.iter()
                                    .any(|p| p.artwork_path.as_deref() == Some(&cached.hash))
                            })
                            .unwrap_or(true);
                        if !still_referenced {
                            self.artwork_cache.remove_file(&cached.file_name);
                        }
                        return Err(err);
                    }
                }
            }
            _ => {
                return Err(AppError::InvalidInput(format!(
                    "Invalid Most Played cover mode: {cover_mode}"
                )));
            }
        };

        for file_name in orphans {
            self.artwork_cache.remove_file(&file_name);
        }
        self.get_most_played_smart_playlist(limit)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::decoder::tests::write_test_mp3;
    use crate::domain::{ImportAction, ImportCandidate, ImportDecision};
    use crate::filesystem::AppPaths;
    use crate::library::repository::{normalize_path, LibraryRepository};
    use crate::metadata::extract_metadata;
    use crate::services::LibraryService;

    #[test]
    fn customize_playlist_persists_cover_across_reopen_cleans_orphans_and_preserves_originals() {
        let mut root = std::env::temp_dir();
        root.push(format!(
            "aurelis_playlist_custom_test_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        let paths = AppPaths::from_root_and_create(root.clone()).unwrap();

        let source_dir = root.join("user_images");
        std::fs::create_dir_all(&source_dir).unwrap();
        let cover_one = source_dir.join("cover1.png");
        let cover_two = source_dir.join("cover2.webp");
        let bad_file = source_dir.join("not_an_image.png");
        std::fs::write(&cover_one, b"\x89PNG\r\n\x1a\ncover-one-bytes").unwrap();
        std::fs::write(&cover_two, b"RIFF\x10\x00\x00\x00WEBPVP8 ").unwrap();
        std::fs::write(&bad_file, b"plain-text-not-image").unwrap();

        let db = Database::open(&paths.db_path).unwrap();
        let lib_repo = LibraryRepository::new(db.clone());
        let lib_svc = LibraryService::new(db.clone(), paths.artwork_cache_dir.clone());
        let pl_svc = PlaylistService::new(db.clone(), paths.artwork_cache_dir.clone());

        let mp3_path = root.join("song.mp3");
        write_test_mp3(&mp3_path, 16);
        let meta = extract_metadata(&mp3_path).unwrap();
        lib_repo
            .commit_import(
                &[ImportCandidate {
                    candidate_id: "c1".into(),
                    folder_id: None,
                    file_path: normalize_path(&mp3_path),
                    file_name: "song.mp3".into(),
                    file_size: std::fs::metadata(&mp3_path).unwrap().len(),
                    modified_ms: 1_000,
                    format: meta.format,
                    title: "Track One".into(),
                    artist: "Artist".into(),
                    album: "Album".into(),
                    album_artist: None,
                    track_number: None,
                    release_year: None,
                    duration_ms: meta.duration_ms,
                    sample_rate: meta.sample_rate,
                    channels: meta.channels,
                    artwork_hash: None,
                    possible_duplicate_of: None,
                    duplicate_reason: None,
                }],
                &[ImportDecision {
                    candidate_id: "c1".into(),
                    action: ImportAction::Import,
                    title_override: None,
                }],
            )
            .unwrap();
        let track_id = lib_repo.list_tracks().unwrap()[0].id.clone();

        let p1 = pl_svc.create_playlist("Night Drive".into(), None).unwrap();
        let _p2 = pl_svc.create_playlist("Daylight".into(), None).unwrap();
        pl_svc
            .add_tracks_to_playlist(&p1.id, vec![track_id.clone()])
            .unwrap();

        // Reject unsupported/corrupt cover payload and duplicate playlist names.
        assert!(pl_svc
            .customize_playlist(
                &p1.id,
                "Night Drive".into(),
                "replace",
                Some(bad_file.display().to_string())
            )
            .is_err());
        assert!(pl_svc
            .customize_playlist(&p1.id, "daylight".into(), "keep", None)
            .is_err());

        // Apply custom cover #1 and new name.
        let updated = pl_svc
            .customize_playlist(
                &p1.id,
                "Midnight Sessions".into(),
                "replace",
                Some(cover_one.display().to_string()),
            )
            .unwrap();
        let hash_one = updated.artwork_path.clone().expect("cover hash saved");
        let cached_one_file = paths.artwork_cache_dir.join(format!("{hash_one}.png"));
        assert!(cached_one_file.is_file());
        assert_eq!(updated.track_count, 1);
        assert!(lib_svc
            .get_artwork_data_url(&hash_one)
            .unwrap()
            .unwrap()
            .starts_with("data:image/png;base64,"));

        // Persist across database reopen.
        db.shutdown();
        let reopened_db = Database::open(&paths.db_path).unwrap();
        let reopened_pl =
            PlaylistService::new(reopened_db.clone(), paths.artwork_cache_dir.clone());
        let reopened_lib =
            LibraryService::new(reopened_db.clone(), paths.artwork_cache_dir.clone());
        let persisted = reopened_pl.get_playlist(&p1.id).unwrap().unwrap();
        assert_eq!(persisted.name, "Midnight Sessions");
        assert_eq!(persisted.artwork_path.as_deref(), Some(hash_one.as_str()));
        assert!(reopened_lib
            .get_artwork_data_url(&hash_one)
            .unwrap()
            .is_some());

        // Replace cover #1 with cover #2 -> old cached file cleaned up, original file untouched.
        let replaced = reopened_pl
            .customize_playlist(
                &p1.id,
                "Midnight Sessions".into(),
                "replace",
                Some(cover_two.display().to_string()),
            )
            .unwrap();
        let hash_two = replaced.artwork_path.clone().expect("second cover hash");
        assert_ne!(hash_one, hash_two);
        assert!(!cached_one_file.exists());
        assert!(paths
            .artwork_cache_dir
            .join(format!("{hash_two}.webp"))
            .is_file());
        assert!(cover_one.is_file());
        assert!(cover_two.is_file());

        // Remove cover -> artwork_path becomes None, cache cleaned up, track preserved.
        let removed = reopened_pl
            .customize_playlist(&p1.id, "Midnight Sessions".into(), "remove", None)
            .unwrap();
        assert!(removed.artwork_path.is_none());
        assert!(!paths
            .artwork_cache_dir
            .join(format!("{hash_two}.webp"))
            .exists());
        assert!(cover_two.is_file());
        assert_eq!(reopened_pl.get_playlist_tracks(&p1.id).unwrap().len(), 1);

        reopened_db.shutdown();
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn most_played_custom_cover_persists_falls_back_when_missing_and_keeps_ranking() {
        let mut root = std::env::temp_dir();
        root.push(format!(
            "aurelis_most_played_cover_test_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        let paths = AppPaths::from_root_and_create(root.clone()).unwrap();

        let source_dir = root.join("user_covers");
        std::fs::create_dir_all(&source_dir).unwrap();
        let cover_one = source_dir.join("mp_cover.jpg");
        let cover_two = source_dir.join("mp_cover2.webp");
        std::fs::write(&cover_one, b"\xFF\xD8\xFF\xE0mp-cover-1").unwrap();
        std::fs::write(&cover_two, b"RIFF\x10\x00\x00\x00WEBPVP8 ").unwrap();

        let track_path = root.join("song.mp3");
        write_test_mp3(&track_path, 16);

        let db = Database::open(&paths.db_path).unwrap();
        let lib_repo = LibraryRepository::new(db.clone());
        let pl_svc = PlaylistService::new(db.clone(), paths.artwork_cache_dir.clone());

        let meta = extract_metadata(&track_path).unwrap();
        lib_repo
            .commit_import(
                &[ImportCandidate {
                    candidate_id: "c1".into(),
                    folder_id: None,
                    file_path: normalize_path(&track_path),
                    file_name: "song.mp3".into(),
                    file_size: std::fs::metadata(&track_path).unwrap().len(),
                    modified_ms: 1_000,
                    format: meta.format,
                    title: "Track One".into(),
                    artist: "Artist".into(),
                    album: "Album".into(),
                    album_artist: None,
                    track_number: None,
                    release_year: None,
                    duration_ms: meta.duration_ms,
                    sample_rate: meta.sample_rate,
                    channels: meta.channels,
                    artwork_hash: None,
                    possible_duplicate_of: None,
                    duplicate_reason: None,
                }],
                &[ImportDecision {
                    candidate_id: "c1".into(),
                    action: ImportAction::Import,
                    title_override: None,
                }],
            )
            .unwrap();
        let track_id = lib_repo.list_tracks().unwrap()[0].id.clone();

        // Increment play count so track appears in dynamic Most Played.
        lib_repo.record_play(&track_id).unwrap();

        // Default: no custom cover.
        let initial = pl_svc.get_most_played_smart_playlist(50).unwrap();
        assert!(initial.artwork_path.is_none());
        assert_eq!(initial.tracks.len(), 1);

        // Set custom JPEG cover -> copied into cache, original untouched, ranking preserved.
        let with_cover = pl_svc
            .set_most_played_cover("replace", Some(cover_one.display().to_string()), 50)
            .unwrap();
        let hash_one = with_cover.artwork_path.clone().expect("custom cover hash");
        assert_eq!(with_cover.tracks.len(), 1);
        assert_eq!(with_cover.tracks[0].play_count, 1);
        assert!(cover_one.is_file());
        let cached_one = paths.artwork_cache_dir.join(format!("{hash_one}.jpg"));
        assert!(cached_one.is_file());

        // Dynamic play count update preserves custom cover.
        lib_repo.record_play(&track_id).unwrap();
        let after_play = pl_svc.get_most_played_smart_playlist(50).unwrap();
        assert_eq!(after_play.artwork_path.as_deref(), Some(hash_one.as_str()));
        assert_eq!(after_play.tracks[0].play_count, 2);

        // Persists across restart.
        db.shutdown();
        let reopened_db = Database::open(&paths.db_path).unwrap();
        let reopened_pl =
            PlaylistService::new(reopened_db.clone(), paths.artwork_cache_dir.clone());
        let persisted = reopened_pl.get_most_played_smart_playlist(50).unwrap();
        assert_eq!(persisted.artwork_path.as_deref(), Some(hash_one.as_str()));

        // Missing cached file on disk -> graceful fallback to None (auto collage).
        std::fs::remove_file(&cached_one).unwrap();
        let missing_fallback = reopened_pl.get_most_played_smart_playlist(50).unwrap();
        assert!(missing_fallback.artwork_path.is_none());

        // Replace with WEBP, then Reset to Default -> cache cleaned up, track & play count intact.
        let replaced = reopened_pl
            .set_most_played_cover("replace", Some(cover_two.display().to_string()), 50)
            .unwrap();
        let hash_two = replaced.artwork_path.clone().expect("webp cover hash");
        let cached_two = paths.artwork_cache_dir.join(format!("{hash_two}.webp"));
        assert!(cached_two.is_file());

        let reset = reopened_pl
            .set_most_played_cover("remove", None, 50)
            .unwrap();
        assert!(reset.artwork_path.is_none());
        assert!(!cached_two.exists());
        assert!(cover_two.is_file());
        assert_eq!(reset.tracks.len(), 1);

        reopened_db.shutdown();
        let _ = std::fs::remove_dir_all(&root);
    }
}
