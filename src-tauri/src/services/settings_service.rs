use std::sync::Mutex;

use crate::database::Database;
use crate::domain::AppSettings;
use crate::errors::AppError;
use crate::settings::SettingsRepository;

/// Application service managing persisted user preferences.
pub struct SettingsService {
    repo: SettingsRepository,
    cached: Mutex<AppSettings>,
}

impl SettingsService {
    /// Initializes `SettingsService` by loading persisted settings or first-launch defaults.
    pub fn new(db: Database) -> Result<Self, AppError> {
        let repo = SettingsRepository::new(db);
        let initial = repo.load_or_default()?;
        Ok(Self {
            repo,
            cached: Mutex::new(initial),
        })
    }

    pub fn get_settings(&self) -> Result<AppSettings, AppError> {
        self.cached
            .lock()
            .map(|g| g.clone())
            .map_err(|_| AppError::Internal("Settings cache lock poisoned.".into()))
    }

    pub fn update_settings(&self, settings: AppSettings) -> Result<AppSettings, AppError> {
        self.repo.save(&settings)?;
        let mut guard = self
            .cached
            .lock()
            .map_err(|_| AppError::Internal("Settings cache lock poisoned.".into()))?;
        *guard = settings.clone();
        Ok(settings)
    }

    pub fn reset_settings(&self) -> Result<AppSettings, AppError> {
        let defaults = AppSettings::default();
        self.update_settings(defaults)
    }
}
