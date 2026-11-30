use tauri::State;

use crate::air::gesture::HandFrameInput;
use crate::app::AppState;
use crate::domain::{AirRuntimeStatus, AirSettings};
use crate::errors::AppError;

#[tauri::command]
pub fn air_get_status(state: State<'_, AppState>) -> Result<AirRuntimeStatus, AppError> {
    state.air_service.get_status()
}

#[tauri::command]
pub fn air_get_diagnostics() -> crate::air::shortcut::ShortcutDiagnostics {
    crate::air::shortcut::get_shortcut_diagnostics()
}

#[tauri::command]
pub fn air_update_settings(
    air: AirSettings,
    state: State<'_, AppState>,
) -> Result<AirRuntimeStatus, AppError> {
    let mut current = state.settings_service.get_settings()?;
    // Keep runtime enabled off on persisted startup defaults; active state lives in AirService.
    let mut persisted_air = air.clone();
    persisted_air.enabled = false;
    current.air = persisted_air;
    let _ = state.settings_service.update_settings(current)?;
    state.air_service.update_settings(air)
}

#[tauri::command]
pub fn air_set_webcam_status(
    status: String,
    error: Option<String>,
    state: State<'_, AppState>,
) -> Result<AirRuntimeStatus, AppError> {
    state.air_service.set_webcam_status(status, error)
}

#[tauri::command]
pub fn air_process_webcam_landmarks(
    frame: HandFrameInput,
    state: State<'_, AppState>,
) -> Result<AirRuntimeStatus, AppError> {
    let current_vol = state
        .playback_service
        .get_state()
        .map(|s| s.volume)
        .unwrap_or(0.85);
    state
        .air_service
        .process_webcam_landmarks(frame, current_vol)
}

#[tauri::command]
pub fn air_set_detection_active(
    active: bool,
    state: State<'_, AppState>,
) -> Result<AirRuntimeStatus, AppError> {
    state.air_service.set_detection_active(active)
}

#[tauri::command]
pub fn air_reset_gesture_feedback(
    state: State<'_, AppState>,
) -> Result<AirRuntimeStatus, AppError> {
    state.air_service.reset_gesture_feedback()
}

#[tauri::command]
pub fn air_start_phone_pairing(state: State<'_, AppState>) -> Result<AirRuntimeStatus, AppError> {
    let mut current = state.settings_service.get_settings()?;
    current.air.camera_mode = "phone".to_string();
    let _ = state.settings_service.update_settings(current)?;
    let _ = state.air_service.update_settings(AirSettings {
        enabled: true,
        camera_mode: "phone".to_string(),
        ..state.air_service.get_status()?.settings
    })?;
    state.air_service.start_phone_pairing()
}

#[tauri::command]
pub fn air_disconnect_phone(state: State<'_, AppState>) -> Result<AirRuntimeStatus, AppError> {
    state.air_service.disconnect_phone()
}

#[tauri::command]
pub fn air_forget_paired_phone(state: State<'_, AppState>) -> Result<AirRuntimeStatus, AppError> {
    state.air_service.forget_paired_phone()
}
