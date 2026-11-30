pub mod library_service;
pub mod playback_service;
pub mod playlist_service;
pub mod settings_service;

pub use library_service::LibraryService;
pub use playback_service::PlaybackService;
pub use playlist_service::PlaylistService;
pub use settings_service::SettingsService;

use crate::domain::AppInfo;

/// Provides application metadata and foundation health status.
#[derive(Debug, Default)]
pub struct SystemService;

impl SystemService {
    /// Creates a new `SystemService` instance.
    pub fn new() -> Self {
        Self
    }

    /// Returns static application identity and runtime platform details.
    pub fn get_app_info(&self) -> AppInfo {
        AppInfo {
            name: "AURELIS",
            version: env!("CARGO_PKG_VERSION"),
            platform: std::env::consts::OS,
            milestone: "Milestone 7 — Desktop Application & Global Controls",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn returns_aurelis_identity() {
        let service = SystemService::new();
        let info = service.get_app_info();

        assert_eq!(info.name, "AURELIS");
        assert_eq!(info.version, env!("CARGO_PKG_VERSION"));
        assert_eq!(
            info.milestone,
            "Milestone 7 — Desktop Application & Global Controls"
        );
        assert!(!info.platform.is_empty());
    }
}
