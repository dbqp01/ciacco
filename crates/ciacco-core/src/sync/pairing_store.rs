//! Persistent mobile-side pairing. The mirror URL and bearer token live in the
//! app's private data directory, never in localStorage or a WebView-readable file.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use crate::db::Database;
use crate::sync::client::parse_pairing_input;

const PAIRING_FILE: &str = "sync-pairing.json";
const PAIRING_CANDIDATE_FILE: &str = "sync-pairing.candidate.json";
/// Serializes read-modify-write pairing transitions inside this process.
static PAIRING_OP_LOCK: Mutex<()> = Mutex::new(());
static PAIRING_TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncPairing {
    pub url: String,
    pub token: String,
    /// Public endpoint learned from the PC's WAN gateway; used when the LAN one
    /// stops answering (outside home).
    #[serde(default)]
    pub remote_url: Option<String>,
    /// A client sync started but did not finish cleanly; resume it on next launch.
    #[serde(default)]
    pub pending_sync: bool,
}

fn pairing_path(db: &Database) -> PathBuf {
    db.app_data_dir().join(PAIRING_FILE)
}

fn candidate_path(db: &Database) -> PathBuf {
    db.app_data_dir().join(PAIRING_CANDIDATE_FILE)
}

fn pairing_lock() -> std::sync::MutexGuard<'static, ()> {
    PAIRING_OP_LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

fn remove_pairing_file(path: &Path) -> Result<(), String> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(format!("Failed removing saved pairing: {err}")),
    }
}

pub fn save_pairing(
    db: &Database,
    pairing_url: &str,
    token: Option<&str>,
) -> Result<SyncPairing, String> {
    let _guard = pairing_lock();
    let (url, token, remote_url) = resolve_pairing(db, pairing_url, token)?;
    let pairing = SyncPairing {
        url,
        token,
        remote_url,
        pending_sync: false,
    };
    write_pairing(&pairing_path(db), &pairing)?;
    remove_pairing_file(&candidate_path(db))?;
    Ok(pairing)
}

/// Resolves the pairing the app would save without writing or contacting the PC.
pub fn resolve_pairing_candidate(
    db: &Database,
    pairing_url: &str,
    token: Option<&str>,
) -> Result<SyncPairing, String> {
    let (url, token, remote_url) = resolve_pairing(db, pairing_url, token)?;
    Ok(SyncPairing {
        url,
        token,
        remote_url,
        pending_sync: false,
    })
}

/// Persists a pairing only after its endpoint has been verified.
pub fn save_resolved_pairing(db: &Database, pairing: &SyncPairing) -> Result<SyncPairing, String> {
    let _guard = pairing_lock();
    if pairing.url.is_empty() || pairing.token.is_empty() {
        return Err("Invalid pairing".into());
    }
    let saved = SyncPairing {
        pending_sync: false,
        ..pairing.clone()
    };
    write_pairing(&pairing_path(db), &saved)?;
    remove_pairing_file(&candidate_path(db))?;
    Ok(saved)
}

/// Persists the pairing as soon as a sync starts so an interrupted run (app
/// killed, network lost) can resume on the next launch. A different PC (or a
/// mistyped token) is staged as a candidate and never touches the saved
/// pairing until that sync succeeds.
pub fn begin_sync(db: &Database, pairing_url: &str, token: Option<&str>) -> Result<(), String> {
    let _guard = pairing_lock();
    let (url, token, remote_url) = resolve_pairing(db, pairing_url, token)?;
    let staged = SyncPairing {
        url,
        token,
        remote_url,
        pending_sync: true,
    };
    match load_pairing(db).ok().flatten() {
        Some(prev) if prev.token != staged.token => {
            write_pairing(&candidate_path(db), &staged)?;
        }
        _ => {
            remove_pairing_file(&candidate_path(db))?;
            write_pairing(&pairing_path(db), &staged)?;
        }
    }
    Ok(())
}

