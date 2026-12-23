//! LAN Sync client: pairs with PC server, diffs mirror root, downloads with
//! resumable HTTP Range, confines deletes inside mirror root, rewrites `.m3u8`
//! playlists, triggers incremental indexing, and applies stats atomically.

use std::collections::{HashMap, HashSet};
use std::fs::{self, OpenOptions};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use reqwest::header::{AUTHORIZATION, CONTENT_RANGE, RANGE};
use reqwest::StatusCode;
use serde::{Deserialize, Serialize};
use walkdir::WalkDir;

use crate::contracts::EventSink;
use crate::db::indexer::is_supported_audio_file;
pub(crate) use crate::db::schema::canonicalize_clean;
use crate::db::schema::is_path_under_folder;
use crate::db::{default_music_dir, Database, Indexer};
use crate::http_util::body_limited;
use crate::integrations::encode_url_segment;
use crate::integrations::lyrics::MAX_LRC_BYTES;
use crate::models::{SyncNowPlaying, SyncProfile, SyncProgress, SyncResult, SyncTrackStats};
use crate::sync::manifest::{
    compute_full_sha256, compute_partial_sha256, SyncLyricsEntry, SyncManifest, SyncPlaylistEntry,
    SyncTrackEntry, SERVED_SHA256_PARTIAL_HEADER,
};
use crate::sync::server::DelegateResult;
use crate::sync::{
    decode_url_component, emit_sync_progress, is_safe_rel_path, SYNC_PROTOCOL_VERSION,
};

const SYNC_INDEX_FILE: &str = ".ciacco-sync-index.json";
const PROGRESS_EMIT_INTERVAL: Duration = Duration::from_millis(120);
const MAX_MANIFEST_BYTES: usize = 64 * 1024 * 1024;
/// Small status/ack JSON bodies from the PC (now playing, WAN advertisement).
const MAX_SYNC_JSON_BYTES: usize = 1024 * 1024;
/// Hard ceiling for one mirrored audio file, even when a manifest omits sizes.
const MAX_SYNC_TRACK_BYTES: u64 = 4 * 1024 * 1024 * 1024;
static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct LocalSyncIndex {
    entries: HashMap<String, CachedMirrorFile>,
    #[serde(default)]
    lyrics: HashMap<String, CachedLyricsFile>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CachedMirrorFile {
    profile: SyncProfile,
    source_sha256_partial: String,
    #[serde(default)]
    local_sha256_partial: Option<String>,
    local_size: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CachedLyricsFile {
    sha256: String,
    local_size: u64,
}

/// Parses `ciacco-sync://host:port?token=...`, `http(s)://host:port?token=...`,
/// or `host:port[?token=...]` together with an optional explicit token override.
pub fn parse_pairing_input(
    pairing_url: &str,
    token_override: Option<&str>,
) -> Result<(String, String), String> {
    let trimmed = pairing_url.trim();
    if trimmed.is_empty() {
        return Err("Pairing URL cannot be empty".to_string());
    }
    if trimmed.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err("Pairing URL contains invalid whitespace or control characters".to_string());
    }

    let (scheme, rest) = if let Some(after) = trimmed.strip_prefix("ciacco-sync://") {
        ("http", after)
    } else if let Some(after) = trimmed.strip_prefix("http://") {
        ("http", after)
    } else if let Some(after) = trimmed.strip_prefix("https://") {
        ("https", after)
    } else if trimmed.contains("://") {
        return Err("Unsupported pairing URL scheme".to_string());
    } else {
        ("http", trimmed)
    };

    let (authority_and_path, query) = match rest.split_once('?') {
        Some((left, q)) => (left, q),
        None => (rest, ""),
    };

    let authority = authority_and_path.trim_end_matches('/');
    if authority.is_empty() || authority.contains('/') {
        return Err(format!("Invalid host/port in pairing URL: {trimmed}"));
    }

    let query_version = query.split('&').find_map(|pair| {
        let (k, v) = pair.split_once('=')?;
        (k == "v").then_some(v)
    });
    if let Some(raw_version) = query_version {
        let version: u32 = raw_version
            .trim()
            .parse()
            .map_err(|_| "Invalid LAN sync protocol version in pairing URL".to_string())?;
        if version < SYNC_PROTOCOL_VERSION {
            return Err(format!(
                "The PC uses an older Ciacco (LAN sync protocol v{version}); update it to v{SYNC_PROTOCOL_VERSION} or newer"
            ));
        }
    }

    let query_token = query.split('&').find_map(|pair| {
        let (k, v) = pair.split_once('=')?;
        (k == "token")
            .then(|| decode_url_component(v))
            .transpose()
            .ok()
            .flatten()
    });

    let token = token_override
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
        .or_else(|| query_token.filter(|s| !s.trim().is_empty()))
        .ok_or_else(|| "Missing pairing token".to_string())?;

    Ok((format!("{scheme}://{authority}"), token))
}

/// Polls the paired PC's live playback for the ecosystem indicator. Returns
/// `None` when there is no saved pairing or the PC is unreachable.
pub async fn fetch_remote_now_playing(db: &Database) -> Option<SyncNowPlaying> {
    let pairing = crate::sync::pairing_store::load_pairing(db)
        .ok()
        .flatten()?;
    let client = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_millis(1200))
        .timeout(Duration::from_millis(2500))
        .build()
        .ok()?;
    for base in pairing_bases(&pairing) {
        let Ok(resp) = client
            .get(format!("{}/now-playing", base.trim_end_matches('/')))
            .header(AUTHORIZATION, format!("Bearer {}", pairing.token))
            .header("x-ciacco-sync-version", SYNC_PROTOCOL_VERSION.to_string())
            .send()
            .await
        else {
            continue;
        };
        if !resp.status().is_success() {
            continue;
        }
        let Some(body) = body_limited(resp, MAX_SYNC_JSON_BYTES).await else {
            continue;
        };
        if let Ok(now_playing) = serde_json::from_slice::<SyncNowPlaying>(&body) {
            return Some(now_playing);
        }
    }
    None
}

pub(crate) fn is_lan_endpoint(base: &str) -> bool {
    let Ok(url) = reqwest::Url::parse(base) else {
        return false;
    };
    if !matches!(url.scheme(), "http" | "https")
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return false;
    }
    url.host_str().is_some_and(crate::sync::is_lan_host)
}

/// Legacy stored endpoints do not enable WAN connections in the LAN client.
fn pairing_bases(pairing: &crate::sync::pairing_store::SyncPairing) -> Vec<String> {
    let mut bases = if is_lan_endpoint(&pairing.url) {
        vec![pairing.url.clone()]
    } else {
        vec![]
    };
    if let Some(remote) = pairing
        .remote_url
        .as_deref()
        .map(str::trim)
        .filter(|remote| *remote != pairing.url && is_lan_endpoint(remote))
    {
        bases.push(remote.to_string());
    }
    bases
}

async fn post_paired_json(
    db: &Database,
    endpoint: &str,
    payload: &serde_json::Value,
) -> Result<Vec<u8>, String> {
    let pairing = crate::sync::pairing_store::load_pairing(db)?
        .ok_or_else(|| "No paired PC is configured".to_string())?;
    let client = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(4))
        .timeout(Duration::from_secs(8))
        .build()
        .map_err(|e| format!("Failed creating sync HTTP client: {e}"))?;
    let body = serde_json::to_vec(payload)
        .map_err(|e| format!("Failed serializing request payload: {e}"))?;

    let mut last_error = "Could not reach paired host".to_string();
    for base in pairing_bases(&pairing) {
        let url = format!("{}{}", base.trim_end_matches('/'), endpoint);
        match client
            .post(&url)
            .header(AUTHORIZATION, format!("Bearer {}", pairing.token))
            .header("x-ciacco-sync-version", SYNC_PROTOCOL_VERSION.to_string())
            .header("content-type", "application/json")
            .body(body.clone())
            .send()
            .await
        {
            Ok(mut resp) if resp.status().is_success() => {
                let mut bytes = Vec::new();
                while let Some(chunk) = resp.chunk().await.map_err(|e| e.to_string())? {
                    if bytes.len() + chunk.len() > 4 * MAX_LRC_BYTES as usize {
                        return Err("Sync response too large".into());
                    }
                    bytes.extend_from_slice(&chunk);
                }
                return Ok(bytes);
            }
            Ok(resp) => {
                last_error = format!("Paired host returned HTTP {} for {endpoint}", resp.status())
            }
            Err(err) => last_error = format!("Could not reach paired host: {err}"),
        }
    }
    Err(last_error)
}

