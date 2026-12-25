//! Evidence-based artist profiles. Use a separate cache namespace: older
//! entries can combine unrelated biographies, portraits and search hits.
//! The previous file is never mutated or imported automatically.

mod identity;

/// Existing public portrait allowlist, shared with the core artwork cache.
pub(crate) fn public_portrait_url(raw: &str) -> bool {
    identity::portrait_allowed(raw)
}

use std::collections::HashMap;
use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{ExtendedColorType, ImageFormat};
use serde::{Deserialize, Serialize};

use crate::integrations::{body_limited, IntegrationsResult, ARTIST_INFO_CACHE_TTL_DAYS};
use crate::models::{ArtistInfo, SimilarArtist};

const MAX_CACHE_ENTRIES: usize = 1000;
const CACHE_TTL_SECS: u64 = ARTIST_INFO_CACHE_TTL_DAYS * 24 * 60 * 60;
const HTTP_TIMEOUT: Duration = Duration::from_secs(5);
/// Artist portraits are small; anything bigger is not a portrait.
const MAX_IMAGE_BYTES: usize = 8 * 1024 * 1024;
/// Portraits are painted at ~100-300 px; 512 keeps HiDPI crisp without decoding
/// huge images per artist on screen.
const PORTRAIT_MAX_DIM: u32 = 512;
const PORTRAIT_JPEG_QUALITY: u8 = 85;
const IMAGE_DIR_NAME: &str = "artist-images";
const PORTRAIT_SWEEP_MARKER: &str = ".portraits-512";
static PORTRAIT_TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);
const USER_AGENT: &str = concat!(
    "Ciacco/",
    env!("CARGO_PKG_VERSION"),
    " (https://github.com/dbqp01/ciacco)"
);

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CachedArtistEntry {
    info: ArtistInfo,
    fetched_at_secs: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct ArtistCacheFile {
    entries: HashMap<String, CachedArtistEntry>,
}

struct ArtistCacheInner {
    path: PathBuf,
    image_dir: PathBuf,
    max_entries: usize,
    ttl_secs: u64,
    state: Mutex<Option<ArtistCacheFile>>,
    pending: tokio::sync::Mutex<HashMap<String, Weak<tokio::sync::Mutex<()>>>>,
    misses: tokio::sync::Mutex<HashMap<String, u64>>,
}

/// Persistent JSON cache for artist info (`<appData>/Cache/artist-info-verified-v1.json`).
#[derive(Clone)]
pub struct ArtistInfoCache {
    inner: Arc<ArtistCacheInner>,
}

impl ArtistInfoCache {
    pub fn in_app_data_dir(app_data_dir: &Path) -> Self {
        let path = app_data_dir
            .join("Cache")
            .join("artist-info-verified-v1.json");
        Self::with_config(path, MAX_CACHE_ENTRIES, CACHE_TTL_SECS)
    }

    pub fn with_config(path: PathBuf, max_entries: usize, ttl_secs: u64) -> Self {
        let image_dir = path
            .parent()
            .map(|dir| dir.join(IMAGE_DIR_NAME))
            .unwrap_or_else(|| PathBuf::from(IMAGE_DIR_NAME));
        Self {
            inner: Arc::new(ArtistCacheInner {
                path,
                image_dir,
                max_entries,
                ttl_secs,
                state: Mutex::new(None),
                pending: Default::default(),
                misses: Default::default(),
            }),
        }
    }

    pub fn image_dir(&self) -> &Path {
        &self.inner.image_dir
    }

    /// One-time startup pass over portraits cached by older builds at full
    /// resolution; runs off-thread and leaves a marker once it has finished.
    pub fn spawn_portrait_sweep(&self) {
        let image_dir = self.inner.image_dir.clone();
        // Skip spawning an OS thread when there are no cached portraits or the
        // one-time migration marker is already present.
        if image_dir.join(PORTRAIT_SWEEP_MARKER).exists() || !image_dir.is_dir() {
            return;
        }
        let spawned = std::thread::Builder::new()
            .name("portrait-shrink".into())
            .spawn(move || {
                let marker = image_dir.join(PORTRAIT_SWEEP_MARKER);
                if marker.exists() || confined_image_dir(&image_dir).is_none() {
                    return;
                }
                let mut all_ok = true;
                if let Ok(entries) = std::fs::read_dir(&image_dir) {
                    for entry in entries.flatten() {
                        let path = entry.path();
                        if !cached_portrait(&image_dir, &path) || path.is_symlink() {
                            continue;
                        }
                        let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
                            continue;
                        };
                        if !matches!(ext, "jpg" | "jpeg" | "png") {
                            continue;
                        }
                        let Ok(bytes) = std::fs::read(&path) else {
                            all_ok = false;
                            continue;
                        };
                        let Some(smaller) = shrink_portrait(&bytes, ext) else {
                            continue;
                        };
                        let Some(tmp_path) = write_portrait_temp(&path, &smaller) else {
                            all_ok = false;
                            continue;
                        };
                        if std::fs::rename(&tmp_path, &path).is_err() {
                            let _ = std::fs::remove_file(&tmp_path);
                            all_ok = false;
                        }
                    }
                }
                if all_ok {
                    if let Ok(mut file) = std::fs::OpenOptions::new()
                        .write(true)
                        .create_new(true)
                        .open(&marker)
                    {
                        let _ = file.write_all(b"1");
                    }
                }
            });
        if let Err(error) = spawned {
            log::warn!("[ArtistInfo] Could not start portrait shrink sweep: {error}");
        }
    }

    fn normalize_key(artist_name: &str) -> String {
        // NFC fixes decomposed tags without folding punctuation or accents
        // (e.g. "M.I.A." and "MIA" are not interchangeable identities).
        icu_normalizer::ComposingNormalizerBorrowed::new_nfc()
            .normalize(artist_name.trim())
            .to_lowercase()
    }

    fn load_from_disk(path: &Path) -> ArtistCacheFile {
        if !path.is_file() {
            return ArtistCacheFile::default();
        }
        match std::fs::read_to_string(path) {
            Ok(raw) => serde_json::from_str(&raw).unwrap_or_default(),
            Err(_) => ArtistCacheFile::default(),
        }
    }

    fn save_to_disk(path: &Path, data: &ArtistCacheFile) {
        let Some(parent) = path.parent() else {
            return;
        };
        if let Err(error) = std::fs::create_dir_all(parent) {
            log::warn!("[ArtistInfo] Failed to create cache directory: {error}");
            return;
        }
        let Ok(json) = serde_json::to_string_pretty(data) else {
            return;
        };
        let tmp_path = path.with_extension("json.tmp");
        if let Err(error) = std::fs::write(&tmp_path, json) {
            log::warn!("[ArtistInfo] Failed to write artist cache: {error}");
            return;
        }
        for attempt in 0..5 {
            // Rename replaces the old file; a failed write leaves it intact.
            match std::fs::rename(&tmp_path, path) {
                Ok(()) => return,
                Err(error) if attempt == 4 => {
                    log::warn!("[ArtistInfo] Failed to replace artist cache: {error}");
                    let _ = std::fs::remove_file(&tmp_path);
                }
                Err(_) => std::thread::sleep(Duration::from_millis(20)),
            }
        }
    }

    pub fn get(&self, artist_name: &str, now_secs: u64) -> Option<ArtistInfo> {
        self.get_with_ttl(artist_name, now_secs, self.inner.ttl_secs)
    }

    pub(super) fn offline(&self, artist_name: &str) -> ArtistInfo {
        let mut info = self
            .get_with_ttl(artist_name, current_unix_secs(), u64::MAX)
            .unwrap_or_else(|| ArtistInfo {
                name: artist_name.trim().into(),
                ..Default::default()
            });
        if !cached_portrait(&self.inner.image_dir, Path::new(&info.image_path)) {
            info.image_path.clear();
        }
        info.image_url.clear();
        info
    }

    /// Returns stale entries as misses but keeps them on disk: a later refresh
    /// replaces the metadata and its photo, and untouched artists keep their image.
    pub fn get_with_ttl(
        &self,
        artist_name: &str,
        now_secs: u64,
        ttl_secs: u64,
    ) -> Option<ArtistInfo> {
        let key = Self::normalize_key(artist_name);
        if key.is_empty() {
            return None;
        }

        let mut guard = self.inner.state.lock().ok()?;
        if guard.is_none() {
            *guard = Some(Self::load_from_disk(&self.inner.path));
        }

        let cache = guard.as_mut()?;
        cache.entries.get(&key).and_then(|entry| {
            (now_secs.saturating_sub(entry.fetched_at_secs) < ttl_secs).then(|| {
                let mut info = entry.info.clone();
                if !cached_portrait(&self.inner.image_dir, Path::new(&info.image_path)) {
                    info.image_path.clear();
                }
                info
            })
        })
    }

    pub fn insert(&self, artist_name: &str, info: ArtistInfo, now_secs: u64) {
        let key = Self::normalize_key(artist_name);
        if key.is_empty() {
            return;
        }

        let Ok(mut guard) = self.inner.state.lock() else {
            return;
        };
        if guard.is_none() {
            *guard = Some(Self::load_from_disk(&self.inner.path));
        }
        let Some(cache) = guard.as_mut() else {
            return;
        };

        if let Some(old_path) = cache
            .entries
            .get(&key)
            .map(|old| old.info.image_path.as_str())
            .filter(|path| !path.is_empty() && *path != info.image_path)
        {
            remove_cached_image(&self.inner.image_dir, old_path);
        }

        while cache.entries.len() >= self.inner.max_entries && !cache.entries.contains_key(&key) {
            let oldest = cache
                .entries
                .iter()
                .min_by_key(|(_, v)| v.fetched_at_secs)
                .map(|(k, _)| k.clone());
            let Some(oldest_key) = oldest else {
                break;
            };
            if let Some(evicted) = cache.entries.remove(&oldest_key) {
                remove_cached_image(&self.inner.image_dir, &evicted.info.image_path);
            }
        }

        cache.entries.insert(
            key,
            CachedArtistEntry {
                info,
                fetched_at_secs: now_secs,
            },
        );
        Self::save_to_disk(&self.inner.path, cache);
    }
}