/// Resolves the input URL against the saved pairing. The 64-hex token
/// identifies the same PC (it persists in its settings), so a re-pair through
/// a new public endpoint keeps the LAN URL as the primary one.
fn resolve_pairing(
    db: &Database,
    pairing_url: &str,
    token: Option<&str>,
) -> Result<(String, String, Option<String>), String> {
    let (url, token) = parse_pairing_input(pairing_url, token)?;
    match load_pairing(db).ok().flatten() {
        Some(prev) if prev.token == token => {
            if prev.url == url {
                Ok((url, token, prev.remote_url))
            } else if is_lan_url(&url) && !is_lan_url(&prev.url) {
                Ok((url, token, Some(prev.url)))
            } else {
                Ok((prev.url, token, Some(url)))
            }
        }
        _ => Ok((url, token, None)),
    }
}

fn is_lan_url(url: &str) -> bool {
    let host = url
        .split_once("://")
        .map_or(url, |(_, rest)| rest)
        .split([':', '/'])
        .next()
        .unwrap_or_default();
    // shortcut: IPv6 LAN pairing URLs aren't recognized; add if the server
    // ever advertises them.
    crate::sync::is_lan_host(host)
}

/// Marks the pending sync finished. A staged candidate is promoted only on
/// success and discarded on failure or cancellation, keeping the previous
/// working pairing intact.
pub fn finish_sync(db: &Database, success: bool, cancelled: bool) -> Result<(), String> {
    let _guard = pairing_lock();
    if let Some(candidate) = load_candidate(db)? {
        if success {
            write_pairing(
                &pairing_path(db),
                &SyncPairing {
                    pending_sync: false,
                    ..candidate
                },
            )?;
        }
        remove_pairing_file(&candidate_path(db))?;
        return Ok(());
    }
    let Some(pairing) = load_pairing(db)? else {
        return Ok(());
    };
    if !pairing.pending_sync || !(success || cancelled) {
        return Ok(());
    }
    write_pairing(
        &pairing_path(db),
        &SyncPairing {
            pending_sync: false,
            ..pairing
        },
    )
}

fn load_candidate(db: &Database) -> Result<Option<SyncPairing>, String> {
    load_pairing_at(&candidate_path(db))
}

/// Remembers the public endpoint the PC advertised; no-op when unchanged.
pub fn learn_remote_url(db: &Database, wan_url: &str) -> Result<(), String> {
    let _guard = pairing_lock();
    let Some(pairing) = load_pairing(db)? else {
        return Ok(());
    };
    let Ok((url, _)) = parse_pairing_input(wan_url, Some(&pairing.token)) else {
        return Ok(());
    };
    if pairing.remote_url.as_deref() == Some(url.as_str()) {
        return Ok(());
    }
    write_pairing(
        &pairing_path(db),
        &SyncPairing {
            remote_url: Some(url),
            ..pairing
        },
    )
}

pub fn load_pairing(db: &Database) -> Result<Option<SyncPairing>, String> {
    load_pairing_at(&pairing_path(db))
}

pub fn forget_pairing(db: &Database) -> Result<(), String> {
    let _guard = pairing_lock();
    remove_pairing_file(&pairing_path(db))?;
    remove_pairing_file(&candidate_path(db))
}