/// Verifies a pairing against the PC (`GET /server-info`) before saving it, so
/// a mistyped token or an unreachable IP never replaces a working pairing.
pub async fn pair_and_save(
    db: &Database,
    pairing_url: &str,
    token: Option<&str>,
) -> Result<crate::sync::pairing_store::SyncPairing, String> {
    let candidate = crate::sync::pairing_store::resolve_pairing_candidate(db, pairing_url, token)?;
    let bases = pairing_bases(&candidate);
    if bases.is_empty() {
        return Err(
            "La dirección de emparejamiento debe estar en la red local (IP privada o .local)."
                .into(),
        );
    }
    let client = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(4))
        .timeout(Duration::from_secs(8))
        .build()
        .map_err(|e| format!("Failed creating pairing HTTP client: {e}"))?;
    let mut last_error = "Could not reach the PC to verify the pairing".to_string();
    for base in bases {
        let url = format!("{}/server-info", base.trim_end_matches('/'));
        match client
            .get(&url)
            .header(AUTHORIZATION, format!("Bearer {}", candidate.token))
            .header("x-ciacco-sync-version", SYNC_PROTOCOL_VERSION.to_string())
            .send()
            .await
        {
            Ok(resp) if resp.status().is_success() => {
                let Some(body) = body_limited(resp, MAX_SYNC_JSON_BYTES).await else {
                    last_error = "The PC returned an invalid pairing response".into();
                    continue;
                };
                let Ok(info) = serde_json::from_slice::<serde_json::Value>(&body) else {
                    last_error = "The PC returned an invalid pairing response".into();
                    continue;
                };
                let version = info.get("version").and_then(|v| v.as_u64()).unwrap_or(0);
                if version >= SYNC_PROTOCOL_VERSION as u64 {
                    // Re-pairing with the same token turns a new LAN IP into a
                    // secondary base; save whichever base actually answered as
                    // primary so later syncs (which have no POST fallback) hit it.
                    let verified = if base == candidate.url {
                        candidate.clone()
                    } else {
                        crate::sync::pairing_store::SyncPairing {
                            url: base.clone(),
                            token: candidate.token.clone(),
                            remote_url: Some(candidate.url.clone()),
                            pending_sync: false,
                        }
                    };
                    return crate::sync::pairing_store::save_resolved_pairing(db, &verified);
                }
                last_error = format!(
                    "The PC uses an older Ciacco (LAN sync protocol v{version}); update it to v{SYNC_PROTOCOL_VERSION} or newer"
                );
            }
            Ok(resp) if resp.status() == StatusCode::UNAUTHORIZED => {
                last_error =
                    "El token de emparejamiento no coincide con el del PC (HTTP 401)".into();
            }
            Ok(resp) => {
                last_error = format!("The PC responded HTTP {} while pairing", resp.status());
            }
            Err(err) => last_error = format!("Could not reach the PC to verify the pairing: {err}"),
        }
    }
    Err(last_error)
}

/// Sends an authenticated transport command to the paired PC on the local network.
pub async fn send_remote_control(
    db: &Database,
    action: &str,
    position_ms: Option<u64>,
    volume: Option<f32>,
    serve_rel_path: Option<&str>,
) -> Result<(), String> {
    let payload = serde_json::json!({
        "action": action,
        "positionMs": position_ms,
        "volume": volume,
        "serveRelPath": serve_rel_path,
    });
    post_paired_json(db, "/control", &payload).await?;
    Ok(())
}

/// Delegates an `"align"` or `"mood"` job to the paired desktop host.
pub async fn delegate_remote_job(
    db: &Database,
    kind: &str,
    audio_hash: &str,
    track_title: Option<&str>,
) -> Result<String, String> {
    let payload = serde_json::json!({
        "kind": kind,
        "audioHash": audio_hash,
        "trackTitle": track_title,
    });
    let bytes = post_paired_json(db, "/jobs/delegate", &payload).await?;
    let parsed: serde_json::Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    parsed
        .get("jobId")
        .and_then(|v| v.as_str())
        .filter(|id| !id.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| "Missing job ID".into())
}

pub(super) async fn fetch_delegate_result(
    db: &Database,
    id: &str,
) -> Result<DelegateResult, String> {
    let bytes = post_paired_json(db, "/jobs/result", &serde_json::json!(id)).await?;
    serde_json::from_slice(&bytes).map_err(|e| e.to_string())
}

/// Wait for the paired PC and import into the local database, never a user sidecar.
pub async fn delegate_track_and_import(
    db: &Database,
    kind: &str,
    track_id: i64,
    cancel: &AtomicBool,
) -> Result<String, String> {
    let track = db
        .get_track_by_id(track_id)
        .map_err(|e| e.to_string())?
        .ok_or("Missing track")?;
    let hash = db
        .get_audio_hash(track_id)
        .map_err(|e| e.to_string())?
        .ok_or("Missing audio hash")?;
    let remote = mirror_relative_path(db, &track.path)
        .map(|rel| format!("mirror:{rel}"))
        .unwrap_or_else(|_| hash.clone());
    let id = delegate_remote_job(db, kind, &remote, None).await?;
    let started = Instant::now();
    let result = loop {
        if cancel.load(Ordering::SeqCst) {
            return Err("Delegation cancelled".into());
        }
        if started.elapsed() >= Duration::from_secs(30 * 60) {
            return Err("Delegation timed out".into());
        }
        tokio::time::sleep(Duration::from_secs(2)).await;
        let polled = match fetch_delegate_result(db, &id).await {
            Ok(result) => result,
            Err(err) => {
                // One transient network error must not abandon a running job.
                log::warn!("[SyncClient] Delegate poll failed, retrying: {err}");
                continue;
            }
        };
        match polled {
            DelegateResult::Pending => continue,
            DelegateResult::Failed => return Err("Desktop job failed".into()),
            result => break result,
        }
    };
    if db
        .get_audio_hash(track_id)
        .map_err(|e| e.to_string())?
        .as_ref()
        != Some(&hash)
    {
        return Err("Track changed while waiting".into());
    }
    match result {
        DelegateResult::Align(lrc)
            if kind == "align"
                && lrc.len() as u64 <= MAX_LRC_BYTES
                && !crate::integrations::lyrics::parse_lrc(&lrc).is_empty() =>
        {
            db.save_app_lyrics(&hash, &track.path, &lrc, "ciacco")
                .map_err(|e| e.to_string())?;
            db.set_has_lyrics(track_id, true)
                .map_err(|e| e.to_string())?;
        }
        DelegateResult::Mood(mut analysis)
            if kind == "mood"
                && (analysis.clap_embedding.is_empty()
                    || analysis.clap_embedding.len() == crate::ml::clap::CLAP_EMBED_DIM) =>
        {
            let meta = fs::metadata(&track.path).map_err(|e| e.to_string())?;
            analysis.file_size = meta.len() as i64;
            analysis.file_mtime = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_millis() as i64)
                .unwrap_or(0);
            analysis.audio_hash = hash;
            analysis.track_path = track.path;
            db.save_track_analysis(&analysis)
                .map_err(|e| e.to_string())?;
        }
        _ => return Err("Invalid delegated result".into()),
    }
    Ok(id)
}

/// Plays one track of the local mirror on the paired PC. The server resolves the
/// mirror-relative path against its own manifest before touching anything.
pub async fn play_track_on_remote(db: &Database, track_path: &str) -> Result<(), String> {
    let rel = mirror_relative_path(db, track_path)?;
    send_remote_control(db, "play-track", None, None, Some(&rel)).await
}

