use tauri::State;

use crate::app::AppState;
use crate::domain::{
    PlaylistCoverSelection, PlaylistSummary, PlaylistTrackEntry, SmartPlaylistSummary,
    TrackPlaylistMembership,
};
use crate::errors::AppError;
use crate::library::artwork::read_validated_cover_image;

#[tauri::command]
pub fn playlist_create(
    name: String,
    artwork_path: Option<String>,
    state: State<'_, AppState>,
) -> Result<PlaylistSummary, AppError> {
    state.playlist_service.create_playlist(name, artwork_path)
}

#[tauri::command]
pub fn playlist_list(state: State<'_, AppState>) -> Result<Vec<PlaylistSummary>, AppError> {
    state.playlist_service.list_playlists()
}

#[tauri::command]
pub fn playlist_get(
    playlist_id: String,
    state: State<'_, AppState>,
) -> Result<Option<PlaylistSummary>, AppError> {
    state.playlist_service.get_playlist(&playlist_id)
}

#[tauri::command]
pub fn playlist_rename(
    playlist_id: String,
    name: String,
    state: State<'_, AppState>,
) -> Result<PlaylistSummary, AppError> {
    state.playlist_service.rename_playlist(&playlist_id, name)
}

#[tauri::command]
pub async fn playlist_pick_cover_image() -> Result<Option<PlaylistCoverSelection>, AppError> {
    let picked = tauri::async_runtime::spawn_blocking(|| {
        rfd::FileDialog::new()
            .set_title("Select playlist cover artwork")
            .add_filter("Supported Images", &["png", "jpg", "jpeg", "webp"])
            .pick_file()
    })
    .await
    .map_err(|err| AppError::Internal(format!("Cover image picker failed: {err}")))?;

    let Some(path) = picked else {
        return Ok(None);
    };
    let (_, _, preview_data_url) = read_validated_cover_image(&path)?;
    Ok(Some(PlaylistCoverSelection {
        source_path: path.display().to_string(),
        preview_data_url,
    }))
}

#[tauri::command]
pub fn playlist_customize(
    playlist_id: String,
    name: String,
    cover_mode: String,
    source_path: Option<String>,
    state: State<'_, AppState>,
) -> Result<PlaylistSummary, AppError> {
    state
        .playlist_service
        .customize_playlist(&playlist_id, name, &cover_mode, source_path)
}

#[tauri::command]
pub fn playlist_delete(playlist_id: String, state: State<'_, AppState>) -> Result<(), AppError> {
    state.playlist_service.delete_playlist(&playlist_id)
}

#[tauri::command]
pub fn playlist_add_tracks(
    playlist_id: String,
    track_ids: Vec<String>,
    state: State<'_, AppState>,
) -> Result<Vec<PlaylistTrackEntry>, AppError> {
    state
        .playlist_service
        .add_tracks_to_playlist(&playlist_id, track_ids)
}

#[tauri::command]
pub fn playlist_remove_track(
    playlist_id: String,
    track_id: String,
    state: State<'_, AppState>,
) -> Result<Vec<PlaylistTrackEntry>, AppError> {
    state
        .playlist_service
        .remove_track_from_playlist(&playlist_id, &track_id)
}

#[tauri::command]
pub fn playlist_reorder_tracks(
    playlist_id: String,
    ordered_track_ids: Vec<String>,
    state: State<'_, AppState>,
) -> Result<Vec<PlaylistTrackEntry>, AppError> {
    state
        .playlist_service
        .reorder_playlist_tracks(&playlist_id, ordered_track_ids)
}

#[tauri::command]
pub fn playlist_reorder_playlists(
    ordered_playlist_ids: Vec<String>,
    state: State<'_, AppState>,
) -> Result<Vec<PlaylistSummary>, AppError> {
    state
        .playlist_service
        .reorder_playlists(ordered_playlist_ids)
}

#[tauri::command]
pub fn playlist_get_tracks(
    playlist_id: String,
    state: State<'_, AppState>,
) -> Result<Vec<PlaylistTrackEntry>, AppError> {
    state.playlist_service.get_playlist_tracks(&playlist_id)
}

#[tauri::command]
pub fn playlist_get_track_membership(
    track_id: String,
    state: State<'_, AppState>,
) -> Result<Option<TrackPlaylistMembership>, AppError> {
    state
        .playlist_service
        .get_track_playlist_membership(&track_id)
}

#[tauri::command]
pub fn playlist_get_most_played(
    limit: Option<usize>,
    state: State<'_, AppState>,
) -> Result<SmartPlaylistSummary, AppError> {
    state
        .playlist_service
        .get_most_played_smart_playlist(limit.unwrap_or(50))
}

#[tauri::command]
pub fn playlist_set_most_played_cover(
    cover_mode: String,
    source_path: Option<String>,
    limit: Option<usize>,
    state: State<'_, AppState>,
) -> Result<SmartPlaylistSummary, AppError> {
    state
        .playlist_service
        .set_most_played_cover(&cover_mode, source_path, limit.unwrap_or(50))
}
