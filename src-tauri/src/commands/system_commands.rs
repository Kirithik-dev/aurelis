use tauri::State;

use crate::app::AppState;
use crate::domain::AppInfo;
use crate::errors::AppError;

/// Returns basic AURELIS application metadata for the startup screen.
#[tauri::command]
pub fn system_get_app_info(state: State<'_, AppState>) -> Result<AppInfo, AppError> {
    Ok(state.system_service.get_app_info())
}

/// Resolves the current listener display name from settings or the operating system.
/// Checks configured display name in settings first, then falls back to Windows USERNAME / USERPROFILE.
#[tauri::command]
pub fn system_get_user_greeting(state: State<'_, AppState>) -> Result<String, AppError> {
    // 1. Check user configured display name in AppSettings
    if let Ok(settings) = state.settings_service.get_settings() {
        if let Some(name) = settings.display_name {
            let trimmed = name.trim();
            if !trimmed.is_empty() {
                return Ok(trimmed.to_string());
            }
        }
    }

    // 2. Fall back to current OS username
    if let Some(os_user) = std::env::var_os("USERNAME").or_else(|| std::env::var_os("USER")) {
        let name_str = os_user.to_string_lossy().trim().to_string();
        if !name_str.is_empty() {
            // Capitalize first character if lowercase
            let mut chars = name_str.chars();
            if let Some(first) = chars.next() {
                let capitalized = format!("{}{}", first.to_uppercase(), chars.as_str());
                return Ok(capitalized);
            }
        }
    }

    // 3. Fall back to neutral listener designation
    Ok("Listener".to_string())
}

/// Minimizes the application window.
#[tauri::command]
pub fn window_minimize(window: tauri::Window) -> Result<(), AppError> {
    window
        .minimize()
        .map_err(|e| AppError::Internal(e.to_string()))
}

/// Toggles between maximized and restored states, returning true if now maximized.
#[tauri::command]
pub fn window_toggle_maximize(window: tauri::Window) -> Result<bool, AppError> {
    let is_max = window
        .is_maximized()
        .map_err(|e| AppError::Internal(e.to_string()))?;
    if is_max {
        window
            .unmaximize()
            .map_err(|e| AppError::Internal(e.to_string()))?;
        Ok(false)
    } else {
        window
            .maximize()
            .map_err(|e| AppError::Internal(e.to_string()))?;
        Ok(true)
    }
}

/// Closes the application window.
#[tauri::command]
pub fn window_close(window: tauri::Window) -> Result<(), AppError> {
    window
        .close()
        .map_err(|e| AppError::Internal(e.to_string()))
}

/// Returns whether the application window is currently maximized.
#[tauri::command]
pub fn window_is_maximized(window: tauri::Window) -> Result<bool, AppError> {
    window
        .is_maximized()
        .map_err(|e| AppError::Internal(e.to_string()))
}

/// Triggers clean uninstallation workflow by invoking the NSIS uninstaller
/// and terminating the running application.
/// If `remove_app_data` is true, cleans application data directory (`%LOCALAPPDATA%\AURELIS`).
/// Original user music files are NEVER touched or removed under any circumstance.
#[tauri::command]
pub fn system_uninstall_app(
    remove_app_data: bool,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<(), AppError> {
    // 1. Locate the NSIS uninstaller executable
    let mut uninstaller_path: Option<std::path::PathBuf> = None;

    // Check common NSIS per-user install location: %LOCALAPPDATA%\Programs\AURELIS\Uninstall AURELIS.exe or uninstall.exe
    if let Some(local_app_data) = std::env::var_os("LOCALAPPDATA") {
        let programs = std::path::PathBuf::from(local_app_data)
            .join("Programs")
            .join("AURELIS");
        let candidate1 = programs.join("Uninstall AURELIS.exe");
        let candidate2 = programs.join("uninstall.exe");
        if candidate1.exists() {
            uninstaller_path = Some(candidate1);
        } else if candidate2.exists() {
            uninstaller_path = Some(candidate2);
        }
    }

    // Check sibling directory to current exe
    if uninstaller_path.is_none() {
        if let Ok(current_exe) = std::env::current_exe() {
            if let Some(parent) = current_exe.parent() {
                let candidate1 = parent.join("Uninstall AURELIS.exe");
                let candidate2 = parent.join("uninstall.exe");
                if candidate1.exists() {
                    uninstaller_path = Some(candidate1);
                } else if candidate2.exists() {
                    uninstaller_path = Some(candidate2);
                }
            }
        }
    }

    // 2. If removing application data is selected, clean AURELIS application directories
    // Strictly preserve original music files (which reside in user folders outside %LOCALAPPDATA%\AURELIS)
    if remove_app_data {
        let root = &state.app_paths.root_dir;
        if root.exists() {
            // Remove cache and logs safely
            let _ = std::fs::remove_dir_all(&state.app_paths.artwork_cache_dir);
            let _ = std::fs::remove_dir_all(&state.app_paths.logs_dir);
            let _ = std::fs::remove_file(&state.app_paths.db_path);
            let _ = std::fs::remove_dir_all(&state.app_paths.data_dir);
        }
    }

    // 3. Spawn the uninstaller if located
    if let Some(path) = uninstaller_path {
        let _ = std::process::Command::new(path).spawn();
    }

    // 4. Exit the application cleanly
    app.exit(0);
    Ok(())
}

/// Deletes all AURELIS-managed application data (SQLite database, WAL/SHM,
/// artwork cache, logs, and certificates) without touching original user music
/// files, then exits the application completely.
#[tauri::command]
pub fn system_reset_app_data(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<(), AppError> {
    let _ = state.playback_service.stop();
    state.library_service.shutdown();
    state.database.reset_all_user_data()?;
    state.database.shutdown();

    let remove_dir_if_exists = |dir: &std::path::Path| -> Result<(), AppError> {
        if dir.exists() {
            std::fs::remove_dir_all(dir).map_err(|e| {
                AppError::Internal(format!("Failed to remove {}: {e}", dir.display()))
            })?;
        }
        Ok(())
    };

    remove_dir_if_exists(&state.app_paths.artwork_cache_dir)?;
    remove_dir_if_exists(&state.app_paths.logs_dir)?;
    remove_dir_if_exists(&state.app_paths.root_dir.join("air-certs"))?;

    if state.app_paths.data_dir.exists() {
        for entry in std::fs::read_dir(&state.app_paths.data_dir)
            .map_err(|e| AppError::Internal(format!("Failed to read data_dir: {e}")))?
        {
            let entry = entry.map_err(|e| AppError::Internal(e.to_string()))?;
            let path = entry.path();
            if path.is_file() {
                // On Windows, library.db may remain locked by the active Connection until process exit;
                // reset_all_user_data() already cleared all tables and truncated WAL.
                let _ = std::fs::remove_file(&path);
            }
        }
    }

    app.exit(0);
    Ok(())
}