fn mirror_relative_path(db: &Database, track_path: &str) -> Result<String, String> {
    let mirror_root = canonicalize_clean(&mirror_path(db, None)).map_err(|e| e.to_string())?;
    let track = canonicalize_clean(Path::new(track_path))
        .map_err(|e| format!("Failed resolving track path: {e}"))?;
    let rel = track
        .strip_prefix(&mirror_root)
        .map_err(|_| "Track is outside the sync mirror folder".to_string())?;
    let rel = rel
        .components()
        .map(|part| part.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/");
    if !is_safe_rel_path(&rel) {
        return Err("Invalid sync relative path".to_string());
    }
    Ok(rel)
}

fn mirror_path(db: &Database, target_dir: Option<&str>) -> PathBuf {
    if let Some(dir) = target_dir.map(str::trim).filter(|s| !s.is_empty()) {
        PathBuf::from(dir)
    } else if cfg!(target_os = "android") {
        // Scoped storage keeps /storage/emulated/0/Music read-only for the app,
        // so the Android mirror lives in app-private storage.
        db.app_data_dir().join("Sync")
    } else if let Some(music) = default_music_dir() {
        music.join("Ciacco").join("Sync")
    } else {
        db.app_data_dir().join("Sync")
    }
}

/// Resolves the mirror directory (`<Music>/Ciacco/Sync` by default or explicit `target_dir`).
pub fn resolve_mirror_root(db: &Database, target_dir: Option<&str>) -> Result<PathBuf, String> {
    let raw = mirror_path(db, target_dir);
    fs::create_dir_all(&raw)
        .map_err(|e| format!("Failed creating sync mirror folder {}: {e}", raw.display()))?;
    canonicalize_clean(&raw)
        .map_err(|e| format!("Failed resolving sync mirror folder {}: {e}", raw.display()))
}

/// Confines a manifest relative path strictly inside `mirror_root_canon`, rejecting
/// traversal segments and any intermediate symlinks pointing outside `mirror_root_canon`.
pub fn resolve_confined_mirror_path(
    mirror_root_canon: &Path,
    rel: &str,
) -> Result<PathBuf, String> {
    if !is_safe_rel_path(rel) {
        return Err(format!("Unsafe relative path rejected: {rel}"));
    }
    let mut cur = mirror_root_canon.to_path_buf();
    for seg in rel.split('/') {
        cur.push(seg);
        if let Ok(meta) = fs::symlink_metadata(&cur) {
            if meta.file_type().is_symlink() {
                let target_canon = canonicalize_clean(&cur).map_err(|e| {
                    format!(
                        "Failed resolving symlink inside mirror {}: {e}",
                        cur.display()
                    )
                })?;
                if !target_canon.starts_with(mirror_root_canon) {
                    return Err(format!(
                        "Refusing symlink escaping mirror root: {}",
                        cur.display()
                    ));
                }
            }
        }
    }
    Ok(cur)
}

/// Deletes `candidate` only if its canonical path resides strictly inside `mirror_root_canon`.
pub fn delete_confined_file(mirror_root_canon: &Path, candidate: &Path) -> Result<bool, String> {
    if !candidate.exists() && fs::symlink_metadata(candidate).is_err() {
        return Ok(false);
    }
    let meta = fs::symlink_metadata(candidate)
        .map_err(|e| format!("Failed stating {}: {e}", candidate.display()))?;
    if meta.file_type().is_symlink() {
        return Err(format!(
            "Refusing to delete symlink inside mirror: {}",
            candidate.display()
        ));
    }
    let canon = canonicalize_clean(candidate)
        .map_err(|e| format!("Failed canonicalizing {}: {e}", candidate.display()))?;
    if canon == mirror_root_canon || !canon.starts_with(mirror_root_canon) {
        return Err(format!(
            "Refusing to delete path outside mirror root: {}",
            candidate.display()
        ));
    }
    fs::remove_file(&canon).map_err(|e| {
        format!(
            "Failed deleting removed mirror track {}: {e}",
            canon.display()
        )
    })?;
    Ok(true)
}

/// Deletes audio files under `mirror_root_canon` that are not in `expected_paths`,
/// refusing any file outside `mirror_root_canon`.
pub fn prune_removed_mirror_tracks(
    mirror_root_canon: &Path,
    expected_paths: &HashSet<PathBuf>,
) -> Result<usize, String> {
    let mut candidates = Vec::new();
    for entry in WalkDir::new(mirror_root_canon)
        .follow_links(false)
        .into_iter()
        .filter_map(Result::ok)
    {
        if !entry.file_type().is_file() {
            continue;
        }
        let path = entry.path();
        if !is_supported_audio_file(path) {
            continue;
        }
        if !expected_paths.contains(path) {
            candidates.push(path.to_path_buf());
        }
    }

    let mut deleted = 0usize;
    for candidate in candidates {
        if delete_confined_file(mirror_root_canon, &candidate)? {
            deleted += 1;
        }
    }

    prune_empty_subdirs(mirror_root_canon);
    Ok(deleted)
}

fn prune_empty_subdirs(mirror_root_canon: &Path) {
    let mut dirs: Vec<PathBuf> = WalkDir::new(mirror_root_canon)
        .follow_links(false)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_dir() && e.path() != mirror_root_canon)
        .map(|e| e.path().to_path_buf())
        .collect();
    dirs.sort_by_key(|d| std::cmp::Reverse(d.components().count()));
    for dir in dirs {
        if let Ok(mut rd) = fs::read_dir(&dir) {
            if rd.next().is_none() {
                let _ = fs::remove_dir(&dir);
            }
        }
    }
}

const SYNCED_PLAYLISTS_MARKER: &str = ".ciacco-sync-playlists.json";

/// Which files this client owns in the phone's custom-playlist directory, keyed
/// by the PC playlist file name. Ownership lets a sync rewrite and prune its
/// own copies without ever touching playlists the user created on the phone.
#[derive(Debug, Default, Serialize, Deserialize)]
struct SyncedPlaylistMarker {
    #[serde(default)]
    files: HashMap<String, String>,
}

fn load_synced_playlist_marker(path: &Path) -> SyncedPlaylistMarker {
    let Ok(bytes) = fs::read(path) else {
        return SyncedPlaylistMarker::default();
    };
    match serde_json::from_slice(&bytes) {
        Ok(marker) => marker,
        Err(err) => {
            log::warn!("[SyncClient] Ignoring invalid playlist ownership marker: {err}");
            SyncedPlaylistMarker::default()
        }
    }
}

fn save_synced_playlist_marker(path: &Path, marker: &SyncedPlaylistMarker) -> Result<(), String> {
    let seq = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let tmp = path.with_file_name(format!(
        "{SYNCED_PLAYLISTS_MARKER}.{}.{seq}.tmp",
        std::process::id()
    ));
    let bytes = serde_json::to_vec(marker)
        .map_err(|e| format!("Failed serializing playlist ownership: {e}"))?;
    fs::write(&tmp, bytes).map_err(|e| format!("Failed writing playlist ownership: {e}"))?;
    if let Err(err) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(format!("Failed committing playlist ownership: {err}"));
    }
    Ok(())
}

fn synced_playlist_dest(
    dir: &Path,
    safe_name: &str,
    marker: &SyncedPlaylistMarker,
    reserved: &HashSet<String>,
    key: &str,
) -> PathBuf {
    if let Some(owned) = marker.files.get(key) {
        return dir.join(owned);
    }
    // A missing mirror file may still be reserved by a different source key.
    let available = |name: &str| {
        let key = path_comparison_key(Path::new(name));
        !reserved.contains(&key) && !dir.join(name).exists()
    };
    let candidate = dir.join(safe_name);
    if available(safe_name) {
        return candidate;
    }
    // Never overwrite a phone-created playlist (or another sync entry): keep
    // both and make the synced copy explicit.
    let stem = safe_name.strip_suffix(".m3u8").unwrap_or(safe_name);
    let mut n = 1usize;
    loop {
        let name = if n == 1 {
            format!("{stem} (PC).m3u8")
        } else {
            format!("{stem} (PC {n}).m3u8")
        };
        let candidate = dir.join(&name);
        if available(&name) {
            return candidate;
        }
        n += 1;
    }
}

fn remove_owned_playlist(dir: &Path, file: &str) {
    let rel = Path::new(file);
    if rel.components().count() != 1 {
        return;
    }
    let path = dir.join(rel);
    if path.is_file() {
        if let Err(err) = fs::remove_file(&path) {
            log::warn!(
                "[SyncClient] Failed removing synced playlist {}: {err}",
                path.display()
            );
        }
    }
}

