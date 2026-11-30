use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use crate::database::Database;
use crate::domain::{
    AlbumDetail, AlbumSummary, ArtistDetail, ArtistSummary, DeleteTracksResult, ImportCandidate,
    ImportDecision, LibraryFolder, PopularTrackSummary, ScanSummary, TrackDeleteFailure,
    TrackSummary,
};
use crate::errors::AppError;
use crate::library::artwork::ArtworkCache;
use crate::library::repository::{
    ImportCommitResult, IntegrityCheckResult, LibraryRepository, TrackDeleteCandidate,
};
use crate::library::scanner::{run_scan, scan_individual_files, ScanProgressCallback};
use crate::library::watcher::{IntegrityReconcileCallback, LibraryWatcher};

pub type ScanCompleteCallback = Arc<dyn Fn(&ScanSummary) + Send + Sync>;

/// Coordinates folder registration, background scanning, import confirmation, and track queries.
pub struct LibraryService {
    repo: LibraryRepository,
    artwork_cache: ArtworkCache,
    pending_candidates: Arc<Mutex<HashMap<String, ImportCandidate>>>,
    scan_in_progress: Arc<AtomicBool>,
    cancel_flag: Arc<AtomicBool>,
    scan_thread: Mutex<Option<JoinHandle<()>>>,
    watcher: Mutex<Option<LibraryWatcher>>,
}

impl LibraryService {
    pub fn new(db: Database, artwork_cache_dir: PathBuf) -> Self {
        Self {
            repo: LibraryRepository::new(db),
            artwork_cache: ArtworkCache::new(artwork_cache_dir),
            pending_candidates: Arc::new(Mutex::new(HashMap::new())),
            scan_in_progress: Arc::new(AtomicBool::new(false)),
            cancel_flag: Arc::new(AtomicBool::new(false)),
            scan_thread: Mutex::new(None),
            watcher: Mutex::new(None),
        }
    }

    pub fn start_watcher(&self, on_reconciled: IntegrityReconcileCallback) -> Result<(), AppError> {
        let mut guard = self
            .watcher
            .lock()
            .map_err(|_| AppError::Internal("Watcher lock poisoned.".into()))?;
        if let Some(prev) = guard.take() {
            prev.shutdown();
        }
        let watcher = LibraryWatcher::start(self.repo.clone(), on_reconciled)?;
        *guard = Some(watcher);
        Ok(())
    }

    pub fn sync_watcher(&self) {
        if let Ok(guard) = self.watcher.lock() {
            if let Some(watcher) = guard.as_ref() {
                watcher.sync_watches();
            }
        }
    }

    pub fn list_folders(&self) -> Result<Vec<LibraryFolder>, AppError> {
        self.repo.list_folders()
    }

    pub fn remove_folder(&self, folder_id: &str) -> Result<(), AppError> {
        if folder_id.trim().is_empty() {
            return Err(AppError::InvalidInput(
                "Folder ID must not be empty.".into(),
            ));
        }
        self.repo.remove_folder(folder_id)?;
        self.sync_watcher();
        Ok(())
    }

    pub fn list_tracks(&self) -> Result<Vec<TrackSummary>, AppError> {
        self.repo.list_tracks()
    }

    pub fn get_track(&self, track_id: &str) -> Result<Option<TrackSummary>, AppError> {
        self.repo.get_track(track_id)
    }

    pub fn set_track_availability(&self, track_id: &str, available: bool) -> Result<(), AppError> {
        self.repo.set_track_availability(track_id, available)
    }

    pub fn verify_files_integrity(&self) -> Result<usize, AppError> {
        self.repo.verify_files_integrity()
    }

    pub fn verify_files_integrity_detailed(&self) -> Result<IntegrityCheckResult, AppError> {
        self.repo.verify_files_integrity_detailed()
    }

    pub fn remove_unavailable_tracks(&self) -> Result<usize, AppError> {
        let removed = self.repo.remove_unavailable_tracks()?;
        self.sync_watcher();
        Ok(removed)
    }

    pub fn remove_track(&self, track_id: &str) -> Result<(), AppError> {
        self.repo.remove_track(track_id)?;
        self.sync_watcher();
        Ok(())
    }

    pub fn get_tracks_for_deletion(
        &self,
        track_ids: &[String],
    ) -> Result<Vec<TrackDeleteCandidate>, AppError> {
        self.repo.get_tracks_for_deletion(track_ids)
    }

