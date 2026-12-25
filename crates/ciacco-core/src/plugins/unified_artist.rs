//! A local artist already renders from the library. Each active source independently
//! returns a checked preview; browsing here never imports, resolves audio or downloads.
use std::collections::{BTreeMap, HashSet};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use super::{
    artist_identity::{resolve_verified, ArtistResolution, Corroboration},
    is_url_allowed, PluginArtistDetail, PluginCapability, PluginInfo, PluginManager,
};
use crate::contracts::{CoreError, CoreResult};
use crate::db::{artist_source::SourceEntry, validate_cached_artwork_url, Database};
use crate::settings::SettingsStore;

pub(crate) use crate::db::artist_source::LocalArtistAnchor;

const DAY: i64 = 24 * 60 * 60;
const MAX_ENTRY_BYTES: usize = 512 * 1024;

fn public_cache_allowed(info: &PluginInfo) -> bool {
    // Display-only accountRequirements strings are not host authorization.
    // An account-capable adapter would need a typed attestation that its artist
    // endpoint is public even when signed in. Until then it is live-only.
    !info.manifest.session_only
        && !info.manifest.capabilities.contains(&PluginCapability::Auth)
        && !info.manifest.config_schema.iter().any(|f| f.secret)
        && !info
            .config
            .values()
            .any(|value| value.as_str() == Some("********"))
        && info
            .manifest
            .account_requirements
            .as_ref()
            .and_then(|r| r.catalog.as_ref())
            .is_none()
}

fn active(plugins: &PluginManager, id: &str) -> Option<PluginInfo> {
    plugins.get_plugin(id).ok().filter(|p| {
        p.enabled
            && p.manifest.id == id
            && p.manifest.capabilities.contains(&PluginCapability::Search)
    })
}

fn scope(info: &PluginInfo) -> String {
    // Config here is PluginInfo's already-redacted presentation config. Never
    // persist it: only this namespace fingerprint accompanies the identity.
    let encoded = serde_json::to_vec(&(&info.manifest, info.installed_at, &info.config))
        .expect("plugin info is JSON");
    format!("{:x}", Sha256::digest(encoded))
}

pub(crate) fn local_artist_for_source(
    plugins: &PluginManager,
    db: &Database,
    provider: &str,
    remote: &str,
) -> CoreResult<Option<String>> {
    let _guard = plugins
        .installation
        .lock()
        .unwrap_or_else(|p| p.into_inner());
    let Some(info) = active(plugins, provider).filter(public_cache_allowed) else {
        return Ok(None);
    };
    Ok(db.local_artist_for_source(provider, remote, &scope(&info))?)
}

fn current_time() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |t| t.as_secs() as i64)
}

fn fresh(fetched_at: i64, now: i64) -> bool {
    fetched_at > 0 && now >= fetched_at && now - fetched_at < DAY
}

fn preview(detail: &mut PluginArtistDetail) {
    // Only fold identical provider-scoped IDs. Never equate titles/editions.
    let mut seen = HashSet::new();
    detail
        .tracks
        .retain(|t| !t.remote_id.is_empty() && seen.insert(t.remote_id.clone()));
    seen.clear();
    detail
        .albums
        .retain(|a| !a.remote_id.is_empty() && seen.insert(a.remote_id.clone()));
    detail.playlists.truncate(24);
    detail.similar_artists.truncate(24);
}

fn artwork(detail: &mut PluginArtistDetail, mut visit: impl FnMut(&mut Option<String>)) {
    visit(&mut detail.artist.artwork_url);
    for t in &mut detail.tracks {
        visit(&mut t.artwork_url);
    }
    for a in &mut detail.albums {
        visit(&mut a.artwork_url);
    }
    for p in &mut detail.playlists {
        visit(&mut p.artwork_url);
    }
    for a in &mut detail.similar_artists {
        visit(&mut a.artwork_url);
    }
}

fn cacheable_id(id: &str) -> bool {
    // IDs are opaque on the wire; IDs shaped like URLs/paths/parameters can be
    // used live but must not become durable references or bearer capabilities.
    !id.is_empty()
        && id.len() <= 256
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
}

