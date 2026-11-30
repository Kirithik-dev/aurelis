use std::path::{Path, PathBuf};

use crate::domain::AppPathsInfo;
use crate::errors::AppError;

const APP_DIR_NAME: &str = "AURELIS";

/// Resolved per-user Windows local application-data directories for AURELIS.
#[derive(Debug, Clone)]
pub struct AppPaths {
    pub root_dir: PathBuf,
    pub data_dir: PathBuf,
    pub db_path: PathBuf,
    pub artwork_cache_dir: PathBuf,
    pub logs_dir: PathBuf,
}

impl AppPaths {
    /// Resolves `%LOCALAPPDATA%\AURELIS` and ensures `data`, `cache\artwork`, and `logs` exist.
    pub fn resolve_and_create() -> Result<Self, AppError> {
        let local_app_data = std::env::var_os("LOCALAPPDATA").ok_or_else(|| {
            AppError::Storage("LOCALAPPDATA environment variable is not set.".into())
        })?;
        let root = PathBuf::from(local_app_data).join(APP_DIR_NAME);
        Self::from_root_and_create(root)
    }

    /// Builds `AppPaths` under an arbitrary root directory and creates required subdirectories.
    pub fn from_root_and_create(root_dir: PathBuf) -> Result<Self, AppError> {
        let data_dir = root_dir.join("data");
        let db_path = data_dir.join("library.db");
        let artwork_cache_dir = root_dir.join("cache").join("artwork");
        let logs_dir = root_dir.join("logs");

        for dir in [&data_dir, &artwork_cache_dir, &logs_dir] {
            create_dir_checked(dir)?;
        }

        Ok(Self {
            root_dir,
            data_dir,
            db_path,
            artwork_cache_dir,
            logs_dir,
        })
    }

    pub fn to_info(&self) -> AppPathsInfo {
        AppPathsInfo {
            data_dir: self.data_dir.display().to_string(),
            artwork_cache_dir: self.artwork_cache_dir.display().to_string(),
            logs_dir: self.logs_dir.display().to_string(),
            database_path: self.db_path.display().to_string(),
        }
    }
}

fn create_dir_checked(dir: &Path) -> Result<(), AppError> {
    std::fs::create_dir_all(dir).map_err(|err| {
        AppError::Storage(format!(
            "Failed to create application directory {}: {err}",
            dir.display()
        ))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_expected_subdirectories_under_root() {
        let mut root = std::env::temp_dir();
        root.push(format!("aurelis_paths_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);

        let paths = AppPaths::from_root_and_create(root.clone()).expect("create app paths");
        assert!(paths.data_dir.is_dir());
        assert!(paths.artwork_cache_dir.is_dir());
        assert!(paths.logs_dir.is_dir());
        assert_eq!(paths.db_path, root.join("data").join("library.db"));

        let _ = std::fs::remove_dir_all(&root);
    }
}
