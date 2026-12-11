//! Persistent mobile-side pairing. The mirror URL and bearer token live in the
//! app's private data directory, never in localStorage or a WebView-readable file.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::db::Database;
use crate::sync::client::parse_pairing_input;

const PAIRING_FILE: &str = "sync-pairing.json";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncPairing {
    pub url: String,
    pub token: String,
}

fn pairing_path(db: &Database) -> PathBuf {
    db.app_data_dir().join(PAIRING_FILE)
}

pub fn save_pairing(
    db: &Database,
    pairing_url: &str,
    token: Option<&str>,
) -> Result<SyncPairing, String> {
    let (url, token) = parse_pairing_input(pairing_url, token)?;
    let pairing = SyncPairing { url, token };
    write_pairing(&pairing_path(db), &pairing)?;
    Ok(pairing)
}

pub fn load_pairing(db: &Database) -> Result<Option<SyncPairing>, String> {
    load_pairing_at(&pairing_path(db))
}

pub fn forget_pairing(db: &Database) -> Result<(), String> {
    match fs::remove_file(pairing_path(db)) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(format!("Failed removing saved pairing: {err}")),
    }
}

fn write_pairing(path: &Path, pairing: &SyncPairing) -> Result<(), String> {
    let json = serde_json::to_vec_pretty(pairing)
        .map_err(|e| format!("Failed serializing saved pairing: {e}"))?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed creating pairing directory: {e}"))?;
    }
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, json).map_err(|e| format!("Failed writing saved pairing: {e}"))?;
    // Windows rename refuses to replace an existing file.
    let _ = fs::remove_file(path);
    fs::rename(&tmp, path).map_err(|e| format!("Failed committing saved pairing: {e}"))
}

fn load_pairing_at(path: &Path) -> Result<Option<SyncPairing>, String> {
    let raw = match fs::read(path) {
        Ok(raw) => raw,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(err) => return Err(format!("Failed reading saved pairing: {err}")),
    };
    match serde_json::from_slice::<SyncPairing>(&raw) {
        Ok(pairing) if !pairing.url.is_empty() && !pairing.token.is_empty() => Ok(Some(pairing)),
        Ok(_) => Ok(None),
        Err(err) => {
            log::warn!("[Sync] Ignoring corrupt saved pairing: {err}");
            Ok(None)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(name: &str) -> PathBuf {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("ciacco_pairing_{name}_{stamp}"));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn round_trips_and_forgets_pairing() {
        let dir = temp_dir("roundtrip");
        let path = dir.join(PAIRING_FILE);
        let pairing = SyncPairing {
            url: "http://192.168.1.10:47823".into(),
            token: "abc".into(),
        };
        write_pairing(&path, &pairing).unwrap();
        assert_eq!(load_pairing_at(&path).unwrap(), Some(pairing));
        fs::remove_file(&path).unwrap();
        assert_eq!(load_pairing_at(&path).unwrap(), None);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn corrupt_pairing_is_ignored() {
        let dir = temp_dir("corrupt");
        let path = dir.join(PAIRING_FILE);
        fs::write(&path, b"not json").unwrap();
        assert_eq!(load_pairing_at(&path).unwrap(), None);
        let _ = fs::remove_dir_all(dir);
    }
}