fn write_pairing(path: &Path, pairing: &SyncPairing) -> Result<(), String> {
    let json = serde_json::to_vec_pretty(pairing)
        .map_err(|e| format!("Failed serializing saved pairing: {e}"))?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed creating pairing directory: {e}"))?;
    }
    // Unique temp name: a background sync and the Android pairing write can
    // race here. std's rename replaces the destination on Windows too.
    let seq = PAIRING_TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let tmp = path.with_extension(format!("json.{}.{seq}.tmp", std::process::id()));
    fs::write(&tmp, json).map_err(|e| format!("Failed writing saved pairing: {e}"))?;
    if let Err(err) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(format!("Failed committing saved pairing: {err}"));
    }
    Ok(())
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
            remote_url: Some("http://203.0.113.7:47823".into()),
            pending_sync: true,
        };
        write_pairing(&path, &pairing).unwrap();
        assert_eq!(load_pairing_at(&path).unwrap(), Some(pairing));
        fs::remove_file(&path).unwrap();
        assert_eq!(load_pairing_at(&path).unwrap(), None);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn legacy_pairing_without_new_fields_loads() {
        let dir = temp_dir("legacy");
        let path = dir.join(PAIRING_FILE);
        fs::write(
            &path,
            br#"{"url":"http://192.168.1.10:47823","token":"abc"}"#,
        )
        .unwrap();
        let pairing = load_pairing_at(&path).unwrap().unwrap();
        assert_eq!(pairing.remote_url, None);
        assert!(!pairing.pending_sync);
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

    #[test]
    fn pairing_with_public_endpoint_keeps_lan_url_primary() {
        let dir = temp_dir("wan-swap");
        let db =
            Database::open_at_with_playlists(dir.join("appdata"), dir.join("playlists")).unwrap();
        save_pairing(&db, "http://192.168.1.10:47823", Some("tok")).unwrap();
        learn_remote_url(&db, "ciacco-sync://1.1.1.1:47823?v=5&token=tok").unwrap();
        let pairing = save_pairing(&db, "ciacco-sync://1.1.1.1:47823?v=5&token=tok", None).unwrap();
        assert_eq!(pairing.url, "http://192.168.1.10:47823");
        assert_eq!(pairing.remote_url.as_deref(), Some("http://1.1.1.1:47823"));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn wan_endpoint_change_still_keeps_the_lan_url_primary() {
        let dir = temp_dir("wan-change");
        let db =
            Database::open_at_with_playlists(dir.join("appdata"), dir.join("playlists")).unwrap();
        save_pairing(&db, "http://192.168.1.10:47823", Some("tok")).unwrap();
        learn_remote_url(&db, "ciacco-sync://1.1.1.1:47823?v=5&token=tok").unwrap();
        let pairing = save_pairing(&db, "ciacco-sync://8.8.4.4:51234?v=5&token=tok", None).unwrap();
        assert_eq!(pairing.url, "http://192.168.1.10:47823");
        assert_eq!(pairing.remote_url.as_deref(), Some("http://8.8.4.4:51234"));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn begin_sync_keeps_a_working_pairing_when_another_pc_fails() {
        let dir = temp_dir("begin-keep");
        let db =
            Database::open_at_with_playlists(dir.join("appdata"), dir.join("playlists")).unwrap();
        save_pairing(&db, "http://192.168.1.10:47823", Some("tok-a")).unwrap();
        begin_sync(&db, "http://192.168.1.20:47823", Some("tok-b")).unwrap();
        let pairing = load_pairing(&db).unwrap().unwrap();
        assert_eq!(pairing.url, "http://192.168.1.10:47823");
        assert_eq!(pairing.token, "tok-a");
        assert!(!pairing.pending_sync);

        begin_sync(&db, "http://192.168.1.20:47823", Some("tok-a")).unwrap();
        let pairing = load_pairing(&db).unwrap().unwrap();
        assert_eq!(pairing.url, "http://192.168.1.10:47823");
        assert!(pairing.pending_sync);
        let _ = fs::remove_dir_all(dir);
    }

    fn open_db(dir: &Path) -> Database {
        Database::open_at_with_playlists(dir.join("appdata"), dir.join("playlists")).unwrap()
    }

    #[test]
    fn finish_sync_promotes_staged_candidate_only_on_success() {
        let dir = temp_dir("candidate-success");
        let db = open_db(&dir);
        save_pairing(&db, "http://192.168.1.10:47823", Some("tok-a")).unwrap();
        begin_sync(&db, "ciacco-sync://192.168.1.20:47823?token=tok-b", None).unwrap();
        assert_eq!(load_candidate(&db).unwrap().unwrap().token, "tok-b");
        assert_eq!(load_pairing(&db).unwrap().unwrap().token, "tok-a");

        finish_sync(&db, true, false).unwrap();
        let active = load_pairing(&db).unwrap().unwrap();
        assert_eq!(active.url, "http://192.168.1.20:47823");
        assert_eq!(active.token, "tok-b");
        assert!(!active.pending_sync);
        assert_eq!(load_candidate(&db).unwrap(), None);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn finish_sync_discards_candidate_on_failure_or_cancel() {
        for cancelled in [false, true] {
            let dir = temp_dir(if cancelled {
                "candidate-cancel"
            } else {
                "candidate-fail"
            });
            let db = open_db(&dir);
            save_pairing(&db, "http://192.168.1.10:47823", Some("tok-a")).unwrap();
            begin_sync(&db, "http://192.168.1.20:47823", Some("tok-b")).unwrap();
            assert_eq!(load_candidate(&db).unwrap().unwrap().token, "tok-b");

            finish_sync(&db, false, cancelled).unwrap();
            let active = load_pairing(&db).unwrap().unwrap();
            assert_eq!(active.url, "http://192.168.1.10:47823");
            assert_eq!(active.token, "tok-a");
            assert!(!active.pending_sync);
            assert_eq!(load_candidate(&db).unwrap(), None);
            let _ = fs::remove_dir_all(dir);
        }
    }

    #[test]
    fn pending_active_pairing_clears_on_cancel_but_keeps_pending_on_failure() {
        let dir = temp_dir("pending-active");
        let db = open_db(&dir);
        save_pairing(&db, "http://192.168.1.10:47823", Some("tok-a")).unwrap();
        begin_sync(&db, "http://192.168.1.10:47823", Some("tok-a")).unwrap();
        assert!(load_pairing(&db).unwrap().unwrap().pending_sync);

        finish_sync(&db, false, false).unwrap();
        assert!(load_pairing(&db).unwrap().unwrap().pending_sync);
        finish_sync(&db, true, false).unwrap();
        assert!(!load_pairing(&db).unwrap().unwrap().pending_sync);

        begin_sync(&db, "http://192.168.1.10:47823", Some("tok-a")).unwrap();
        assert!(load_pairing(&db).unwrap().unwrap().pending_sync);
        finish_sync(&db, false, true).unwrap();
        assert!(!load_pairing(&db).unwrap().unwrap().pending_sync);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn concurrent_failed_syncs_never_corrupt_active_pairing() {
        let dir = temp_dir("candidate-concurrent");
        let db = open_db(&dir);
        save_pairing(&db, "http://192.168.1.10:47823", Some("tok-a")).unwrap();
        let mut handles = Vec::new();
        for i in 0..4 {
            let db = db.clone();
            handles.push(std::thread::spawn(move || {
                for round in 0..10 {
                    let token = format!("tok-b{i}-{round}");
                    begin_sync(&db, "http://192.168.1.20:47823", Some(&token)).unwrap();
                    finish_sync(&db, false, round % 2 == 0).unwrap();
                }
            }));
        }
        for handle in handles {
            handle.join().unwrap();
        }
        let active = load_pairing(&db).unwrap().unwrap();
        assert_eq!(active.url, "http://192.168.1.10:47823");
        assert_eq!(active.token, "tok-a");
        assert!(!active.pending_sync);
        assert_eq!(load_candidate(&db).unwrap(), None);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn lan_url_accepts_mdns_names_case_insensitively_and_rejects_bare_local() {
        assert!(is_lan_url("http://pc.local:47823"));
        assert!(is_lan_url("http://MyPC.LOCAL:47823"));
        assert!(is_lan_url("http://192.168.1.20:47823"));
        for url in [
            "http://.local:47823",
            "http://..local:47823",
            "http://evil-local:47823",
            "http://example.com:47823",
            "http://8.8.8.8:47823",
        ] {
            assert!(!is_lan_url(url), "{url} must be rejected");
        }
    }

    #[test]
    fn save_resolved_pairing_replaces_active_and_clears_candidate() {
        let dir = temp_dir("save-resolved");
        let db = open_db(&dir);
        save_pairing(&db, "http://192.168.1.10:47823", Some("tok-a")).unwrap();
        begin_sync(&db, "http://192.168.1.20:47823", Some("tok-b")).unwrap();
        assert!(load_candidate(&db).unwrap().is_some());

        let verified = SyncPairing {
            url: "http://192.168.1.30:47823".into(),
            token: "tok-c".into(),
            remote_url: Some("http://203.0.113.7:47823".into()),
            pending_sync: true,
        };
        let saved = save_resolved_pairing(&db, &verified).unwrap();
        assert!(!saved.pending_sync);
        assert_eq!(load_pairing(&db).unwrap().unwrap(), saved);
        assert_eq!(load_candidate(&db).unwrap(), None);
        assert!(save_resolved_pairing(
            &db,
            &SyncPairing {
                url: String::new(),
                token: "tok".into(),
                remote_url: None,
                pending_sync: false,
            }
        )
        .is_err());
        let _ = fs::remove_dir_all(dir);
    }
}
