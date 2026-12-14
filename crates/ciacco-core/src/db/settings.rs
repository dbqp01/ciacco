//! JSON persistence for Ciacco v5 settings (`v5-settings.json`).

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::db::{DbError, DbResult};
use crate::models::AppSettings;

const SETTINGS_FILE_NAME: &str = "v5-settings.json";
static TMP_FILE_COUNTER: AtomicU64 = AtomicU64::new(0);

pub fn settings_path(app_data_dir: &Path) -> PathBuf {
    app_data_dir.join(SETTINGS_FILE_NAME)
}

pub fn load_settings(app_data_dir: &Path) -> DbResult<AppSettings> {
    load_settings_at(&settings_path(app_data_dir))
}

pub fn save_settings(app_data_dir: &Path, settings: &AppSettings) -> DbResult<()> {
    save_settings_at(&settings_path(app_data_dir), settings)
}

pub(crate) fn load_settings_at(path: &Path) -> DbResult<AppSettings> {
    if !path.exists() {
        return Ok(AppSettings::default());
    }

    let raw = fs::read_to_string(path)?;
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

pub(crate) fn save_settings_at(path: &Path, settings: &AppSettings) -> DbResult<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(SETTINGS_FILE_NAME);
    let tmp_path = path.with_file_name(format!(
        "{file_name}.{}.tmp",
        TMP_FILE_COUNTER.fetch_add(1, Ordering::Relaxed)
    ));

    let json = serde_json::to_string_pretty(settings)
        .map_err(|e| DbError::Message(format!("Failed to serialize settings: {e}")))?;

    fs::write(&tmp_path, json)?;
    if let Err(err) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(err.into());
    }
    Ok(())
}
