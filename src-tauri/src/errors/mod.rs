use serde::Serialize;
use thiserror::Error;

/// Typed application error returned across the Tauri command boundary.
#[derive(Debug, Error, Serialize)]
#[serde(tag = "code", content = "message")]
pub enum AppError {
    #[error("invalid request: {0}")]
    InvalidInput(String),

    #[error("file not found: {0}")]
    FileNotFound(String),

    #[error("unsupported or corrupt audio: {0}")]
    UnsupportedOrCorruptAudio(String),

    #[error("audio output device unavailable: {0}")]
    AudioDeviceUnavailable(String),

    #[error("audio output error: {0}")]
    AudioOutput(String),

    #[error("storage error: {0}")]
    Storage(String),

    #[error("database error: {0}")]
    Database(String),

    #[error("initialization error: {0}")]
    Initialization(String),

    #[error("internal application error: {0}")]
    Internal(String),
}
