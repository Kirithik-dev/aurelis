use rusqlite::OptionalExtension;

use crate::database::Database;
use crate::domain::AppSettings;
use crate::errors::AppError;

const SETTINGS_KEY: &str = "app_settings";

/// SQLite-backed persistence for `AppSettings`.
pub struct SettingsRepository {
    db: Database,
}

impl SettingsRepository {
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    /// Loads persisted settings or returns defaults on first launch.
    pub fn load_or_default(&self) -> Result<AppSettings, AppError> {
        let conn = self.db.lock()?;
        let raw: Option<String> = conn
            .query_row(
                "SELECT value_json FROM app_settings WHERE key = ?1",
                [SETTINGS_KEY],
                |row| row.get(0),
            )
            .optional()
            .map_err(|err| AppError::Database(format!("Failed to read app_settings: {err}")))?;

        match raw {
            Some(json) => {
                let settings: AppSettings = serde_json::from_str(&json).map_err(|err| {
                    AppError::Database(format!("Stored app_settings JSON is invalid: {err}"))
                })?;
                validate_settings(&settings)?;
                Ok(settings)
            }
            None => Ok(AppSettings::default()),
        }
    }

    /// Validates and persists `settings` inside a short SQLite transaction.
    pub fn save(&self, settings: &AppSettings) -> Result<(), AppError> {
        validate_settings(settings)?;
        let json = serde_json::to_string(settings)
            .map_err(|err| AppError::Internal(format!("Failed to serialize settings: {err}")))?;

        let mut conn = self.db.lock()?;
        let tx = conn.transaction().map_err(|err| {
            AppError::Database(format!("Failed to begin settings transaction: {err}"))
        })?;

        tx.execute(
            "INSERT INTO app_settings (key, value_json, updated_at)
             VALUES (?1, ?2, datetime('now'))
             ON CONFLICT(key) DO UPDATE SET
               value_json = excluded.value_json,
               updated_at = datetime('now')",
            rusqlite::params![SETTINGS_KEY, json],
        )
        .map_err(|err| AppError::Database(format!("Failed to save app_settings: {err}")))?;

        tx.commit().map_err(|err| {
            AppError::Database(format!("Failed to commit settings transaction: {err}"))
        })?;
        Ok(())
    }
}