/// Rewrites `.m3u8` manifests into `playlists_dest_dir` pointing to local files under
/// `mirror_root_canon`, preserving `#EXTM3U`, comments, and `#EXTINF` lines.
pub fn apply_synced_playlists(
    playlists: &[SyncPlaylistEntry],
    playlists_dest_dir: &Path,
    mirror_root_canon: &Path,
) -> Result<usize, String> {
    let marker_path = playlists_dest_dir.join(SYNCED_PLAYLISTS_MARKER);
    if playlists.is_empty() {
        if !playlists_dest_dir.is_dir() {
            return Ok(0);
        }
        // The PC no longer has playlists: remove only the copies this client made.
        let mut marker = load_synced_playlist_marker(&marker_path);
        if !marker.files.is_empty() {
            for file in marker.files.values() {
                remove_owned_playlist(playlists_dest_dir, file);
            }
            marker.files.clear();
            save_synced_playlist_marker(&marker_path, &marker)?;
        }
        return Ok(0);
    }
    fs::create_dir_all(playlists_dest_dir).map_err(|e| {
        format!(
            "Failed creating playlists dir {}: {e}",
            playlists_dest_dir.display()
        )
    })?;

    let mut marker = load_synced_playlist_marker(&marker_path);
    // A pre-upgrade server could emit Mix.m3u and Mix.m3u8 with the exact same
    // key. They cannot be disambiguated here: leave both mirror and marker alone.
    let mut incoming = HashSet::with_capacity(playlists.len());
    if !playlists
        .iter()
        .all(|pl| incoming.insert(pl.file_name.as_str()))
    {
        return Err("Repeated playlist source identifier; keeping existing playlists. Update the sync server.".into());
    }

    // Older senders advertised a sole .m3u as .m3u8. Transfer that ownership
    // in memory only when the old key is absent and there is exactly one heir.
    let mut aliases: HashMap<String, Option<&str>> = HashMap::new();
    for entry in playlists {
        let source = Path::new(&entry.file_name);
        if !source
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("m3u"))
        {
            continue;
        }
        if let Some(stem) = source.file_stem().and_then(|s| s.to_str()) {
            aliases
                .entry(format!("{stem}.m3u8"))
                .and_modify(|candidate| *candidate = None)
                .or_insert(Some(entry.file_name.as_str()));
        }
    }
    for (old, key) in aliases {
        let Some(key) = key else { continue };
        if !incoming.contains(old.as_str()) && !marker.files.contains_key(key) {
            if let Some(owned) = marker.files.remove(&old) {
                marker.files.insert(key.to_owned(), owned);
            }
        }
    }

    let reserved: HashSet<_> = marker
        .files
        .values()
        .map(|f| path_comparison_key(Path::new(f)))
        .collect();
    let mut next_files: HashMap<String, String> = HashMap::with_capacity(playlists.len());
    let mut applied = 0usize;
    for entry in playlists {
        let safe_name = sanitize_playlist_filename(&entry.file_name, &entry.name);
        let dest = synced_playlist_dest(
            playlists_dest_dir,
            &safe_name,
            &marker,
            &reserved,
            &entry.file_name,
        );
        let mut out_lines = Vec::new();
        let mut pending_extinf: Vec<String> = Vec::new();

        for raw_line in entry.content.lines() {
            let line = raw_line.trim().trim_start_matches('\u{feff}');
            if line.is_empty() {
                continue;
            }
            if let Some(comment) = line.strip_prefix('#') {
                if comment.to_ascii_uppercase().starts_with("EXTINF") {
                    pending_extinf.push(line.to_string());
                } else {
                    out_lines.push(line.to_string());
                }
                continue;
            }

            match resolve_confined_mirror_path(mirror_root_canon, line) {
                Ok(local_path) => {
                    out_lines.append(&mut pending_extinf);
                    out_lines.push(local_path.to_string_lossy().into_owned());
                }
                Err(err) => {
                    log::warn!("[SyncClient] Skipping unsafe playlist entry '{line}': {err}");
                    pending_extinf.clear();
                }
            }
        }

        let mut content = out_lines.join("\n");
        content.push('\n');

        let seq = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let tmp = playlists_dest_dir.join(format!("{safe_name}.{seq}.tmp"));
        fs::write(&tmp, content.as_bytes())
            .map_err(|e| format!("Failed writing temp playlist {}: {e}", tmp.display()))?;
        if let Err(err) = fs::rename(&tmp, &dest) {
            let _ = fs::remove_file(&tmp);
            return Err(format!(
                "Failed finalizing playlist {}: {err}",
                dest.display()
            ));
        }
        if let Some(file_name) = dest.file_name().and_then(|name| name.to_str()) {
            next_files.insert(entry.file_name.clone(), file_name.to_string());
        }
        applied += 1;
    }

    // Playlists deleted on the PC: drop the copies this client owns.
    for (key, file) in &marker.files {
        if !next_files.contains_key(key) {
            remove_owned_playlist(playlists_dest_dir, file);
        }
    }
    marker.files = next_files;
    save_synced_playlist_marker(&marker_path, &marker)?;

    Ok(applied)
}

fn sanitize_playlist_filename(file_name: &str, fallback_name: &str) -> String {
    let raw = Path::new(file_name)
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(fallback_name);
    let mut clean: String = raw
        .trim()
        .chars()
        .map(|ch| {
            if ch.is_control() || matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
            {
                '-'
            } else {
                ch
            }
        })
        .collect();
    while clean.ends_with('.') || clean.ends_with(' ') {
        clean.pop();
    }
    if clean.is_empty() || clean == "." || clean == ".." {
        clean = "Synced Playlist".to_string();
    }
    format!("{clean}.m3u8")
}