    /// Permanently deletes validated library tracks from disk and SQLite (plus orphan artwork).
    /// If deleting a file from disk fails, its database row is preserved and reported in `failed`.
    pub fn delete_validated_tracks(
        &self,
        targets: Vec<TrackDeleteCandidate>,
    ) -> Result<DeleteTracksResult, AppError> {
        let suppress_paths: Vec<PathBuf> = targets
            .iter()
            .map(|t| PathBuf::from(&t.file_path))
            .collect();
        if let Ok(guard) = self.watcher.lock() {
            if let Some(watcher) = guard.as_ref() {
                watcher.ignore_paths(&suppress_paths);
            }
        }

        let mut deleted_ids = Vec::new();
        let mut failed = Vec::new();

        for target in targets {
            match validate_and_delete_audio_file(&target.file_path) {
                Ok(()) => deleted_ids.push(target.id),
                Err(err) => failed.push(TrackDeleteFailure {
                    track_id: target.id,
                    title: target.title,
                    file_path: target.file_path,
                    error: err,
                }),
            }
        }

        if !deleted_ids.is_empty() {
            let orphan_artwork = self.repo.delete_tracks_and_cleanup_artwork(&deleted_ids)?;
            for file_name in orphan_artwork {
                self.artwork_cache.remove_file(&file_name);
            }
            self.sync_watcher();
        }

        Ok(DeleteTracksResult {
            deleted_ids,
            failed,
        })
    }

    pub fn record_play(&self, track_id: &str) -> Result<(), AppError> {
        self.repo.record_play(track_id)
    }

    pub fn list_recently_added(&self, limit: usize) -> Result<Vec<TrackSummary>, AppError> {
        self.repo.list_recently_added(limit.clamp(1, 100))
    }

    pub fn list_random_tracks(&self, limit: usize) -> Result<Vec<TrackSummary>, AppError> {
        self.repo.list_random_tracks(limit.clamp(1, 50))
    }

    pub fn list_recently_played(&self, limit: usize) -> Result<Vec<TrackSummary>, AppError> {
        self.repo.list_recently_played(limit.clamp(1, 100))
    }

    pub fn list_popular_tracks(&self, limit: usize) -> Result<Vec<PopularTrackSummary>, AppError> {
        self.repo.list_popular_tracks(limit.clamp(1, 50))
    }

    pub fn search_tracks(&self, query: &str, limit: usize) -> Result<Vec<TrackSummary>, AppError> {
        self.repo.search_tracks(query, limit.clamp(1, 100))
    }

    pub fn toggle_favorite(&self, track_id: &str) -> Result<bool, AppError> {
        self.repo.toggle_favorite(track_id)
    }

    pub fn list_favorite_ids(&self) -> Result<Vec<String>, AppError> {
        self.repo.list_favorite_ids()
    }

    pub fn list_favorites(&self) -> Result<Vec<TrackSummary>, AppError> {
        self.repo.list_favorites()
    }

    pub fn list_artists(&self) -> Result<Vec<ArtistSummary>, AppError> {
        self.repo.list_artists()
    }

    pub fn get_artist_detail(&self, artist_key: &str) -> Result<ArtistDetail, AppError> {
        self.repo.get_artist_detail(artist_key)
    }

    pub fn list_albums(&self) -> Result<Vec<AlbumSummary>, AppError> {
        self.repo.list_albums()
    }

    pub fn get_album_detail(&self, album_key: &str) -> Result<AlbumDetail, AppError> {
        self.repo.get_album_detail(album_key)
    }

    pub fn get_artwork_data_url(&self, hash: &str) -> Result<Option<String>, AppError> {
        let Some((file_name, mime_type)) = self.repo.get_artwork_record(hash)? else {
            return Ok(None);
        };
        self.artwork_cache
            .read_data_url(hash, &file_name, &mime_type)
    }

    /// Registers `folder_path` and starts a background scan for import review.
    pub fn add_and_scan_folder(
        &self,
        folder_path: String,
        on_progress: Option<ScanProgressCallback>,
        on_complete: Option<ScanCompleteCallback>,
    ) -> Result<LibraryFolder, AppError> {
        let trimmed = folder_path.trim();
        if trimmed.is_empty() {
            return Err(AppError::InvalidInput(
                "Folder path must not be empty.".into(),
            ));
        }

        let folder = self
            .repo
            .register_folder(PathBuf::from(trimmed).as_path())?;
        self.sync_watcher();
        self.start_background_scan(vec![folder.clone()], on_progress, on_complete)?;
        Ok(folder)
    }

