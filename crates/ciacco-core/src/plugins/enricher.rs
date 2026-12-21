//! Unified plugin artist enrichment, fallback resolution, and SQLite caching.
//!
//! Shared across Desktop (`cxx`), Android (`UniFFI`), and CLI so shells never
//! reimplement plugin search fallbacks, candidate matching, or cache logic.

use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use icu_normalizer::DecomposingNormalizerBorrowed;
use serde::{Deserialize, Serialize};

use crate::contracts::{CoreError, CoreResult};
use crate::db::{validate_cached_artwork_url, Database, PluginArtistCacheRow};
use crate::plugins::{
    PluginAlbum, PluginArtist, PluginCapability, PluginInfo, PluginManager, PluginPlaylist,
    PluginRuntimeKind, PluginSearchItem, PluginTrack,
};
use crate::settings::SettingsStore;

/// Cached artist catalog rows stay fresh for 24 hours before re-querying plugins.
pub const ARTIST_CACHE_TTL_SECS: i64 = 24 * 60 * 60;
/// Maximum number of artist enrichment rows retained in `plugin_artist_cache`.
pub const ARTIST_CACHE_MAX_ENTRIES: usize = 500;

const MAX_CANDIDATES: usize = 3;
const MAX_ALBUMS: usize = 200;
const MAX_TRACKS: usize = 200;
const MAX_PLAYLISTS: usize = 24;
const MAX_SIMILAR_ARTISTS: usize = 24;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedArtistCatalog {
    pub artist_key: String,
    pub artist_name: String,
    pub plugin_id: String,
    pub remote_id: String,
    pub artwork_url: String,
    pub description: String,
    #[serde(default)]
    pub subscriber_count: Option<u64>,
    #[serde(default)]
    pub albums: Vec<PluginAlbum>,
    #[serde(default)]
    pub tracks: Vec<PluginTrack>,
    #[serde(default)]
    pub playlists: Vec<PluginPlaylist>,
    #[serde(default)]
    pub similar_artists: Vec<PluginArtist>,
    pub fetched_at: i64,
    pub from_cache: bool,
    pub resolved: bool,
}

/// Normalizes an artist display name into a stable matching key:
/// decomposes Latin accents, lowercases, strips trailing `" - topic"`,
/// replaces punctuation with spaces, and collapses whitespace.
///
/// Examples:
/// - `"Absa G."` -> `"absa g"`
/// - `"Absa G"` -> `"absa g"`
/// - `"Pandit Ajay Prasanna - Topic"` -> `"pandit ajay prasanna"`
/// - `"Café Tacvba"` -> `"cafe tacvba"`
pub fn normalize_artist_key(name: &str) -> String {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let decomposed = DecomposingNormalizerBorrowed::new_nfd().normalize(trimmed);
    let mut folded = String::with_capacity(decomposed.len());
    let mut prev_is_latin = false;
    for ch in decomposed.chars() {
        let code = ch as u32;
        if (0x0300..=0x036F).contains(&code) && prev_is_latin {
            continue;
        }
        let lower = ch.to_lowercase();
        for lch in lower {
            prev_is_latin = lch.is_ascii_alphabetic();
            folded.push(lch);
        }
    }

    let stripped = strip_topic_suffix(&folded);

    let mut out = String::with_capacity(stripped.len());
    let mut last_was_space = true;
    for ch in stripped.chars() {
        let is_sep = ch.is_whitespace() || is_strip_punctuation(ch);
        if is_sep {
            if !last_was_space {
                out.push(' ');
                last_was_space = true;
            }
        } else {
            out.push(ch);
            last_was_space = false;
        }
    }
    if out.ends_with(' ') {
        out.pop();
    }
    out
}

fn strip_topic_suffix(input: &str) -> &str {
    let trimmed = input.trim();
    for sep in [" - topic", " – topic", " — topic", "- topic"] {
        if let Some(prefix) = trimmed.strip_suffix(sep) {
            return prefix.trim_end();
        }
    }
    trimmed
}

fn is_strip_punctuation(ch: char) -> bool {
    matches!(
        ch,
        '.' | ','
            | '·'
            | '•'
            | '-'
            | '–'
            | '—'
            | '_'
            | ':'
            | ';'
            | '!'
            | '?'
            | '/'
            | '\\'
            | '('
            | ')'
            | '['
            | ']'
            | '{'
            | '}'
            | '"'
            | '\''
            | '`'
            | '’'
            | '“'
            | '”'
    )
}