/// Runs a full LAN sync from `pairing_url` into `target_dir` (or `<Music>/Ciacco/Sync`),
/// emitting `CoreEvent::SyncProgress` events to `events`.
pub async fn run_lan_sync_client(
    db: Database,
    indexer: &Indexer,
    events: Arc<dyn EventSink>,
    pairing_url: String,
    token: Option<String>,
    target_dir: Option<String>,
    cancel_flag: Arc<AtomicBool>,
) -> Result<SyncResult, String> {
    sync_with_settings(
        db,
        indexer,
        events,
        pairing_url,
        token,
        target_dir,
        cancel_flag,
        None,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub(crate) async fn sync_with_settings(
    db: Database,
    indexer: &Indexer,
    events: Arc<dyn EventSink>,
    pairing_url: String,
    token: Option<String>,
    target_dir: Option<String>,
    cancel_flag: Arc<AtomicBool>,
    settings: Option<&crate::settings::SettingsStore>,
) -> Result<SyncResult, String> {
    let (base, _) = parse_pairing_input(&pairing_url, token.as_deref())?;
    if !is_lan_endpoint(&base) {
        return Err(
            "La sincronización de esta versión requiere una dirección IP privada o .local de la red local.".into(),
        );
    }
    let staged = match crate::sync::pairing_store::begin_sync(&db, &pairing_url, token.as_deref()) {
        Ok(()) => true,
        Err(err) => {
            log::warn!("[SyncClient] Could not persist pairing before sync: {err}");
            false
        }
    };

    let result = run_lan_sync_client_inner(
        &db,
        indexer,
        events.as_ref(),
        &pairing_url,
        token.as_deref(),
        target_dir.as_deref(),
        &cancel_flag,
        settings,
    )
    .await;

    if staged {
        let success = result.is_ok();
        if let Err(err) = crate::sync::pairing_store::finish_sync(
            &db,
            success,
            cancel_flag.load(Ordering::SeqCst),
        ) {
            log::warn!("[SyncClient] Could not finalize saved pairing: {err}");
        }
    }

    if let Err(ref err) = result {
        let stage = if cancel_flag.load(Ordering::SeqCst) {
            "cancelled"
        } else {
            "error"
        };
        emit_sync_progress(
            events.as_ref(),
            &SyncProgress {
                running: false,
                stage: stage.to_string(),
                completed_files: 0,
                total_files: 0,
                bytes_transferred: 0,
                bytes_per_sec: 0.0,
                current_file: None,
                error: Some(err.clone()),
            },
        );
    }

    result
}

#[allow(clippy::too_many_arguments)]
async fn run_lan_sync_client_inner(
    db: &Database,
    indexer: &Indexer,
    events: &dyn EventSink,
    pairing_url: &str,
    token_override: Option<&str>,
    target_dir: Option<&str>,
    cancel_flag: &AtomicBool,
    settings: Option<&crate::settings::SettingsStore>,
) -> Result<SyncResult, String> {
    check_cancelled(cancel_flag)?;
    let (mut base_url, token) = parse_pairing_input(pairing_url, token_override)?;
    let mirror_root = resolve_mirror_root(db, target_dir)?;

    emit_sync_progress(
        events,
        &SyncProgress {
            running: true,
            stage: "connecting".to_string(),
            ..Default::default()
        },
    );

    let mut default_headers = reqwest::header::HeaderMap::new();
    default_headers.insert(
        reqwest::header::HeaderName::from_static("x-ciacco-sync-version"),
        reqwest::header::HeaderValue::from_str(&SYNC_PROTOCOL_VERSION.to_string())
            .map_err(|e| format!("Failed building sync client headers: {e}"))?,
    );
    let client = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .default_headers(default_headers)
        .connect_timeout(Duration::from_secs(10))
        .read_timeout(Duration::from_secs(60))
        .build()
        .map_err(|e| format!("Failed creating HTTP client: {e}"))?;

    let send = |req: reqwest::RequestBuilder| cancellable_sync_io(cancel_flag, req.send());
    let _ = send(
        client
            .post(format!("{base_url}/sync-request"))
            .header(AUTHORIZATION, format!("Bearer {token}"))
            .header("content-type", "application/json")
            .body("{}"),
    )
    .await?; // Older peers may advertise WAN; this client stays LAN-only.

    check_cancelled(cancel_flag)?;
    let manifest_url = format!("{base_url}/manifest");
    let mut resp = match send(
        client
            .get(&manifest_url)
            .header(AUTHORIZATION, format!("Bearer {token}")),
    )
    .await?
    {
        Ok(resp) => resp,
        Err(err) => {
            let fallback = crate::sync::pairing_store::load_pairing(db)
                .ok()
                .flatten()
                .and_then(|pairing| pairing.remote_url)
                .filter(|remote| *remote != base_url && is_lan_endpoint(remote));
            match fallback {
                Some(remote) => {
                    base_url = remote;
                    send(
                        client
                            .get(format!("{base_url}/manifest"))
                            .header(AUTHORIZATION, format!("Bearer {token}")),
                    )
                    .await?
                    .map_err(|e| format!("Failed connecting to sync server {base_url}: {e}"))?
                }
                None => {
                    return Err(format!(
                        "Failed connecting to sync server {manifest_url}: {err}"
                    ))
                }
            }
        }
    };

    if !resp.status().is_success() {
        return Err(format!(
            "Sync server returned HTTP {} for /manifest",
            resp.status()
        ));
    }

    if resp
        .content_length()
        .is_some_and(|len| len > MAX_MANIFEST_BYTES as u64)
    {
        return Err(format!(
            "Sync manifest exceeds {MAX_MANIFEST_BYTES} bytes; refusing to download it"
        ));
    }
    let mut manifest_bytes: Vec<u8> = Vec::new();
    while let Some(chunk) = cancellable_sync_io(cancel_flag, resp.chunk())
        .await?
        .map_err(|e| format!("Failed reading sync manifest response: {e}"))?
    {
        if manifest_bytes.len() + chunk.len() > MAX_MANIFEST_BYTES {
            return Err(format!(
                "Sync manifest exceeds {MAX_MANIFEST_BYTES} bytes; refusing to download it"
            ));
        }
        manifest_bytes.extend_from_slice(&chunk);
    }
    let manifest: SyncManifest = serde_json::from_slice(&manifest_bytes)
        .map_err(|e| format!("Failed decoding sync manifest: {e}"))?;
    if manifest.version < SYNC_PROTOCOL_VERSION {
        return Err(format!(
            "The PC uses an older Ciacco (LAN sync protocol v{}); update it to v{SYNC_PROTOCOL_VERSION} or newer",
            manifest.version
        ));
    }

    let local_index = load_local_sync_index(&mirror_root);
    if manifest.tracks.is_empty()
        && !(local_index.entries.is_empty() && local_index.lyrics.is_empty())
    {
        return Err(
            "Server returned an empty manifest; keeping existing mirrored tracks".to_string(),
        );
    }

    check_cancelled(cancel_flag)?;

    emit_sync_progress(
        events,
        &SyncProgress {
            running: true,
            stage: "comparing".to_string(),
            total_files: manifest.tracks.len(),
            ..Default::default()
        },
    );

    let mut index_guard = SyncIndexGuard {
        mirror_root: &mirror_root,
        index: local_index,
        dirty: false,
    };
    let mut expected_paths: HashSet<PathBuf> = HashSet::with_capacity(manifest.tracks.len());
    let mut to_download: Vec<(SyncTrackEntry, PathBuf)> = Vec::new();
    let mut skipped = 0usize;

    for entry in &manifest.tracks {
        check_cancelled(cancel_flag)?;
        let dest = resolve_confined_mirror_path(&mirror_root, &entry.serve_rel_path)?;
        expected_paths.insert(dest.clone());

        if is_mirror_track_up_to_date(&dest, entry, manifest.profile, &index_guard.index) {
            // Record skipped files too: pruning only walks index entries, so an
            // entry missing here (legacy index, or first v5 sync) is never
            // deleted after the PC removes the track.
            if let Ok(meta) = fs::metadata(&dest) {
                index_guard.index.entries.insert(
                    entry.serve_rel_path.clone(),
                    CachedMirrorFile {
                        profile: manifest.profile,
                        source_sha256_partial: entry.sha256_partial.clone(),
                        local_sha256_partial: compute_partial_sha256(&dest).ok(),
                        local_size: meta.len(),
                    },
                );
                index_guard.dirty = true;
            }
            skipped += 1;
        } else {
            to_download.push((entry.clone(), dest));
        }
    }

    let audio_serve_paths: HashSet<&str> = manifest
        .tracks
        .iter()
        .map(|track| track.serve_rel_path.as_str())
        .collect();
    let mut lyrics_to_download: Vec<(SyncLyricsEntry, PathBuf)> = Vec::new();
    for entry in &manifest.lyrics {
        check_cancelled(cancel_flag)?;
        if audio_serve_paths.contains(entry.serve_rel_path.as_str()) {
            log::warn!(
                "[SyncClient] Skipping lyrics path that collides with audio: {}",
                entry.serve_rel_path
            );
            continue;
        }
        let dest = match resolve_confined_mirror_path(&mirror_root, &entry.serve_rel_path) {
            Ok(dest) => dest,
            Err(err) => {
                log::warn!(
                    "[SyncClient] Skipping unsafe lyrics path {}: {err}",
                    entry.serve_rel_path
                );
                continue;
            }
        };
        if is_mirror_lyrics_up_to_date(&dest, entry) {
            continue;
        }
        lyrics_to_download.push((entry.clone(), dest));
    }

    let total_files = to_download.len() + lyrics_to_download.len();
    let mut copied = 0usize;
    let mut bytes_transferred: u64 = 0;
    let transfer_start = Instant::now();
    let mut last_emit = Instant::now() - PROGRESS_EMIT_INTERVAL;

    for (idx, (entry, dest)) in to_download.iter_mut().enumerate() {
        check_cancelled(cancel_flag)?;
        let serve_rel_path = entry.serve_rel_path.clone();

        if last_emit.elapsed() >= PROGRESS_EMIT_INTERVAL {
            last_emit = Instant::now();
            emit_sync_progress(
                events,
                &SyncProgress {
                    running: true,
                    stage: "copying".to_string(),
                    completed_files: idx,
                    total_files,
                    bytes_transferred,
                    bytes_per_sec: calc_rate(bytes_transferred, transfer_start),
                    current_file: Some(serve_rel_path.clone()),
                    error: None,
                },
            );
        }

        let downloaded_size = download_file_resumable(
            &client,
            &base_url,
            &token,
            entry,
            dest,
            manifest.profile,
            cancel_flag,
            &mut bytes_transferred,
            |bytes_now| {
                if last_emit.elapsed() >= PROGRESS_EMIT_INTERVAL {
                    last_emit = Instant::now();
                    emit_sync_progress(
                        events,
                        &SyncProgress {
                            running: true,
                            stage: "copying".to_string(),
                            completed_files: idx,
                            total_files,
                            bytes_transferred: bytes_now,
                            bytes_per_sec: calc_rate(bytes_now, transfer_start),
                            current_file: Some(serve_rel_path.clone()),
                            error: None,
                        },
                    );
                }
            },
        )
        .await?;

        index_guard.index.entries.insert(
            entry.serve_rel_path.clone(),
            CachedMirrorFile {
                profile: manifest.profile,
                source_sha256_partial: entry.sha256_partial.clone(),
                local_sha256_partial: if manifest.profile == SyncProfile::Original {
                    None
                } else {
                    entry.served_sha256_partial.clone()
                },
                local_size: downloaded_size,
            },
        );
        index_guard.dirty = true;
        copied += 1;
        if copied.is_multiple_of(10)
            && save_local_sync_index(&mirror_root, &index_guard.index).is_ok()
        {
            index_guard.dirty = false;
        }

        emit_sync_progress(
            events,
            &SyncProgress {
                running: true,
                stage: "copying".to_string(),
                completed_files: copied,
                total_files,
                bytes_transferred,
                bytes_per_sec: calc_rate(bytes_transferred, transfer_start),
                current_file: Some(entry.serve_rel_path.clone()),
                error: None,
            },
        );
        last_emit = Instant::now();
    }

    let mut lyrics_copied = 0usize;
    for (entry, dest) in &lyrics_to_download {
        check_cancelled(cancel_flag)?;
        match download_lyrics_file(
            &client,
            &base_url,
            &token,
            entry,
            dest,
            cancel_flag,
            &mut bytes_transferred,
        )
        .await
        {
            Ok(size) => {
                index_guard.index.lyrics.insert(
                    entry.serve_rel_path.clone(),
                    CachedLyricsFile {
                        sha256: entry.sha256.clone(),
                        local_size: size,
                    },
                );
                index_guard.dirty = true;
                lyrics_copied += 1;
                if (copied + lyrics_copied).is_multiple_of(10)
                    && save_local_sync_index(&mirror_root, &index_guard.index).is_ok()
                {
                    index_guard.dirty = false;
                }
            }
            // A missing or unreadable sidecar must not abort the whole sync:
            // audio, stats and playlists still have to be applied.
            Err(_) if cancel_flag.load(Ordering::SeqCst) => return Err("Sync cancelled".into()),
            Err(err) => log::warn!(
                "[SyncClient] Skipping lyrics {}: {err}",
                entry.serve_rel_path
            ),
        }

        emit_sync_progress(
            events,
            &SyncProgress {
                running: true,
                stage: "copying".to_string(),
                completed_files: copied + lyrics_copied,
                total_files,
                bytes_transferred,
                bytes_per_sec: calc_rate(bytes_transferred, transfer_start),
                current_file: Some(entry.serve_rel_path.clone()),
                error: None,
            },
        );
    }

    let active_serve_set: HashSet<&str> = manifest
        .tracks
        .iter()
        .map(|t| t.serve_rel_path.as_str())
        .collect();
    let expected_norm: HashSet<String> = expected_paths
        .iter()
        .map(|p| path_comparison_key(p))
        .collect();

    let mut stale_paths: Vec<PathBuf> = Vec::new();
    for (tracked_rel, cached) in &index_guard.index.entries {
        check_cancelled(cancel_flag)?;
        if active_serve_set.contains(tracked_rel.as_str()) {
            continue;
        }
        let Ok(dest) = resolve_confined_mirror_path(&mirror_root, tracked_rel) else {
            continue;
        };
        // Never prune a replacement file or an old transcode of unknown identity.
        let expected_hash = if cached.profile == SyncProfile::Original {
            Some(&cached.source_sha256_partial)
        } else {
            cached.local_sha256_partial.as_ref()
        };
        if !expected_norm.contains(&path_comparison_key(&dest))
            && fs::metadata(&dest).is_ok_and(|m| m.len() == cached.local_size)
            && expected_hash
                .is_some_and(|hash| compute_partial_sha256(&dest).as_ref().ok() == Some(hash))
        {
            stale_paths.push(dest);
        }
    }
    let active_lyrics_set: HashSet<&str> = manifest
        .lyrics
        .iter()
        .map(|entry| entry.serve_rel_path.as_str())
        .collect();
    let mut stale_lyrics: Vec<PathBuf> = Vec::new();
    for (tracked_rel, cached) in index_guard.index.lyrics.iter() {
        if active_lyrics_set.contains(tracked_rel.as_str()) {
            continue;
        }
        let Ok(dest) = resolve_confined_mirror_path(&mirror_root, tracked_rel) else {
            continue;
        };
        if compute_full_sha256(&dest).ok().as_deref() == Some(cached.sha256.as_str()) {
            stale_lyrics.push(dest);
        }
    }
    // Keep the old index until pruning succeeds, so cancellation can resume safely.
    check_cancelled(cancel_flag)?;
    let mut deleted = 0usize;
    for stale in stale_paths {
        check_cancelled(cancel_flag)?;
        if delete_confined_file(&mirror_root, &stale)? {
            deleted += 1;
        }
    }
    for stale in stale_lyrics {
        check_cancelled(cancel_flag)?;
        if delete_confined_file(&mirror_root, &stale)? {
            deleted += 1;
        }
    }
    index_guard
        .index
        .entries
        .retain(|k, _| active_serve_set.contains(k.as_str()));

    index_guard
        .index
        .lyrics
        .retain(|k, _| active_lyrics_set.contains(k.as_str()));
    save_local_sync_index(&mirror_root, &index_guard.index)?;
    index_guard.dirty = false;

    prune_empty_subdirs(&mirror_root);

    check_cancelled(cancel_flag)?;
    emit_sync_progress(
        events,
        &SyncProgress {
            running: true,
            stage: "applying".to_string(),
            completed_files: copied + lyrics_copied,
            total_files,
            bytes_transferred,
            bytes_per_sec: calc_rate(bytes_transferred, transfer_start),
            current_file: None,
            error: None,
        },
    );

    let mirror_str = mirror_root.to_string_lossy().into_owned();
    let folders = db.get_folders().map_err(|e| e.to_string())?;
    let covered_by_visible_folder = folders.iter().any(|f| {
        f.show_in_collection
            && (is_path_under_folder(&mirror_str, &f.path)
                || canonicalize_clean(Path::new(&f.path))
                    .ok()
                    .is_some_and(|canon| {
                        is_path_under_folder(&mirror_str, &canon.to_string_lossy())
                    }))
    });
    if !covered_by_visible_folder {
        let matching_hidden_path = folders.iter().find_map(|f| {
            if f.show_in_collection {
                return None;
            }
            canonicalize_clean(Path::new(&f.path))
                .ok()
                .filter(|canon| canon == &mirror_root)
                .map(|_| f.path.as_str())
        });
        db.add_folder(matching_hidden_path.unwrap_or(&mirror_str))
            .map_err(|e| e.to_string())?;
    }

    let playlists_dir = db.custom_playlists_dir();
    // Serialize with playlists created/edited on the phone (also across CLI processes).
    let playlists_applied = {
        let _guard = db
            .lock_playlist_writes()
            .map_err(|e| format!("Failed locking playlist writes: {e}"))?;
        apply_synced_playlists(&manifest.playlists, &playlists_dir, &mirror_root)?
    };

    indexer.index_all(db).await.map_err(|e| e.to_string())?;

    let stats_applied = apply_manifest_stats(db, &manifest, &mirror_root).await?;
    if let (Some(store), Some(shared)) = (settings, manifest.settings) {
        store.patch(shared.patch()).map_err(|err| err.to_string())?;
    }

    emit_sync_progress(
        events,
        &SyncProgress {
            running: false,
            stage: "done".to_string(),
            completed_files: copied + lyrics_copied,
            total_files,
            bytes_transferred,
            bytes_per_sec: calc_rate(bytes_transferred, transfer_start),
            current_file: None,
            error: None,
        },
    );

    Ok(SyncResult {
        copied,
        skipped,
        deleted,
        playlists_applied,
        stats_applied,
    })
}

async fn apply_manifest_stats(
    db: &Database,
    manifest: &SyncManifest,
    mirror_root_canon: &Path,
) -> Result<usize, String> {
    if manifest.stats.is_empty() {
        return Ok(0);
    }
    let rel_to_serve: HashMap<&str, &str> = manifest
        .tracks
        .iter()
        .map(|t| (t.rel_path.as_str(), t.serve_rel_path.as_str()))
        .collect();

    let mut entries: Vec<(String, SyncTrackStats)> = Vec::with_capacity(manifest.stats.len());
    for (rel_path, stat) in &manifest.stats {
        let Some(serve_rel) = rel_to_serve.get(rel_path.as_str()) else {
            continue;
        };
        if let Ok(local_path) = resolve_confined_mirror_path(mirror_root_canon, serve_rel) {
            entries.push((local_path.to_string_lossy().into_owned(), stat.clone()));
        }
    }

    let db_clone = db.clone();
    tokio::task::spawn_blocking(move || db_clone.apply_sync_stats_snapshot(&entries))
        .await
        .map_err(|e| format!("Failed applying sync stats: {e}"))?
        .map_err(|e| e.to_string())
}

struct SyncIndexGuard<'a> {
    mirror_root: &'a Path,
    index: LocalSyncIndex,
    dirty: bool,
}

impl Drop for SyncIndexGuard<'_> {
    fn drop(&mut self) {
        if self.dirty {
            let _ = save_local_sync_index(self.mirror_root, &self.index);
            self.dirty = false;
        }
    }
}

