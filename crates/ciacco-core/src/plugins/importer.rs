//! Imports remote playlists and favorites ("likes") from plugins with local
//! library deduplication while preserving unmatched `plugin://` URIs.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::contracts::{CoreError, CoreResult};
use crate::db::{Database, PluginTrackMapRow};
use crate::models::Track;

use super::{format_plugin_uri, PluginCapability, PluginManager, PluginTrack};

const DURATION_TOLERANCE_MS: u64 = 10_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportPlaylistReport {
    pub playlist_name: String,
    pub playlist_path: String,
    pub total_tracks: usize,
    pub matched_local: usize,
    pub remote_only: usize,
    pub missing_uris: Vec<String>,
    /// The provider could not read every page; the playlist keeps what it got.
    #[serde(default)]
    pub incomplete: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportLikesReport {
    pub total_tracks: usize,
    pub loved_local: usize,
    pub remote_only: usize,
    pub next_page: Option<u32>,
    /// A later page failed or the page budget was reached; earlier pages are imported.
    #[serde(default)]
    pub incomplete: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportSubscriptionsReport {
    pub playlist_name: String,
    pub playlist_path: String,
    pub artist_count: usize,
    pub total_tracks: usize,
    pub matched_local: usize,
    pub remote_only: usize,
    pub missing_uris: Vec<String>,
    pub next_page: Option<u32>,
    #[serde(default)]
    pub incomplete: bool,
}

/// Upper bound for one interactive import so a misbehaving provider cannot loop forever.
const MAX_IMPORT_PAGES: u32 = 500;

/// Fetches a remote playlist, deduplicates tracks against the local library,
/// caches remote metadata in `PluginTrackMap`, and creates a local `.m3u8`.
pub fn import_playlist(
    plugins: &PluginManager,
    db: &Database,
    plugin_id: &str,
    remote_playlist_id: &str,
    custom_name: Option<&str>,
) -> CoreResult<ImportPlaylistReport> {
    let provider = plugins
        .prepare_operation(plugin_id, PluginCapability::ImportPlaylists)?
        .into_provider()?;
    let mut detail = provider.get_playlist(remote_playlist_id)?;
    sanitize_catalog_artwork(provider.as_ref(), &mut detail.tracks);

    let local_tracks = db.get_tracks(None).map_err(CoreError::from)?;
    let local_index = build_local_index(&local_tracks);

    let mut entries = Vec::with_capacity(detail.tracks.len());
    let mut missing_uris = Vec::new();
    let mut matched_local = 0usize;
    let mut remote_only = 0usize;

    for track in &detail.tracks {
        let plugin_uri = format_plugin_uri(plugin_id, track.remote_id.trim());
        let local_match = resolve_local_match(db, &local_index, &plugin_uri, track);
        cache_plugin_track(db, &plugin_uri, track, local_match.map(|t| t.id))?;
        if let Some(local) = local_match {
            matched_local += 1;
            entries.push(local.path.clone());
        } else {
            remote_only += 1;
            entries.push(plugin_uri.clone());
            missing_uris.push(plugin_uri);
        }
    }

    let playlist_name = custom_name
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| {
            let title = detail.playlist.title.trim();
            if title.is_empty() {
                "Imported Playlist"
            } else {
                title
            }
        });
    let created = db
        .create_custom_playlist(playlist_name, &entries, None)
        .map_err(CoreError::from)?;

    Ok(ImportPlaylistReport {
        playlist_name: created.name,
        playlist_path: created.path,
        total_tracks: detail.tracks.len(),
        matched_local,
        remote_only,
        missing_uris,
        incomplete: detail.incomplete,
    })
}

/// Fetches remote liked/favorite tracks, marks matching local tracks as loved (`Love = 1`),
/// and caches remote-only metadata in `PluginTrackMap`.
pub fn import_likes(
    plugins: &PluginManager,
    db: &Database,
    plugin_id: &str,
    page: u32,
) -> CoreResult<ImportLikesReport> {
    let provider = plugins
        .prepare_operation(plugin_id, PluginCapability::ImportLikes)?
        .into_provider()?;
    let mut likes = provider.get_likes(page)?;
    sanitize_catalog_artwork(provider.as_ref(), &mut likes.tracks);

    let local_tracks = db.get_tracks(None).map_err(CoreError::from)?;
    let local_index = build_local_index(&local_tracks);
    let (loved_local, remote_only) =
        apply_likes_tracks(db, &local_index, plugin_id, &likes.tracks)?;

    Ok(ImportLikesReport {
        total_tracks: likes.tracks.len(),
        loved_local,
        remote_only,
        next_page: likes.next_page,
        incomplete: false,
    })
}

/// Reads likes until the provider stops. A failure after the first page keeps
/// every already-imported track and reports `incomplete`; only a first-page
/// failure returns the error, since nothing was imported.
pub fn import_all_likes(
    plugins: &PluginManager,
    db: &Database,
    plugin_id: &str,
) -> CoreResult<ImportLikesReport> {
    let provider = plugins
        .prepare_operation(plugin_id, PluginCapability::ImportLikes)?
        .into_provider()?;
    let local_tracks = db.get_tracks(None).map_err(CoreError::from)?;
    let local_index = build_local_index(&local_tracks);

    let mut report = ImportLikesReport {
        total_tracks: 0,
        loved_local: 0,
        remote_only: 0,
        next_page: None,
        incomplete: false,
    };
    let mut page = 0u32;
    let mut pages_read = 0u32;

    loop {
        if pages_read >= MAX_IMPORT_PAGES {
            report.incomplete = true;
            report.next_page = Some(page);
            break;
        }
        let mut likes = match provider.get_likes(page) {
            Ok(likes) => likes,
            Err(err) if pages_read == 0 => return Err(err),
            Err(_) => {
                report.incomplete = true;
                report.next_page = Some(page);
                break;
            }
        };
        sanitize_catalog_artwork(provider.as_ref(), &mut likes.tracks);
        let (loved, remote) = apply_likes_tracks(db, &local_index, plugin_id, &likes.tracks)?;
        report.total_tracks += likes.tracks.len();
        report.loved_local += loved;
        report.remote_only += remote;
        pages_read += 1;

        match likes.next_page {
            None => break,
            // A provider that repeats or zeroes its cursor would loop forever.
            Some(next) if next != page && next != 0 => page = next,
            Some(_) => {
                report.incomplete = true;
                report.next_page = Some(page);
                break;
            }
        }
    }

    Ok(report)
}

/// Builds a local playlist from one page of a provider's subscription feed.
/// Saved artists are counted for the report; the provider exposes them for
/// browsing separately so this playable list stays limited to tracks.
pub fn import_subscriptions(
    plugins: &PluginManager,
    db: &Database,
    plugin_id: &str,
    page: u32,
) -> CoreResult<ImportSubscriptionsReport> {
    let provider = plugins
        .prepare_operation(plugin_id, PluginCapability::ImportSubscriptions)?
        .into_provider()?;
    let mut subscriptions = provider.get_subscriptions(page)?;
    sanitize_catalog_artwork(provider.as_ref(), &mut subscriptions.tracks);
    let local_tracks = db.get_tracks(None).map_err(CoreError::from)?;
    let local_index = build_local_index(&local_tracks);
    let artist_count = unique_artist_count(&subscriptions.artists);

    import_subscription_tracks(
        db,
        &local_index,
        plugin_id,
        &subscriptions.tracks,
        artist_count,
        subscriptions.next_page,
        false,
    )
}

/// Reads every subscription page until the provider stops. A later failure
/// keeps the tracks and artists already collected and marks the report partial.
pub fn import_all_subscriptions(
    plugins: &PluginManager,
    db: &Database,
    plugin_id: &str,
) -> CoreResult<ImportSubscriptionsReport> {
    let provider = plugins
        .prepare_operation(plugin_id, PluginCapability::ImportSubscriptions)?
        .into_provider()?;
    let local_tracks = db.get_tracks(None).map_err(CoreError::from)?;
    let local_index = build_local_index(&local_tracks);

    let mut tracks = Vec::new();
    let mut seen_tracks = HashSet::new();
    let mut artists = HashSet::new();
    let mut page = 0u32;
    let mut pages_read = 0u32;
    let mut next_page = None;
    let mut incomplete = false;

    loop {
        if pages_read >= MAX_IMPORT_PAGES {
            incomplete = true;
            next_page = Some(page);
            break;
        }
        let mut batch = match provider.get_subscriptions(page) {
            Ok(batch) => batch,
            Err(err) if pages_read == 0 => return Err(err),
            Err(_) => {
                incomplete = true;
                next_page = Some(page);
                break;
            }
        };
        sanitize_catalog_artwork(provider.as_ref(), &mut batch.tracks);
        for artist in &batch.artists {
            let remote_id = artist.remote_id.trim();
            if !remote_id.is_empty() {
                artists.insert(remote_id.to_string());
            }
        }
        for track in batch.tracks {
            let remote_id = track.remote_id.trim();
            if !remote_id.is_empty() && seen_tracks.insert(remote_id.to_string()) {
                tracks.push(track);
            }
        }
        pages_read += 1;

        match batch.next_page {
            None => break,
            Some(next) if next != page && next != 0 => page = next,
            Some(_) => {
                incomplete = true;
                next_page = Some(page);
                break;
            }
        }
    }

    import_subscription_tracks(
        db,
        &local_index,
        plugin_id,
        &tracks,
        artists.len(),
        next_page,
        incomplete,
    )
}

fn unique_artist_count(artists: &[super::PluginArtist]) -> usize {
    artists
        .iter()
        .map(|artist| artist.remote_id.trim())
        .filter(|remote_id| !remote_id.is_empty())
        .collect::<HashSet<_>>()
        .len()
}

fn sanitize_catalog_artwork(provider: &dyn super::PluginProvider, tracks: &mut [PluginTrack]) {
    let manifest = provider.manifest();
    let base_url = provider.public_base_url();
    for track in tracks {
        super::catalog_artwork_for(manifest, base_url, &mut track.artwork_url);
    }
}

#[allow(clippy::too_many_arguments)]
fn import_subscription_tracks(
    db: &Database,
    local_index: &HashMap<String, Vec<&Track>>,
    plugin_id: &str,
    tracks: &[PluginTrack],
    artist_count: usize,
    next_page: Option<u32>,
    incomplete: bool,
) -> CoreResult<ImportSubscriptionsReport> {
    let mut entries = Vec::with_capacity(tracks.len());
    let mut missing_uris = Vec::new();
    let mut matched_local = 0usize;
    let mut remote_only = 0usize;
    let mut seen = HashSet::new();

    for track in tracks {
        let remote_id = track.remote_id.trim();
        if remote_id.is_empty() || !seen.insert(remote_id.to_string()) {
            continue;
        }
        let plugin_uri = format_plugin_uri(plugin_id, remote_id);
        let local_match = resolve_local_match(db, local_index, &plugin_uri, track);
        cache_plugin_track(db, &plugin_uri, track, local_match.map(|t| t.id))?;
        if let Some(local) = local_match {
            matched_local += 1;
            entries.push(local.path.clone());
        } else {
            remote_only += 1;
            entries.push(plugin_uri.clone());
            missing_uris.push(plugin_uri);
        }
    }

    let created = db
        .create_custom_playlist("Suscripciones", &entries, None)
        .map_err(CoreError::from)?;

    Ok(ImportSubscriptionsReport {
        playlist_name: created.name,
        playlist_path: created.path,
        artist_count,
        total_tracks: entries.len(),
        matched_local,
        remote_only,
        missing_uris,
        next_page,
        incomplete,
    })
}

fn apply_likes_tracks(
    db: &Database,
    local_index: &HashMap<String, Vec<&Track>>,
    plugin_id: &str,
    tracks: &[PluginTrack],
) -> CoreResult<(usize, usize)> {
    let mut loved_local = 0usize;
    let mut remote_only = 0usize;

    for track in tracks {
        let plugin_uri = format_plugin_uri(plugin_id, track.remote_id.trim());
        let local_match = resolve_local_match(db, local_index, &plugin_uri, track);
        cache_plugin_track(db, &plugin_uri, track, local_match.map(|t| t.id))?;
        if let Some(local) = local_match {
            db.set_track_love(local.id, 1).map_err(CoreError::from)?;
            loved_local += 1;
        } else {
            remote_only += 1;
        }
    }

    Ok((loved_local, remote_only))
}

fn cache_plugin_track(
    db: &Database,
    plugin_uri: &str,
    track: &PluginTrack,
    local_track_id: Option<i64>,
) -> CoreResult<()> {
    db.upsert_plugin_track_map(&PluginTrackMapRow {
        plugin_uri: plugin_uri.to_string(),
        local_track_id,
        title: track.title.clone(),
        artist: track.artists.join(", "),
        album: track.album.clone(),
        duration_ms: track.duration_ms,
        artwork_url: track.artwork_url.clone(),
        mime_type: track.mime_type.clone().unwrap_or_default(),
        bitrate: track.bitrate.unwrap_or(0),
        lossless: track.lossless.unwrap_or(false),
        updated_at: 0,
    })
    .map_err(CoreError::from)
}

fn resolve_local_match<'a>(
    db: &Database,
    index: &HashMap<String, Vec<&'a Track>>,
    plugin_uri: &str,
    remote: &PluginTrack,
) -> Option<&'a Track> {
    if let Ok(Some(mapped)) = db.get_plugin_track_map(plugin_uri) {
        if let Some(local_id) = mapped.local_track_id {
            if let Some(found) = index
                .values()
                .flatten()
                .copied()
                .find(|t| t.id == local_id && Path::new(&t.path).is_file())
            {
                return Some(found);
            }
        }
    }

    let title_key = normalize_key(&remote.title);
    if title_key.is_empty() {
        return None;
    }
    let candidates = index.get(&title_key)?;
    let remote_artists: Vec<String> = remote
        .artists
        .iter()
        .map(|a| normalize_key(a))
        .filter(|a| !a.is_empty())
        .collect();

    candidates.iter().copied().find(|local| {
        if !Path::new(&local.path).is_file() {
            return false;
        }
        let duration_ok = local.duration_ms == 0
            || remote.duration_ms == 0
            || local.duration_ms.abs_diff(remote.duration_ms) <= DURATION_TOLERANCE_MS;
        if !duration_ok {
            return false;
        }
        if remote_artists.is_empty() {
            return local.duration_ms > 0 && remote.duration_ms > 0;
        }
        local
            .artists
            .iter()
            .map(|a| normalize_key(a))
            .any(|la| remote_artists.iter().any(|ra| ra == &la))
    })
}

fn build_local_index(tracks: &[Track]) -> HashMap<String, Vec<&Track>> {
    let mut map: HashMap<String, Vec<&Track>> = HashMap::new();
    for track in tracks {
        let key = normalize_key(&track.title);
        if !key.is_empty() {
            map.entry(key).or_default().push(track);
        }
    }
    map
}

fn normalize_key(raw: &str) -> String {
    raw.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}
