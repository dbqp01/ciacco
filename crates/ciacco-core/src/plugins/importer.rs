//! Imports remote playlists and favorites ("likes") from plugins with local
//! library deduplication while preserving unmatched `plugin://` URIs.

use std::collections::HashMap;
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
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportLikesReport {
    pub total_tracks: usize,
    pub loved_local: usize,
    pub remote_only: usize,
    pub next_page: Option<u32>,
}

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
    let detail = provider.get_playlist(remote_playlist_id)?;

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
    let likes = provider.get_likes(page)?;

    let local_tracks = db.get_tracks(None).map_err(CoreError::from)?;
    let local_index = build_local_index(&local_tracks);

    let mut loved_local = 0usize;
    let mut remote_only = 0usize;

    for track in &likes.tracks {
        let plugin_uri = format_plugin_uri(plugin_id, track.remote_id.trim());
        let local_match = resolve_local_match(db, &local_index, &plugin_uri, track);
        cache_plugin_track(db, &plugin_uri, track, local_match.map(|t| t.id))?;
        if let Some(local) = local_match {
            db.set_track_love(local.id, 1).map_err(CoreError::from)?;
            loved_local += 1;
        } else {
            remote_only += 1;
        }
    }

    Ok(ImportLikesReport {
        total_tracks: likes.tracks.len(),
        loved_local,
        remote_only,
        next_page: likes.next_page,
    })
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