pub(crate) fn sync_temp_path(
    dest: &Path,
    profile: SyncProfile,
    source_sha256_partial: &str,
) -> PathBuf {
    let file_name = dest.file_name().and_then(|s| s.to_str()).unwrap_or("track");
    let profile_tag = match profile {
        SyncProfile::Original => "orig",
        SyncProfile::Compact192 => "c192",
        SyncProfile::Compact256 => "c256",
    };
    let short_hash: String = source_sha256_partial
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .take(12)
        .collect();
    let hash_tag = if short_hash.is_empty() {
        "none"
    } else {
        short_hash.as_str()
    };
    dest.with_file_name(format!("{file_name}.{profile_tag}.{hash_tag}.sync.tmp"))
}

fn cleanup_stale_sync_temps(dest: &Path, keep_tmp: &Path) {
    let Some(parent) = dest.parent() else {
        return;
    };
    let Some(file_name) = dest.file_name().and_then(|s| s.to_str()) else {
        return;
    };
    let prefix = format!("{file_name}.");
    let Ok(entries) = fs::read_dir(parent) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path == keep_tmp {
            continue;
        }
        if let Some(name) = path.file_name().and_then(|s| s.to_str()) {
            if name.starts_with(&prefix) && name.ends_with(".sync.tmp") {
                let _ = fs::remove_file(&path);
            }
        }
    }
}

fn mirror_write_error(error: std::io::Error) -> String {
    if error.kind() == std::io::ErrorKind::StorageFull {
        "Sin espacio suficiente. Libera espacio y reanuda la sincronización.".into()
    } else {
        format!("Error de escritura durante la sincronización: {error}")
    }
}

/// Validates and removes a partial file when a response is incoherent.
fn discard_partial(path: &Path) {
    let _ = fs::remove_file(path);
}

fn is_valid_partial_hash(hash: &str) -> bool {
    hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit())
}

fn served_hash_header(resp: &reqwest::Response) -> Option<String> {
    resp.headers()
        .get(SERVED_SHA256_PARTIAL_HEADER)
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|hash| is_valid_partial_hash(hash))
        .map(str::to_ascii_lowercase)
}

fn parse_content_range(header: &str) -> Option<(u64, u64, u64)> {
    let trimmed = header.trim();
    if !trimmed
        .get(..6)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("bytes "))
    {
        return None;
    }
    let (span, total) = trimmed[6..].trim().split_once('/')?;
    let total: u64 = total.trim().parse().ok()?;
    let (start, end) = span.trim().split_once('-')?;
    let start: u64 = start.trim().parse().ok()?;
    let end: u64 = end.trim().parse().ok()?;
    (total > 0 && start <= end && end < total).then_some((start, end, total))
}