fn durable(detail: &PluginArtistDetail, info: &PluginInfo) -> Option<String> {
    if !cacheable_id(&detail.artist.remote_id) {
        return None;
    }
    let mut detail = detail.clone();
    let had_portrait = detail.artist.artwork_url.is_some();
    detail.radio_id = None;
    detail.tracks.retain(|t| cacheable_id(&t.remote_id));
    detail.albums.retain(|a| cacheable_id(&a.remote_id));
    detail.playlists.retain(|p| cacheable_id(&p.remote_id));
    detail
        .similar_artists
        .retain(|a| cacheable_id(&a.remote_id));
    artwork(&mut detail, |art| {
        *art = art
            .as_deref()
            .and_then(validate_cached_artwork_url)
            .filter(|url| {
                url.starts_with("https://")
                    && !url.contains('?')
                    && is_url_allowed(url, &info.manifest.allowed_domains, false)
            });
    });
    // Public biographies can embed arbitrary URLs (not artwork with checked origin).
    if detail
        .description
        .as_deref()
        .is_some_and(|s| s.contains("://"))
    {
        detail.description = None;
    }
    let mut non_art = detail.clone();
    artwork(&mut non_art, |url| *url = None);
    // A provider can use a URL as a title or another free-text field. Never
    // persist such an envelope (artwork above has a separate URL policy).
    let text = serde_json::to_string(&non_art).ok()?.to_ascii_lowercase();
    if ["://", "bearer ", "access_token=", "file:", "cookie="]
        .iter()
        .any(|marker| text.contains(marker))
    {
        return None;
    }
    let mut stored = serde_json::to_value(&detail).ok()?;
    if had_portrait && detail.artist.artwork_url.is_none() {
        // Persist only the fact that a live portrait existed, never its proxy URL.
        stored["needsLivePortrait"] = Value::Bool(true);
    }
    let raw = serde_json::to_string(&stored).ok()?;
    (raw.len() <= MAX_ENTRY_BYTES).then_some(raw)
}

fn reply(
    provider: &str,
    status: &str,
    detail: Option<&PluginArtistDetail>,
    evidence: &str,
    anchors: &[LocalArtistAnchor],
    fetched_at: i64,
    cached: bool,
) -> Value {
    let refs: BTreeMap<_, _> = anchors
        .iter()
        .filter_map(|a| a.mapped_remote_id.as_deref().map(|id| (id, a.track_id)))
        .collect();
    json!({
        "providerId":provider,"remoteArtistId":detail.map_or("",|d|d.artist.remote_id.as_str()),
        "status":status,"evidence":evidence,"detail":detail,"fromCache":cached,"fetchedAt":fetched_at,
        "coverage":"popular","incomplete":true,"nextPage":null,"localTrackIds":refs,
    })
}

fn cancelled() -> CoreError {
    CoreError::Conflict("Consulta de artista reemplazada".into())
}

pub(super) struct SourceOptions {
    pub force_refresh: bool,
    pub corroboration: Corroboration,
}