/// Returns true when two normalized artist keys match exactly, or (when
/// `allow_containment` is true) one is a whole-word containment of the other
/// (e.g. `"ajay prasanna"` inside `"pandit ajay prasanna"`).
pub fn artist_keys_match(target_key: &str, candidate_key: &str, allow_containment: bool) -> bool {
    if target_key.is_empty() || candidate_key.is_empty() {
        return false;
    }
    if target_key == candidate_key {
        return true;
    }
    if allow_containment && target_key.len() >= 4 && candidate_key.len() >= 4 {
        let padded_target = format!(" {target_key} ");
        let padded_candidate = format!(" {candidate_key} ");
        return padded_candidate.contains(&padded_target)
            || padded_target.contains(&padded_candidate);
    }
    false
}

pub struct PluginEnricher {
    plugins: Arc<PluginManager>,
    db: Arc<Database>,
    settings: Arc<SettingsStore>,
}

impl PluginEnricher {
    pub fn new(
        plugins: Arc<PluginManager>,
        db: Arc<Database>,
        settings: Arc<SettingsStore>,
    ) -> Self {
        Self {
            plugins,
            db,
            settings,
        }
    }

    pub fn cached_artist_photo(&self, artist_name: &str) -> Option<String> {
        let key = normalize_artist_key(artist_name);
        if key.is_empty() {
            return None;
        }
        let session_sources = self.plugins.session_only_sources();
        if let Ok(Some(row)) = self.db.get_cached_artist_enrichment(&key) {
            if !session_sources.contains(&row.plugin_id) && !row.artwork_url.is_empty() {
                return Some(row.artwork_url);
            }
        }
        self.cached_artist_photos_map().remove(&key)
    }

    pub fn cached_artist_photos_map(&self) -> BTreeMap<String, String> {
        self.db.list_cached_artist_photos().unwrap_or_default()
    }

    pub async fn resolve_artist_catalog(
        &self,
        artist_name: &str,
        local_albums: &[String],
        force_refresh: bool,
    ) -> CoreResult<ResolvedArtistCatalog> {
        let trimmed_name = artist_name.trim().to_string();
        let artist_key = normalize_artist_key(&trimmed_name);
        if artist_key.is_empty() {
            return Ok(ResolvedArtistCatalog {
                artist_name: trimmed_name,
                ..Default::default()
            });
        }

        let now = now_secs();
        if !force_refresh {
            if let Ok(Some(row)) = self.db.get_cached_artist_enrichment(&artist_key) {
                let session_sources = self.plugins.session_only_sources();
                // Photo-only warm rows store an empty remote_id so opening the
                // artist page still fetches the full catalog and upgrades the row.
                let is_full_row = !row.remote_id.trim().is_empty();
                let is_fresh = row.fetched_at > 0
                    && now.saturating_sub(row.fetched_at) < ARTIST_CACHE_TTL_SECS;
                if is_full_row && is_fresh && !session_sources.contains(&row.plugin_id) {
                    return Ok(row_to_resolved_catalog(row, &trimmed_name, true));
                }
            }
        }

        // Enforce global Internet permission before constructing any plugin provider.
        let _internet = self.settings.internet().lease()?;

        let plugins = Arc::clone(&self.plugins);
        let db = Arc::clone(&self.db);
        let settings = Arc::clone(&self.settings);
        let local_album_keys: HashSet<String> = local_albums
            .iter()
            .map(|album| normalize_artist_key(album))
            .filter(|key| key.len() >= 3)
            .collect();

        tokio::task::spawn_blocking(move || {
            resolve_artist_catalog_blocking(
                &plugins,
                &db,
                &settings,
                &trimmed_name,
                &artist_key,
                &local_album_keys,
            )
        })
        .await
        .map_err(|err| CoreError::Internal(format!("artist enricher task failed: {err}")))?
    }

    pub async fn warm_artist_photos(&self, artist_names: &[String], limit: usize) -> usize {
        if limit == 0 || artist_names.is_empty() || !self.settings.internet().enabled() {
            return 0;
        }
        let plugins = Arc::clone(&self.plugins);
        let db = Arc::clone(&self.db);
        let settings = Arc::clone(&self.settings);
        let names: Vec<String> = artist_names.to_vec();

        tokio::task::spawn_blocking(move || {
            warm_artist_photos_blocking(&plugins, &db, &settings, &names, limit)
        })
        .await
        .unwrap_or(0)
    }
}