fn expected_served_size(
    entry: &mut SyncTrackEntry,
    profile: SyncProfile,
    response_total: Option<u64>,
) -> Result<u64, String> {
    let declared = if profile == SyncProfile::Original {
        Some(entry.size)
    } else {
        entry.served_size
    };
    let expected = match (declared, response_total) {
        (Some(declared), Some(total)) if declared != total => {
            return Err(format!(
                "Declared size for {} ({declared}) does not match served size ({total})",
                entry.serve_rel_path
            ));
        }
        (Some(declared), _) => declared,
        (None, Some(total)) => {
            if profile != SyncProfile::Original {
                entry.served_size = Some(total);
            }
            total
        }
        (None, None) => {
            return Err(format!(
                "Missing served size for {}; refusing unverified download",
                entry.serve_rel_path
            ));
        }
    };
    if expected > MAX_SYNC_TRACK_BYTES {
        return Err(format!(
            "Declared size for {} exceeds the sync limit",
            entry.serve_rel_path
        ));
    }
    Ok(expected)
}

fn expected_served_hash(
    entry: &mut SyncTrackEntry,
    profile: SyncProfile,
    response_hash: Option<String>,
) -> Result<String, String> {
    let declared = if profile == SyncProfile::Original {
        Some(entry.sha256_partial.clone())
    } else {
        entry.served_sha256_partial.clone()
    };
    let expected = match (declared, response_hash) {
        (Some(declared), Some(response)) if !declared.eq_ignore_ascii_case(&response) => {
            return Err(format!(
                "Served checksum for {} does not match the manifest",
                entry.serve_rel_path
            ));
        }
        (Some(declared), _) => declared.to_ascii_lowercase(),
        (None, Some(response)) => {
            if profile != SyncProfile::Original {
                entry.served_sha256_partial = Some(response.clone());
            }
            response
        }
        (None, None) => {
            return Err(format!(
                "Missing served checksum for {}; refusing unverified download",
                entry.serve_rel_path
            ));
        }
    };
    if !is_valid_partial_hash(&expected) {
        return Err(format!(
            "Invalid expected checksum for {}",
            entry.serve_rel_path
        ));
    }
    Ok(expected)
}

#[allow(clippy::too_many_arguments)]
pub(super) async fn download_file_resumable<F: FnMut(u64)>(
    client: &reqwest::Client,
    base_url: &str,
    token: &str,
    entry: &mut SyncTrackEntry,
    dest: &Path,
    profile: SyncProfile,
    cancel_flag: &AtomicBool,
    bytes_transferred: &mut u64,
    mut on_progress: F,
) -> Result<u64, String> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed creating mirror dir {}: {e}", parent.display()))?;
    }

    let tmp_path = sync_temp_path(dest, profile, &entry.sha256_partial);
    cleanup_stale_sync_temps(dest, &tmp_path);
    let url = format!(
        "{base_url}/file?rel={}",
        encode_url_segment(&entry.serve_rel_path)
    );

    let mut attempt_resume = fs::metadata(&tmp_path)
        .ok()
        .filter(|m| m.is_file())
        .map(|m| m.len())
        .unwrap_or(0);
    let declared_size = if profile == SyncProfile::Original {
        Some(entry.size)
    } else {
        entry.served_size
    };
    if declared_size.is_some_and(|size| size > MAX_SYNC_TRACK_BYTES)
        || attempt_resume > MAX_SYNC_TRACK_BYTES
    {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!(
            "Declared size for {} exceeds the sync limit",
            entry.serve_rel_path
        ));
    }
    if declared_size.is_some_and(|size| attempt_resume > size) {
        let _ = fs::remove_file(&tmp_path);
        attempt_resume = 0;
    }

    'download: for attempt in 0..3 {
        if attempt > 0 {
            tokio::time::sleep(Duration::from_millis(250 << (attempt - 1))).await;
        }
        check_cancelled(cancel_flag)?;

        let mut req = client
            .get(&url)
            .header(AUTHORIZATION, format!("Bearer {token}"));
        if attempt_resume > 0 {
            req = req.header(RANGE, format!("bytes={attempt_resume}-"));
        }

        let mut resp = match cancellable_sync_io(cancel_flag, req.send()).await? {
            Ok(resp) if resp.status().is_server_error() && attempt < 2 => continue,
            Ok(resp) => resp,
            Err(_) if attempt < 2 => continue,
            Err(e) => return Err(format!("Failed downloading {}: {e}", entry.serve_rel_path)),
        };

        let response_hash = served_hash_header(&resp);
        if resp.status() == StatusCode::RANGE_NOT_SATISFIABLE && attempt_resume > 0 {
            let total_from_header = resp
                .headers()
                .get(CONTENT_RANGE)
                .and_then(|v| v.to_str().ok())
                .and_then(parse_unsatisfied_total);
            let expected =
                expected_served_size(entry, profile, total_from_header).and_then(|size| {
                    expected_served_hash(entry, profile, response_hash.clone())
                        .map(|hash| (size, hash))
                });
            if let Ok((expected_size, expected_hash)) = expected {
                if attempt_resume == expected_size
                    && compute_partial_sha256(&tmp_path).ok().as_deref()
                        == Some(expected_hash.as_str())
                {
                    fs::rename(&tmp_path, dest).map_err(|e| {
                        format!("Failed finalizing downloaded {}: {e}", dest.display())
                    })?;
                    return Ok(attempt_resume);
                }
            }
            let _ = fs::remove_file(&tmp_path);
            attempt_resume = 0;
            continue;
        }

        let status = resp.status();
        if status != StatusCode::OK && status != StatusCode::PARTIAL_CONTENT {
            return Err(format!(
                "Server returned HTTP {status} for {}",
                entry.serve_rel_path
            ));
        }

        let content_range = if status == StatusCode::PARTIAL_CONTENT {
            let Some(range) = resp
                .headers()
                .get(CONTENT_RANGE)
                .and_then(|v| v.to_str().ok())
                .and_then(parse_content_range)
            else {
                discard_partial(&tmp_path);
                return Err(format!(
                    "Invalid or missing Content-Range for {}",
                    entry.serve_rel_path
                ));
            };
            Some(range)
        } else {
            None
        };
        let response_total = match content_range {
            Some((_, _, total)) => Some(total),
            None => resp.content_length(),
        };
        let expected_size =
            expected_served_size(entry, profile, response_total).inspect_err(|_| {
                discard_partial(&tmp_path);
            })?;
        let expected_hash =
            expected_served_hash(entry, profile, response_hash).inspect_err(|_| {
                discard_partial(&tmp_path);
            })?;

        if let Some((start, end, total)) = content_range {
            if total != expected_size || start != attempt_resume || end + 1 != total {
                discard_partial(&tmp_path);
                return Err(format!(
                    "Invalid Content-Range for {}: expected bytes {}-{}/{}",
                    entry.serve_rel_path,
                    attempt_resume,
                    expected_size.saturating_sub(1),
                    expected_size
                ));
            }
            if let Some(length) = resp.content_length() {
                if length != end - start + 1 {
                    discard_partial(&tmp_path);
                    return Err(format!(
                        "Content-Length mismatch for {}: expected {} bytes for range, got {length}",
                        entry.serve_rel_path,
                        end - start + 1
                    ));
                }
            }
        } else if let Some(length) = resp.content_length() {
            if length != expected_size {
                discard_partial(&tmp_path);
                return Err(format!(
                    "Content-Length mismatch for {}: expected {expected_size} bytes, got {length}",
                    entry.serve_rel_path
                ));
            }
        }

        let is_append = content_range.is_some() && attempt_resume > 0;
        let file = if is_append {
            OpenOptions::new().create(true).append(true).open(&tmp_path)
        } else {
            attempt_resume = 0;
            OpenOptions::new()
                .create(true)
                .write(true)
                .truncate(true)
                .open(&tmp_path)
        }
        .map_err(mirror_write_error)?;

        let mut writer = BufWriter::new(file);
        let mut written_this_attempt = attempt_resume;

        let mut cancel_tick = tokio::time::interval(Duration::from_millis(250));
        loop {
            let chunk = tokio::select! {
                biased;
                _ = cancel_tick.tick() => {
                    if cancel_flag.load(Ordering::SeqCst) {
                        let _ = writer.flush();
                        return Err("Sync cancelled".to_string());
                    }
                    continue;
                }
                chunk = resp.chunk() => match chunk {
                    Ok(chunk) => chunk,
                    Err(_) if attempt < 2 => {
                        writer.flush().map_err(mirror_write_error)?;
                        attempt_resume = written_this_attempt;
                        continue 'download;
                    }
                    Err(e) => return Err(format!("Failed reading chunk for {}: {e}", entry.serve_rel_path)),
                },
            };
            let Some(chunk) = chunk else {
                break;
            };
            if cancel_flag.load(Ordering::SeqCst) {
                let _ = writer.flush();
                return Err("Sync cancelled".to_string());
            }
            if written_this_attempt.saturating_add(chunk.len() as u64) > expected_size {
                let _ = writer.flush();
                drop(writer);
                discard_partial(&tmp_path);
                return Err(format!(
                    "Download exceeded declared size for {}",
                    entry.serve_rel_path
                ));
            }
            writer.write_all(&chunk).map_err(mirror_write_error)?;
            let chunk_len = chunk.len() as u64;
            written_this_attempt += chunk_len;
            *bytes_transferred += chunk_len;
            on_progress(*bytes_transferred);
        }

        writer.flush().map_err(mirror_write_error)?;
        drop(writer);

        if written_this_attempt != expected_size {
            discard_partial(&tmp_path);
            return Err(format!(
                "Size mismatch for {}: expected {} bytes, got {}",
                entry.serve_rel_path, expected_size, written_this_attempt
            ));
        }
        let actual_hash = compute_partial_sha256(&tmp_path).map_err(|e| {
            discard_partial(&tmp_path);
            format!("Failed verifying downloaded {}: {e}", entry.serve_rel_path)
        })?;
        if actual_hash != expected_hash {
            discard_partial(&tmp_path);
            return Err(format!(
                "Checksum mismatch for {} after download",
                entry.serve_rel_path
            ));
        }

        fs::rename(&tmp_path, dest)
            .map_err(|e| format!("Failed finalizing {}: {e}", dest.display()))?;
        return Ok(written_this_attempt);
    }

    Err(format!(
        "Failed downloading {} after range retry",
        entry.serve_rel_path
    ))
}

