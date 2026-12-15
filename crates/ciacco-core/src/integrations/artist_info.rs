//! Artist Info integration: Deezer profile & related artists + TheAudioDB portrait
//! and biography + Wikipedia REST summary, with a persistent JSON disk cache
//! (monthly refresh by default, max 1000 entries) and permanent local copies of
//! artist photos under `Cache/artist-images/`.

use std::collections::HashMap;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{ExtendedColorType, ImageFormat};
use serde::{Deserialize, Serialize};

use crate::integrations::{
    body_limited, encode_url_segment, json_body, IntegrationsResult, ARTIST_INFO_CACHE_TTL_DAYS,
};
use crate::models::{ArtistInfo, SimilarArtist};

const MAX_CACHE_ENTRIES: usize = 1000;
// Version each entry so writing an unrelated verified result cannot promote
// legacy, name-only merges. Keep the old file/portraits for rollback.
const ARTIST_IDENTITY_REVISION: u32 = 2;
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
/// TheAudioDB's documented public test key; if revoked, the chain falls through.
const AUDIODB_KEY: &str = "123";
const USER_AGENT: &str = concat!(
    "Ciacco/",
    env!("CARGO_PKG_VERSION"),
    " (https://github.com/dbqp01)"
);

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CachedArtistEntry {
    #[serde(default)]
    identity_revision: u32,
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
}

/// Persistent JSON cache for artist info (`<appData>/Cache/artist-info-cache.json`).
#[derive(Clone)]
pub struct ArtistInfoCache {
    inner: Arc<ArtistCacheInner>,
}

impl ArtistInfoCache {
    pub fn in_app_data_dir(app_data_dir: &Path) -> Self {
        let path = app_data_dir.join("Cache").join("artist-info-cache.json");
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
        let spawned = std::thread::Builder::new()
            .name("portrait-shrink".into())
            .spawn(move || {
                let marker = image_dir.join(PORTRAIT_SWEEP_MARKER);
                if marker.exists() || !image_dir.is_dir() {
                    return;
                }
                let mut all_ok = true;
                if let Ok(entries) = std::fs::read_dir(&image_dir) {
                    for entry in entries.flatten() {
                        let path = entry.path();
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
                        let tmp_path = path.with_extension("tmp");
                        if std::fs::write(&tmp_path, &smaller).is_err() {
                            all_ok = false;
                            continue;
                        }
                        if path.exists() {
                            let _ = std::fs::remove_file(&path);
                        }
                        if std::fs::rename(&tmp_path, &path).is_err() {
                            let _ = std::fs::remove_file(&tmp_path);
                            all_ok = false;
                        }
                    }
                }
                if all_ok {
                    let _ = std::fs::write(&marker, b"1");
                }
            });
        if let Err(error) = spawned {
            log::warn!("[ArtistInfo] Could not start portrait shrink sweep: {error}");
        }
    }