fn prioritized_search_plugins(
    plugins: &PluginManager,
    allow_session_only: bool,
) -> Vec<PluginInfo> {
    let Ok(list) = plugins.list_plugins() else {
        return Vec::new();
    };
    let mut candidates: Vec<PluginInfo> = list
        .into_iter()
        .filter(|info| {
            info.enabled
                && info
                    .manifest
                    .capabilities
                    .contains(&PluginCapability::Search)
                && (allow_session_only || !info.manifest.session_only)
        })
        .collect();

    candidates.sort_by(|a, b| {
        let a_rank = plugin_priority_rank(a);
        let b_rank = plugin_priority_rank(b);
        a_rank
            .cmp(&b_rank)
            .then_with(|| a.manifest.id.cmp(&b.manifest.id))
    });
    candidates
}

fn plugin_priority_rank(info: &PluginInfo) -> (u8, u8) {
    let session_tier = if info.manifest.session_only { 1 } else { 0 };
    let id_tier = match info.manifest.id.as_str() {
        "yt-music" | "ytm-bridge" => 0,
        _ => 1,
    };
    (session_tier, id_tier)
}

fn can_fallback_to_all_search(info: &PluginInfo) -> bool {
    info.manifest.runtime == PluginRuntimeKind::Http
        && info.manifest.capabilities.contains(&PluginCapability::Home)
}

fn search_matching_artists(
    plugins: &PluginManager,
    info: &PluginInfo,
    artist_name: &str,
    artist_key: &str,
) -> Vec<PluginArtist> {
    let plugin_id = &info.manifest.id;
    let first = plugins.search(plugin_id, artist_name, "artist", 0);
    let mut matched = first
        .as_ref()
        .map(|res| match_artist_candidates(&res.items, artist_key))
        .unwrap_or_default();

    if (first.is_err() || matched.is_empty()) && can_fallback_to_all_search(info) {
        if let Ok(fallback) = plugins.search(plugin_id, artist_name, "all", 0) {
            matched = match_artist_candidates(&fallback.items, artist_key);
        }
    }

    matched
}

fn match_artist_candidates(items: &[PluginSearchItem], target_key: &str) -> Vec<PluginArtist> {
    let mut exact = Vec::new();
    let mut seen = HashSet::new();

    let artists: Vec<&PluginArtist> = items
        .iter()
        .filter_map(|item| match item {
            PluginSearchItem::Artist(artist) if !artist.remote_id.trim().is_empty() => Some(artist),
            _ => None,
        })
        .collect();

    for artist in &artists {
        let candidate_key = normalize_artist_key(&artist.name);
        if artist_keys_match(target_key, &candidate_key, false)
            && seen.insert(artist.remote_id.clone())
        {
            exact.push((*artist).clone());
            if exact.len() >= MAX_CANDIDATES {
                return exact;
            }
        }
    }

    if !exact.is_empty() {
        return exact;
    }

    let mut contained = Vec::new();
    for artist in &artists {
        let candidate_key = normalize_artist_key(&artist.name);
        if artist_keys_match(target_key, &candidate_key, true)
            && seen.insert(artist.remote_id.clone())
        {
            contained.push((*artist).clone());
            if contained.len() >= MAX_CANDIDATES {
                break;
            }
        }
    }
    contained
}

fn merge_tracks(target: &mut Vec<PluginTrack>, incoming: Vec<PluginTrack>, limit: usize) {
    let mut seen: HashSet<String> = target
        .iter()
        .filter(|t| !t.remote_id.trim().is_empty())
        .map(|t| t.remote_id.clone())
        .collect();
    for track in incoming {
        if target.len() >= limit {
            break;
        }
        let id = track.remote_id.trim();
        if !id.is_empty() && !seen.insert(id.to_string()) {
            continue;
        }
        target.push(track);
    }
}

