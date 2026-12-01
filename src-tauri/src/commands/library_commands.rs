use std::sync::Arc;

use tauri::{AppHandle, Emitter, State};

use crate::app::AppState;
use crate::domain::{
    AlbumDetail, AlbumSummary, ArtistDetail, ArtistSummary, DeleteTracksResult,
    GlobalSearchResults, ImportDecision, LibraryChangedPayload, LibraryFolder, PlaybackSnapshot,
    PopularTrackSummary, ScanProgress, ScanSummary, TrackSummary,
};
use crate::errors::AppError;
use crate::library::repository::IntegrityCheckResult;
use crate::library::scanner::ScanProgressCallback;
use crate::services::library_service::ScanCompleteCallback;

/// Opens a native Windows file picker allowing single or multiple supported audio files.
#[tauri::command]
pub async fn library_pick_files() -> Result<Vec<String>, AppError> {
    let picked = tauri::async_runtime::spawn_blocking(|| {
        rfd::FileDialog::new()
            .set_title("Select audio files")
            .add_filter(
                "Supported Audio",
                crate::audio::decoder::SUPPORTED_EXTENSIONS,
            )
            .pick_files()
    })
    .await
    .map_err(|err| AppError::Internal(format!("File picker task failed: {err}")))?;

    Ok(picked
        .unwrap_or_default()
        .into_iter()
        .map(|p| p.display().to_string())
        .collect())
}