    fn normalize_key(artist_name: &str) -> String {
        artist_name.trim().to_lowercase()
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
            if path.exists() {
                let _ = std::fs::remove_file(path);
            }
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
            (entry.identity_revision == ARTIST_IDENTITY_REVISION
                && Self::normalize_key(&entry.info.name) == key
                && now_secs.saturating_sub(entry.fetched_at_secs) < ttl_secs)
                .then(|| entry.info.clone())
        })
    }

    pub fn insert(&self, artist_name: &str, info: ArtistInfo, now_secs: u64) {
        let key = Self::normalize_key(artist_name);
        if key.is_empty() || Self::normalize_key(&info.name) != key {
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
                identity_revision: ARTIST_IDENTITY_REVISION,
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

/// shortcut: webp portraits are left untouched, TheAudioDB/Deezer serve JPEG.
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

fn remove_cached_image(image_dir: &Path, path: &str) {
    if path.is_empty() {
        return;
    }
    let file = Path::new(path);
    if file.starts_with(image_dir) {
        let _ = std::fs::remove_file(file);
    }
}

async fn cache_artist_image(http: &reqwest::Client, image_dir: &Path, image_url: &str) -> String {
    let path = image_dir.join(image_file_name(image_url));
    if path.is_file() {
        return path.to_string_lossy().into_owned();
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
    if bytes.is_empty() {
        return String::new();
    }
    if std::fs::create_dir_all(image_dir).is_err() {
        return String::new();
    }
    let shrunk = shrink_portrait(&bytes, image_ext(image_url));
    let payload: &[u8] = shrunk.as_deref().unwrap_or(bytes.as_ref());
    let tmp_path = path.with_extension("tmp");
    if std::fs::write(&tmp_path, payload).is_err() {
        return String::new();
    }
    if path.exists() {
        let _ = std::fs::remove_file(&path);
    }
    if std::fs::rename(&tmp_path, &path).is_err() {
        let _ = std::fs::remove_file(&tmp_path);
        return String::new();
    }
    path.to_string_lossy().into_owned()
}

/// Fetch artist info from the local cache (monthly default, `refresh_days`
/// overrides; 0 forces a refetch), or resolve an identity through the public
/// music catalogs and Wikimedia on a miss. No result is better than a mixed profile.
pub async fn get_artist_info(
    http: &reqwest::Client,
    cache: &ArtistInfoCache,
    artist_name: &str,
    refresh_days: Option<u32>,
) -> IntegrationsResult<ArtistInfo> {
    let trimmed = artist_name.trim();
    if trimmed.is_empty() {
        return Ok(ArtistInfo::default());
    }

    let ttl_secs = match refresh_days {
        Some(days) => u64::from(days) * 24 * 60 * 60,
        None => CACHE_TTL_SECS,
    };
    let now = current_unix_secs();
    let cache_for_get = cache.clone();
    let name_for_get = trimmed.to_string();
    let cached_opt = tokio::task::spawn_blocking(move || {
        cache_for_get.get_with_ttl(&name_for_get, now, ttl_secs)
    })
    .await
    .ok()
    .flatten()
    .filter(|info| !is_deezer_placeholder(&info.image_url));
    if let Some(mut cached) = cached_opt {
        if cached.name.trim().is_empty() || cached.name.eq_ignore_ascii_case("unknown artist") {
            cached.name = trimmed.to_string();
        }
        if !cached.image_url.is_empty() {
            cached.image_path =
                cache_artist_image(http, cache.image_dir(), &cached.image_url).await;
        }
        return Ok(cached);
    }

    // The interface is Spanish; try eswiki first (including es-PE users).
    // Names are only sent once the caller has opted into an online lookup.
    let (deezer, audiodb, wiki) = tokio::join!(
        fetch_deezer_artist(http, trimmed),
        fetch_theaudiodb_artist(http, trimmed),
        fetch_wikipedia_artist(http, trimmed)
    );
    let (mut info, related_owner) = resolve_artist(trimmed, deezer, audiodb, wiki);
    if let Some(owner) = related_owner {
        info.similar_artists = fetch_deezer_related(http, owner).await;
    }

    if !info.image_url.is_empty() {
        info.image_path = cache_artist_image(http, cache.image_dir(), &info.image_url).await;
    }

    let has_data = !info.biography.is_empty()
        || !info.image_url.is_empty()
        || !info.url.is_empty()
        || !info.similar_artists.is_empty();
    if has_data {
        let cache_for_insert = cache.clone();
        let name_for_insert = trimmed.to_string();
        let info_for_insert = info.clone();
        let _ = tokio::task::spawn_blocking(move || {
            cache_for_insert.insert(&name_for_insert, info_for_insert, now);
        })
        .await;
    }

    Ok(info)
}

// --- Source identity and trust boundaries ---

#[derive(Debug)]
enum Candidate<T> {
    Missing,
    Unique(T),
    Ambiguous,
}

impl<T> Candidate<T> {
    fn unique(self) -> Option<T> {
        match self {
            Self::Unique(value) => Some(value),
            _ => None,
        }
    }
}

/// Only de-duplicate multiple records about the same provider entity.
/// Do not pick the most popular of two different exact names.
fn one_identity<T: PartialEq>(values: impl IntoIterator<Item = T>) -> Candidate<T> {
    let mut values = values.into_iter();
    let Some(first) = values.next() else {
        return Candidate::Missing;
    };
    if values.any(|value| value != first) {
        Candidate::Ambiguous
    } else {
        Candidate::Unique(first)
    }
}

fn artist_key(name: &str) -> String {
    name.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn null_string<'de, D: serde::Deserializer<'de>>(de: D) -> Result<String, D::Error> {
    Ok(Option::<String>::deserialize(de)?.unwrap_or_default())
}

fn same_artist(left: &str, right: &str) -> bool {
    !left.trim().is_empty() && artist_key(left) == artist_key(right)
}

fn is_mbid(value: &str) -> bool {
    value.len() == 36
        && value.bytes().enumerate().all(|(index, ch)| {
            if matches!(index, 8 | 13 | 18 | 23) {
                ch == b'-'
            } else {
                ch.is_ascii_hexdigit()
            }
        })
        && !value.bytes().all(|ch| matches!(ch, b'0' | b'-'))
}

fn qid(value: &str) -> bool {
    value.strip_prefix('Q').is_some_and(|digits| {
        !digits.is_empty() && digits.len() <= 18 && digits.bytes().all(|b| b.is_ascii_digit())
    })
}

fn https_asset(value: &str, host: &str) -> String {
    let Ok(url) = reqwest::Url::parse(value) else {
        return String::new();
    };
    let Some(actual) = url.host_str() else {
        return String::new();
    };
    if url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && url.port_or_known_default() == Some(443)
        && (actual == host
            || actual
                .strip_suffix(host)
                .is_some_and(|prefix| prefix.ends_with('.')))
    {
        url.into()
    } else {
        String::new()
    }
}

fn resolve_artist(
    name: &str,
    deezer: Candidate<DeezerArtistItem>,
    audiodb: Candidate<AudioDbArtistItem>,
    wiki: Candidate<WikiArtistData>,
) -> (ArtistInfo, Option<u64>) {
    let mut info = ArtistInfo {
        name: name.to_owned(),
        ..ArtistInfo::default()
    };
    if matches!(deezer, Candidate::Ambiguous)
        || matches!(audiodb, Candidate::Ambiguous)
        || matches!(wiki, Candidate::Ambiguous)
    {
        return (info, None);
    }
    let deezer = deezer.unique();
    let audiodb = audiodb.unique();
    let wiki = wiki.unique();
    let audio_link = audiodb.as_ref().zip(wiki.as_ref()).is_some_and(|(a, w)| {
        is_mbid(&a.mbid)
            && w.mbid
                .as_deref()
                .is_some_and(|id| id.eq_ignore_ascii_case(&a.mbid))
    });
    let deezer_link = deezer
        .as_ref()
        .zip(wiki.as_ref())
        .is_some_and(|(d, w)| Some(d.id) == w.deezer_id);
    if audiodb
        .as_ref()
        .zip(wiki.as_ref())
        .is_some_and(|(a, w)| is_mbid(&a.mbid) && w.mbid.is_some() && !audio_link)
        || deezer
            .as_ref()
            .zip(wiki.as_ref())
            .is_some_and(|(d, w)| w.deezer_id.is_some() && Some(d.id) != w.deezer_id)
    {
        // Two plausible people, two incompatible identifiers.
        return (info, None);
    }

    // A short alias has too little information to guess between homonyms.
    // Only publish it when two providers agree on a stable identifier.
    let distinctive = name.split_whitespace().count() >= 2;
    if !distinctive && !audio_link && !deezer_link {
        return (info, None);
    }

    if let Some(wiki) = wiki {
        info.biography = wiki.biography;
        info.url = wiki.url;
        info.image_url = wiki.image_url;
        // Only extend the Wikipedia profile from a matching provider entity.
        if info.image_url.is_empty() && audio_link {
            info.image_url = audiodb
                .as_ref()
                .map_or_else(String::new, AudioDbArtistItem::best_image);
        }
        if deezer_link {
            let owner = deezer.as_ref().expect("matched Deezer entity");
            if info.image_url.is_empty() {
                info.image_url = owner.best_image();
            }
            return (info, Some(owner.id));
        }
        return (info, None);
    }
    if let Some(audio) = audiodb {
        info.biography = audio.biography();
        info.image_url = audio.best_image();
        if !info.biography.is_empty() || !info.image_url.is_empty() {
            return (info, None);
        }
    }
    if let Some(deezer) = deezer {
        info.image_url = deezer.best_image();
        return (info, Some(deezer.id));
    }
    (info, None)
}

// --- Deezer API ---

#[derive(Debug, Deserialize)]
struct DeezerArtistSearchResponse {
    #[serde(default)]
    data: Vec<DeezerArtistItem>,
}

#[derive(Debug, Deserialize)]
struct DeezerArtistItem {
    id: u64,
    #[serde(default)]
    name: String,
    #[serde(default)]
    link: String,
    #[serde(default)]
    picture_xl: String,
    #[serde(default)]
    picture_big: String,
    #[serde(default)]
    picture_medium: String,
    #[serde(default)]
    picture: String,
}

impl PartialEq for DeezerArtistItem {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl DeezerArtistItem {
    fn verified_url(&self) -> Option<String> {
        if self.id == 0 {
            return None;
        }
        let url = reqwest::Url::parse(&self.link).ok()?;
        if url.scheme() != "https"
            || !matches!(url.host_str(), Some("www.deezer.com" | "deezer.com"))
            || !url.username().is_empty()
            || url.password().is_some()
            || url.port_or_known_default() != Some(443)
        {
            return None;
        }
        let path: Vec<_> = url.path_segments()?.filter(|s| !s.is_empty()).collect();
        let path = match path.as_slice() {
            [kind, id] | [_, kind, id] if *kind == "artist" => id,
            _ => return None,
        };
        (path.parse::<u64>().ok()? == self.id)
            .then(|| format!("https://www.deezer.com/artist/{}", self.id))
    }

    fn best_image(&self) -> String {
        [
            &self.picture_big,
            &self.picture_xl,
            &self.picture_medium,
            &self.picture,
        ]
        .iter()
        .filter(|value| !is_deezer_placeholder(value))
        .map(|value| https_asset(value, "dzcdn.net"))
        .find(|value| !value.is_empty())
        .unwrap_or_default()
    }
}

fn is_deezer_placeholder(url: &str) -> bool {
    url.contains("/artist//")
}

fn select_deezer(search: DeezerArtistSearchResponse, name: &str) -> Candidate<DeezerArtistItem> {
    match one_identity(
        search
            .data
            .into_iter()
            .filter(|a| same_artist(&a.name, name)),
    ) {
        Candidate::Unique(value) if value.verified_url().is_none() => Candidate::Missing,
        other => other,
    }
}

async fn fetch_deezer_artist(http: &reqwest::Client, name: &str) -> Candidate<DeezerArtistItem> {
    let Ok(resp) = http
        .get("https://api.deezer.com/search/artist")
        .header("User-Agent", USER_AGENT)
        .timeout(HTTP_TIMEOUT)
        .query(&[("q", name), ("limit", "8")])
        .send()
        .await
    else {
        return Candidate::Missing;
    };
    if !resp.status().is_success() {
        return Candidate::Missing;
    }
    json_body(resp)
        .await
        .map_or(Candidate::Missing, |search| select_deezer(search, name))
}

fn select_deezer_related(search: DeezerArtistSearchResponse, owner: u64) -> Vec<SimilarArtist> {
    let mut seen = std::collections::HashSet::new();
    search
        .data
        .into_iter()
        .filter_map(|a| {
            if a.id == owner || a.name.trim().is_empty() || !seen.insert(a.id) {
                return None;
            }
            Some(SimilarArtist {
                url: a.verified_url()?,
                image_url: a.best_image(),
                name: a.name,
            })
        })
        .take(6)
        .collect()
}

async fn fetch_deezer_related(http: &reqwest::Client, owner: u64) -> Vec<SimilarArtist> {
    let Ok(resp) = http
        .get(format!("https://api.deezer.com/artist/{owner}/related"))
        .header("User-Agent", USER_AGENT)
        .timeout(HTTP_TIMEOUT)
        .query(&[("limit", "8")])
        .send()
        .await
    else {
        return Vec::new();
    };
    if !resp.status().is_success() {
        return Vec::new();
    }
    json_body(resp)
        .await
        .map_or_else(Vec::new, |search| select_deezer_related(search, owner))
}

// --- TheAudioDB ---

#[derive(Debug, Deserialize)]
struct AudioDbSearchResponse {
    artists: Option<Vec<AudioDbArtistItem>>,
}

#[derive(Debug, Deserialize)]
struct AudioDbArtistItem {
    #[serde(default, rename = "idArtist", deserialize_with = "null_string")]
    id: String,
    #[serde(default, rename = "strArtist", deserialize_with = "null_string")]
    name: String,
    #[serde(default, rename = "strMusicBrainzID", deserialize_with = "null_string")]
    mbid: String,
    #[serde(default, rename = "strArtistThumb", deserialize_with = "null_string")]
    thumb: String,
    #[serde(default, rename = "strArtistCutout", deserialize_with = "null_string")]
    cutout: String,
    #[serde(default, rename = "strBiographyEN")]
    biography_en: Option<String>,
    #[serde(default, rename = "strBiographyES")]
    biography_es: Option<String>,
    #[serde(default, rename = "strBiography")]
    biography_legacy: Option<String>,
}

impl PartialEq for AudioDbArtistItem {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id && self.mbid.eq_ignore_ascii_case(&other.mbid)
    }
}

impl AudioDbArtistItem {
    fn best_image(&self) -> String {
        [&self.thumb, &self.cutout]
            .into_iter()
            .map(|value| https_asset(value, "theaudiodb.com"))
            .find(|value| !value.is_empty())
            .unwrap_or_default()
    }

    fn biography(&self) -> String {
        [
            &self.biography_es,
            &self.biography_en,
            &self.biography_legacy,
        ]
        .into_iter()
        .filter_map(|value| value.as_deref())
        .map(str::trim)
        .find(|value| plausible_biography(value) && subject_in_intro(value, &self.name))
        .unwrap_or_default()
        .to_owned()
    }
}

fn select_audiodb(search: AudioDbSearchResponse, name: &str) -> Candidate<AudioDbArtistItem> {
    match one_identity(
        search
            .artists
            .unwrap_or_default()
            .into_iter()
            .filter(|a| same_artist(&a.name, name)),
    ) {
        Candidate::Unique(value)
            if !is_mbid(&value.mbid) && !value.id.parse::<u64>().is_ok_and(|id| id > 0) =>
        {
            Candidate::Missing
        }
        other => other,
    }
}

async fn fetch_theaudiodb_artist(
    http: &reqwest::Client,
    name: &str,
) -> Candidate<AudioDbArtistItem> {
    let Ok(resp) = http
        .get(format!(
            "https://www.theaudiodb.com/api/v1/json/{AUDIODB_KEY}/search.php"
        ))
        .header("User-Agent", USER_AGENT)
        .timeout(HTTP_TIMEOUT)
        .query(&[("s", name)])
        .send()
        .await
    else {
        return Candidate::Missing;
    };
    if !resp.status().is_success() {
        return Candidate::Missing;
    }
    json_body(resp)
        .await
        .map_or(Candidate::Missing, |search| select_audiodb(search, name))
}

// --- Wikipedia + public Wikidata statements ---

#[derive(Debug)]
struct WikiArtistData {
    qid: String,
    biography: String,
    url: String,
    image_url: String,
    mbid: Option<String>,
    deezer_id: Option<u64>,
}

impl PartialEq for WikiArtistData {
    fn eq(&self, other: &Self) -> bool {
        self.qid == other.qid
    }
}

#[derive(Debug, Default, Deserialize)]
struct WikiSummaryResponse {
    #[serde(rename = "type", default)]
    page_type: String,
    #[serde(default)]
    lang: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    wikibase_item: String,
    #[serde(default)]
    extract: String,
    #[serde(default)]
    thumbnail: Option<WikiThumbnail>,
}

#[derive(Debug, Deserialize)]
struct WikiThumbnail {
    #[serde(default)]
    source: String,
}

#[derive(Debug, Deserialize)]
struct MediaWikiSearchResponse {
    query: Option<MediaWikiQuery>,
}

#[derive(Debug, Deserialize)]
struct MediaWikiQuery {
    #[serde(default)]
    search: Vec<MediaWikiSearchHit>,
}

#[derive(Debug, Deserialize)]
struct MediaWikiSearchHit {
    ns: i32,
    title: String,
}

fn wiki_title_matches(title: &str, name: &str) -> bool {
    let title = title.replace('_', " ");
    if same_artist(&title, name) {
        return !non_artist_topic(&title);
    }
    title.rsplit_once(" (").is_some_and(|(base, role)| {
        role.strip_suffix(')').is_some_and(|role| {
            same_artist(base, name) && musical_role(role) && !non_artist_topic(title.as_str())
        })
    })
}

fn non_artist_topic(text: &str) -> bool {
    let text = text.trim().to_lowercase();
    [
        "list ",
        "a list ",
        "lists ",
        "lista ",
        "listas ",
        "anexo:",
        "category:",
        "categoría:",
        "discography ",
        "discografía ",
        "timeline ",
    ]
    .iter()
    .any(|p| text.starts_with(p))
        || [
            "disambiguation",
            "desambiguación",
            "surnames",
            "given name",
            "fictional character",
            "municipality",
            "locality",
            "municipio",
            "localidad",
            "personaje ficticio",
            "apellidos",
        ]
        .iter()
        .any(|s| text.contains(s))
}

fn non_artist_description(text: &str) -> bool {
    non_artist_topic(text)
        || [
            "town",
            "city",
            "village",
            "ciudad",
            "pueblo",
            "album",
            "álbum",
            "song",
            "canción",
            "novel",
            "película",
            "film",
        ]
        .iter()
        .any(|word| {
            let text = text.to_lowercase();
            text.starts_with(&format!("{word} ")) || text.ends_with(&format!(" {word}"))
        })
}

fn plausible_biography(text: &str) -> bool {
    text.trim().chars().count() >= 24 && !non_artist_topic(text)
}

fn subject_in_intro(text: &str, name: &str) -> bool {
    let intro: String = text.chars().take(420).collect();
    let key = artist_key(name);
    if key.is_empty() || !musical_role(&intro) {
        return false;
    }
    let intro = artist_key(&intro);
    intro.match_indices(&key).any(|(i, hit)| {
        let before = intro[..i].chars().next_back();
        let after = intro[i + hit.len()..].chars().next();
        !before.is_some_and(char::is_alphanumeric) && !after.is_some_and(char::is_alphanumeric)
    })
}

fn musical_role(text: &str) -> bool {
    let text = text.to_lowercase();
    let roles = [
        "musician",
        "singer",
        "rapper",
        "composer",
        "guitarist",
        "bassist",
        "drummer",
        "pianist",
        "vocalist",
        "dj",
        "songwriter",
        "band",
        "orchestra",
        "ensemble",
        "cantante",
        "rapero",
        "rapera",
        "compositor",
        "compositora",
        "músico",
        "música",
        "banda",
        "orquesta",
        "vocalista",
        "guitarrista",
        "bajista",
        "baterista",
        "pianista",
        "cantautor",
        "cantautora",
        "dúo",
        "duo",
    ];
    text.split(|c: char| !c.is_alphabetic())
        .any(|w| roles.contains(&w))
        || [
            "record producer",
            "music group",
            "music duo",
            "music producer",
            "musical group",
            "grupo de música",
            "productor musical",
            "productora musical",
        ]
        .iter()
        .any(|phrase| text.contains(phrase))
}

fn verified_wiki(s: WikiSummaryResponse, lang: &str, name: &str) -> Option<WikiArtistData> {
    if s.page_type != "standard"
        || s.lang != lang
        || !qid(&s.wikibase_item)
        || !wiki_title_matches(&s.title, name)
        || !musical_role(&s.description)
        || non_artist_description(&s.description)
        || !plausible_biography(&s.extract)
        || !subject_in_intro(&s.extract, name)
    {
        return None;
    }
    Some(WikiArtistData {
        qid: s.wikibase_item,
        biography: s.extract.trim().to_owned(),
        url: format!(
            "https://{lang}.wikipedia.org/wiki/{}",
            encode_wiki_path_segment(&s.title)
        ),
        image_url: s.thumbnail.map_or_else(String::new, |img| {
            https_asset(&img.source, "upload.wikimedia.org")
        }),
        mbid: None,
        deezer_id: None,
    })
}

async fn fetch_wikipedia_artist(http: &reqwest::Client, name: &str) -> Candidate<WikiArtistData> {
    let mut result = fetch_wikipedia_for_lang(http, name, "es").await;
    if matches!(result, Candidate::Missing) {
        result = fetch_wikipedia_for_lang(http, name, "en").await;
    }
    if let Candidate::Unique(artist) = &mut result {
        let (mbid, deezer_id) = wikidata_artist_ids(http, &artist.qid).await;
        artist.mbid = mbid;
        artist.deezer_id = deezer_id;
    }
    result
}

// One in flight and at most 150 requests/minute per Ciacco process. Once the
// server asks for backoff, skip new API work rather than leaving UI slots held.
static WIKI_NEXT: tokio::sync::Mutex<Option<std::time::Instant>> =
    tokio::sync::Mutex::const_new(None);

async fn wikimedia_json<T: serde::de::DeserializeOwned>(req: reqwest::RequestBuilder) -> Option<T> {
    let mut next = WIKI_NEXT.lock().await;
    if let Some(delay) =
        next.and_then(|deadline| deadline.checked_duration_since(std::time::Instant::now()))
    {
        if delay > Duration::from_millis(400) {
            return None;
        }
        tokio::time::sleep(delay).await;
    }
    let resp = req
        .header("User-Agent", USER_AGENT)
        .timeout(HTTP_TIMEOUT)
        .send()
        .await
        .ok()?;
    if matches!(resp.status().as_u16(), 429 | 503) {
        let secs = resp
            .headers()
            .get("retry-after")
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.parse::<u64>().ok())
            .unwrap_or(60)
            .clamp(5, 3600);
        *next = Some(std::time::Instant::now() + Duration::from_secs(secs));
        return None;
    }
    *next = Some(std::time::Instant::now() + Duration::from_millis(400));
    if !resp.status().is_success() {
        return None;
    }
    json_body(resp).await
}

async fn fetch_wikipedia_for_lang(
    http: &reqwest::Client,
    name: &str,
    lang: &str,
) -> Candidate<WikiArtistData> {
    let url = format!("https://{lang}.wikipedia.org/w/api.php");
    let query = [
        ("action", "query"),
        ("list", "search"),
        ("srnamespace", "0"),
        ("srsearch", name),
        ("srlimit", "8"),
        ("format", "json"),
    ];
    let Some(search): Option<MediaWikiSearchResponse> =
        wikimedia_json(http.get(url).query(&query)).await
    else {
        return Candidate::Missing;
    };
    let Some(query) = search.query else {
        return Candidate::Missing;
    };
    let titles: Vec<_> = query
        .search
        .into_iter()
        .filter(|hit| hit.ns == 0 && wiki_title_matches(&hit.title, name))
        .collect();
    if titles.len() > 3 {
        return Candidate::Ambiguous;
    }
    let mut valid = Vec::new();
    for hit in titles {
        let encoded = encode_wiki_path_segment(&hit.title);
        let url = format!("https://{lang}.wikipedia.org/api/rest_v1/page/summary/{encoded}");
        if let Some(summary) = wikimedia_json(http.get(url)).await {
            if let Some(artist) = verified_wiki(summary, lang, name) {
                valid.push(artist);
            }
        }
    }
    one_identity(valid)
}

fn claim_id(value: &serde_json::Value, entity: &str, property: &str) -> Option<String> {
    let values = value
        .get("entities")?
        .get(entity)?
        .get("claims")?
        .get(property)?
        .as_array()?;
    let mut ids = values
        .iter()
        .filter(|v| v["rank"].as_str() != Some("deprecated"))
        .filter_map(|v| {
            v.pointer("/mainsnak/datavalue/value")
                .and_then(serde_json::Value::as_str)
        })
        .filter(|id| !id.is_empty());
    let first = ids.next()?;
    ids.all(|id| id.eq_ignore_ascii_case(first))
        .then(|| first.to_owned())
}

async fn wikidata_artist_ids(
    http: &reqwest::Client,
    entity: &str,
) -> (Option<String>, Option<u64>) {
    // Only an already-matched public Q identifier leaves for this endpoint.
    if !qid(entity) {
        return (None, None);
    }
    let req = http.get("https://www.wikidata.org/w/api.php").query(&[
        ("action", "wbgetentities"),
        ("ids", entity),
        ("props", "claims"),
        ("format", "json"),
    ]);
    let Some(value) = wikimedia_json::<serde_json::Value>(req).await else {
        return (None, None);
    };
    (
        claim_id(&value, entity, "P434").filter(|id| is_mbid(id)),
        claim_id(&value, entity, "P2722")
            .and_then(|id| id.parse::<u64>().ok())
            .filter(|id| *id > 0),
    )
}

fn encode_wiki_path_segment(input: &str) -> String {
    let replaced = input.trim().replace(' ', "_");
    encode_url_segment(&replaced)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_cache_path(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "ciacco_artist_cache_{}_{}.json",
            name,
            std::process::id()
        ))
    }

    #[test]
    fn artist_cache_read_write_and_ttl_eviction() {
        let path = temp_cache_path("ttl");
        let _ = std::fs::remove_file(&path);

        let ttl = 14 * 24 * 60 * 60;
        let cache = ArtistInfoCache::with_config(path.clone(), 150, ttl);

        let info = ArtistInfo {
            name: "Daft Punk".to_string(),
            biography: "French electronic music duo.".to_string(),
            url: "https://en.wikipedia.org/wiki/Daft_Punk".to_string(),
            image_url: "https://example.com/daft.jpg".to_string(),
            image_path: String::new(),
            similar_artists: vec![SimilarArtist {
                name: "Justice".to_string(),
                url: "https://www.deezer.com/artist/1".to_string(),
                image_url: "https://example.com/justice.jpg".to_string(),
            }],
        };

        let t0 = 1_700_000_000;
        cache.insert("Daft Punk", info, t0);

        let reloaded = ArtistInfoCache::with_config(path.clone(), 150, ttl);
        let hit = reloaded
            .get("daft punk", t0 + 100)
            .expect("expected cache hit from disk");
        assert_eq!(hit.name, "Daft Punk");
        assert_eq!(hit.similar_artists.len(), 1);
        assert_eq!(hit.similar_artists[0].name, "Justice");

        assert!(reloaded.get("Daft Punk", t0 + ttl + 1).is_none());

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn artist_cache_evicts_oldest_when_max_entries_reached() {
        let path = temp_cache_path("max");
        let _ = std::fs::remove_file(&path);

        let cache = ArtistInfoCache::with_config(path.clone(), 2, 3600);
        let make = |name: &str| ArtistInfo {
            name: name.to_string(),
            ..ArtistInfo::default()
        };

        cache.insert("Artist A", make("Artist A"), 100);
        cache.insert("Artist B", make("Artist B"), 200);
        cache.insert("Artist C", make("Artist C"), 300);

        assert!(
            cache.get("Artist A", 350).is_none(),
            "oldest should be evicted"
        );
        assert!(cache.get("Artist B", 350).is_some());
        assert!(cache.get("Artist C", 350).is_some());

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn encodes_wiki_path_segments() {
        assert_eq!(encode_wiki_path_segment("Daft Punk"), "Daft_Punk");
        assert_eq!(encode_wiki_path_segment("AC/DC"), "AC%2FDC");
    }

    #[test]
    fn deezer_generic_avatar_is_not_a_portrait() {
        assert!(is_deezer_placeholder(
            "https://cdn-images.dzcdn.net/images/artist//1000x1000-000000-80-0-0.jpg"
        ));
        assert!(!is_deezer_placeholder(
            "https://cdn-images.dzcdn.net/images/artist/d436860d1533979131de7c05347420c5/500x500-000000-80-0-0.jpg"
        ));
    }

    #[test]
    fn audiodb_portrait_prefers_thumb_then_cutout() {
        let make = |thumb: &str, cutout: &str| AudioDbArtistItem {
            id: "12".into(),
            name: "X".into(),
            mbid: String::new(),
            thumb: thumb.to_string(),
            cutout: cutout.to_string(),
            biography_en: None,
            biography_es: None,
            biography_legacy: None,
        };
        let thumb = "https://www.theaudiodb.com/images/t.jpg";
        let cutout = "https://www.theaudiodb.com/images/c.png";
        assert_eq!(make(thumb, cutout).best_image(), thumb);
        assert_eq!(
            make("https://example.invalid/x", cutout).best_image(),
            cutout
        );
        assert_eq!(make("", "").best_image(), "");
    }

    #[test]
    fn image_file_names_are_stable_and_keyed_by_url() {
        let a = image_file_name("https://cdn.example.com/a.jpg?x=1");
        assert_eq!(a, image_file_name("https://cdn.example.com/a.jpg?x=1"));
        assert_eq!(a.len(), 16 + 4);
        assert!(a.ends_with(".jpg"));
        assert_ne!(a, image_file_name("https://cdn.example.com/b.jpg?x=1"));
        assert!(image_file_name("https://cdn.example.com/a.webp").ends_with(".webp"));
        assert!(image_file_name("https://cdn.example.com/a").ends_with(".jpg"));
    }

    const MBID: &str = "63e17de0-0e90-4a2e-87b6-5778cbce1b31";
    const OTHER_MBID: &str = "12345678-1234-1234-9234-123456789abc";

    fn wiki_fixture(title: &str, description: &str, extract: &str) -> WikiSummaryResponse {
        serde_json::from_value(serde_json::json!({
            "type":"standard", "lang":"es", "title":title,
            "description":description, "extract":extract, "wikibase_item":"Q1001",
            "thumbnail":{"source":"https://upload.wikimedia.org/wikipedia/commons/x.jpg"}
        }))
        .unwrap()
    }

    fn catalog_audio(name: &str, mbid: &str) -> AudioDbArtistItem {
        serde_json::from_value(serde_json::json!({
            "idArtist":"101", "strArtist":name, "strMusicBrainzID":mbid,
            "strArtistThumb":null,
            "strBiographyES":format!("{name} es una cantante y compositora peruana."),
            "strBiographyEN":format!("{name} is a singer and songwriter.")
        }))
        .unwrap()
    }

    fn catalog_deezer(name: &str, id: u64) -> DeezerArtistItem {
        serde_json::from_value(serde_json::json!({
            "id":id, "name":name,
            "link":format!("https://www.deezer.com/es/artist/{id}"),
            "picture_big":"https://cdn-images.dzcdn.net/images/artist/abcdef/500.jpg"
        }))
        .unwrap()
    }

    #[test]
    fn wiki_rejects_lists_places_alias_collisions_and_wrong_language() {
        assert!(verified_wiki(
            wiki_fixture(
                "List of people from St Albans",
                "musicians",
                "A list of people from St Albans. Cyclo is a singer."
            ),
            "es",
            "Cyclo"
        )
        .is_none());
        for (title, description, extract) in [
            (
                "Cyclo",
                "banda peruana",
                "Lista de personas de otro pueblo. Cyclo es una banda.",
            ),
            (
                "Cyclo",
                "localidad del Perú",
                "Cyclo es una localidad visitada por un cantante.",
            ),
            (
                "Cyclo (álbum)",
                "álbum de una banda",
                "Cyclo es un disco de una banda peruana.",
            ),
            (
                "Anexo:Cyclo",
                "banda",
                "Cyclo es una banda local de larga trayectoria.",
            ),
            (
                "Cyclo Kid",
                "banda peruana",
                "Cyclo Kid es una banda local de larga trayectoria.",
            ),
            (
                "Cyclo",
                "cantante peruano",
                "Dante es un cantante con una larga trayectoria.",
            ),
        ] {
            assert!(
                verified_wiki(wiki_fixture(title, description, extract), "es", "Cyclo").is_none(),
                "{title} / {description}"
            );
        }
        let mut disambiguation =
            wiki_fixture("Cyclo", "banda de música", "Cyclo es una banda peruana.");
        disambiguation.page_type = "disambiguation".into();
        assert!(verified_wiki(disambiguation, "es", "Cyclo").is_none());
        let summary = wiki_fixture(
            "Cyclo (cantante)",
            "cantante peruano",
            "Cyclo es un cantante peruano reconocido.",
        );
        assert!(verified_wiki(summary, "en", "Cyclo").is_none());
    }

    #[test]
    fn spanish_wiki_matches_authority_ids_before_adding_related_owner() {
        let mut wiki = verified_wiki(
            wiki_fixture(
                "Cyclo (cantante)",
                "cantante peruano",
                "Cyclo es un cantante peruano de música electrónica.",
            ),
            "es",
            "Cyclo",
        )
        .unwrap();
        let claims = serde_json::json!({"entities":{"Q1001":{"claims":{
            "P434":[{"rank":"normal","mainsnak":{"datavalue":{"value": MBID}}},
                     {"rank":"deprecated","mainsnak":{"datavalue":{"value": OTHER_MBID}}}],
            "P2722":[{"rank":"normal","mainsnak":{"datavalue":{"value":"42"}}}]
        }}}});
        wiki.mbid = claim_id(&claims, "Q1001", "P434");
        wiki.deezer_id = claim_id(&claims, "Q1001", "P2722").and_then(|id| id.parse().ok());
        let (info, owner) = resolve_artist(
            "Cyclo",
            Candidate::Unique(catalog_deezer("Cyclo", 42)),
            Candidate::Unique(catalog_audio("Cyclo", MBID)),
            Candidate::Unique(wiki),
        );
        assert_eq!(owner, Some(42));
        assert_eq!(
            info.url,
            "https://es.wikipedia.org/wiki/Cyclo_%28cantante%29"
        );
        assert!(info.biography.starts_with("Cyclo es un cantante peruano"));
        let rel = DeezerArtistSearchResponse {
            data: vec![
                catalog_deezer("Cyclo", 42),
                catalog_deezer("Dante Fixture", 90),
                catalog_deezer("Dante Fixture", 90),
            ],
        };
        let related = select_deezer_related(rel, owner.unwrap());
        assert_eq!(related.len(), 1);
        assert_eq!(related[0].url, "https://www.deezer.com/artist/90");
    }

    #[test]
    fn ambiguous_ids_abstain_and_independent_profiles_never_merge() {
        let ambiguous = select_deezer(
            DeezerArtistSearchResponse {
                data: vec![catalog_deezer("Dante", 42), catalog_deezer("dante", 43)],
            },
            "Dante",
        );
        assert!(matches!(ambiguous, Candidate::Ambiguous));
        let different = select_deezer(
            DeezerArtistSearchResponse {
                data: vec![catalog_deezer("AC DC", 2)],
            },
            "AC/DC",
        );
        assert!(matches!(different, Candidate::Missing));
        let mut forged = catalog_deezer("Cyclo", 42);
        forged.link = "https://www.deezer.com/artist/99".into();
        assert!(matches!(
            select_deezer(DeezerArtistSearchResponse { data: vec![forged] }, "Cyclo"),
            Candidate::Missing
        ));
        let duplicate = select_deezer(
            DeezerArtistSearchResponse {
                data: vec![catalog_deezer("Cyclo", 42), catalog_deezer("Cyclo", 42)],
            },
            "Cyclo",
        );
        let (unknown, similar) =
            resolve_artist("Cyclo", duplicate, Candidate::Missing, Candidate::Missing);
        assert!(unknown.biography.is_empty() && unknown.image_url.is_empty() && similar.is_none());

        let mut wiki = verified_wiki(
            wiki_fixture(
                "Dante Fixture",
                "cantante peruano",
                "Dante Fixture es un cantante peruano muy reconocido.",
            ),
            "es",
            "Dante Fixture",
        )
        .unwrap();
        wiki.mbid = Some(MBID.into());
        let (unknown, similar) = resolve_artist(
            "Dante Fixture",
            Candidate::Missing,
            Candidate::Unique(catalog_audio("Dante Fixture", OTHER_MBID)),
            Candidate::Unique(wiki),
        );
        assert!(unknown.biography.is_empty() && similar.is_none());
        let wiki = verified_wiki(
            wiki_fixture(
                "Dante Fixture",
                "cantante peruano",
                "Dante Fixture es un cantante peruano muy reconocido.",
            ),
            "es",
            "Dante Fixture",
        )
        .unwrap();
        let (profile, similar) = resolve_artist(
            "Dante Fixture",
            Candidate::Unique(catalog_deezer("Dante Fixture", 42)),
            Candidate::Missing,
            Candidate::Unique(wiki),
        );
        assert!(profile.biography.starts_with("Dante Fixture"));
        assert!(
            similar.is_none(),
            "must not borrow relations from a name match"
        );
    }

    #[test]
    fn legacy_cache_never_becomes_valid_when_another_credit_finishes() {
        let path = temp_cache_path("identity");
        let raw = serde_json::json!({"entries":{"dante":{"info":{"name":"Dante",
            "biography":"A list of people from St Albans.",
            "url":"https://en.wikipedia.org/wiki/List","imageUrl":"","imagePath":"",
            "similarArtists":[]},"fetched_at_secs":100}}});
        std::fs::write(&path, serde_json::to_vec(&raw).unwrap()).unwrap();
        let cache = ArtistInfoCache::with_config(path.clone(), 100, 1000);
        assert!(cache.get("Dante", 120).is_none());
        let cycle = ArtistInfo {
            name: "Cyclo".into(),
            biography: "Cyclo es artista.".into(),
            ..Default::default()
        };
        cache.insert("Dante", cycle.clone(), 120); // late callback must not be cached under current selection
        assert!(cache.get("Dante", 121).is_none());
        cache.insert("Cyclo", cycle, 130);
        cache.insert(
            "Dante & Cyclo",
            ArtistInfo {
                name: "Dante & Cyclo".into(),
                ..Default::default()
            },
            140,
        );
        let disk = ArtistInfoCache::with_config(path.clone(), 100, 1000);
        assert!(disk.get("Dante", 150).is_none());
        assert_eq!(
            disk.get("Cyclo", 150).unwrap().biography,
            "Cyclo es artista."
        );
        assert!(disk.get("Dante & Cyclo", 150).unwrap().biography.is_empty());
        let _ = std::fs::remove_file(&path);
    }

    fn synthetic_jpeg(size: u32) -> Vec<u8> {
        let rgb = image::RgbImage::from_fn(size, size, |x, y| {
            image::Rgb([(x % 256) as u8, (y % 256) as u8, 128])
        });
        let mut out = Vec::new();
        JpegEncoder::new_with_quality(&mut out, 90)
            .encode(rgb.as_raw(), size, size, ExtendedColorType::Rgb8)
            .expect("encode synthetic jpeg");
        out
    }

    #[test]
    fn portraits_are_downscaled_before_they_reach_the_webview() {
        let shrunk = shrink_portrait(&synthetic_jpeg(1000), "jpg").expect("large portrait shrinks");
        let decoded = image::load_from_memory(&shrunk).expect("decoded shrunk portrait");
        assert_eq!((decoded.width(), decoded.height()), (512, 512));

        assert!(
            shrink_portrait(&synthetic_jpeg(200), "jpg").is_none(),
            "small portraits must keep their original bytes"
        );
    }
}