fn resolve_artist_catalog_blocking(
    plugins: &PluginManager,
    db: &Database,
    settings: &SettingsStore,
    artist_name: &str,
    artist_key: &str,
    local_album_keys: &HashSet<String>,
) -> CoreResult<ResolvedArtistCatalog> {
    let candidates_plugins = prioritized_search_plugins(plugins, true);
    if candidates_plugins.is_empty() {
        return Ok(ResolvedArtistCatalog {
            artist_key: artist_key.to_string(),
            artist_name: artist_name.to_string(),
            ..Default::default()
        });
    }

    let has_artist_tracks_cap = |info: &PluginInfo| {
        info.manifest
            .capabilities
            .contains(&PluginCapability::ArtistTracks)
    };

    for info in candidates_plugins {
        if !settings.internet().enabled() {
            return Err(settings
                .internet()
                .lease()
                .err()
                .unwrap_or_else(|| CoreError::Conflict("Internet desactivado".into())));
        }
        let plugin_id = info.manifest.id.clone();
        let matched = search_matching_artists(plugins, &info, artist_name, artist_key);
        if matched.is_empty() {
            continue;
        }

        let mut best: Option<(usize, ResolvedArtistCatalog)> = None;
        for entry in matched.into_iter().take(MAX_CANDIDATES) {
            let Ok(detail) = plugins.get_artist(&plugin_id, &entry.remote_id) else {
                continue;
            };
            let effective_id = {
                let canonical = detail.artist.remote_id.trim();
                if !canonical.is_empty() {
                    canonical.to_string()
                } else {
                    entry.remote_id.trim().to_string()
                }
            };
            if effective_id.is_empty() {
                continue;
            }

            let artwork_url = detail
                .artist
                .artwork_url
                .as_deref()
                .and_then(validate_cached_artwork_url)
                .or_else(|| {
                    entry
                        .artwork_url
                        .as_deref()
                        .and_then(validate_cached_artwork_url)
                })
                .unwrap_or_default();

            let display_name = {
                let d = detail.artist.name.trim();
                if !d.is_empty() {
                    d.to_string()
                } else if !entry.name.trim().is_empty() {
                    entry.name.trim().to_string()
                } else {
                    artist_name.to_string()
                }
            };

            let description = detail.description.unwrap_or_default().trim().to_string();
            let subscriber_count = detail
                .artist
                .subscriber_count
                .or(entry.subscriber_count)
                .filter(|&c| c > 0);

            let mut albums = detail.albums;
            albums.truncate(MAX_ALBUMS);

            let mut tracks = Vec::new();
            merge_tracks(&mut tracks, detail.tracks, MAX_TRACKS);
            if tracks.is_empty() && has_artist_tracks_cap(&info) {
                if let Ok(page) = plugins.get_artist_tracks(&plugin_id, &effective_id, 0) {
                    merge_tracks(&mut tracks, page.tracks, MAX_TRACKS);
                }
            }

            let mut playlists = detail.playlists;
            playlists.truncate(MAX_PLAYLISTS);

            let mut similar_artists = detail.similar_artists;
            similar_artists.truncate(MAX_SIMILAR_ARTISTS);

            let local_album_matches = albums
                .iter()
                .filter(|album| local_album_keys.contains(&normalize_artist_key(&album.title)))
                .count();
            let score = tracks.len()
                + albums.len() * 3
                + playlists.len()
                + usize::from(!artwork_url.is_empty()) * 2
                + local_album_matches * 10;

            let catalog = ResolvedArtistCatalog {
                artist_key: artist_key.to_string(),
                artist_name: display_name,
                plugin_id: plugin_id.clone(),
                remote_id: effective_id,
                artwork_url,
                description,
                subscriber_count,
                albums,
                tracks,
                playlists,
                similar_artists,
                fetched_at: now_secs(),
                from_cache: false,
                resolved: true,
            };

            let replace = best
                .as_ref()
                .is_none_or(|(best_score, _)| score > *best_score);
            if replace {
                best = Some((score, catalog));
            }
        }

        if let Some((_, catalog)) = best {
            let is_session_only =
                info.manifest.session_only || plugins.session_only_sources().contains(&plugin_id);
            if !is_session_only {
                let row = catalog_to_cache_row(&catalog);
                if db.upsert_artist_enrichment(&row).is_ok() {
                    let _ = db.prune_stale_artist_enrichment(ARTIST_CACHE_MAX_ENTRIES);
                }
            }
            return Ok(catalog);
        }
    }

    Ok(ResolvedArtistCatalog {
        artist_key: artist_key.to_string(),
        artist_name: artist_name.to_string(),
        ..Default::default()
    })
}