fn current_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn image_ext(image_url: &str) -> &'static str {
    match image_url
        .split(['?', '#'])
        .next()
        .and_then(|path| path.rsplit('.').next())
    {
        Some("jpeg") => "jpeg",
        Some("png") => "png",
        Some("webp") => "webp",
        _ => "jpg",
    }
}

fn image_file_name(image_url: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325; // FNV-1a 64
    for byte in image_url.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:016x}.{}", image_ext(image_url))
}

/// Already downsized WebP thumbnails are kept as supplied.
fn shrink_portrait(bytes: &[u8], ext: &str) -> Option<Vec<u8>> {
    if !matches!(ext, "jpg" | "jpeg" | "png") {
        return None;
    }
    let decoded = image::load_from_memory(bytes).ok()?;
    if decoded.width() <= PORTRAIT_MAX_DIM && decoded.height() <= PORTRAIT_MAX_DIM {
        return None;
    }
    let resized = decoded.resize(PORTRAIT_MAX_DIM, PORTRAIT_MAX_DIM, FilterType::Triangle);
    let mut out = Vec::new();
    if ext == "png" {
        resized
            .write_to(&mut Cursor::new(&mut out), ImageFormat::Png)
            .ok()?;
    } else {
        let rgb = resized.to_rgb8();
        let mut encoder = JpegEncoder::new_with_quality(&mut out, PORTRAIT_JPEG_QUALITY);
        encoder
            .encode(&rgb, rgb.width(), rgb.height(), ExtendedColorType::Rgb8)
            .ok()?;
    }
    Some(out)
}

