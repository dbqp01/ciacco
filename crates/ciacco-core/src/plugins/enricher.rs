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
    /// One verified source for a local artist. All catalogue I/O is isolated
    /// from the caller's executor; `still_current` must be a non-blocking check
    /// (e.g. an atomic generation) and may run on the transport thread.
    pub async fn resolve_artist_source(
        &self,
        name: &str,
        provider: &str,
        still_current: impl Fn() -> bool + Send + Sync + 'static,
    ) -> CoreResult<serde_json::Value> {
        self.resolve_artist_source_with_refresh(name, provider, false, still_current)
            .await
    }

    pub async fn resolve_artist_source_with_refresh(
        &self,
        name: &str,
        provider: &str,
        force_refresh: bool,
        still_current: impl Fn() -> bool + Send + Sync + 'static,
    ) -> CoreResult<serde_json::Value> {
        let (db, settings) = (self.db.clone(), self.settings.clone());
        let (name, provider) = (name.to_owned(), provider.to_owned());
        self.plugins
            .with_artist_budget(still_current, move |plugins, current| {
                super::unified_artist::source(
                    plugins,
                    &db,
                    &settings,
                    &name,
                    &provider,
                    current.as_ref(),
                    super::unified_artist::SourceOptions {
                        force_refresh,
                        corroboration: super::artist_identity::Corroboration::Full,
                    },
                )
            })
            .await
    }

    /// Local hybrid screen uses cache-only corroboration on initial open;
    /// explicit refresh may verify at most the shared bounded album budget.
    /// Both are speculative relative to a transport preparation.
    pub(super) async fn resolve_hybrid_artist_source(
        &self,
        name: &str,
        provider: &str,
        force_refresh: bool,
        foreground_epoch: u64,
        still_current: impl Fn() -> bool + Send + Sync + 'static,
    ) -> CoreResult<serde_json::Value> {
        use super::artist_identity::Corroboration;
        let (db, settings) = (self.db.clone(), self.settings.clone());
        let (name, provider) = (name.to_owned(), provider.to_owned());
        let corroboration = if force_refresh {
            Corroboration::BoundedRefresh
        } else {
            Corroboration::CachedOnly
        };
        self.plugins
            .with_speculative_artist_budget(
                foreground_epoch,
                still_current,
                move |plugins, current| {
                    super::unified_artist::source(
                        plugins,
                        &db,
                        &settings,
                        &name,
                        &provider,
                        current.as_ref(),
                        super::unified_artist::SourceOptions {
                            force_refresh,
                            corroboration,
                        },
                    )
                },
            )
            .await
    }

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
    use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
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

    #[derive(Default)]
    struct Outage {
        third_namesake: AtomicBool,
        fail: AtomicBool,
        pause_once: AtomicBool,
        entered: tokio::sync::Notify,
        release: tokio::sync::Notify,
    }

    async fn spawn_mock_provider(
        search_artist_hits: Arc<AtomicUsize>,
        search_all_hits: Arc<AtomicUsize>,
        artist_tracks_hits: Arc<AtomicUsize>,
        outage: Arc<Outage>,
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
                let outage = Arc::clone(&outage);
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

                    let body = if path.starts_with("/v1/search") && path.contains("q=Fixture") {
                        search_artist_hits.fetch_add(1, Ordering::SeqCst);
                        if outage.third_namesake.load(Ordering::SeqCst) && path.contains("page=1") {
                            json!({"items":[{"kind":"artist", "remoteId":"BAND", "name":"Fixture"}]})
                        } else {
                            json!({"items":[
                                {"kind":"artist","remoteId":"Band","name":"Fixture"},
                                {"kind":"artist","remoteId":"band","name":"Fixture"}],
                                "nextPage":outage.third_namesake.load(Ordering::SeqCst).then_some(1)})
                        }
                    } else if matches!(
                        path,
                        "/v1/artists/Band" | "/v1/artists/band" | "/v1/artists/BAND"
                    ) {
                        search_all_hits.fetch_add(1, Ordering::SeqCst);
                        let id = path.rsplit('/').next().unwrap();
                        let mapped = if id == "Band" { "song" } else { "Song" };
                        json!({"artist":{"name":"Fixture","remoteId":id, "artworkUrl":format!("http://{addr}/art.svg")},
                            "tracks":[{"remoteId":mapped,"title":"Start","artists":["Fixture"]}]})
                    } else if path.starts_with("/v1/search") && path.contains("kind=artist") {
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
                    let status = if outage.fail.load(Ordering::SeqCst) {
                        if outage.pause_once.swap(false, Ordering::SeqCst) {
                            outage.entered.notify_one();
                            outage.release.notified().await;
                        }
                        "503 Unavailable"
                    } else {
                        "200 OK"
                    };
                    let response = format!(
                        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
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
    async fn hybrid_album_corroboration_defers_cold_cache_and_play_preempts_global_budget() {
        let requests = Arc::new(AtomicUsize::new(0));
        let album_requests = Arc::new(AtomicUsize::new(0));
        let pause = Arc::new(AtomicBool::new(false));
        let entered = Arc::new(tokio::sync::Notify::new());
        let release = Arc::new(tokio::sync::Notify::new());
        let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = {
            let (requests, album_requests, pause, entered, release) = (
                requests.clone(),
                album_requests.clone(),
                pause.clone(),
                entered.clone(),
                release.clone(),
            );
            tokio::spawn(async move {
                while let Ok((stream, _)) = listener.accept().await {
                    let (requests, album_requests, pause, entered, release) = (
                        requests.clone(),
                        album_requests.clone(),
                        pause.clone(),
                        entered.clone(),
                        release.clone(),
                    );
                    tokio::spawn(async move {
                        let mut reader = BufReader::new(stream);
                        let mut line = String::new();
                        if reader.read_line(&mut line).await.unwrap_or(0) == 0 {
                            return;
                        }
                        let path = line.split_whitespace().nth(1).unwrap_or("");
                        loop {
                            let mut header = String::new();
                            if reader.read_line(&mut header).await.unwrap_or(0) == 0
                                || header.trim().is_empty()
                            {
                                break;
                            }
                        }
                        requests.fetch_add(1, Ordering::SeqCst);
                        let body = if path.starts_with("/v1/search") {
                            json!({"items":[
                                {"kind":"artist","remoteId":"A","name":"Corroboration"},
                                {"kind":"artist","remoteId":"B","name":"Corroboration"}]
                            })
                        } else if matches!(path, "/v1/artists/A" | "/v1/artists/B") {
                            let id = path.rsplit('/').next().unwrap();
                            let range = if id == "A" { 0..3 } else { 3..5 };
                            let albums = range.map(|i| json!({
                                "remoteId":format!("album-{i}"),"title":format!("Release {i}"),"artists":["Corroboration"]
                            })).collect::<Vec<_>>();
                            json!({"artist":{"remoteId":id,"name":"Corroboration"},"albums":albums,
                                "tracks":[{"remoteId":"other","title":"Unrelated","artists":["Corroboration"]}]})
                        } else if let Some(id) = path
                            .strip_prefix("/v1/albums/album-")
                            .and_then(|id| id.parse::<usize>().ok())
                        {
                            album_requests.fetch_add(1, Ordering::SeqCst);
                            if pause.swap(false, Ordering::SeqCst) {
                                entered.notify_one();
                                release.notified().await;
                            }
                            json!({"album":{"remoteId":format!("album-{id}"),"title":format!("Release {id}"),"artists":["Corroboration"]},
                                "tracks":[{"remoteId":format!("track-{id}"),"title":format!("Song {id}"),"artists":["Corroboration"],"album":format!("Release {id}")}]})
                        } else {
                            json!({"items":[]})
                        };
                        let bytes = serde_json::to_vec(&body).unwrap();
                        let header = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", bytes.len());
                        let mut stream = reader.into_inner();
                        let _ = stream.write_all(header.as_bytes()).await;
                        let _ = stream.write_all(&bytes).await;
                    });
                }
            })
        };
        let env = TestEnv::new("hybrid-corroboration-budget");
        env.install_http_plugin("budget-provider", &format!("http://{addr}"), false);
        for index in 0..5 {
            env.db.lock_conn().unwrap().execute(
                "INSERT INTO Track (TrackID, Artists, AlbumArtists, TrackTitle, AlbumTitle, Path, SafePath, IndexingSuccess)
                 VALUES (?1, ';Corroboration;', ';Corroboration;', ?2, ?3, ?4, ?4, 1)",
                rusqlite::params![index + 1, format!("Song {index}"), format!("Release {index}"), format!("fixture-{index}.wav")],
            ).unwrap();
        }
        let enricher =
            PluginEnricher::new(env.plugins.clone(), env.db.clone(), env.settings.clone());
        let preview = enricher
            .resolve_hybrid_artist_source(
                "Corroboration",
                "budget-provider",
                false,
                env.plugins.foreground_playback_epoch(),
                || true,
            )
            .await
            .unwrap();
        assert_eq!(preview["status"], "deferred");
        assert!(preview["detail"].is_null());
        assert_eq!(
            album_requests.load(Ordering::SeqCst),
            0,
            "mere navigation makes no album requests"
        );
        let before_refresh = requests.load(Ordering::SeqCst);
        let refresh = enricher
            .resolve_hybrid_artist_source(
                "Corroboration",
                "budget-provider",
                true,
                env.plugins.foreground_playback_epoch(),
                || true,
            )
            .await
            .unwrap();
        assert_eq!(
            refresh["status"], "deferred",
            "fifth unexamined release is not negative evidence against the second namesake"
        );
        assert!(refresh["detail"].is_null());
        assert_eq!(
            album_requests.load(Ordering::SeqCst),
            4,
            "one global budget across both namesakes"
        );
        assert!(requests.load(Ordering::SeqCst) > before_refresh);
        let entries: i64 = env
            .db
            .lock_conn()
            .unwrap()
            .query_row("SELECT count(*) FROM ArtistSourceLink", [], |r| r.get(0))
            .unwrap();
        assert_eq!(entries, 0, "defer cannot certify or persist a source");
        let cached_preview = enricher
            .resolve_hybrid_artist_source(
                "Corroboration",
                "budget-provider",
                false,
                env.plugins.foreground_playback_epoch(),
                || true,
            )
            .await
            .unwrap();
        assert_eq!(cached_preview["status"], "deferred");
        assert_eq!(
            album_requests.load(Ordering::SeqCst),
            4,
            "cached proofs do not initiate the missing fifth request"
        );

        // Reconfigure the source to invalidate the album cache epoch. Pin the
        // first explicit probe and invalidate its transport predicate via Play.
        env.plugins.set_enabled("budget-provider", false).unwrap();
        env.plugins.set_enabled("budget-provider", true).unwrap();
        pause.store(true, Ordering::SeqCst);
        let old_epoch = env.plugins.foreground_playback_epoch();
        let (canceled, ()) = tokio::time::timeout(std::time::Duration::from_secs(5), async {
            tokio::join!(
                enricher.resolve_hybrid_artist_source(
                    "Corroboration",
                    "budget-provider",
                    true,
                    old_epoch,
                    || true
                ),
                async {
                    entered.notified().await;
                    let guard = env.plugins.foreground_playback();
                    let nested = env.plugins.foreground_playback();
                    drop(guard);
                    assert!(
                        env.plugins.foreground_preparing(),
                        "nested foreground guard remains active"
                    );
                    let before = requests.load(Ordering::SeqCst);
                    let denied = enricher
                        .resolve_hybrid_artist_source(
                            "Corroboration",
                            "budget-provider",
                            true,
                            env.plugins.foreground_playback_epoch(),
                            || true,
                        )
                        .await;
                    assert!(denied.is_err());
                    assert_eq!(
                        requests.load(Ordering::SeqCst),
                        before,
                        "no new speculative HTTP while Play prepares"
                    );
                    drop(nested);
                    assert!(!env.plugins.foreground_preparing());
                    // Let a canceled server finish its synthetic response. It
                    // cannot cause another request or durable write.
                    release.notify_one();
                }
            )
        })
        .await
        .expect("fixture first probe never reached transport");
        assert!(canceled.is_err());
        assert_eq!(
            album_requests.load(Ordering::SeqCst),
            5,
            "Play cancels first probe; no subsequent album request"
        );
        let before = requests.load(Ordering::SeqCst);
        assert!(enricher
            .resolve_hybrid_artist_source(
                "Corroboration",
                "budget-provider",
                true,
                old_epoch,
                || true,
            )
            .await
            .is_err());
        assert_eq!(
            requests.load(Ordering::SeqCst),
            before,
            "queued old browse remains canceled after Play completes"
        );

        // Leaving the view uses the same cancellable transport boundary.
        pause.store(true, Ordering::SeqCst);
        let live = Arc::new(AtomicBool::new(true));
        let current = live.clone();
        let (left, ()) = tokio::time::timeout(std::time::Duration::from_secs(5), async {
            tokio::join!(
                enricher.resolve_hybrid_artist_source(
                    "Corroboration",
                    "budget-provider",
                    true,
                    env.plugins.foreground_playback_epoch(),
                    move || current.load(Ordering::Acquire),
                ),
                async {
                    entered.notified().await;
                    live.store(false, Ordering::Release);
                    release.notify_one();
                }
            )
        })
        .await
        .expect("navigation cancellation fixture never reached first album");
        assert!(left.is_err());
        assert_eq!(
            album_requests.load(Ordering::SeqCst),
            6,
            "leaving a view cancels its first probe and prevents later probes"
        );
        server.abort();
    }

    #[tokio::test]
    async fn local_artist_source_exact_copy_across_homonyms_cache_and_offline_without_imports() {
        let searches = Arc::new(AtomicUsize::new(0));
        let details = Arc::new(AtomicUsize::new(0));
        let tracks = Arc::new(AtomicUsize::new(0));
        let fail = Arc::new(Outage::default());
        let endpoint = spawn_mock_provider(
            searches.clone(),
            details.clone(),
            tracks.clone(),
            fail.clone(),
        )
        .await;
        let env = TestEnv::new("verified-source");
        env.install_http_plugin("fixture-provider", &endpoint, false);
        let initial_epoch = env.plugins.artist_source_epoch();
        env.plugins.set_enabled("fixture-provider", false).unwrap();
        env.plugins.set_enabled("fixture-provider", true).unwrap();
        assert!(!env.plugins.artist_source_epoch_current(initial_epoch));
        {
            let _mutation = env.plugins.changing_artist_scope();
            assert!(!env
                .plugins
                .artist_source_epoch_current(env.plugins.artist_source_epoch()));
        }
        env.db.lock_conn().unwrap().execute_batch(
            "INSERT INTO Track (TrackID, Artists, AlbumArtists, TrackTitle, AlbumTitle, Path, SafePath, IndexingSuccess)
             VALUES (1, ';Fixture;', ';Fixture;', 'Start', 'Release', 'fixture.wav','fixture.wav', 1);
             INSERT INTO PluginTrackMap(PluginUri,LocalTrackID) VALUES('plugin://fixture-provider/Song',1);
             INSERT INTO PluginDownloadedCopy(PluginUri,TrackID,FilePath) VALUES('plugin://fixture-provider/Song',1,'fixture.wav');"
        ).unwrap();
        let enricher =
            PluginEnricher::new(env.plugins.clone(), env.db.clone(), env.settings.clone());
        let fetch = || enricher.resolve_artist_source("Fixture", "fixture-provider", || true);
        fail.third_namesake.store(true, Ordering::SeqCst);
        let ambiguous = fetch().await.unwrap();
        assert_eq!(
            ambiguous["status"], "unverified",
            "page two contains a third namesake that also verifies exactMap"
        );
        assert!(ambiguous["detail"].is_null());
        assert_eq!(searches.load(Ordering::SeqCst), 2);
        assert_eq!(
            details.load(Ordering::SeqCst),
            3,
            "all three bounded candidates are checked against real evidence"
        );
        fail.third_namesake.store(false, Ordering::SeqCst);
        let first = fetch().await.unwrap();
        assert_eq!(first["remoteArtistId"], "band");
        assert_eq!(first["evidence"], "exactMap");
        assert_eq!(first["coverage"], "popular");
        assert_eq!(first["incomplete"], true);
        assert_eq!(first["status"], "fresh");
        assert_eq!(first["fromCache"], false);
        let before_portrait = details.load(Ordering::SeqCst);
        let warm = fetch().await.unwrap();
        assert_eq!(warm["fromCache"], true);
        assert!(warm["detail"]["artist"]["artworkUrl"]
            .as_str()
            .unwrap()
            .starts_with("http://127.0.0.1:"));
        assert_eq!(
            details.load(Ordering::SeqCst),
            before_portrait + 1,
            "only the verified ID is revisited"
        );
        let stored: String = env
            .db
            .lock_conn()
            .unwrap()
            .query_row("SELECT Detail FROM ArtistSourceMetadata", [], |r| r.get(0))
            .unwrap();
        assert!(!stored.contains("127.0.0.1"));
        assert!(stored.contains("needsLivePortrait"));
        assert_eq!(
            searches.load(Ordering::SeqCst),
            3,
            "the warm catalogue does not repeat search"
        );
        fail.fail.store(true, Ordering::SeqCst);
        env.db
            .lock_conn()
            .unwrap()
            .execute("UPDATE ArtistSourceMetadata SET FetchedAt=1", [])
            .unwrap();
        let stale = fetch().await.unwrap();
        assert_eq!(stale["remoteArtistId"], "band");
        assert_eq!(stale["status"], "stale");
        let before_offline = searches.load(Ordering::SeqCst);
        let before_offline_details = details.load(Ordering::SeqCst);
        assert!(before_offline > 1);
        env.settings
            .patch(crate::SettingsPatch {
                internet_enabled: Some(false),
                ..Default::default()
            })
            .unwrap();
        let offline = fetch().await.unwrap();
        assert_eq!(offline["status"], "offline");
        assert_eq!(offline["remoteArtistId"], "band");
        assert_eq!(searches.load(Ordering::SeqCst), before_offline);
        assert_eq!(details.load(Ordering::SeqCst), before_offline_details);
        assert!(offline["detail"]["artist"]["artworkUrl"].is_null());
        assert_eq!(tracks.load(Ordering::SeqCst), 0);
        env.settings
            .patch(crate::SettingsPatch {
                internet_enabled: Some(true),
                ..Default::default()
            })
            .unwrap();
        fail.pause_once.store(true, Ordering::SeqCst);
        let (changed, ()) = tokio::time::timeout(std::time::Duration::from_secs(10), async {
            tokio::join!(fetch(), async {
                fail.entered.notified().await;
                // The local copy lost its origin while the catalogue was in flight.
                env.db
                    .lock_conn()
                    .unwrap()
                    .execute("DELETE FROM PluginDownloadedCopy", [])
                    .unwrap();
                fail.release.notify_one();
            })
        })
        .await
        .expect("fixture never reached provider");
        let changed = changed.unwrap();
        assert_eq!(changed["status"], "unverified");
        assert!(changed["detail"].is_null());
        let conn = env.db.lock_conn().unwrap();
        let counts = conn
            .query_row(
                "SELECT (SELECT count(*) FROM Track), (SELECT count(*) FROM PluginTrackMap)",
                [],
                |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)),
            )
            .unwrap();
        assert_eq!(counts, (1, 1));
    }

    #[tokio::test]
    async fn artist_navigation_shares_two_slots_and_cancels_stalled_transports() {
        use tokio::time::{timeout, Duration};
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let env = TestEnv::new("artist-slots");
        env.install_http_plugin(
            "fixture-provider",
            &format!("http://{}", listener.local_addr().unwrap()),
            false,
        );
        env.db.lock_conn().unwrap().execute_batch(
            "INSERT INTO Track (TrackID, Artists, AlbumArtists, TrackTitle, AlbumTitle, Path, SafePath, IndexingSuccess)
             VALUES (1, ';Fixture;', ';Fixture;', 'Start', 'Release', 'fixture.wav','fixture.wav', 1);
             INSERT INTO PluginTrackMap(PluginUri,LocalTrackID) VALUES('plugin://fixture-provider/Song',1);
             INSERT INTO PluginDownloadedCopy(PluginUri,TrackID,FilePath) VALUES('plugin://fixture-provider/Song',1,'fixture.wav');"
        ).unwrap();
        let fetch = |current: Arc<AtomicBool>| {
            // Separate enrichers, just like CiaccoCore::resolve_artist_source.
            let e = PluginEnricher::new(env.plugins.clone(), env.db.clone(), env.settings.clone());
            tokio::spawn(async move {
                e.resolve_artist_source("Fixture", "fixture-provider", move || {
                    current.load(Ordering::Acquire)
                })
                .await
            })
        };
        let accept_search = || async {
            let (socket, _) = listener.accept().await.unwrap();
            let mut socket = BufReader::new(socket);
            let mut line = String::new();
            socket.read_line(&mut line).await.unwrap();
            assert!(line.starts_with("GET /v1/search?"), "{line}");
            socket
        };
        let live = || Arc::new(AtomicBool::new(true));
        let old = live();
        let first = fetch(old.clone());
        let _held_headers = timeout(Duration::from_secs(5), accept_search())
            .await
            .unwrap();
        let second = fetch(live());
        let mut held_body = timeout(Duration::from_secs(5), accept_search())
            .await
            .unwrap();
        held_body
            .get_mut()
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 4096\r\n\r\n{")
            .await
            .unwrap();
        let superseded = live();
        let queued = fetch(superseded.clone());
        let latest = fetch(live());
        assert!(
            timeout(Duration::from_millis(300), accept_search())
                .await
                .is_err(),
            "pre-existing generations already occupy both provider slots"
        );
        superseded.store(false, Ordering::Release);
        assert!(
            timeout(Duration::from_secs(2), queued)
                .await
                .unwrap()
                .unwrap()
                .is_err(),
            "queued, obsolete navigation must finish without occupying a worker"
        );
        old.store(false, Ordering::Release);
        assert!(
            timeout(Duration::from_secs(2), first)
                .await
                .unwrap()
                .unwrap()
                .is_err(),
            "superseding the request must release the headers wait"
        );
        let _latest_headers = timeout(Duration::from_secs(2), accept_search())
            .await
            .unwrap();
        env.plugins.set_enabled("fixture-provider", false).unwrap();
        env.plugins.set_enabled("fixture-provider", true).unwrap();
        for worker in [second, latest] {
            assert!(
                timeout(Duration::from_secs(2), worker)
                    .await
                    .unwrap()
                    .unwrap()
                    .is_err(),
                "an invalidated provider epoch cannot resume, even after immediate re-enable"
            );
        }
        env.settings
            .patch(crate::SettingsPatch {
                internet_enabled: Some(false),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(fetch(live()).await.unwrap().unwrap()["status"], "offline");
        assert!(timeout(Duration::from_millis(150), accept_search())
            .await
            .is_err());
        let conn = env.db.lock_conn().unwrap();
        let counts: (i64,i64,i64) = conn.query_row("SELECT (SELECT count(*) FROM Track), (SELECT count(*) FROM PluginTrackMap), (SELECT count(*) FROM ArtistSourceMetadata)", [], |r| Ok((r.get(0)?,r.get(1)?,r.get(2)?))).unwrap();
        assert_eq!(counts, (1, 1, 0));
    }

    #[tokio::test]
    async fn paged_and_explicit_artist_reads_share_slots_and_release_on_task_drop() {
        use tokio::time::{timeout, Duration};
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let env = TestEnv::new("artist-pages");
        env.install_http_plugin(
            "fixture-provider",
            &format!("http://{}", listener.local_addr().unwrap()),
            false,
        );
        env.install_http_plugin(
            "other-provider",
            &format!("http://{}", listener.local_addr().unwrap()),
            false,
        );
        let page = |n| {
            let p = env.plugins.clone();
            tokio::spawn(async move {
                p.browse_artist_tracks("fixture-provider".into(), "Ab".into(), n, || true)
                    .await
            })
        };
        let accept = |expected: String| {
            let listener = &listener;
            async move {
                let (socket, _) = listener.accept().await.unwrap();
                let mut socket = BufReader::new(socket);
                let mut line = String::new();
                socket.read_line(&mut line).await.unwrap();
                assert_eq!(line.trim_end(), format!("GET {expected} HTTP/1.1"));
                socket
            }
        };
        let p = env.plugins.clone();
        let detail = tokio::spawn(async move {
            p.browse_artist("other-provider".into(), "Ab".into(), || true)
                .await
        });
        let _held = timeout(Duration::from_secs(5), accept("/v1/artists/Ab".into()))
            .await
            .unwrap();
        let first = page(0);
        let _first = timeout(
            Duration::from_secs(5),
            accept("/v1/artists/Ab/tracks?page=0".into()),
        )
        .await
        .unwrap();
        let next = page(1);
        assert!(timeout(Duration::from_millis(200), listener.accept())
            .await
            .is_err());
        detail.abort();
        assert!(detail.await.unwrap_err().is_cancelled());
        let mut fresh = timeout(
            Duration::from_secs(2),
            accept("/v1/artists/Ab/tracks?page=1".into()),
        )
        .await
        .unwrap();
        let body = r#"{"tracks":[],"nextPage":2,"coverage":"published","incomplete":true}"#;
        fresh
            .get_mut()
            .write_all(
                format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                )
                .as_bytes(),
            )
            .await
            .unwrap();
        assert_eq!(next.await.unwrap().unwrap().next_page, Some(2));
        env.settings
            .patch(crate::SettingsPatch {
                internet_enabled: Some(false),
                ..Default::default()
            })
            .unwrap();
        assert!(timeout(Duration::from_secs(2), first)
            .await
            .unwrap()
            .unwrap()
            .is_err());
        assert!(page(2).await.unwrap().is_err());
        assert!(timeout(Duration::from_millis(100), listener.accept())
            .await
            .is_err());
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
            Arc::default(),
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
            Arc::default(),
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

    #[tokio::test]
    async fn track_anchored_fallback_and_artist_tracks_probe_resolve_single_release_and_accents() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
        let addr = listener.local_addr().unwrap();
        let queries = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
        let tracks_probes = Arc::new(AtomicUsize::new(0));
        let q_clone = Arc::clone(&queries);
        let t_clone = Arc::clone(&tracks_probes);
        tokio::spawn(async move {
            loop {
                let Ok((stream, _)) = listener.accept().await else {
                    break;
                };
                let queries = Arc::clone(&q_clone);
                let tracks_probes = Arc::clone(&t_clone);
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
                    if path.starts_with("/v1/search") {
                        queries.lock().unwrap().push(path.to_owned());
                    }
                    let body = if path.starts_with("/v1/search")
                        && path.contains("kind=artist")
                        && path.contains("q=Ron")
                    {
                        json!({
                            "items": [
                                {"kind": "artist", "remoteId": "famous-ron", "name": "Ron"}
                            ],
                            "nextPage": 1
                        })
                    } else if path.starts_with("/v1/search")
                        && path.contains("kind=all")
                        && path.contains("q=Ron")
                        && path.contains("Alba")
                    {
                        json!({
                            "items": [
                                {"kind": "artist", "remoteId": "eselronn", "name": "Ron"}
                            ]
                        })
                    } else if path == "/v1/artists/famous-ron" {
                        json!({
                            "artist": {"remoteId": "famous-ron", "name": "Ron"},
                            "albums": [],
                            "tracks": [{"remoteId": "f1", "title": "Other", "artists": ["Ron"]}]
                        })
                    } else if path == "/v1/artists/eselronn" {
                        json!({
                            "artist": {"remoteId": "eselronn", "name": "Ron"},
                            "albums": [{"remoteId": "alb-cenit", "title": "Cénit"}],
                            "tracks": []
                        })
                    } else if path == "/v1/albums/alb-cenit" {
                        json!({
                            "album": {"remoteId": "alb-cenit", "title": "Cénit", "artists": ["Ron"]},
                            "tracks": [{"remoteId": "r1", "title": "Alba", "artists": ["Ron"]}]
                        })
                    } else if path.starts_with("/v1/search")
                        && path.contains("kind=artist")
                        && path.contains("q=M")
                    {
                        json!({
                            "items": [
                                {"kind": "artist", "remoteId": "merida-id", "name": "Merida"}
                            ],
                            "nextPage": 1
                        })
                    } else if path == "/v1/artists/merida-id" {
                        json!({
                            "artist": {"remoteId": "merida-id", "name": "Merida"},
                            "albums": [],
                            "tracks": []
                        })
                    } else if path.starts_with("/v1/artists/merida-id/tracks") {
                        tracks_probes.fetch_add(1, Ordering::SeqCst);
                        json!({
                            "tracks": [{"remoteId": "m1", "title": "Viento", "artists": ["Merida"]}],
                            "coverage": "popular",
                            "incomplete": true
                        })
                    } else if path.starts_with("/v1/artists/eselronn/tracks") {
                        tracks_probes.fetch_add(1, Ordering::SeqCst);
                        json!({
                            "tracks": [],
                            "coverage": "popular",
                            "incomplete": true
                        })
                    } else {
                        json!({ "items": [] })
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

        let env = TestEnv::new("artist-fallback");
        env.install_http_plugin("fixture-provider", &format!("http://{addr}"), false);
        env.db
            .lock_conn()
            .unwrap()
            .execute_batch(
                "INSERT INTO Track (TrackID, Artists, AlbumArtists, TrackTitle, AlbumTitle, Path, SafePath, IndexingSuccess)
                 VALUES (1, ';Ron;', ';Ron;', 'Alba', 'Cénit', 'ron.wav', 'ron.wav', 1),
                        (2, ';Mérida;', ';Mérida;', 'Viento', 'Sur', 'merida.wav', 'merida.wav', 1);",
            )
            .unwrap();
        let enricher =
            PluginEnricher::new(env.plugins.clone(), env.db.clone(), env.settings.clone());

        let ron = enricher
            .resolve_artist_source("Ron", "fixture-provider", || true)
            .await
            .unwrap();
        assert_eq!(ron["status"], "fresh");
        assert_eq!(ron["remoteArtistId"], "eselronn");
        assert_eq!(ron["evidence"], "releases");
        assert!(queries
            .lock()
            .unwrap()
            .iter()
            .any(|q| q.contains("kind=all") && q.contains("q=Ron")));

        let merida = enricher
            .resolve_artist_source("Mérida", "fixture-provider", || true)
            .await
            .unwrap();
        assert_eq!(merida["status"], "fresh");
        assert_eq!(merida["remoteArtistId"], "merida-id");
        assert_eq!(merida["evidence"], "tracks");
        assert!(tracks_probes.load(Ordering::SeqCst) >= 1);
    }
}