fn warm_artist_photos_blocking(
    plugins: &PluginManager,
    db: &Database,
    settings: &SettingsStore,
    artist_names: &[String],
    limit: usize,
) -> usize {
    let candidates_plugins = prioritized_search_plugins(plugins, false);
    if candidates_plugins.is_empty() {
        return 0;
    }

    let existing_photos = db.list_cached_artist_photos().unwrap_or_default();
    let mut seen_keys = HashSet::new();
    let mut warmed = 0usize;

    for raw_name in artist_names {
        if warmed >= limit || !settings.internet().enabled() {
            break;
        }
        let name = raw_name.trim();
        let key = normalize_artist_key(name);
        if key.is_empty() || !seen_keys.insert(key.clone()) || existing_photos.contains_key(&key) {
            continue;
        }

        for info in &candidates_plugins {
            if info.manifest.session_only
                || plugins.session_only_sources().contains(&info.manifest.id)
            {
                continue;
            }
            let matched = search_matching_artists(plugins, info, name, &key);
            let best_photo = matched.into_iter().find_map(|artist| {
                let url = artist
                    .artwork_url
                    .as_deref()
                    .and_then(validate_cached_artwork_url)?;
                let display_name = if artist.name.trim().is_empty() {
                    name.to_string()
                } else {
                    artist.name.trim().to_string()
                };
                Some((display_name, url))
            });
            if let Some((display_name, artwork_url)) = best_photo {
                // Preserve any existing full catalog row; only fill missing photo.
                let row = if let Ok(Some(mut existing)) = db.get_cached_artist_enrichment(&key) {
                    if !existing.artwork_url.is_empty() {
                        break;
                    }
                    existing.artwork_url = artwork_url;
                    existing
                } else {
                    PluginArtistCacheRow {
                        artist_key: key.clone(),
                        plugin_id: info.manifest.id.clone(),
                        // Leave remote_id empty so opening the artist view still
                        // fetches the full discography and upgrades this row.
                        remote_id: String::new(),
                        display_name,
                        artwork_url,
                        description: String::new(),
                        subscriber_count: None,
                        albums_json: "[]".to_string(),
                        tracks_json: "[]".to_string(),
                        playlists_json: "[]".to_string(),
                        similar_artists_json: "[]".to_string(),
                        fetched_at: now_secs(),
                    }
                };
                if db.upsert_artist_enrichment(&row).is_ok() {
                    let _ = db.prune_stale_artist_enrichment(ARTIST_CACHE_MAX_ENTRIES);
                    warmed += 1;
                }
                break;
            }
        }
    }

    warmed
}

fn catalog_to_cache_row(catalog: &ResolvedArtistCatalog) -> PluginArtistCacheRow {
    PluginArtistCacheRow {
        artist_key: catalog.artist_key.clone(),
        plugin_id: catalog.plugin_id.clone(),
        remote_id: catalog.remote_id.clone(),
        display_name: catalog.artist_name.clone(),
        artwork_url: catalog.artwork_url.clone(),
        description: catalog.description.clone(),
        subscriber_count: catalog.subscriber_count,
        albums_json: serde_json::to_string(&catalog.albums).unwrap_or_else(|_| "[]".into()),
        tracks_json: serde_json::to_string(&catalog.tracks).unwrap_or_else(|_| "[]".into()),
        playlists_json: serde_json::to_string(&catalog.playlists).unwrap_or_else(|_| "[]".into()),
        similar_artists_json: serde_json::to_string(&catalog.similar_artists)
            .unwrap_or_else(|_| "[]".into()),
        fetched_at: catalog.fetched_at,
    }
}

fn row_to_resolved_catalog(
    row: PluginArtistCacheRow,
    fallback_name: &str,
    from_cache: bool,
) -> ResolvedArtistCatalog {
    let artist_name = if row.display_name.trim().is_empty() {
        fallback_name.to_string()
    } else {
        row.display_name
    };
    ResolvedArtistCatalog {
        artist_key: row.artist_key,
        artist_name,
        plugin_id: row.plugin_id,
        remote_id: row.remote_id,
        artwork_url: row.artwork_url,
        description: row.description,
        subscriber_count: row.subscriber_count,
        albums: serde_json::from_str(&row.albums_json).unwrap_or_default(),
        tracks: serde_json::from_str(&row.tracks_json).unwrap_or_default(),
        playlists: serde_json::from_str(&row.playlists_json).unwrap_or_default(),
        similar_artists: serde_json::from_str(&row.similar_artists_json).unwrap_or_default(),
        fetched_at: row.fetched_at,
        from_cache,
        resolved: true,
    }
}

fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    use serde_json::json;
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
    use tokio::net::TcpListener;

    use crate::contracts::{AppPaths, NullEventSink};

    static TEST_SEQ: AtomicU64 = AtomicU64::new(0);

    struct TestEnv {
        root: PathBuf,
        paths: AppPaths,
        db: Arc<Database>,
        settings: Arc<SettingsStore>,
        plugins: Arc<PluginManager>,
    }

    impl TestEnv {
        fn new(label: &str) -> Self {
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let seq = TEST_SEQ.fetch_add(1, Ordering::Relaxed);
            let root = std::env::temp_dir().join(format!(
                "ciacco_enricher_test_{label}_{}_{seq}_{nanos}",
                std::process::id()
            ));
            let paths = AppPaths::from_root(root.join("app_data"), root.join("playlists"));
            paths.ensure_dirs().expect("ensure dirs");
            let db = Arc::new(Database::open_with_paths(&paths).expect("open db"));
            let settings = Arc::new(SettingsStore::load_or_default(
                &paths,
                Arc::new(NullEventSink),
            ));
            let plugins = Arc::new(PluginManager::new(
                paths.plugins_dir(),
                paths.plugin_registry_cache_dir(),
                Arc::clone(&db),
                Arc::clone(&settings),
            ));
            Self {
                root,
                paths,
                db,
                settings,
                plugins,
            }
        }

        fn install_http_plugin(&self, id: &str, endpoint: &str, session_only: bool) {
            let dir = self.root.join(format!("pkg-{id}"));
            fs::create_dir_all(&dir).unwrap();
            let manifest = json!({
                "id": id,
                "name": format!("Test {id}"),
                "version": "1.0.0",
                "apiVersion": 1,
                "runtime": "http",
                "endpoint": endpoint,
                "allowedDomains": ["images.example.com"],
                "allowLocalhost": true,
                "capabilities": ["home", "search", "artist_tracks"],
                "sessionOnly": session_only,
                "defaultEnabled": false
            });
            fs::write(
                dir.join("manifest.json"),
                serde_json::to_vec_pretty(&manifest).unwrap(),
            )
            .unwrap();
            self.plugins.install_from_dir(&dir).unwrap();
            self.plugins.set_enabled(id, true).unwrap();
        }
    }

    impl Drop for TestEnv {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    async fn spawn_mock_provider(
        search_artist_hits: Arc<AtomicUsize>,
        search_all_hits: Arc<AtomicUsize>,
        artist_tracks_hits: Arc<AtomicUsize>,
    ) -> String {
        let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            loop {
                let Ok((stream, _)) = listener.accept().await else {
                    break;
                };
                let search_artist_hits = Arc::clone(&search_artist_hits);
                let search_all_hits = Arc::clone(&search_all_hits);
                let artist_tracks_hits = Arc::clone(&artist_tracks_hits);
                tokio::spawn(async move {
                    let mut reader = BufReader::new(stream);
                    let mut request_line = String::new();
                    if reader.read_line(&mut request_line).await.unwrap_or(0) == 0 {
                        return;
                    }
                    let path = request_line.split_whitespace().nth(1).unwrap_or("");
                    loop {
                        let mut header = String::new();
                        if reader.read_line(&mut header).await.unwrap_or(0) == 0
                            || header.trim().is_empty()
                        {
                            break;
                        }
                    }

                    let body = if path.starts_with("/v1/search") && path.contains("kind=artist") {
                        search_artist_hits.fetch_add(1, Ordering::SeqCst);
                        json!({ "items": [] })
                    } else if path.starts_with("/v1/search") && path.contains("kind=all") {
                        search_all_hits.fetch_add(1, Ordering::SeqCst);
                        json!({
                            "items": [
                                {
                                    "kind": "artist",
                                    "remoteId": "search-alias-id",
                                    "name": "Pandit Ajay Prasanna - Topic",
                                    "artworkUrl": "https://images.example.com/search.jpg?size=500"
                                }
                            ]
                        })
                    } else if path.starts_with("/v1/artists/search-alias-id") {
                        json!({
                            "artist": {
                                "remoteId": "canonical-artist-id",
                                "name": "Pandit Ajay Prasanna",
                                "artworkUrl": "https://images.example.com/artist.jpg?w=800",
                                "subscriberCount": 42000
                            },
                            "description": "Classical bansuri flutist.",
                            "tracks": [],
                            "albums": [
                                {
                                    "remoteId": "alb-1",
                                    "title": "Evening Ragas",
                                    "artists": ["Pandit Ajay Prasanna"],
                                    "year": 2022,
                                    "artworkUrl": "https://images.example.com/album.jpg"
                                }
                            ],
                            "playlists": [
                                {
                                    "remoteId": "pl-1",
                                    "title": "Essential Bansuri",
                                    "trackCount": 12
                                }
                            ],
                            "similarArtists": [
                                {
                                    "remoteId": "sim-1",
                                    "name": "Hariprasad Chaurasia"
                                }
                            ]
                        })
                    } else if path.starts_with("/v1/artists/canonical-artist-id/tracks") {
                        artist_tracks_hits.fetch_add(1, Ordering::SeqCst);
                        json!({
                            "tracks": [
                                {
                                    "remoteId": "trk-1",
                                    "title": "Raga Yaman",
                                    "artists": ["Pandit Ajay Prasanna"],
                                    "album": "Evening Ragas",
                                    "durationMs": 310000
                                }
                            ],
                            "coverage": "popular",
                            "incomplete": true
                        })
                    } else {
                        json!({ "error": "not found", "path": path })
                    };

                    let bytes = serde_json::to_vec(&body).unwrap();
                    let response = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        bytes.len()
                    );
                    let mut stream = reader.into_inner();
                    let _ = stream.write_all(response.as_bytes()).await;
                    let _ = stream.write_all(&bytes).await;
                });
            }
        });
        format!("http://{addr}")
    }

    #[test]
    fn normalize_artist_key_handles_punctuation_topic_and_accents() {
        assert_eq!(normalize_artist_key("Absa G."), "absa g");
        assert_eq!(normalize_artist_key("Absa G"), "absa g");
        assert_eq!(
            normalize_artist_key("Absa G."),
            normalize_artist_key("Absa G")
        );
        assert_eq!(
            normalize_artist_key("Pandit Ajay Prasanna - Topic"),
            "pandit ajay prasanna"
        );
        assert!(artist_keys_match(
            &normalize_artist_key("Ajay Prasanna"),
            &normalize_artist_key("Pandit Ajay Prasanna - Topic"),
            true
        ));
        assert!(!artist_keys_match(
            &normalize_artist_key("Aria"),
            &normalize_artist_key("Varias"),
            true
        ));
        assert_eq!(normalize_artist_key("Café  Tacvba!"), "cafe tacvba");
    }

    #[test]
    fn sqlite_artist_cache_persists_across_reload_sanitizes_urls_and_prunes() {
        let env = TestEnv::new("sqlite-reload");
        env.db
            .upsert_artist_enrichment(&PluginArtistCacheRow {
                artist_key: "absa g".into(),
                plugin_id: "yt-music".into(),
                remote_id: "UC123".into(),
                display_name: "Absa G.".into(),
                artwork_url: "https://images.example.com/absa.jpg?w=500".into(),
                description: "Bio".into(),
                subscriber_count: Some(900),
                albums_json: "[]".into(),
                tracks_json: "[]".into(),
                playlists_json: "[]".into(),
                similar_artists_json: "[]".into(),
                fetched_at: 100,
            })
            .unwrap();
        env.db
            .upsert_artist_enrichment(&PluginArtistCacheRow {
                artist_key: "secret artist".into(),
                plugin_id: "yt-music".into(),
                remote_id: "UC456".into(),
                display_name: "Secret".into(),
                artwork_url: "https://images.example.com/pic.jpg?token=leaked".into(),
                description: String::new(),
                subscriber_count: None,
                albums_json: "[]".into(),
                tracks_json: "[]".into(),
                playlists_json: "[]".into(),
                similar_artists_json: "[]".into(),
                fetched_at: 200,
            })
            .unwrap();

        let reopened = Database::open_with_paths(&env.paths).unwrap();
        let row = reopened
            .get_cached_artist_enrichment("absa g")
            .unwrap()
            .expect("cached row");
        assert_eq!(row.remote_id, "UC123");
        assert_eq!(row.artwork_url, "https://images.example.com/absa.jpg?w=500");
        assert_eq!(row.subscriber_count, Some(900));

        let secret = reopened
            .get_cached_artist_enrichment("secret artist")
            .unwrap()
            .expect("secret row");
        assert!(secret.artwork_url.is_empty());

        let photos = reopened.list_cached_artist_photos().unwrap();
        assert_eq!(photos.len(), 1);
        assert_eq!(
            photos["absa g"],
            "https://images.example.com/absa.jpg?w=500"
        );

        let deleted = reopened.prune_stale_artist_enrichment(1).unwrap();
        assert_eq!(deleted, 1);
        assert!(reopened
            .get_cached_artist_enrichment("absa g")
            .unwrap()
            .is_none());
        assert!(reopened
            .get_cached_artist_enrichment("secret artist")
            .unwrap()
            .is_some());
    }

    #[tokio::test]
    async fn resolve_artist_catalog_falls_back_probes_tracks_and_caches() {
        let artist_hits = Arc::new(AtomicUsize::new(0));
        let all_hits = Arc::new(AtomicUsize::new(0));
        let tracks_hits = Arc::new(AtomicUsize::new(0));
        let endpoint = spawn_mock_provider(
            Arc::clone(&artist_hits),
            Arc::clone(&all_hits),
            Arc::clone(&tracks_hits),
        )
        .await;

        let env = TestEnv::new("fallback-flow");
        env.install_http_plugin("ytm-bridge", &endpoint, false);
        let enricher = PluginEnricher::new(
            Arc::clone(&env.plugins),
            Arc::clone(&env.db),
            Arc::clone(&env.settings),
        );

        let first = enricher
            .resolve_artist_catalog("Ajay Prasanna", &["Evening Ragas".to_string()], false)
            .await
            .expect("first resolve");
        assert!(first.resolved);
        assert!(!first.from_cache);
        assert_eq!(first.plugin_id, "ytm-bridge");
        assert_eq!(first.remote_id, "canonical-artist-id");
        assert_eq!(
            first.artwork_url,
            "https://images.example.com/artist.jpg?w=800"
        );
        assert_eq!(first.description, "Classical bansuri flutist.");
        assert_eq!(first.subscriber_count, Some(42000));
        assert_eq!(first.albums.len(), 1);
        assert_eq!(first.tracks.len(), 1);
        assert_eq!(first.tracks[0].remote_id, "trk-1");
        assert_eq!(first.playlists.len(), 1);
        assert_eq!(first.similar_artists.len(), 1);
        assert_eq!(artist_hits.load(Ordering::SeqCst), 1);
        assert_eq!(all_hits.load(Ordering::SeqCst), 1);
        assert_eq!(tracks_hits.load(Ordering::SeqCst), 1);

        let second = enricher
            .resolve_artist_catalog("Ajay Prasanna", &[], false)
            .await
            .expect("cached resolve");
        assert!(second.resolved);
        assert!(second.from_cache);
        assert_eq!(second.remote_id, "canonical-artist-id");
        assert_eq!(second.tracks.len(), 1);
        // Second call must hit SQLite cache and never re-query the plugin.
        assert_eq!(artist_hits.load(Ordering::SeqCst), 1);
        assert_eq!(all_hits.load(Ordering::SeqCst), 1);
        assert_eq!(tracks_hits.load(Ordering::SeqCst), 1);
        assert_eq!(
            enricher.cached_artist_photo("Ajay Prasanna").as_deref(),
            Some("https://images.example.com/artist.jpg?w=800")
        );

        let json = serde_json::to_value(&second).unwrap();
        assert_eq!(json["remoteId"], "canonical-artist-id");
        assert_eq!(json["fromCache"], true);
        assert_eq!(json["pluginId"], "ytm-bridge");
    }

    #[tokio::test]
    async fn session_only_plugin_results_are_never_persisted_to_sqlite() {
        let artist_hits = Arc::new(AtomicUsize::new(0));
        let all_hits = Arc::new(AtomicUsize::new(0));
        let tracks_hits = Arc::new(AtomicUsize::new(0));
        let endpoint = spawn_mock_provider(
            Arc::clone(&artist_hits),
            Arc::clone(&all_hits),
            Arc::clone(&tracks_hits),
        )
        .await;

        let env = TestEnv::new("session-only");
        env.install_http_plugin("ephemeral-src", &endpoint, true);
        let enricher = PluginEnricher::new(
            Arc::clone(&env.plugins),
            Arc::clone(&env.db),
            Arc::clone(&env.settings),
        );

        let first = enricher
            .resolve_artist_catalog("Ajay Prasanna", &[], false)
            .await
            .expect("session resolve");
        assert!(first.resolved);
        assert!(!first.from_cache);
        assert_eq!(first.plugin_id, "ephemeral-src");
        assert!(env
            .db
            .get_cached_artist_enrichment("ajay prasanna")
            .unwrap()
            .is_none());
        assert!(enricher.cached_artist_photo("Ajay Prasanna").is_none());
        assert!(enricher.cached_artist_photos_map().is_empty());

        let second = enricher
            .resolve_artist_catalog("Ajay Prasanna", &[], false)
            .await
            .expect("second session resolve");
        assert!(second.resolved);
        assert!(!second.from_cache);
        assert_eq!(all_hits.load(Ordering::SeqCst), 2);
    }
}