fn cached_portrait(image_dir: &Path, file: &Path) -> bool {
    file.parent() == Some(image_dir)
        && matches!(
            file.extension().and_then(|ext| ext.to_str()),
            Some("jpg" | "jpeg" | "webp" | "png")
        )
        && file
            .file_stem()
            .and_then(|s| s.to_str())
            .is_some_and(|name| name.len() == 16 && name.bytes().all(|ch| ch.is_ascii_hexdigit()))
        && confined_portrait(image_dir, file)
}

// Reject links in both cache children and check the resolved paths as well:
// on Windows a directory junction may redirect a syntactically valid path.
fn confined_image_dir(image_dir: &Path) -> Option<PathBuf> {
    let cache_dir = image_dir.parent()?;
    let image_name = image_dir.file_name()?;
    for dir in [cache_dir, image_dir] {
        let metadata = std::fs::symlink_metadata(dir).ok()?;
        if metadata.file_type().is_symlink() || !metadata.is_dir() {
            return None;
        }
    }
    let cache = cache_dir.canonicalize().ok()?;
    let images = image_dir.canonicalize().ok()?;
    (images == cache.join(image_name)).then_some(images)
}

fn confined_portrait(image_dir: &Path, file: &Path) -> bool {
    let (Some(images), Some(file_name), Ok(metadata), Ok(portrait)) = (
        confined_image_dir(image_dir),
        file.file_name(),
        std::fs::symlink_metadata(file),
        file.canonicalize(),
    ) else {
        return false;
    };
    !metadata.file_type().is_symlink() && metadata.is_file() && portrait == images.join(file_name)
}