#[tauri::command]
pub fn library_scan_files(
    paths: Vec<String>,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<(), AppError> {
    let (on_progress, on_complete) = make_scan_callbacks(app);
    state
        .library_service
        .scan_files(paths, Some(on_progress), Some(on_complete))
}

/// Opens a native Windows folder picker for selecting a local music directory.
#[tauri::command]
pub async fn library_pick_folder() -> Result<Option<String>, AppError> {
    let picked = tauri::async_runtime::spawn_blocking(|| {
        rfd::FileDialog::new()
            .set_title("Select a music folder")
            .pick_folder()
    })
    .await
    .map_err(|err| AppError::Internal(format!("Folder picker task failed: {err}")))?;

    Ok(picked.map(|p| p.display().to_string()))
}

#[tauri::command]
pub fn library_list_folders(state: State<'_, AppState>) -> Result<Vec<LibraryFolder>, AppError> {
    state.library_service.list_folders()
}

#[tauri::command]
pub fn library_add_and_scan_folder(
    path: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<LibraryFolder, AppError> {
    let (on_progress, on_complete) = make_scan_callbacks(app);
    state
        .library_service
        .add_and_scan_folder(path, Some(on_progress), Some(on_complete))
}

#[tauri::command]
pub fn library_remove_folder(
    folder_id: String,
    state: State<'_, AppState>,
) -> Result<(), AppError> {
    state.library_service.remove_folder(&folder_id)
}

#[tauri::command]
pub fn library_rescan(app: AppHandle, state: State<'_, AppState>) -> Result<(), AppError> {
    let (on_progress, on_complete) = make_scan_callbacks(app);
    state
        .library_service
        .rescan_all(Some(on_progress), Some(on_complete))
}

#[tauri::command]
pub fn library_cancel_scan(state: State<'_, AppState>) {
    state.library_service.cancel_scan();
}

#[tauri::command]
pub fn library_confirm_import(
    decisions: Vec<ImportDecision>,
    state: State<'_, AppState>,
) -> Result<Vec<TrackSummary>, AppError> {
    state.library_service.confirm_import(decisions)?;
    state.library_service.list_tracks()
}

#[tauri::command]
pub fn library_list_tracks(state: State<'_, AppState>) -> Result<Vec<TrackSummary>, AppError> {
    state.library_service.list_tracks()
}

#[tauri::command]
pub fn library_get_recently_added(
    limit: Option<usize>,
    state: State<'_, AppState>,
) -> Result<Vec<TrackSummary>, AppError> {
    state
        .library_service
        .list_recently_added(limit.unwrap_or(25))
}

#[tauri::command]
pub fn library_get_random_tracks(
    limit: Option<usize>,
    state: State<'_, AppState>,
) -> Result<Vec<TrackSummary>, AppError> {
    state
        .library_service
        .list_random_tracks(limit.unwrap_or(10))
}

#[tauri::command]
pub fn library_get_recently_played(
    limit: Option<usize>,
    state: State<'_, AppState>,
) -> Result<Vec<TrackSummary>, AppError> {
    state
        .library_service
        .list_recently_played(limit.unwrap_or(12))
}

#[tauri::command]
pub fn library_get_popular_tracks(
    limit: Option<usize>,
    state: State<'_, AppState>,
) -> Result<Vec<PopularTrackSummary>, AppError> {
    state
        .library_service
        .list_popular_tracks(limit.unwrap_or(8))
}

#[tauri::command]
pub fn library_search_tracks(
    query: String,
    limit: Option<usize>,
    state: State<'_, AppState>,
) -> Result<Vec<TrackSummary>, AppError> {
    state
        .library_service
        .search_tracks(&query, limit.unwrap_or(20))
}

#[tauri::command]
pub fn library_get_artwork(
    artwork_hash: String,
    state: State<'_, AppState>,
) -> Result<Option<String>, AppError> {
    state.library_service.get_artwork_data_url(&artwork_hash)
}

/// Loads an indexed library track into the existing playback engine and plays it
/// within the provided or default library track order.
#[tauri::command]
pub fn library_play_track(
    track_id: String,
    context_track_ids: Option<Vec<String>>,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<PlaybackSnapshot, AppError> {
    let all_tracks = state.library_service.list_tracks()?;
    let target = all_tracks.iter().find(|tr| tr.id == track_id);
    let target = match target {
        Some(t) => t,
        None => {
            return Err(AppError::FileNotFound(
                "Track not found or audio file has been moved/deleted.".into(),
            ));
        }
    };

    if !std::path::Path::new(&target.file_path).is_file() {
        let _ = state
            .library_service
            .set_track_availability(&track_id, false);
        emit_library_reconciliation(
            &app,
            &state,
            IntegrityCheckResult {
                missing_ids: vec![track_id],
                restored_ids: Vec::new(),
            },
            "playback-missing",
        );
        return Err(AppError::FileNotFound(
            "Original audio file does not exist on disk.".into(),
        ));
    }

    let ordered_tracks: Vec<TrackSummary> = if let Some(ids) = context_track_ids {
        let mut list = Vec::with_capacity(ids.len());
        for id in ids {
            if let Some(t) = all_tracks.iter().find(|tr| tr.id == id) {
                if std::path::Path::new(&t.file_path).is_file() {
                    list.push(t.clone());
                }
            }
        }
        if !list.iter().any(|t| t.id == track_id) {
            list.push(target.clone());
        }
        list
    } else {
        all_tracks
            .into_iter()
            .filter(|t| std::path::Path::new(&t.file_path).is_file())
            .collect()
    };

    if ordered_tracks.is_empty() {
        return Err(AppError::FileNotFound(
            "No playable tracks available.".into(),
        ));
    }

    match state
        .playback_service
        .play_in_context(ordered_tracks, &track_id)
    {
        Ok(snap) => {
            let _ = state.library_service.record_play(&track_id);
            let _ = app.emit("playback://state-changed", &snap);
            Ok(snap)
        }
        Err(err @ AppError::FileNotFound(_)) => {
            let _ = state
                .library_service
                .set_track_availability(&track_id, false);
            emit_library_reconciliation(
                &app,
                &state,
                IntegrityCheckResult {
                    missing_ids: vec![track_id],
                    restored_ids: Vec::new(),
                },
                "playback-missing",
            );
            Err(err)
        }
        Err(err) => Err(err),
    }
}

#[tauri::command]
pub fn library_verify_integrity(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<usize, AppError> {
    let report = state.library_service.verify_files_integrity_detailed()?;
    let missing_count = report.missing_ids.len();
    emit_library_reconciliation(&app, &state, report, "integrity-check");
    let _ = app.emit("library://integrity-checked", missing_count);
    Ok(missing_count)
}

/// Reconciles playback and notifies the frontend when tracked files appear or disappear.
pub(crate) fn emit_library_reconciliation(
    app: &AppHandle,
    state: &AppState,
    report: IntegrityCheckResult,
    reason: &str,
) {
    if !report.missing_ids.is_empty() {
        match state
            .playback_service
            .reconcile_missing_tracks(&report.missing_ids)
        {
            Ok(Some(snap)) => {
                let _ = app.emit("playback://state-changed", &snap);
            }
            Ok(None) => {}
            Err(err) => {
                tracing::warn!(error = %err, "Failed to reconcile playback state with missing files");
            }
        }
    }

    if !report.missing_ids.is_empty() || !report.restored_ids.is_empty() {
        let payload = LibraryChangedPayload {
            missing_track_ids: report.missing_ids,
            restored_track_ids: report.restored_ids,
            reason: reason.to_string(),
        };
        let _ = app.emit("library://changed", &payload);
    }
}

#[tauri::command]
pub fn library_remove_unavailable(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<usize, AppError> {
    let removed_count = state.library_service.remove_unavailable_tracks()?;
    let _ = app.emit("library://unavailable-removed", removed_count);
    Ok(removed_count)
}

#[tauri::command]
pub fn library_remove_track(track_id: String, state: State<'_, AppState>) -> Result<(), AppError> {
    state.library_service.remove_track(&track_id)
}

/// Permanently deletes one or more registered library tracks from disk and SQLite.
#[tauri::command]
pub fn library_delete_tracks(
    track_ids: Vec<String>,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<DeleteTracksResult, AppError> {
    if track_ids.is_empty() {
        return Err(AppError::InvalidInput(
            "No tracks were selected for deletion.".into(),
        ));
    }

    let targets = state.library_service.get_tracks_for_deletion(&track_ids)?;
    if targets.is_empty() {
        return Err(AppError::FileNotFound(
            "Selected tracks were not found in the library.".into(),
        ));
    }

    let target_ids: Vec<String> = targets.iter().map(|t| t.id.clone()).collect();

    // Release file handles safely if the currently loaded/playing track is being deleted.
    if let Some(snap) = state.playback_service.unload_if_active(&target_ids)? {
        let _ = app.emit("playback://state-changed", &snap);
    }

    // Non-destructive removal: remove only from AURELIS database, never delete original audio files.
    let mut deleted_ids = Vec::with_capacity(target_ids.len());
    for id in &target_ids {
        if state.library_service.remove_track(id).is_ok() {
            deleted_ids.push(id.clone());
        }
    }
    let result = DeleteTracksResult {
        deleted_ids,
        failed: Vec::new(),
    };

    if !result.deleted_ids.is_empty() {
        emit_library_reconciliation(
            &app,
            &state,
            IntegrityCheckResult {
                missing_ids: result.deleted_ids.clone(),
                restored_ids: Vec::new(),
            },
            "user-delete",
        );
    }

    Ok(result)
}

#[tauri::command]
pub fn favorites_toggle(
    track_id: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<bool, AppError> {
    let is_favorite = state.library_service.toggle_favorite(&track_id)?;
    let _ = app.emit("favorites://changed", &track_id);
    Ok(is_favorite)
}

#[tauri::command]
pub fn favorites_list_ids(state: State<'_, AppState>) -> Result<Vec<String>, AppError> {
    state.library_service.list_favorite_ids()
}

#[tauri::command]
pub fn favorites_list(state: State<'_, AppState>) -> Result<Vec<TrackSummary>, AppError> {
    state.library_service.list_favorites()
}

#[tauri::command]
pub fn library_list_artists(state: State<'_, AppState>) -> Result<Vec<ArtistSummary>, AppError> {
    state.library_service.list_artists()
}

#[tauri::command]
pub fn library_get_artist_detail(
    artist_key: String,
    state: State<'_, AppState>,
) -> Result<ArtistDetail, AppError> {
    state.library_service.get_artist_detail(&artist_key)
}

#[tauri::command]
pub fn library_list_albums(state: State<'_, AppState>) -> Result<Vec<AlbumSummary>, AppError> {
    state.library_service.list_albums()
}

#[tauri::command]
pub fn library_get_album_detail(
    album_key: String,
    state: State<'_, AppState>,
) -> Result<AlbumDetail, AppError> {
    state.library_service.get_album_detail(&album_key)
}

#[tauri::command]
pub fn search_global(
    query: String,
    limit: Option<usize>,
    state: State<'_, AppState>,
) -> Result<GlobalSearchResults, AppError> {
    let trimmed = query.trim().to_string();
    let per_group = limit.unwrap_or(6).clamp(1, 25);
    if trimmed.is_empty() {
        return Ok(GlobalSearchResults {
            query: trimmed,
            tracks: Vec::new(),
            artists: Vec::new(),
            albums: Vec::new(),
            playlists: Vec::new(),
            favorites: Vec::new(),
        });
    }

    let q_lower = trimmed.to_lowercase();
    let tracks = state.library_service.search_tracks(&trimmed, per_group)?;

    let artists = state
        .library_service
        .list_artists()?
        .into_iter()
        .filter(|a| a.name.to_lowercase().contains(&q_lower))
        .take(per_group)
        .collect();

    let albums = state
        .library_service
        .list_albums()?
        .into_iter()
        .filter(|a| {
            a.title.to_lowercase().contains(&q_lower) || a.artist.to_lowercase().contains(&q_lower)
        })
        .take(per_group)
        .collect();

    let playlists = state
        .playlist_service
        .list_playlists()?
        .into_iter()
        .filter(|p| p.name.to_lowercase().contains(&q_lower))
        .take(per_group)
        .collect();

    let favorites = state
        .library_service
        .list_favorites()?
        .into_iter()
        .filter(|t| {
            t.title.to_lowercase().contains(&q_lower)
                || t.artist.to_lowercase().contains(&q_lower)
                || t.album.to_lowercase().contains(&q_lower)
        })
        .take(per_group)
        .collect();

    Ok(GlobalSearchResults {
        query: trimmed,
        tracks,
        artists,
        albums,
        playlists,
        favorites,
    })
}

fn make_scan_callbacks(app: AppHandle) -> (ScanProgressCallback, ScanCompleteCallback) {
    let progress_handle = app.clone();
    let on_progress: ScanProgressCallback = Arc::new(move |progress: &ScanProgress| {
        let _ = progress_handle.emit("library://scan-progress", progress);
    });

    let complete_handle = app;
    let on_complete: ScanCompleteCallback = Arc::new(move |summary: &ScanSummary| {
        let _ = complete_handle.emit("library://scan-completed", summary);
    });

    (on_progress, on_complete)
}