/// Downloads one small `.lrc` sidecar, always verifying exact size and full SHA-256.
async fn download_lyrics_file(
    client: &reqwest::Client,
    base_url: &str,
    token: &str,
    entry: &SyncLyricsEntry,
    dest: &Path,
    cancel_flag: &AtomicBool,
    bytes_transferred: &mut u64,
) -> Result<u64, String> {
    if entry.size == 0 || entry.size > MAX_LRC_BYTES {
        return Err(format!(
            "Sidecar {} is outside the 2 MiB limit",
            entry.serve_rel_path
        ));
    }
    let Some(parent) = dest.parent() else {
        return Err(format!("Invalid lyrics destination {}", dest.display()));
    };
    fs::create_dir_all(parent)
        .map_err(|e| format!("Failed creating mirror dir {}: {e}", parent.display()))?;

    let file_name = dest
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("lyrics.lrc");
    let tmp_path = dest.with_file_name(format!(
        ".{file_name}.{}.sync.tmp",
        TMP_COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    let url = format!(
        "{base_url}/file?rel={}",
        encode_url_segment(&entry.serve_rel_path)
    );

    let write_result: Result<(), String> = async {
        let mut resp = cancellable_sync_io(
            cancel_flag,
            client
                .get(&url)
                .header(AUTHORIZATION, format!("Bearer {token}"))
                .send(),
        )
        .await?
        .map_err(|e| format!("Failed downloading {}: {e}", entry.serve_rel_path))?;
        if resp.status() != StatusCode::OK {
            return Err(format!(
                "Server returned HTTP {} for {}",
                resp.status(),
                entry.serve_rel_path
            ));
        }
        if resp.content_length().is_some_and(|len| len > entry.size) {
            return Err(format!(
                "Server announced more bytes than declared for {}",
                entry.serve_rel_path
            ));
        }

        let file = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&tmp_path)
            .map_err(mirror_write_error)?;
        let mut writer = BufWriter::new(file);
        let mut written: u64 = 0;
        let mut cancel_tick = tokio::time::interval(Duration::from_millis(250));
        loop {
            let chunk = tokio::select! {
                biased;
                _ = cancel_tick.tick() => {
                    if cancel_flag.load(Ordering::SeqCst) {
                        return Err("Sync cancelled".to_string());
                    }
                    continue;
                }
                chunk = resp.chunk() => chunk.map_err(|e| {
                    format!("Failed reading chunk for {}: {e}", entry.serve_rel_path)
                })?,
            };
            let Some(chunk) = chunk else {
                break;
            };
            if cancel_flag.load(Ordering::SeqCst) {
                return Err("Sync cancelled".to_string());
            }
            written += chunk.len() as u64;
            if written > entry.size || written > MAX_LRC_BYTES {
                return Err(format!(
                    "Lyrics {} exceeded its declared size",
                    entry.serve_rel_path
                ));
            }
            writer.write_all(&chunk).map_err(mirror_write_error)?;
            *bytes_transferred += chunk.len() as u64;
        }
        writer.flush().map_err(mirror_write_error)?;
        Ok(())
    }
    .await;

    if let Err(err) = write_result {
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }

    let written = fs::metadata(&tmp_path).map(|meta| meta.len()).unwrap_or(0);
    if written != entry.size {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!(
            "Size mismatch for {}: expected {} bytes, got {written}",
            entry.serve_rel_path, entry.size
        ));
    }
    if compute_full_sha256(&tmp_path).ok().as_deref() != Some(entry.sha256.as_str()) {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!(
            "Checksum mismatch for {} after download",
            entry.serve_rel_path
        ));
    }
    fs::rename(&tmp_path, dest)
        .map_err(|e| format!("Failed finalizing {}: {e}", dest.display()))?;
    Ok(written)
}

fn parse_unsatisfied_total(header_val: &str) -> Option<u64> {
    let suffix = header_val.trim().strip_prefix("bytes */")?;
    suffix.trim().parse().ok()
}

fn is_mirror_track_up_to_date(
    dest: &Path,
    entry: &SyncTrackEntry,
    profile: SyncProfile,
    local_index: &LocalSyncIndex,
) -> bool {
    let Ok(meta) = fs::metadata(dest) else {
        return false;
    };
    if !meta.is_file() {
        return false;
    }
    let local_size = meta.len();

    if profile == SyncProfile::Original {
        return local_size == entry.size
            && compute_partial_sha256(dest).ok().as_deref() == Some(entry.sha256_partial.as_str());
    }

    if let (Some(served_size), Some(served_hash)) =
        (entry.served_size, entry.served_sha256_partial.as_deref())
    {
        return local_size == served_size
            && compute_partial_sha256(dest).ok().as_deref() == Some(served_hash);
    }

    if let Some(cached) = local_index.entries.get(&entry.serve_rel_path) {
        if cached.profile != profile
            || cached.source_sha256_partial != entry.sha256_partial
            || cached.local_size != local_size
        {
            return false;
        }
        // Verify the stored local hash when available so a corrupted mirror file
        // is re-downloaded even if the server has no cached transcode to compare.
        return match cached.local_sha256_partial.as_deref() {
            Some(local_hash) => compute_partial_sha256(dest).ok().as_deref() == Some(local_hash),
            None => true,
        };
    }

    false
}

fn is_mirror_lyrics_up_to_date(dest: &Path, entry: &SyncLyricsEntry) -> bool {
    if entry.size == 0 || entry.size > MAX_LRC_BYTES {
        return false;
    }
    let Ok(meta) = fs::metadata(dest) else {
        return false;
    };
    meta.is_file()
        && meta.len() == entry.size
        && compute_full_sha256(dest).ok().as_deref() == Some(entry.sha256.as_str())
}

fn load_local_sync_index(mirror_root: &Path) -> LocalSyncIndex {
    let Ok(bytes) = fs::read(mirror_root.join(SYNC_INDEX_FILE)) else {
        return LocalSyncIndex::default();
    };
    serde_json::from_slice(&bytes).unwrap_or_default()
}

fn save_local_sync_index(mirror_root: &Path, index: &LocalSyncIndex) -> Result<(), String> {
    let path = mirror_root.join(SYNC_INDEX_FILE);
    let tmp = mirror_root.join(format!(
        "{SYNC_INDEX_FILE}.{}.tmp",
        TMP_COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    let bytes =
        serde_json::to_vec(index).map_err(|e| format!("Failed serializing sync index: {e}"))?;
    fs::write(&tmp, bytes).map_err(|e| format!("Failed writing temp sync index: {e}"))?;
    if let Err(err) = fs::rename(&tmp, &path) {
        let _ = fs::remove_file(&tmp);
        return Err(format!("Failed saving sync index: {err}"));
    }
    Ok(())
}

fn check_cancelled(cancel_flag: &AtomicBool) -> Result<(), String> {
    if cancel_flag.load(Ordering::SeqCst) {
        Err("Sync cancelled".to_string())
    } else {
        Ok(())
    }
}

/// Keep one in-flight request across flag checks. Dropping it on cancellation
/// stops waiting for the peer; transport timeouts still apply without a cancel.
async fn cancellable_sync_io<F: std::future::Future>(
    cancel: &AtomicBool,
    operation: F,
) -> Result<F::Output, String> {
    tokio::pin!(operation);
    loop {
        check_cancelled(cancel)?;
        tokio::select! {
            biased;
            result = &mut operation => return Ok(result),
            _ = tokio::time::sleep(Duration::from_millis(250)) => {}
        }
    }
}

/// Case-normalized path key so a case-only rename is not treated as a removal on
/// case-insensitive filesystems (Windows/macOS).
fn path_comparison_key(path: &Path) -> String {
    let key = path.to_string_lossy().into_owned();
    if cfg!(any(target_os = "windows", target_os = "macos")) {
        key.to_lowercase()
    } else {
        key
    }
}

fn calc_rate(bytes: u64, started: Instant) -> f64 {
    let secs = started.elapsed().as_secs_f64();
    if secs <= 0.001 {
        0.0
    } else {
        bytes as f64 / secs
    }
}