    /// Scans individual or multiple user-selected audio files in the background for import review.
    pub fn scan_files(
        &self,
        paths: Vec<String>,
        on_progress: Option<ScanProgressCallback>,
        on_complete: Option<ScanCompleteCallback>,
    ) -> Result<(), AppError> {
        let parsed: Vec<PathBuf> = paths
            .into_iter()
            .map(|p| p.trim().to_string())
            .filter(|p| !p.is_empty())
            .map(PathBuf::from)
            .collect();
        if parsed.is_empty() {
            return Err(AppError::InvalidInput(
                "No audio files were provided.".into(),
            ));
        }

        if self
            .scan_in_progress
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return Err(AppError::InvalidInput(
                "A library scan is already in progress.".into(),
            ));
        }

        self.cancel_flag.store(false, Ordering::Relaxed);
        let repo = self.repo.clone();
        let artwork_cache = self.artwork_cache.clone();
        let pending_map = Arc::clone(&self.pending_candidates);
        let in_progress = Arc::clone(&self.scan_in_progress);
        let cancel_flag = Arc::clone(&self.cancel_flag);

        let handle = std::thread::Builder::new()
            .name("aurelis-file-scanner".into())
            .spawn(move || {
                let summary = scan_individual_files(
                    parsed,
                    &repo,
                    &artwork_cache,
                    &cancel_flag,
                    on_progress.as_ref(),
                );
                if let Ok(mut guard) = pending_map.lock() {
                    guard.clear();
                    for cand in &summary.candidates {
                        guard.insert(cand.candidate_id.clone(), cand.clone());
                    }
                }
                in_progress.store(false, Ordering::Release);
                if let Some(cb) = on_complete {
                    cb(&summary);
                }
            })
            .map_err(|err| {
                self.scan_in_progress.store(false, Ordering::Release);
                AppError::Internal(format!("Failed to spawn file scanner thread: {err}"))
            })?;

        if let Ok(mut guard) = self.scan_thread.lock() {
            if let Some(prev) = guard.take() {
                let _ = prev.join();
            }
            *guard = Some(handle);
        }
        Ok(())
    }

    /// Rescans all registered library folders in the background.
    pub fn rescan_all(
        &self,
        on_progress: Option<ScanProgressCallback>,
        on_complete: Option<ScanCompleteCallback>,
    ) -> Result<(), AppError> {
        let folders = self.repo.list_folders()?;
        if folders.is_empty() {
            return Err(AppError::InvalidInput(
                "No music folders are registered yet.".into(),
            ));
        }
        self.start_background_scan(folders, on_progress, on_complete)
    }

    pub fn cancel_scan(&self) {
        self.cancel_flag.store(true, Ordering::Relaxed);
    }

    /// Commits user-confirmed import decisions for pending scan candidates.
    pub fn confirm_import(
        &self,
        decisions: Vec<ImportDecision>,
    ) -> Result<ImportCommitResult, AppError> {
        let candidates: Vec<ImportCandidate> = {
            let mut guard = self
                .pending_candidates
                .lock()
                .map_err(|_| AppError::Internal("Pending candidates lock poisoned.".into()))?;
            let list: Vec<ImportCandidate> = guard.values().cloned().collect();
            guard.clear();
            list
        };

        let res = self.repo.commit_import(&candidates, &decisions)?;
        self.sync_watcher();
        Ok(res)
    }

    fn start_background_scan(
        &self,
        folders: Vec<LibraryFolder>,
        on_progress: Option<ScanProgressCallback>,
        on_complete: Option<ScanCompleteCallback>,
    ) -> Result<(), AppError> {
        if self
            .scan_in_progress
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return Err(AppError::InvalidInput(
                "A library scan is already in progress.".into(),
            ));
        }

        self.cancel_flag.store(false, Ordering::Relaxed);

        let repo = self.repo.clone();
        let artwork_cache = self.artwork_cache.clone();
        let pending_map = Arc::clone(&self.pending_candidates);
        let in_progress = Arc::clone(&self.scan_in_progress);
        let cancel_flag = Arc::clone(&self.cancel_flag);

        let handle = std::thread::Builder::new()
            .name("aurelis-library-scanner".into())
            .spawn(move || {
                let summary = run_scan(
                    folders,
                    &repo,
                    &artwork_cache,
                    &cancel_flag,
                    on_progress.as_ref(),
                );

                if let Ok(mut guard) = pending_map.lock() {
                    guard.clear();
                    for cand in &summary.candidates {
                        guard.insert(cand.candidate_id.clone(), cand.clone());
                    }
                }

                in_progress.store(false, Ordering::Release);
                if let Some(cb) = on_complete {
                    cb(&summary);
                }
            })
            .map_err(|err| {
                self.scan_in_progress.store(false, Ordering::Release);
                AppError::Internal(format!("Failed to spawn library scanner thread: {err}"))
            })?;

        if let Ok(mut guard) = self.scan_thread.lock() {
            if let Some(prev) = guard.take() {
                let _ = prev.join();
            }
            *guard = Some(handle);
        }

        Ok(())
    }

    pub fn shutdown(&self) {
        self.cancel_flag.store(true, Ordering::Release);
        if let Ok(mut guard) = self.watcher.lock() {
            if let Some(watcher) = guard.take() {
                watcher.shutdown();
            }
        }
        if let Ok(mut guard) = self.scan_thread.lock() {
            if let Some(handle) = guard.take() {
                let _ = handle.join();
            }
        }
    }
}