pub fn validate_settings(settings: &AppSettings) -> Result<(), AppError> {
    if let Some(ref name) = settings.display_name {
        if name.trim().is_empty() {
            return Err(AppError::InvalidInput(
                "displayName must not be empty or whitespace-only.".into(),
            ));
        }
    }
    if !settings.default_volume.is_finite() || !(0.0..=1.0).contains(&settings.default_volume) {
        return Err(AppError::InvalidInput(
            "defaultVolume must be between 0.0 and 1.0.".into(),
        ));
    }
    if settings.schema_version == 0 {
        return Err(AppError::InvalidInput("schemaVersion must be >= 1.".into()));
    }
    let ap = &settings.audio_processing;
    if ap.eq_bands_db.len() != crate::domain::EQ_BAND_FREQUENCIES_HZ.len() {
        return Err(AppError::InvalidInput(format!(
            "eqBandsDb must contain exactly {} bands.",
            crate::domain::EQ_BAND_FREQUENCIES_HZ.len()
        )));
    }
    for &gain in &ap.eq_bands_db {
        if !gain.is_finite() || !(-12.0..=12.0).contains(&gain) {
            return Err(AppError::InvalidInput(
                "EQ band gains must be finite values between -12.0 and +12.0 dB.".into(),
            ));
        }
    }
    if !ap.preamp_db.is_finite() || !(-12.0..=12.0).contains(&ap.preamp_db) {
        return Err(AppError::InvalidInput(
            "preampDb must be between -12.0 and +12.0 dB.".into(),
        ));
    }
    if !ap.bass_boost_db.is_finite() || !(0.0..=12.0).contains(&ap.bass_boost_db) {
        return Err(AppError::InvalidInput(
            "bassBoostDb must be between 0.0 and +12.0 dB.".into(),
        ));
    }
    let mode = settings.air.camera_mode.trim();
    if mode != "webcam" && mode != "phone" {
        return Err(AppError::InvalidInput(
            "air.cameraMode must be 'webcam' or 'phone'.".into(),
        ));
    }
    if !settings.air.sensitivity.is_finite() || !(0.1..=1.0).contains(&settings.air.sensitivity) {
        return Err(AppError::InvalidInput(
            "air.sensitivity must be between 0.1 and 1.0.".into(),
        ));
    }
    if !(400..=2500).contains(&settings.air.cooldown_ms) {
        return Err(AppError::InvalidInput(
            "air.cooldownMs must be between 400 and 2500 ms.".into(),
        ));
    }
    if settings.air.activation_shortcut.trim().is_empty() {
        return Err(AppError::InvalidInput(
            "air.activationShortcut cannot be empty.".into(),
        ));
    }
    if let Some(ref name) = settings.display_name {
        if name.len() > 64 {
            return Err(AppError::InvalidInput(
                "displayName cannot exceed 64 characters.".into(),
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn returns_defaults_on_first_launch_and_persists_across_reopen() {
        let mut dir = std::env::temp_dir();
        dir.push(format!("aurelis_settings_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp dir");
        let db_path: PathBuf = dir.join("library.db");

        {
            let db = Database::open(&db_path).expect("open db");
            let repo = SettingsRepository::new(db.clone());
            let initial = repo.load_or_default().expect("load defaults");
            assert_eq!(initial, AppSettings::default());

            let updated = AppSettings {
                default_volume: 0.55,
                muted: true,
                reduced_motion: true,
                ..AppSettings::default()
            };
            repo.save(&updated).expect("save settings");
            db.shutdown();
        }

        {
            let db2 = Database::open(&db_path).expect("reopen db");
            let repo2 = SettingsRepository::new(db2.clone());
            let loaded = repo2.load_or_default().expect("load persisted");
            assert!((loaded.default_volume - 0.55).abs() < 1e-6);
            assert!(loaded.muted);
            assert!(loaded.reduced_motion);
            db2.shutdown();
        }

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn rejects_invalid_volume_in_settings() {
        let db = Database::open_in_memory().expect("open in-memory");
        let repo = SettingsRepository::new(db);
        let bad = AppSettings {
            default_volume: 1.5,
            ..AppSettings::default()
        };
        assert!(matches!(repo.save(&bad), Err(AppError::InvalidInput(_))));
    }

    #[test]
    fn display_name_onboarding_persistence_and_whitespace_rejection() {
        let dir = std::env::temp_dir().join(format!("aurelis_stage1_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        let db_path = dir.join("library.db");

        // Fresh database: no display name -> onboarding required
        {
            let db = Database::open(&db_path).expect("open db");
            let repo = SettingsRepository::new(db.clone());
            let initial = repo.load_or_default().expect("load defaults");
            assert_eq!(initial.display_name, None);

            // Whitespace-only display name must be rejected
            let whitespace = AppSettings {
                display_name: Some("   \t  ".to_string()),
                ..AppSettings::default()
            };
            assert!(matches!(
                repo.save(&whitespace),
                Err(AppError::InvalidInput(_))
            ));

            // Valid display name saves cleanly
            let valid = AppSettings {
                display_name: Some("Kirithik".to_string()),
                ..AppSettings::default()
            };
            repo.save(&valid).expect("save valid display name");
            db.shutdown();
        }

        // Reopen database: saved display name persists -> onboarding skipped
        {
            let db2 = Database::open(&db_path).expect("reopen db");
            let repo2 = SettingsRepository::new(db2.clone());
            let loaded = repo2.load_or_default().expect("load persisted");
            assert_eq!(loaded.display_name.as_deref(), Some("Kirithik"));
            db2.shutdown();
        }

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn legacy_air_settings_json_remains_deserializable() {
        let db = Database::open_in_memory().expect("open in-memory");
        {
            let conn = db.lock().unwrap();
            conn.execute(
                "INSERT INTO app_settings (key, value_json, updated_at) VALUES (?1, ?2, datetime('now'))",
                rusqlite::params![
                    "app_settings",
                    r#"{"schemaVersion":1,"displayName":"Alex","air":{"enabled":true,"cameraMode":"webcam","activationShortcut":"Left Shift"}}"#
                ],
            )
            .unwrap();
        }
        let repo = SettingsRepository::new(db);
        let loaded = repo.load_or_default().expect("load legacy settings");
        assert_eq!(loaded.display_name.as_deref(), Some("Alex"));
        assert_eq!(loaded.air.activation_shortcut, "Left Shift");
    }
}
