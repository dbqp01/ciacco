//! Artist Info integration: Deezer profile & related artists + Wikipedia REST summary
//! with a 14-day persistent JSON disk cache (max 150 entries).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::integrations::{json_body, IntegrationsResult, ARTIST_INFO_CACHE_TTL_DAYS};
use crate::models::{ArtistInfo, SimilarArtist};

const MAX_CACHE_ENTRIES: usize = 150;
const CACHE_TTL_SECS: u64 = ARTIST_INFO_CACHE_TTL_DAYS * 24 * 60 * 60;
const HTTP_TIMEOUT: Duration = Duration::from_secs(5);
const USER_AGENT: &str = concat!(
    "Dafhi/",
    env!("CARGO_PKG_VERSION"),
    " (https://github.com/dbqp01/dopamine-v2)"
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

/// Persistent JSON cache for artist info (`<appData>/Dopamine/Cache/artist-info-cache.json`).
pub struct ArtistInfoCache {
    path: PathBuf,
    max_entries: usize,
    ttl_secs: u64,
    state: Mutex<Option<ArtistCacheFile>>,
}

impl ArtistInfoCache {
    pub fn in_app_data_dir(app_data_dir: &Path) -> Self {
        let path = app_data_dir.join("Cache").join("artist-info-cache.json");
        Self::with_config(path, MAX_CACHE_ENTRIES, CACHE_TTL_SECS)
    }

    pub fn with_config(path: PathBuf, max_entries: usize, ttl_secs: u64) -> Self {
        Self {
            path,
            max_entries,
            ttl_secs,
            state: Mutex::new(None),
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
        // Write a sibling temp file and rename it into place so a crash mid-write
        // cannot leave a truncated cache that resets to default on next launch.
        let tmp_path = path.with_extension("json.tmp");
        if let Err(error) = std::fs::write(&tmp_path, json) {
            log::warn!("[ArtistInfo] Failed to write artist cache: {error}");
            return;
        }
        if path.exists() {
            // Windows rename does not replace an existing file.
            let _ = std::fs::remove_file(path);
        }
        if let Err(error) = std::fs::rename(&tmp_path, path) {
            log::warn!("[ArtistInfo] Failed to replace artist cache: {error}");
            let _ = std::fs::remove_file(&tmp_path);
        }
    }

    pub fn get(&self, artist_name: &str, now_secs: u64) -> Option<ArtistInfo> {
        let key = Self::normalize_key(artist_name);
        if key.is_empty() {
            return None;
        }

        let mut guard = self.state.lock().ok()?;
        if guard.is_none() {
            *guard = Some(Self::load_from_disk(&self.path));
        }

        let cache = guard.as_mut()?;
        if let Some(entry) = cache.entries.get(&key) {
            if now_secs.saturating_sub(entry.fetched_at_secs) < self.ttl_secs {
                return Some(entry.info.clone());
            }
            // Expired — evict and persist.
            cache.entries.remove(&key);
            Self::save_to_disk(&self.path, cache);
        }

        None
    }

    pub fn insert(&self, artist_name: &str, info: ArtistInfo, now_secs: u64) {
        let key = Self::normalize_key(artist_name);
        if key.is_empty() {
            return;
        }

        let Ok(mut guard) = self.state.lock() else {
            return;
        };
        if guard.is_none() {
            *guard = Some(Self::load_from_disk(&self.path));
        }
        let Some(cache) = guard.as_mut() else {
            return;
        };

        // 1. Evict expired entries.
        let ttl = self.ttl_secs;
        cache
            .entries
            .retain(|_, v| now_secs.saturating_sub(v.fetched_at_secs) < ttl);

        // 2. Enforce max_entries by evicting oldest entries first.
        while cache.entries.len() >= self.max_entries && !cache.entries.contains_key(&key) {
            if let Some(oldest_key) = cache
                .entries
                .iter()
                .min_by_key(|(_, v)| v.fetched_at_secs)
                .map(|(k, _)| k.clone())
            {
                cache.entries.remove(&oldest_key);
            } else {
                break;
            }
        }

        cache.entries.insert(
            key,
            CachedArtistEntry {
                info,
                fetched_at_secs: now_secs,
            },
        );
        Self::save_to_disk(&self.path, cache);
    }
}

fn current_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Fetch artist info from local 14-day cache, or in parallel from Deezer + Wikipedia on cache miss.
pub async fn get_artist_info(
    http: &reqwest::Client,
    cache: &ArtistInfoCache,
    artist_name: &str,
) -> IntegrationsResult<ArtistInfo> {
    let trimmed = artist_name.trim();
    if trimmed.is_empty() {
        return Ok(ArtistInfo::default());
    }

    let now = current_unix_secs();
    if let Some(mut cached) = cache.get(trimmed, now) {
        // Always guarantee the real artist name is preserved.
        if cached.name.trim().is_empty() || cached.name.eq_ignore_ascii_case("unknown artist") {
            cached.name = trimmed.to_string();
        }
        return Ok(cached);
    }

    let (deezer_opt, wiki_opt) = tokio::join!(
        fetch_deezer_artist(http, trimmed),
        fetch_wikipedia_summary(http, trimmed, "en")
    );

    let mut info = ArtistInfo {
        name: trimmed.to_string(),
        biography: String::new(),
        url: String::new(),
        image_url: String::new(),
        similar_artists: Vec::new(),
    };

    if let Some(dz) = deezer_opt {
        if !dz.image_url.is_empty() {
            info.image_url = dz.image_url;
        }
        if !dz.url.is_empty() {
            info.url = dz.url;
        }
        info.similar_artists = dz.similar_artists;
    }

    if let Some(wiki) = wiki_opt {
        if !wiki.biography.is_empty() {
            info.biography = wiki.biography;
        }
        if !wiki.url.is_empty() {
            info.url = wiki.url;
        }
        if info.image_url.is_empty() && !wiki.image_url.is_empty() {
            info.image_url = wiki.image_url;
        }
    }

    // Only cache when we actually fetched at least one piece of metadata.
    let has_data = !info.biography.is_empty()
        || !info.image_url.is_empty()
        || !info.url.is_empty()
        || !info.similar_artists.is_empty();
    if has_data {
        cache.insert(trimmed, info.clone(), now);
    }

    Ok(info)
}

// --- Deezer API ---

struct DeezerArtistData {
    url: String,
    image_url: String,
    similar_artists: Vec<SimilarArtist>,
}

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

impl DeezerArtistItem {
    fn best_image(&self) -> String {
        for candidate in [
            &self.picture_xl,
            &self.picture_big,
            &self.picture_medium,
            &self.picture,
        ] {
            if !candidate.trim().is_empty() {
                return candidate.clone();
            }
        }
        String::new()
    }
}

async fn fetch_deezer_artist(
    http: &reqwest::Client,
    artist_name: &str,
) -> Option<DeezerArtistData> {
    let resp = http
        .get("https://api.deezer.com/search/artist")
        .header("User-Agent", USER_AGENT)
        .timeout(HTTP_TIMEOUT)
        .query(&[("q", artist_name), ("limit", "5")])
        .send()
        .await
        .ok()?;

    if !resp.status().is_success() {
        return None;
    }

    let search: DeezerArtistSearchResponse = json_body(resp).await?;
    let target_lower = artist_name.to_lowercase();
    let artist = search
        .data
        .iter()
        .find(|a| a.name.to_lowercase() == target_lower)
        .or_else(|| search.data.first())?;

    let artist_id = artist.id;
    let url = artist.link.clone();
    let image_url = artist.best_image();

    // Fetch up to 6 related/similar artists.
    let related_url = format!("https://api.deezer.com/artist/{}/related", artist_id);
    let similar_artists = match http
        .get(&related_url)
        .header("User-Agent", USER_AGENT)
        .timeout(HTTP_TIMEOUT)
        .query(&[("limit", "6")])
        .send()
        .await
    {
        Ok(r) if r.status().is_success() => {
            match json_body::<DeezerArtistSearchResponse>(r).await {
                Some(rel) => rel
                    .data
                    .into_iter()
                    .take(6)
                    .filter(|a| !a.name.trim().is_empty())
                    .map(|a| SimilarArtist {
                        image_url: a.best_image(),
                        name: a.name,
                        url: a.link,
                    })
                    .collect(),
                None => Vec::new(),
            }
        }
        _ => Vec::new(),
    };

    Some(DeezerArtistData {
        url,
        image_url,
        similar_artists,
    })
}

// --- Wikipedia REST + MediaWiki fallback ---

struct WikiArtistData {
    biography: String,
    url: String,
    image_url: String,
}

#[derive(Debug, Deserialize)]
struct WikiSummaryResponse {
    #[serde(rename = "type", default)]
    page_type: String,
    #[serde(default)]
    extract: String,
    #[serde(default)]
    thumbnail: Option<WikiThumbnail>,
    #[serde(default)]
    content_urls: Option<WikiContentUrls>,
}

#[derive(Debug, Deserialize)]
struct WikiThumbnail {
    #[serde(default)]
    source: String,
}

#[derive(Debug, Deserialize)]
struct WikiContentUrls {
    #[serde(default)]
    desktop: Option<WikiDesktopUrl>,
}

#[derive(Debug, Deserialize)]
struct WikiDesktopUrl {
    #[serde(default)]
    page: String,
}

#[derive(Debug, Deserialize)]
struct MediaWikiSearchResponse {
    #[serde(default)]
    query: Option<MediaWikiQuery>,
}

#[derive(Debug, Deserialize)]
struct MediaWikiQuery {
    #[serde(default)]
    search: Vec<MediaWikiSearchHit>,
}

#[derive(Debug, Deserialize)]
struct MediaWikiSearchHit {
    #[serde(default)]
    title: String,
}

async fn fetch_wikipedia_summary(
    http: &reqwest::Client,
    artist_name: &str,
    lang: &str,
) -> Option<WikiArtistData> {
    if let Some(data) = fetch_wikipedia_for_lang(http, artist_name, lang).await {
        return Some(data);
    }
    if !lang.eq_ignore_ascii_case("en") {
        return fetch_wikipedia_for_lang(http, artist_name, "en").await;
    }
    None
}

async fn fetch_wikipedia_for_lang(
    http: &reqwest::Client,
    artist_name: &str,
    lang: &str,
) -> Option<WikiArtistData> {
    // Only the music-focused search is trusted: a direct summary of a common band
    // name can resolve to an unrelated article (Queen, Placebo, Bush...).
    let search_url = format!("https://{}.wikipedia.org/w/api.php", lang);
    let query = format!("{} musician OR band OR singer", artist_name);
    let resp = http
        .get(&search_url)
        .header("User-Agent", USER_AGENT)
        .timeout(HTTP_TIMEOUT)
        .query(&[
            ("action", "query"),
            ("list", "search"),
            ("srsearch", query.as_str()),
            ("srlimit", "3"),
            ("format", "json"),
        ])
        .send()
        .await
        .ok()?;

    if !resp.status().is_success() {
        return None;
    }

    let search_data: MediaWikiSearchResponse = json_body(resp).await?;
    let hits = search_data.query?.search;
    for hit in hits {
        if hit.title.trim().is_empty() {
            continue;
        }
        if let Some(summary) = fetch_wiki_rest_page(http, lang, &hit.title).await {
            if summary.page_type != "disambiguation" && !summary.extract.trim().is_empty() {
                return Some(summary_to_wiki_data(summary));
            }
        }
    }

    None
}

async fn fetch_wiki_rest_page(
    http: &reqwest::Client,
    lang: &str,
    title: &str,
) -> Option<WikiSummaryResponse> {
    let encoded = encode_wiki_path_segment(title);
    let url = format!(
        "https://{}.wikipedia.org/api/rest_v1/page/summary/{}",
        lang, encoded
    );

    let resp = http
        .get(&url)
        .header("User-Agent", USER_AGENT)
        .timeout(HTTP_TIMEOUT)
        .send()
        .await
        .ok()?;

    if !resp.status().is_success() {
        return None;
    }

    json_body(resp).await
}

fn summary_to_wiki_data(summary: WikiSummaryResponse) -> WikiArtistData {
    let url = summary
        .content_urls
        .and_then(|c| c.desktop)
        .map(|d| d.page)
        .unwrap_or_default();
    let image_url = summary.thumbnail.map(|t| t.source).unwrap_or_default();
    WikiArtistData {
        biography: summary.extract.trim().to_string(),
        url,
        image_url,
    }
}

/// Percent-encode a Wikipedia page title for `/page/summary/{title}`.
fn encode_wiki_path_segment(input: &str) -> String {
    let replaced = input.trim().replace(' ', "_");
    let mut out = String::with_capacity(replaced.len());
    for byte in replaced.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*byte as char);
            }
            _ => {
                out.push_str(&format!("%{:02X}", byte));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_cache_path(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "dopamine_artist_cache_{}_{}.json",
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
            similar_artists: vec![SimilarArtist {
                name: "Justice".to_string(),
                url: "https://www.deezer.com/artist/1".to_string(),
                image_url: "https://example.com/justice.jpg".to_string(),
            }],
        };

        let t0 = 1_700_000_000;
        cache.insert("Daft Punk", info.clone(), t0);

        // Reload from disk via a fresh ArtistInfoCache instance.
        let reloaded = ArtistInfoCache::with_config(path.clone(), 150, ttl);
        let hit = reloaded
            .get("daft punk", t0 + 100)
            .expect("expected cache hit from disk");
        assert_eq!(hit.name, "Daft Punk");
        assert_eq!(hit.similar_artists.len(), 1);
        assert_eq!(hit.similar_artists[0].name, "Justice");

        // After TTL expires, get() must return None and evict the entry.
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
}