fn validate_and_delete_audio_file(raw_path: &str) -> Result<(), String> {
    let trimmed = raw_path.trim();
    if trimmed.is_empty() {
        return Err("Track file path is empty.".into());
    }
    let path = Path::new(trimmed);
    if path.components().any(|c| matches!(c, Component::ParentDir)) {
        return Err("Refusing path containing directory traversal.".into());
    }
    if path.is_dir() {
        return Err("Refusing to delete a directory.".into());
    }
    if !path.exists() {
        return Ok(());
    }
    if !path.is_file() {
        return Err("Target path is not a regular file.".into());
    }
    std::fs::remove_file(path).map_err(|err| format!("Failed to delete file: {err}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::decoder::tests::write_test_mp3;
    use crate::domain::{ImportAction, ImportDecision};
    use crate::filesystem::AppPaths;
    use crate::library::scanner::run_scan;

    #[test]
    fn delete_validated_tracks_removes_files_db_and_orphan_artwork_and_reports_failures() {
        let mut root = std::env::temp_dir();
        root.push(format!("aurelis_delete_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);

        let music_dir = root.join("music");
        std::fs::create_dir_all(&music_dir).unwrap();
        let mp3_a = music_dir.join("DelA.mp3");
        let mp3_b = music_dir.join("DelB.mp3");
        write_test_mp3(&mp3_a, 15);
        write_test_mp3(&mp3_b, 15);

        let paths = AppPaths::from_root_and_create(root.clone()).unwrap();
        let db = Database::open(&paths.db_path).unwrap();
        let service = LibraryService::new(db.clone(), paths.artwork_cache_dir.clone());

        let folder = service.repo.register_folder(&music_dir).unwrap();
        let summary = run_scan(
            vec![folder],
            &service.repo,
            &service.artwork_cache,
            &AtomicBool::new(false),
            None,
        );
        assert_eq!(summary.candidates.len(), 2);

        let decisions: Vec<ImportDecision> = summary
            .candidates
            .iter()
            .map(|c| ImportDecision {
                candidate_id: c.candidate_id.clone(),
                action: ImportAction::Import,
                title_override: None,
            })
            .collect();
        service
            .repo
            .commit_import(&summary.candidates, &decisions)
            .unwrap();

        let all = service.list_tracks().unwrap();
        assert_eq!(all.len(), 2);

        // Bulk delete registered tracks -> deletes files on disk and DB records.
        let targets = service
            .get_tracks_for_deletion(&[all[0].id.clone(), all[1].id.clone()])
            .unwrap();
        let res = service.delete_validated_tracks(targets).unwrap();
        assert_eq!(res.deleted_ids.len(), 2);
        assert!(res.failed.is_empty());
        assert!(!mp3_a.exists());
        assert!(!mp3_b.exists());
        assert!(service.list_tracks().unwrap().is_empty());

        // Path validation rejects directory traversal and folders.
        assert!(validate_and_delete_audio_file("../outside.mp3").is_err());
        assert!(validate_and_delete_audio_file(&music_dir.display().to_string()).is_err());

        db.shutdown();
        let _ = std::fs::remove_dir_all(&root);
    }
}
