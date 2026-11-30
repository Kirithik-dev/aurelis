use tauri::State;

use crate::app::AppState;
use crate::domain::{AppPathsInfo, AppSettings};
use crate::errors::AppError;

#[tauri::command]
pub fn settings_get(state: State<'_, AppState>) -> Result<AppSettings, AppError> {
    state.settings_service.get_settings()
}

#[tauri::command]
pub fn settings_update(
    settings: AppSettings,
    state: State<'_, AppState>,
) -> Result<AppSettings, AppError> {
    crate::air::shortcut::update_global_controls(&settings.global_controls);
    crate::air::shortcut::set_target_shortcut(&settings.air.activation_shortcut);
    state.settings_service.update_settings(settings)
}

#[tauri::command]
pub fn settings_reset(state: State<'_, AppState>) -> Result<AppSettings, AppError> {
    state.settings_service.reset_settings()
}

#[tauri::command]
pub fn system_get_data_paths(state: State<'_, AppState>) -> AppPathsInfo {
    state.app_paths.to_info()
}