pub(super) fn source(
    plugins: &PluginManager,
    db: &Database,
    settings: &SettingsStore,
    name: &str,
    provider: &str,
    still_current: &dyn Fn() -> bool,
    options: SourceOptions,
) -> CoreResult<Value> {
    let SourceOptions {
        force_refresh,
        corroboration,
    } = options;
    if !still_current() {
        return Err(cancelled());
    }
    let epoch = plugins.artist_source_epoch();
    let owner_current = || still_current() && plugins.artist_source_epoch_current(epoch);
    let empty = |status| reply(provider, status, None, "", &[], 0, false);
    let Some(info) = active(plugins, provider) else {
        return Ok(empty("unavailable"));
    };
    let namespace = scope(&info);
    let origins = db.artist_origins(name, provider)?;
    let online = settings.internet().lease().ok();
    let can_cache = public_cache_allowed(&info);
    let cached = if can_cache && !origins.anchors.is_empty() {
        db.verified_artist_entry(name, provider, &origins.version, &namespace)?
            .and_then(|row| {
                let raw: Value = serde_json::from_str(&row.detail).ok()?;
                let needs_portrait = raw["needsLivePortrait"] == true;
                let mut d: PluginArtistDetail = serde_json::from_value(raw).ok()?;
                if d.artist.remote_id != row.remote_id {
                    return None;
                }
                if online.is_none() {
                    artwork(&mut d, |url| *url = None);
                }
                Some((row, d, needs_portrait))
            })
    } else {
        None
    };
    // Never start the adapter, or any artwork request, when offline.
    let now = current_time();
    let allowed_local =
        || owner_current() && active(plugins, provider).is_some_and(|p| scope(&p) == namespace);
    if !allowed_local() {
        return Err(cancelled());
    }
    let from_cached = |status, row: &SourceEntry, detail: &PluginArtistDetail| {
        reply(
            provider,
            status,
            Some(detail),
            &row.evidence,
            &origins.anchors,
            row.fetched_at,
            true,
        )
    };
    let Some(lease) = online else {
        return Ok(cached.as_ref().map_or_else(
            || empty("offline"),
            |(r, d, _)| from_cached("offline", r, d),
        ));
    };
    let allowed = || lease.check().is_ok() && owner_current();
    if !allowed() {
        return Err(cancelled());
    }
    if let Some((row, d, needs_portrait)) = cached
        .as_ref()
        .filter(|(r, _, _)| !force_refresh && fresh(r.fetched_at, now))
    {
        if !*needs_portrait {
            return Ok(from_cached("fresh", row, d));
        }
        // A verified public catalogue is still useful if this optional request
        // fails. Do not search again, merge a new catalogue or persist live URLs.
        // get_artist applies the adapter's normal artwork origin policy.
        let live = plugins.get_artist(provider, &row.remote_id).ok();
        let _guard = plugins
            .installation
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        if !allowed()
            || !allowed_local()
            || db.artist_origins(name, provider)?.version != origins.version
        {
            return Err(cancelled());
        }
        let mut display = d.clone();
        if let Some(live) = live.filter(|l| {
            l.artist.remote_id == row.remote_id
                && super::artist_identity::evidence_key(&l.artist.name)
                    == super::artist_identity::evidence_key(&d.artist.name)
        }) {
            display.artist.artwork_url = live.artist.artwork_url;
        }
        return Ok(from_cached("fresh", row, &display));
    }

    let resolution = resolve_verified(
        plugins,
        provider,
        name,
        &origins.anchors,
        &allowed,
        corroboration,
    );
    // Revalidate and publish under the same short lock used for install, config
    // and disable. Never hold this lock while calling any provider.
    let _guard = plugins
        .installation
        .lock()
        .unwrap_or_else(|p| p.into_inner());
    if !allowed() || !allowed_local() {
        return Err(cancelled());
    }
    match resolution {
        Err(_) => {
            let Some((row, detail, _)) = cached.as_ref() else {
                return Ok(empty("unavailable"));
            };
            // Resolution can take seconds. A failed refresh cannot resurrect a
            // link whose local copy/owned release disappeared during that wait.
            if db.artist_origins(name, provider)?.version != origins.version {
                return Ok(empty("unverified"));
            }
            if !allowed() {
                return Err(cancelled());
            }
            Ok(from_cached("stale", row, detail))
        }
        Ok(ArtistResolution::Deferred) => {
            // Budget/cold cache is not negative identity evidence. Preserve a
            // previously verified, still-valid source as an explicitly stale
            // preview; never invalidate it or persist an unverified candidate.
            if db.artist_origins(name, provider)?.version != origins.version {
                return Ok(empty("unverified"));
            }
            if !allowed() {
                return Err(cancelled());
            }
            Ok(cached.as_ref().map_or_else(
                || empty("deferred"),
                |(row, detail, _)| from_cached("deferred", row, detail),
            ))
        }
        Ok(ArtistResolution::Unverified) => {
            // A successful recheck that no longer proves identity is not an outage.
            if cached.is_some() {
                db.invalidate_artist_link(name, provider, &origins.version, &namespace)?;
            }
            Ok(empty("unverified"))
        }
        Ok(ArtistResolution::Verified(detail, evidence)) => {
            let mut detail = *detail;
            preview(&mut detail);
            let written_at = current_time();
            let stored = can_cache.then(|| durable(&detail, &info)).flatten();
            let current = || owner_current() && lease.check().is_ok(); // atomic; never re-enter SQLite
            if let Some(raw) = stored {
                let row = SourceEntry {
                    remote_id: detail.artist.remote_id.clone(),
                    evidence: evidence.into(),
                    fetched_at: written_at,
                    detail: raw,
                };
                if !db.store_verified_artist(
                    name,
                    provider,
                    &origins.version,
                    &namespace,
                    &row,
                    &current,
                )? {
                    return Err(cancelled());
                }
            } else if db.artist_origins(name, provider)?.version != origins.version {
                return Err(cancelled());
            }
            if !allowed() {
                return Err(cancelled());
            }
            Ok(reply(
                provider,
                "fresh",
                Some(&detail),
                evidence,
                &origins.anchors,
                written_at,
                false,
            ))
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugins::{PluginArtist, PluginTrack};

    fn public_source() -> PluginInfo {
        serde_json::from_value(json!({"manifest":{
            "id":"source","name":"Public fixture","version":"1.0.0","apiVersion":1,
            "capabilities":["search"],"allowedDomains":["img.example.com"],"allowLocalhost":true
        },"enabled":true,"config":{},"installedAt":1}))
        .unwrap()
    }

    #[test]
    fn catalog_freshness_expires_at_24h_and_rejects_clock_reversal() {
        assert!(fresh(100, 100));
        assert!(fresh(100, 100 + DAY - 1));
        assert!(!fresh(100, 100 + DAY));
        assert!(!fresh(100, 99));
        assert!(!fresh(0, 0));
    }

    #[test]
    fn only_public_metadata_can_persist_never_live_urls_or_session_artwork() {
        let mut info = public_source();
        assert!(public_cache_allowed(&info));
        info.manifest.session_only = true;
        assert!(!public_cache_allowed(&info));
        info.manifest.session_only = false;
        info.manifest.capabilities.push(PluginCapability::Auth);
        assert!(!public_cache_allowed(&info));
        let info = public_source();
        let mut detail = PluginArtistDetail {
            artist: PluginArtist {
                remote_id: "Artist-ID".into(),
                artwork_url: Some("http://127.0.0.1:1234/v1/artwork/id".into()),
                ..Default::default()
            },
            description: Some("Visit https://example.invalid/?access_token=fixture".into()),
            radio_id: Some("https://example.invalid/stream".into()),
            tracks: vec![
                PluginTrack {
                    remote_id: "abc".into(),
                    artwork_url: Some("https://img.example.com/cover.jpg?token=fixture".into()),
                    ..Default::default()
                },
                PluginTrack {
                    remote_id: "ABC".into(),
                    artwork_url: Some("https://img.example.com/cover.jpg".into()),
                    ..Default::default()
                },
                PluginTrack {
                    remote_id: "https://example.invalid/stream?sig=fixture".into(),
                    ..Default::default()
                },
                PluginTrack {
                    remote_id: "abc".into(),
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        preview(&mut detail);
        assert_eq!(detail.tracks.len(), 3);
        let raw = durable(&detail, &info).unwrap();
        for forbidden in ["127.0.0.1", "token=", "example.invalid"] {
            assert!(!raw.contains(forbidden));
        }
        let saved: PluginArtistDetail = serde_json::from_str(&raw).unwrap();
        assert_eq!(saved.tracks.len(), 2);
        assert_eq!(saved.tracks[0].remote_id, "abc");
        assert_eq!(saved.tracks[1].remote_id, "ABC");
        assert_eq!(
            saved.tracks[1].artwork_url.as_deref(),
            Some("https://img.example.com/cover.jpg")
        );
    }
}
