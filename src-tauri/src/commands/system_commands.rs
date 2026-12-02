use tauri::State;

use crate::app::AppState;
use crate::domain::AppInfo;
use crate::errors::AppError;

/// Returns basic AURELIS application metadata for the startup screen.
#[tauri::command]
pub fn system_get_app_info(state: State<'_, AppState>) -> Result<AppInfo, AppError> {
    Ok(state.system_service.get_app_info())
}

fn resolve_user_greeting(settings: &crate::domain::AppSettings) -> String {
    if let Some(ref name) = settings.display_name {
        let trimmed = name.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    "Listener".to_string()
}

/// Resolves the current listener display name from AURELIS-owned persistent settings.
/// Never substitutes the Windows account username.
#[tauri::command]
pub fn system_get_user_greeting(state: State<'_, AppState>) -> Result<String, AppError> {
    let settings = state.settings_service.get_settings()?;
    Ok(resolve_user_greeting(&settings))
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

fn resolve_nsis_uninstaller_path(
    current_exe: Option<&std::path::Path>,
    local_app_data: Option<&std::ffi::OsStr>,
) -> Option<std::path::PathBuf> {
    let mut candidate_dirs: Vec<std::path::PathBuf> = Vec::new();

    if let Some(parent) = current_exe.and_then(|exe| exe.parent()) {
        candidate_dirs.push(parent.to_path_buf());
    }
    if let Some(local) = local_app_data {
        let base = std::path::PathBuf::from(local);
        // Tauri 2 NSIS currentUser installs to %LOCALAPPDATA%\AURELIS
        candidate_dirs.push(base.join("AURELIS"));
        candidate_dirs.push(base.join("Programs").join("AURELIS"));
    }

    for dir in candidate_dirs {
        for name in ["uninstall.exe", "Uninstall AURELIS.exe"] {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }

    None
}

/// Triggers clean uninstallation workflow by invoking the registered NSIS uninstaller
/// and terminating the running application only after the uninstaller starts.
/// If `remove_app_data` is true, cleans AURELIS application data directory (`%LOCALAPPDATA%\AURELIS`).
/// Original user music files are NEVER touched or removed under any circumstance.
#[tauri::command]
pub fn system_uninstall_app(
    remove_app_data: bool,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<(), AppError> {
    let current_exe = std::env::current_exe().ok();
    let local_app_data = std::env::var_os("LOCALAPPDATA");
    let uninstaller_path =
        resolve_nsis_uninstaller_path(current_exe.as_deref(), local_app_data.as_deref())
            .ok_or_else(|| {
                tracing::error!("NSIS uninstaller executable not found");
                AppError::FileNotFound(
                    "Could not locate the AURELIS Windows uninstaller (uninstall.exe). \
                     If you are running a development build or portable binary, please uninstall AURELIS from Windows Settings -> Installed Apps."
                        .to_string(),
                )
            })?;

    tracing::info!(
        uninstaller = %uninstaller_path.display(),
        "Spawning AURELIS Windows NSIS uninstaller"
    );

    // Launch the registered NSIS uninstaller via direct process invocation (no shell).
    // Exit AURELIS only after the uninstaller process has been spawned successfully.
    std::process::Command::new(&uninstaller_path)
        .spawn()
        .map_err(|e| {
            tracing::error!(
                uninstaller = %uninstaller_path.display(),
                error = %e,
                "Failed to spawn AURELIS uninstaller"
            );
            AppError::Internal(format!(
                "Failed to launch AURELIS uninstaller ({}): {e}",
                uninstaller_path.display()
            ))
        })?;

    let _ = state.playback_service.stop();
    state.library_service.shutdown();
    let _ = state.database.close_for_reset();

    if remove_app_data {
        let root = &state.app_paths.root_dir;
        if root.exists() {
            let _ = std::fs::remove_dir_all(&state.app_paths.artwork_cache_dir);
            let _ = std::fs::remove_dir_all(&state.app_paths.logs_dir);
            let _ = std::fs::remove_dir_all(&state.app_paths.data_dir);
        }
    }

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
    state.database.close_for_reset()?;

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
    remove_dir_if_exists(&state.app_paths.data_dir)?;

    app.exit(0);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{resolve_nsis_uninstaller_path, resolve_user_greeting};
    use crate::app::AppState;
    use crate::filesystem::AppPaths;

    struct TestDir(std::path::PathBuf);

    impl TestDir {
        fn new(label: &str) -> Self {
            let unique = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let path = std::env::temp_dir().join(format!(
                "aurelis_sys_cmd_{label}_{}_{unique}",
                std::process::id()
            ));
            std::fs::create_dir_all(&path).unwrap();
            Self(path)
        }

        fn path(&self) -> &std::path::Path {
            &self.0
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn finds_nsis_uninstaller_in_local_app_data_aurelis_dir() {
        let temp = TestDir::new("localappdata");
        let aurelis_dir = temp.path().join("AURELIS");
        std::fs::create_dir_all(&aurelis_dir).unwrap();
        let uninstaller = aurelis_dir.join("uninstall.exe");
        std::fs::write(&uninstaller, b"stub").unwrap();

        let found = resolve_nsis_uninstaller_path(None, Some(temp.path().as_os_str()));
        assert_eq!(found, Some(uninstaller));
    }

    #[test]
    fn finds_nsis_uninstaller_next_to_current_exe() {
        let temp = TestDir::new("sibling");
        let exe_path = temp.path().join("AURELIS.exe");
        let uninstaller = temp.path().join("uninstall.exe");
        std::fs::write(&exe_path, b"exe").unwrap();
        std::fs::write(&uninstaller, b"stub").unwrap();

        let found = resolve_nsis_uninstaller_path(Some(&exe_path), None);
        assert_eq!(found, Some(uninstaller));
    }

    #[test]
    fn returns_none_when_uninstaller_is_missing() {
        let temp = TestDir::new("missing");
        let exe_path = temp.path().join("AURELIS.exe");
        let found = resolve_nsis_uninstaller_path(Some(&exe_path), Some(temp.path().as_os_str()));
        assert_eq!(found, None);
    }

    #[test]
    fn fresh_install_never_uses_windows_username_and_preserves_identity_on_reopen() {
        let temp = TestDir::new("onboarding_identity");
        let app_paths = AppPaths::from_root_and_create(temp.path().to_path_buf()).unwrap();

        let state = AppState::initialize(app_paths.clone(), None).unwrap();
        let initial_settings = state.settings_service.get_settings().unwrap();
        assert_eq!(initial_settings.display_name, None);
        assert_eq!(resolve_user_greeting(&initial_settings), "Listener");

        if let Some(win_user) = std::env::var_os("USERNAME").or_else(|| std::env::var_os("USER")) {
            assert_ne!(
                resolve_user_greeting(&initial_settings),
                win_user.to_string_lossy()
            );
        }

        let mut updated = initial_settings;
        updated.display_name = Some("Aurelia".to_string());
        state.settings_service.update_settings(updated).unwrap();
        state.shutdown();
        drop(state);

        let reopened = AppState::initialize(app_paths, None).unwrap();
        let persisted = reopened.settings_service.get_settings().unwrap();
        assert_eq!(persisted.display_name.as_deref(), Some("Aurelia"));
        assert_eq!(resolve_user_greeting(&persisted), "Aurelia");
        reopened.shutdown();
    }
}