fn remove_cached_image(image_dir: &Path, path: &str) {
    let file = Path::new(path);
    if cached_portrait(image_dir, file) {
        let _ = std::fs::remove_file(file);
    }
}

fn write_portrait_temp(path: &Path, payload: &[u8]) -> Option<PathBuf> {
    let sequence = PORTRAIT_TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let tmp_path = path.with_extension(format!("tmp-{}-{sequence}", std::process::id()));
    let mut tmp = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp_path)
        .ok()?;
    if tmp.write_all(payload).is_err() {
        drop(tmp);
        let _ = std::fs::remove_file(&tmp_path);
        return None;
    }
    Some(tmp_path)
}

async fn cache_artist_image(http: &reqwest::Client, image_dir: &Path, image_url: &str) -> String {
    if !identity::portrait_allowed(image_url) {
        return String::new();
    }
    let path = image_dir.join(image_file_name(image_url));
    if cached_portrait(image_dir, &path) {
        return path.to_string_lossy().into_owned();
    }
    if std::fs::symlink_metadata(&path).is_ok() {
        return String::new();
    }

    let Ok(resp) = http
        .get(image_url)
        .header("User-Agent", USER_AGENT)
        .timeout(HTTP_TIMEOUT)
        .send()
        .await
    else {
        return String::new();
    };
    if !resp.status().is_success() {
        return String::new();
    }
    let bytes = match body_limited(resp, MAX_IMAGE_BYTES).await {
        Some(bytes) => bytes,
        None => return String::new(),
    };
    // Bound decoded area as well as compressed bytes; never cache an HTML error.
    let dimensions = image::ImageReader::new(Cursor::new(&bytes))
        .with_guessed_format()
        .ok()
        .and_then(|reader| reader.into_dimensions().ok());
    if !matches!(dimensions, Some((1..=4096, 1..=4096))) {
        return String::new();
    }
    if std::fs::create_dir_all(image_dir).is_err() {
        return String::new();
    }
    if confined_image_dir(image_dir).is_none() {
        return String::new();
    }
    let shrunk = shrink_portrait(&bytes, image_ext(image_url));
    let payload: &[u8] = shrunk.as_deref().unwrap_or(bytes.as_ref());
    let Some(tmp_path) = write_portrait_temp(&path, payload) else {
        return String::new();
    };
    if std::fs::rename(&tmp_path, &path).is_err() {
        let _ = std::fs::remove_file(&tmp_path);
        return String::new();
    }
    if cached_portrait(image_dir, &path) {
        path.to_string_lossy().into_owned()
    } else {
        String::new()
    }
}

/// On-demand artist identity. The caller controls the online preference and
/// the visible window. Manual refresh (0) bypasses both positive and negative
/// TTLs; it never bypasses MusicBrainz's rate limit.
pub async fn get_artist_info(
    http: &reqwest::Client,
    cache: &ArtistInfoCache,
    artist_name: &str,
    refresh_days: Option<u32>,
) -> IntegrationsResult<ArtistInfo> {
    lookup(
        &identity::Sources::new(http),
        cache,
        artist_name,
        refresh_days,
    )
    .await
}

