use std::fs::OpenOptions;
use std::path::Path;
use std::sync::Mutex;

use tracing_subscriber::EnvFilter;

use crate::errors::AppError;

const LOG_FILE_NAME: &str = "aurelis.log";

/// Initializes structured `tracing` diagnostics writing to `<logs_dir>/aurelis.log`.
///
/// Safe to call in tests; if a global subscriber is already registered, returns `Ok(())`.
pub fn init_logging(logs_dir: &Path) -> Result<(), AppError> {
    let log_path = logs_dir.join(LOG_FILE_NAME);
    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log_path)
        .map_err(|err| {
            AppError::Initialization(format!(
                "Failed to open log file {}: {err}",
                log_path.display()
            ))
        })?;

    let env_filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info,aurelis_lib=debug"));

    let _ = tracing_subscriber::fmt()
        .with_env_filter(env_filter)
        .with_ansi(false)
        .with_target(true)
        .with_writer(Mutex::new(file))
        .try_init();

    tracing::info!("AURELIS diagnostic logging initialized");
    Ok(())
}
