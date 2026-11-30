use tauri::{Emitter, State};

use crate::app::AppState;
use crate::domain::{PlaybackQueueState, PlaybackSnapshot, RepeatMode};
use crate::errors::AppError;

/// Opens a native Windows file picker filtered to MP3 files.
#[tauri::command]
pub async fn playback_pick_file() -> Result<Option<String>, AppError> {
    let picked = tauri::async_runtime::spawn_blocking(|| {
        rfd::FileDialog::new()
            .set_title("Select an audio file")
            .add_filter(
                "Supported Audio",
                crate::audio::decoder::SUPPORTED_EXTENSIONS,
            )
            .pick_file()
    })
    .await
    .map_err(|err| AppError::Internal(format!("File picker task failed: {err}")))?;

    Ok(picked.map(|p| p.display().to_string()))
}

#[tauri::command]
pub fn playback_load(
    path: String,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<PlaybackSnapshot, AppError> {
    let snap = state.playback_service.load(path)?;
    let _ = app.emit("playback://state-changed", &snap);
    Ok(snap)
}

#[tauri::command]
pub fn playback_play(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<PlaybackSnapshot, AppError> {
    let snap = state.playback_service.play()?;
    let _ = app.emit("playback://state-changed", &snap);
    Ok(snap)
}

#[tauri::command]
pub fn playback_pause(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<PlaybackSnapshot, AppError> {
    let snap = state.playback_service.pause()?;
    let _ = app.emit("playback://state-changed", &snap);
    Ok(snap)
}

#[tauri::command]
pub fn playback_resume(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<PlaybackSnapshot, AppError> {
    let snap = state.playback_service.resume()?;
    let _ = app.emit("playback://state-changed", &snap);
    Ok(snap)
}

#[tauri::command]
pub fn playback_stop(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<PlaybackSnapshot, AppError> {
    let snap = state.playback_service.stop()?;
    let _ = app.emit("playback://state-changed", &snap);
    Ok(snap)
}

#[tauri::command]
pub fn playback_seek(
    position_ms: u64,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<PlaybackSnapshot, AppError> {
    let snap = state.playback_service.seek(position_ms)?;
    let _ = app.emit("playback://state-changed", &snap);
    Ok(snap)
}

#[tauri::command]
pub fn playback_set_volume(
    volume: f32,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<PlaybackSnapshot, AppError> {
    let snap = state.playback_service.set_volume(volume)?;
    let _ = app.emit("playback://state-changed", &snap);
    Ok(snap)
}

#[tauri::command]
pub fn playback_set_mute(
    muted: bool,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<PlaybackSnapshot, AppError> {
    let snap = state.playback_service.set_mute(muted)?;
    let _ = app.emit("playback://state-changed", &snap);
    Ok(snap)
}

#[tauri::command]
pub fn playback_get_state(state: State<'_, AppState>) -> Result<PlaybackSnapshot, AppError> {
    state.playback_service.get_state()
}

#[tauri::command]
pub fn playback_toggle_shuffle(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<PlaybackSnapshot, AppError> {
    let snap = state.playback_service.toggle_shuffle()?;
    let _ = app.emit("playback://state-changed", &snap);
    Ok(snap)
}

#[tauri::command]
pub fn playback_next(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<PlaybackSnapshot, AppError> {
    let (started_id, snap) = state.playback_service.next()?;
    if let Some(id) = started_id {
        let _ = state.library_service.record_play(&id);
    }
    let _ = app.emit("playback://state-changed", &snap);
    Ok(snap)
}

#[tauri::command]
pub fn playback_previous(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<PlaybackSnapshot, AppError> {
    let (started_id, snap) = state.playback_service.previous()?;
    if let Some(id) = started_id {
        let _ = state.library_service.record_play(&id);
    }
    let _ = app.emit("playback://state-changed", &snap);
    Ok(snap)
}

#[tauri::command]
pub fn playback_set_repeat(
    mode: RepeatMode,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<PlaybackSnapshot, AppError> {
    let snap = state.playback_service.set_repeat_mode(mode)?;
    let _ = app.emit("playback://state-changed", &snap);
    Ok(snap)
}

#[tauri::command]
pub fn playback_get_queue(state: State<'_, AppState>) -> Result<PlaybackQueueState, AppError> {
    state.playback_service.get_queue_state()
}

#[tauri::command]
pub fn playback_play_next(
    track_id: String,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<PlaybackQueueState, AppError> {
    let track = state
        .library_service
        .get_track(&track_id)?
        .filter(|t| t.available && std::path::Path::new(&t.file_path).is_file())
        .ok_or_else(|| {
            AppError::FileNotFound("Track not found or audio file is unavailable.".into())
        })?;
    let (snap, queue) = state.playback_service.play_next(track)?;
    let _ = app.emit("playback://state-changed", &snap);
    let _ = app.emit("playback://queue-changed", &queue);
    Ok(queue)
}

#[tauri::command]
pub fn playback_add_to_queue(
    track_id: String,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<PlaybackQueueState, AppError> {
    let track = state
        .library_service
        .get_track(&track_id)?
        .filter(|t| t.available && std::path::Path::new(&t.file_path).is_file())
        .ok_or_else(|| {
            AppError::FileNotFound("Track not found or audio file is unavailable.".into())
        })?;
    let (snap, queue) = state.playback_service.add_to_queue(track)?;
    let _ = app.emit("playback://state-changed", &snap);
    let _ = app.emit("playback://queue-changed", &queue);
    Ok(queue)
}

#[tauri::command]
pub fn playback_remove_from_queue(
    track_id: String,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<PlaybackQueueState, AppError> {
    let (snap, queue) = state.playback_service.remove_from_queue(&track_id)?;
    let _ = app.emit("playback://state-changed", &snap);
    let _ = app.emit("playback://queue-changed", &queue);
    Ok(queue)
}

#[tauri::command]
pub fn playback_clear_upcoming(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<PlaybackQueueState, AppError> {
    let (snap, queue) = state.playback_service.clear_upcoming()?;
    let _ = app.emit("playback://state-changed", &snap);
    let _ = app.emit("playback://queue-changed", &queue);
    Ok(queue)
}

#[tauri::command]
pub fn playback_play_queued_track(
    track_id: String,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<PlaybackSnapshot, AppError> {
    let (started_id, snap, queue) = state.playback_service.play_queued_track(&track_id)?;
    if let Some(id) = started_id {
        let _ = state.library_service.record_play(&id);
    }
    let _ = app.emit("playback://state-changed", &snap);
    let _ = app.emit("playback://queue-changed", &queue);
    Ok(snap)
}
