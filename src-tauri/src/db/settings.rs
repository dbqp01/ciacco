//! Lightweight JSON persistence for Dopamine v2 settings (`<appData>/Dopamine/v2-settings.json`).
//! Legacy Electron settings files are left completely untouched.

use std::fs;
use std::path::{Path, PathBuf};

use crate::db::{DbError, DbResult};
use crate::models::AppSettings;

const SETTINGS_FILE_NAME: &str = "v2-settings.json";

pub fn settings_path(app_data_dir: &Path) -> PathBuf {
    app_data_dir.join(SETTINGS_FILE_NAME)
}

pub fn load_settings(app_data_dir: &Path) -> DbResult<AppSettings> {
    let path = settings_path(app_data_dir);
    if !path.exists() {
        return Ok(AppSettings::default());
    }

    let raw = fs::read_to_string(&path)?;
    match serde_json::from_str::<AppSettings>(&raw) {
        Ok(settings) => Ok(settings),
        Err(err) => {
            log::warn!(
                "[Settings] Failed to parse {}: {err}; falling back to defaults",
                path.display()
            );
            Ok(AppSettings::default())
        }
    }
}

pub fn save_settings(app_data_dir: &Path, settings: &AppSettings) -> DbResult<()> {
    fs::create_dir_all(app_data_dir)?;
    let path = settings_path(app_data_dir);
    let tmp_path = app_data_dir.join(format!("{SETTINGS_FILE_NAME}.tmp"));

    let json = serde_json::to_string_pretty(settings)
        .map_err(|e| DbError::Message(format!("Failed to serialize settings: {e}")))?;

    fs::write(&tmp_path, json)?;
    fs::rename(&tmp_path, &path)?;
    Ok(())
}