// The second candidate comes from the same identity-verified provider flow
// as the primary. Keep Wikimedia attribution only for the image it describes.
async fn choose_cached_portrait<F, Future>(info: &mut ArtistInfo, alternate: String, mut fetch: F)
where
    F: FnMut(String) -> Future,
    Future: std::future::Future<Output = String>,
{
    if info.image_url.is_empty() {
        return;
    }
    info.image_path = fetch(info.image_url.clone()).await;
    if !info.image_path.is_empty() || alternate.is_empty() {
        return;
    }
    let path = fetch(alternate.clone()).await;
    if !path.is_empty() {
        info.image_url = alternate;
        info.image_path = path;
        info.image_source.clear();
        info.image_credit.clear();
        info.image_license.clear();
        info.image_license_url.clear();
    }
}

async fn lookup(
    sources: &identity::Sources<'_>,
    cache: &ArtistInfoCache,
    artist_name: &str,
    refresh_days: Option<u32>,
) -> IntegrationsResult<ArtistInfo> {
    let name = artist_name.trim();
    let fallback = || ArtistInfo {
        name: name.to_owned(),
        ..Default::default()
    };
    if name.is_empty()
        || name.len() > 256
        || name.chars().any(char::is_control)
        || name.eq_ignore_ascii_case("unknown artist")
    {
        return Ok(fallback());
    }

    let key = ArtistInfoCache::normalize_key(name);
    let ttl = refresh_days.map_or(cache.inner.ttl_secs, |days| u64::from(days) * 86400);
    // A viewport request and an explicit artist selection can overlap. The
    // second reader rechecks the cache; cancellation just drops the guard.
    let gate = {
        let mut pending = cache.inner.pending.lock().await;
        pending.retain(|_, gate| gate.strong_count() > 0);
        if let Some(gate) = pending.get(&key).and_then(Weak::upgrade) {
            gate
        } else {
            let gate = Arc::new(tokio::sync::Mutex::new(()));
            pending.insert(key.clone(), Arc::downgrade(&gate));
            gate
        }
    };
    let _guard = gate.lock().await;
    let now = current_unix_secs();
    if ttl > 0
        && cache
            .inner
            .misses
            .lock()
            .await
            .get(&key)
            .is_some_and(|until| *until > now)
    {
        return Ok(fallback());
    }
    let read = cache.clone();
    let artist = key.clone();
    let (fresh, stale) = tokio::task::spawn_blocking(move || {
        let fresh = read.get_with_ttl(&artist, now, ttl);
        let stale = if fresh.is_none() {
            read.get_with_ttl(&artist, now, 90 * 86400)
        } else {
            None
        };
        (fresh, stale)
    })
    .await
    .unwrap_or_default();

    if let Some(mut info) = fresh {
        if !info.image_url.is_empty() {
            info.image_path =
                cache_artist_image(sources.http, cache.image_dir(), &info.image_url).await;
        }
        return Ok(info);
    }

    let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
    let resolved = tokio::time::timeout_at(deadline, sources.resolve(name)).await;
    let Ok(Some((mut info, complete, alternate))) = resolved else {
        // Network failures are not evidence that an artist does not exist.
        return stale.ok_or_else(|| {
            crate::integrations::IntegrationsError::Message(
                "No se pudo verificar el artista. Vuelve a intentarlo.".into(),
            )
        });
    };
    if info.musicbrainz_id.is_empty() {
        let mut misses = cache.inner.misses.lock().await;
        misses.retain(|_, until| *until > now);
        if misses.len() < MAX_CACHE_ENTRIES {
            misses.insert(key, now + 1800);
        }
        return Ok(info);
    }
    cache.inner.misses.lock().await.remove(&key);
    if !complete {
        if let Some(previous) = stale.filter(|old| old.musicbrainz_id == info.musicbrainz_id) {
            return Ok(previous);
        }
    }
    let portrait_finished = tokio::time::timeout_at(
        deadline,
        choose_cached_portrait(&mut info, alternate, |url| async move {
            cache_artist_image(sources.http, cache.image_dir(), &url).await
        }),
    )
    .await
    .is_ok();
    if complete && portrait_finished {
        let writer = cache.clone();
        let value = info.clone();
        let _ = tokio::task::spawn_blocking(move || writer.insert(&key, value, now)).await;
    }
    Ok(info)
}

#[cfg(test)]
mod tests;
