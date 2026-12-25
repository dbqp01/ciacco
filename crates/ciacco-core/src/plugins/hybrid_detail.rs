//! Shared, progressive artist/album read models. The shell renders snapshots;
//! all source selection, identity evidence and track-page merging live here.

use std::collections::{BTreeMap, HashSet};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use super::{
    format_plugin_uri, PluginAlbumDetail, PluginArtistDetail, PluginArtistTracksCoverage,
    PluginCapability, PluginEnricher, PluginManager,
};
use crate::{
    contracts::{CoreError, CoreResult},
    models::{Album, Artist, ArtistInfo, LibrarySnapshot, Track},
    CiaccoCore,
};

const SURFACE_DEADLINE: Duration = Duration::from_secs(12);

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum ArtistTarget {
    Local {
        name: String,
    },
    Remote {
        #[serde(rename = "providerId")]
        provider_id: String,
        #[serde(rename = "remoteId")]
        remote_id: String,
        name: String,
    },
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalArtistPresentation {
    pub artist: Option<Artist>,
    pub tracks: Vec<Track>,
    pub albums: Vec<Album>,
    pub genres: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalAlbumPresentation {
    pub album: Option<Album>,
    pub tracks: Vec<Track>,
}

fn credit_eq(credits: &[String], key: &str) -> bool {
    credits
        .iter()
        .any(|credit| crate::library::artist_key(credit) == key)
}

/// Keep the exact local grouping rule: casing may differ, accents and punctuation
/// may not. A provider display name never authorizes merging local recordings.
pub fn project_local_artist(library: &LibrarySnapshot, name: &str) -> LocalArtistPresentation {
    let key = crate::library::artist_key(name);
    if key.is_empty() {
        return LocalArtistPresentation::default();
    }
    let mut tracks: Vec<_> = library
        .tracks
        .iter()
        .filter(|t| credit_eq(&t.artists, &key) || credit_eq(&t.album_artists, &key))
        .cloned()
        .collect();
    tracks.sort_by(|a, b| {
        b.play_count
            .cmp(&a.play_count)
            .then_with(|| a.title.cmp(&b.title))
            .then_with(|| a.id.cmp(&b.id))
    });
    let mut albums: Vec<_> = library
        .albums
        .iter()
        .filter(|a| credit_eq(&a.artists, &key) || credit_eq(&a.album_artists, &key))
        .cloned()
        .collect();
    albums.sort_by(|a, b| {
        b.year
            .cmp(&a.year)
            .then_with(|| a.album_key.cmp(&b.album_key))
    });
    let mut seen = HashSet::new();
    let genres = tracks
        .iter()
        .flat_map(|t| t.genres.iter())
        .map(|g| g.trim())
        .filter(|g| !g.is_empty() && seen.insert(*g))
        .take(6)
        .map(str::to_owned)
        .collect();
    LocalArtistPresentation {
        artist: library
            .artists
            .iter()
            .find(|a| crate::library::artist_key(&a.name) == key)
            .cloned(),
        tracks,
        albums,
        genres,
    }
}

pub fn project_local_album(library: &LibrarySnapshot, album_key: &str) -> LocalAlbumPresentation {
    let mut tracks: Vec<_> = library
        .tracks
        .iter()
        .filter(|t| t.album_key == album_key)
        .cloned()
        .collect();
    tracks.sort_by(|a, b| {
        a.disc_number
            .cmp(&b.disc_number)
            .then_with(|| a.track_number.cmp(&b.track_number))
            .then_with(|| a.title.cmp(&b.title))
            .then_with(|| a.id.cmp(&b.id))
    });
    LocalAlbumPresentation {
        album: library
            .albums
            .iter()
            .find(|a| a.album_key == album_key)
            .cloned(),
        tracks,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SourceStatus {
    Loading,
    Fresh,
    Stale,
    Offline,
    Unverified,
    Deferred,
    Unavailable,
    TimedOut,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtistSourcePresentation {
    pub provider_id: String,
    pub provider_name: String,
    pub remote_artist_id: String,
    pub status: SourceStatus,
    pub detail: Option<PluginArtistDetail>,
    /// Exact, certified downloaded track mappings only, never fuzzy matches.
    pub local_track_ids: BTreeMap<String, i64>,
    pub from_cache: bool,
    pub evidence: String,
    /// Artist overview never declares the entire discography complete.
    pub albums_incomplete: bool,
    pub tracks_coverage: PluginArtistTracksCoverage,
    pub tracks_incomplete: bool,
    pub tracks_next_page: Option<u32>,
    pub loading_page: bool,
}

impl ArtistSourcePresentation {
    fn pending(provider_id: String, provider_name: String, remote_artist_id: String) -> Self {
        Self {
            provider_id,
            provider_name,
            remote_artist_id,
            status: SourceStatus::Loading,
            detail: None,
            local_track_ids: BTreeMap::new(),
            from_cache: false,
            evidence: String::new(),
            albums_incomplete: true,
            tracks_coverage: PluginArtistTracksCoverage::Popular,
            tracks_incomplete: true,
            tracks_next_page: None,
            loading_page: false,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HybridArtistSnapshot {
    pub revision: u64,
    pub target: ArtistTarget,
    pub local: LocalArtistPresentation,
    pub sources: Vec<ArtistSourcePresentation>,
    pub info: Option<ArtistInfo>,
    pub info_loading: bool,
    pub online: bool,
    pub finished: bool,
    pub saved: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct VerifiedSource {
    provider_id: String,
    remote_artist_id: String,
    status: String,
    detail: Option<PluginArtistDetail>,
    #[serde(default)]
    evidence: String,
    #[serde(default)]
    from_cache: bool,
}

pub struct HybridArtistBrowse {
    plugins: Arc<PluginManager>,
    db: Arc<crate::db::Database>,
    settings: Arc<crate::settings::SettingsStore>,
    runtime: Option<tokio::runtime::Handle>,
    state: Mutex<HybridArtistSnapshot>,
    live: AtomicBool,
    epoch: u64,
    foreground_epoch: u64,
    // Check the captured lease, not merely the current flag: off→on is a
    // distinct navigation context. Offline reads never open the runtime.
    lease: Option<crate::network::InternetLease>,
}

impl CiaccoCore {
    pub fn local_album_presentation(&self, key: &str) -> CoreResult<LocalAlbumPresentation> {
        Ok(project_local_album(
            &self.db.get_local_search_snapshot()?,
            key,
        ))
    }

    /// Revalidate only already-known certified provider recordings. No
    /// adapter creation, account metadata or network access is involved.
    pub fn certified_album_copies(
        &self,
        provider: &str,
        remote_ids: &[String],
    ) -> CoreResult<Vec<Track>> {
        super::validate_plugin_id(provider)?;
        if remote_ids.len() > 50_000 || remote_ids.iter().any(|id| !usable_id(id)) {
            return Err(CoreError::InvalidArgument(
                "Invalid album copy selection".into(),
            ));
        }
        let mut copies = BTreeMap::<String, Option<Track>>::new();
        let mut rows = Vec::new();
        for remote in remote_ids {
            let uri = format_plugin_uri(provider, remote);
            if !copies.contains_key(&uri) {
                copies.insert(uri.clone(), self.db.verified_plugin_track(&uri)?);
            }
            if let Some(Some(track)) = copies.get(&uri) {
                rows.push(track.clone());
            }
        }
        Ok(rows)
    }

    pub fn begin_hybrid_artist(
        self: &Arc<Self>,
        target: ArtistTarget,
        force_refresh: bool,
    ) -> CoreResult<Arc<HybridArtistBrowse>> {
        let foreground_epoch = self.plugins.foreground_playback_epoch();
        let (name, explicit) = match &target {
            ArtistTarget::Local { name } => (name.as_str(), None),
            ArtistTarget::Remote {
                provider_id,
                remote_id,
                name,
            } => {
                super::validate_plugin_id(provider_id)?;
                if !usable_id(remote_id) {
                    return Err(CoreError::InvalidArgument(
                        "Invalid remote artist identity".into(),
                    ));
                }
                (
                    name.as_str(),
                    Some((provider_id.as_str(), remote_id.as_str())),
                )
            }
        };
        if name.trim().is_empty() || name.len() > 1024 {
            return Err(CoreError::InvalidArgument("Invalid artist name".into()));
        }
        let lease = self.settings.internet().lease().ok();
        let online = lease.is_some();
        let local_name = if let Some((provider, remote)) = explicit {
            self.local_artist_for_source(provider, remote)?
        } else {
            Some(name.to_owned())
        };
        let local = match &local_name {
            Some(name) => project_local_artist(&self.db.get_local_search_snapshot()?, name),
            None => LocalArtistPresentation::default(),
        };
        let saved = is_saved(&self.settings, &target);
        let load_info = online && explicit.is_none();
        // All active sources have a slot in the projection. Offline we return
        // the local section immediately without constructing provider adapters.
        let sources: Vec<_> = if online {
            self.plugins
                .list_plugins()?
                .into_iter()
                .filter(|p| {
                    p.enabled && p.manifest.capabilities.contains(&PluginCapability::Search)
                })
                .filter(|p| explicit.is_none_or(|(provider, _)| p.manifest.id == provider))
                .map(|p| {
                    ArtistSourcePresentation::pending(
                        p.manifest.id,
                        p.manifest.name,
                        explicit.map_or(String::new(), |(_, remote)| remote.to_owned()),
                    )
                })
                .collect()
        } else {
            Vec::new()
        };
        let epoch = self.plugins.artist_source_epoch();
        let pending = sources
            .iter()
            .map(|s| s.provider_id.clone())
            .collect::<Vec<_>>();
        let explicit_id = explicit.map(|(_, r)| r.to_owned());
        let runtime = (!pending.is_empty() || load_info)
            .then(|| self.ensure_runtime().map(|rt| rt.handle().clone()))
            .transpose()?;
        let browse = Arc::new(HybridArtistBrowse {
            plugins: self.plugins.clone(),
            db: self.db.clone(),
            settings: self.settings.clone(),
            runtime: runtime.clone(),
            state: Mutex::new(HybridArtistSnapshot {
                revision: 1,
                target,
                local,
                sources,
                info: None,
                info_loading: load_info,
                online,
                finished: pending.is_empty() && !load_info,
                saved,
            }),
            live: AtomicBool::new(true),
            epoch,
            foreground_epoch,
            lease,
        });
        if let Some(runtime) = runtime {
            let deadline = tokio::time::Instant::now() + SURFACE_DEADLINE;
            if load_info {
                let worker = browse.clone();
                let integrations = self.integrations.clone();
                let artist_name = local_name.clone().unwrap_or_default();
                runtime.spawn(async move {
                    let guard = worker.clone();
                    let current: super::artist_work::Current = Arc::new(move || guard.current());
                    let info = tokio::time::timeout_at(
                        deadline,
                        super::artist_work::while_current(
                            &current,
                            integrations.get_artist_info(&artist_name, force_refresh.then_some(0)),
                        ),
                    )
                    .await;
                    if worker.current() {
                        let mut state = worker.state.lock().unwrap_or_else(|p| p.into_inner());
                        if worker.current() {
                            state.info = info.ok().and_then(Result::ok).and_then(Result::ok);
                            state.info_loading = false;
                            state.finished = state
                                .sources
                                .iter()
                                .all(|s| s.status != SourceStatus::Loading && !s.loading_page);
                            state.revision = state.revision.wrapping_add(1);
                        }
                    }
                });
            }
            for provider in pending {
                let worker = browse.clone();
                let local_name = local_name.clone().unwrap_or_default();
                let remote_id = explicit_id.clone();
                runtime.spawn(async move {
                    worker
                        .initial_source(provider, local_name, remote_id, force_refresh, deadline)
                        .await;
                });
            }
        }
        Ok(browse)
    }

    /// Remote album keeps provider order, even repeated recordings. The vector
    /// of local alternatives is aligned to the provider's rows, not deduped.
    pub async fn hybrid_remote_album(
        &self,
        provider: String,
        remote: String,
        current: impl Fn() -> bool + Send + Sync + 'static,
    ) -> CoreResult<HybridRemoteAlbum> {
        self.settings.internet().lease()?;
        fetch_hybrid_remote_album(
            self.plugins.clone(),
            self.db.clone(),
            provider,
            remote,
            current,
        )
        .await
    }
}

async fn fetch_hybrid_remote_album(
    plugins: Arc<PluginManager>,
    db: Arc<crate::db::Database>,
    provider: String,
    remote: String,
    current: impl Fn() -> bool + Send + Sync + 'static,
) -> CoreResult<HybridRemoteAlbum> {
    tokio::time::timeout(
        SURFACE_DEADLINE,
        plugins.with_artist_budget(current, move |plugins, current| {
            let detail = plugins.album_detail(&provider, &remote, current.clone())?;
            let mapped = db.saved_plugin_track_ids()?;
            let mut copies: BTreeMap<String, Option<Track>> = BTreeMap::new();
            let local_tracks = detail
                .tracks
                .iter()
                .map(|t| {
                    let uri = format_plugin_uri(&provider, &t.remote_id);
                    if !mapped.contains_key(&uri) {
                        return Ok(None);
                    }
                    if let Some(cached) = copies.get(&uri) {
                        return Ok(cached.clone());
                    }
                    let local = db.verified_plugin_track(&uri)?;
                    copies.insert(uri, local.clone());
                    Ok(local)
                })
                .collect::<Result<Vec<Option<Track>>, crate::db::DbError>>()?;
            Ok(HybridRemoteAlbum {
                detail: (*detail).clone(),
                local_tracks,
            })
        }),
    )
    .await
    .map_err(|_| CoreError::Conflict("Album browse budget exceeded".into()))?
}

/// A non-blocking remote album surface; cancellation invalidates the native
/// worker even if the shell stops polling or the provider is still answering.
pub struct HybridAlbumBrowse {
    live: AtomicBool,
    plugins: Arc<PluginManager>,
    epoch: u64,
    lease: crate::network::InternetLease,
    result: Mutex<Option<Result<Arc<HybridRemoteAlbum>, String>>>,
}

impl CiaccoCore {
    pub fn begin_hybrid_remote_album(
        self: &Arc<Self>,
        provider: String,
        remote: String,
    ) -> CoreResult<Arc<HybridAlbumBrowse>> {
        super::validate_plugin_id(&provider)?;
        if !usable_id(&remote) {
            return Err(CoreError::InvalidArgument(
                "Invalid remote album identity".into(),
            ));
        }
        let browse = Arc::new(HybridAlbumBrowse {
            live: AtomicBool::new(true),
            plugins: self.plugins.clone(),
            epoch: self.plugins.artist_source_epoch(),
            lease: self.settings.internet().lease()?,
            result: Mutex::new(None),
        });
        let worker = browse.clone();
        let db = self.db.clone();
        self.ensure_runtime()?.spawn(async move {
            let guard = worker.clone();
            let result = fetch_hybrid_remote_album(
                worker.plugins.clone(),
                db,
                provider,
                remote,
                move || guard.current(),
            )
            .await;
            if worker.current() {
                *worker.result.lock().unwrap_or_else(|p| p.into_inner()) = Some(
                    result
                        .map(Arc::new)
                        .map_err(|_| "Album unavailable".to_owned()),
                );
            }
        });
        Ok(browse)
    }
}

impl HybridAlbumBrowse {
    fn current(&self) -> bool {
        self.live.load(Ordering::Acquire)
            && self.lease.check().is_ok()
            && self.plugins.artist_source_epoch_current(self.epoch)
    }

    pub fn cancel(&self) {
        self.live.store(false, Ordering::Release);
    }

    pub fn snapshot(&self) -> CoreResult<Option<Arc<HybridRemoteAlbum>>> {
        if !self.current() {
            return Err(CoreError::Conflict("Album browse replaced".into()));
        }
        let result = self.result.lock().unwrap_or_else(|p| p.into_inner());
        match result.as_ref() {
            None => Ok(None),
            Some(Ok(detail)) => Ok(Some(detail.clone())),
            Some(Err(error)) => Err(CoreError::NotFound(error.clone())),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HybridRemoteAlbum {
    #[serde(flatten)]
    pub detail: PluginAlbumDetail,
    pub local_tracks: Vec<Option<Track>>,
}

fn is_saved(settings: &crate::settings::SettingsStore, target: &ArtistTarget) -> bool {
    settings
        .get()
        .saved_artists
        .iter()
        .any(|bookmark| match target {
            ArtistTarget::Remote {
                provider_id,
                remote_id,
                ..
            } => &bookmark.provider_id == provider_id && &bookmark.remote_id == remote_id,
            ArtistTarget::Local { name } => {
                bookmark.provider_id.is_empty()
                    && bookmark.remote_id.is_empty()
                    && crate::library::artist_key(&bookmark.name)
                        == crate::library::artist_key(name)
            }
        })
}

fn usable_id(id: &str) -> bool {
    !id.is_empty() && id.trim() == id && id.len() <= 1024 && !id.chars().any(char::is_control)
}

fn dedup_artist_detail(detail: &mut PluginArtistDetail) {
    let mut seen = HashSet::new();
    detail
        .tracks
        .retain(|t| usable_id(&t.remote_id) && seen.insert(t.remote_id.clone()));
    seen.clear();
    detail
        .albums
        .retain(|a| usable_id(&a.remote_id) && seen.insert(a.remote_id.clone()));
    seen.clear();
    detail
        .similar_artists
        .retain(|a| usable_id(&a.remote_id) && seen.insert(a.remote_id.clone()));
    seen.clear();
    detail
        .playlists
        .retain(|p| usable_id(&p.remote_id) && seen.insert(p.remote_id.clone()));
}

impl HybridArtistBrowse {
    fn current(&self) -> bool {
        self.live.load(Ordering::Acquire)
            && self.plugins.artist_source_epoch_current(self.epoch)
            && self.lease.as_ref().map_or_else(
                || !self.settings.internet().enabled(),
                |l| l.check().is_ok(),
            )
    }

    pub fn cancel(&self) {
        self.live.store(false, Ordering::Release);
    }

    /// Poll only changed revisions; callers never clone large catalogues during
    /// idle frames. Permission/epoch changes invalidate old remote projections.
    pub fn snapshot_after(&self, revision: u64) -> CoreResult<Option<HybridArtistSnapshot>> {
        if !self.current() {
            return Err(CoreError::Conflict("Artist browse replaced".into()));
        }
        let mut state = self.state.lock().unwrap_or_else(|p| p.into_inner());
        let saved = is_saved(&self.settings, &state.target);
        if saved != state.saved {
            state.saved = saved;
            state.revision = state.revision.wrapping_add(1);
        }
        Ok((state.revision != revision).then(|| state.clone()))
    }

    fn update(&self, provider: &str, f: impl FnOnce(&mut ArtistSourcePresentation)) {
        if !self.current() {
            return;
        }
        let mut state = self.state.lock().unwrap_or_else(|p| p.into_inner());
        if !self.current() {
            return;
        }
        if let Some(source) = state.sources.iter_mut().find(|s| s.provider_id == provider) {
            f(source);
            state.finished = !state.info_loading
                && state
                    .sources
                    .iter()
                    .all(|s| s.status != SourceStatus::Loading && !s.loading_page);
            state.revision = state.revision.wrapping_add(1);
        }
    }

    async fn initial_source(
        self: Arc<Self>,
        provider: String,
        local_name: String,
        explicit: Option<String>,
        force_refresh: bool,
        deadline: tokio::time::Instant,
    ) {
        let speculative = explicit.is_none();
        let worker = self.clone();
        let still_current = move || worker.current();
        let mut result = if let Some(remote) = explicit {
            let expected = remote.clone();
            tokio::time::timeout_at(
                deadline,
                self.plugins
                    .browse_artist(provider.clone(), remote, still_current),
            )
            .await
            .map(|result| {
                result.and_then(|detail| {
                    if detail.artist.remote_id != expected {
                        return Err(CoreError::Conflict("Remote artist identity changed".into()));
                    }
                    Ok(VerifiedSource {
                        provider_id: provider.clone(),
                        remote_artist_id: expected,
                        status: "fresh".into(),
                        detail: Some(detail),
                        evidence: "explicit".into(),
                        from_cache: false,
                    })
                })
            })
        } else {
            let enricher =
                PluginEnricher::new(self.plugins.clone(), self.db.clone(), self.settings.clone());
            tokio::time::timeout_at(
                deadline,
                enricher.resolve_hybrid_artist_source(
                    &local_name,
                    &provider,
                    force_refresh,
                    self.foreground_epoch,
                    still_current,
                ),
            )
            .await
            .map(|result| {
                result.and_then(|value| {
                    serde_json::from_value(value)
                        .map_err(|_| CoreError::Internal("Invalid artist source projection".into()))
                })
            })
        };
        // Play cancels only the background identity work, not the local
        // artist surface or the selected transport's catalogue request.
        if speculative
            && !self
                .plugins
                .speculative_artist_current(self.foreground_epoch)
        {
            self.update(&provider, |s| s.status = SourceStatus::Deferred);
            return;
        }
        let supports_pages = self.plugins.get_plugin(&provider).is_ok_and(|p| {
            p.manifest
                .capabilities
                .contains(&PluginCapability::ArtistTracks)
        });
        // The file certificate lookup is local-only, even when online. Don't
        // hand inferred track mappings (or stale deleted files) to shells.
        let local = if let Ok(Ok(source)) = &mut result {
            if source.provider_id != provider
                || source.detail.as_ref().is_some_and(|d| {
                    d.artist.remote_id != source.remote_artist_id
                        || !usable_id(&source.remote_artist_id)
                })
            {
                self.update(&provider, |s| s.status = SourceStatus::Unverified);
                return;
            }
            if let Some(detail) = &mut source.detail {
                dedup_artist_detail(detail);
            }
            source
                .detail
                .as_ref()
                .map(|d| self.certified_ids(&provider, &d.tracks))
                .unwrap_or_default()
        } else {
            BTreeMap::new()
        };
        self.update(&provider, |source| match result {
            Err(_) => source.status = SourceStatus::TimedOut,
            Ok(Err(_)) => source.status = SourceStatus::Unavailable,
            Ok(Ok(verified)) => {
                source.status = match verified.status.as_str() {
                    "fresh" => SourceStatus::Fresh,
                    "stale" => SourceStatus::Stale,
                    "unverified" => SourceStatus::Unverified,
                    "deferred" => SourceStatus::Deferred,
                    "offline" => SourceStatus::Offline,
                    _ => SourceStatus::Unavailable,
                };
                source.remote_artist_id = verified.remote_artist_id;
                source.from_cache = verified.from_cache;
                source.evidence = verified.evidence;
                source.tracks_next_page =
                    (supports_pages && verified.detail.is_some()).then_some(0);
                source.detail = verified.detail;
                source.local_track_ids = local;
            }
        });
    }

    fn certified_ids(
        &self,
        provider: &str,
        tracks: &[super::PluginTrack],
    ) -> BTreeMap<String, i64> {
        let mapped = self.db.saved_plugin_track_ids().unwrap_or_default();
        tracks
            .iter()
            .filter_map(|t| {
                let uri = format_plugin_uri(provider, &t.remote_id);
                if !mapped.contains_key(&uri) {
                    return None;
                }
                self.db
                    .verified_plugin_track(&uri)
                    .ok()
                    .flatten()
                    .map(|local| (t.remote_id.clone(), local.id))
            })
            .collect()
    }

    /// Reserve just one page per provider. Consumers request by provider
    /// identity; they do not calculate the cursor or concatenate results.
    pub fn load_more(self: &Arc<Self>, provider: &str) -> CoreResult<()> {
        if !self.current() {
            return Err(CoreError::Conflict("Artist browse replaced".into()));
        }
        let runtime = self
            .runtime
            .as_ref()
            .ok_or_else(|| CoreError::Conflict("Artist browse is offline".into()))?;
        let (remote, page) = {
            let mut state = self.state.lock().unwrap_or_else(|p| p.into_inner());
            let source = state
                .sources
                .iter_mut()
                .find(|s| s.provider_id == provider)
                .ok_or_else(|| CoreError::InvalidArgument("Unknown artist source".into()))?;
            if source.loading_page || source.status == SourceStatus::Loading {
                return Ok(());
            }
            let Some(page) = source.tracks_next_page else {
                return Ok(());
            };
            if !usable_id(&source.remote_artist_id) || source.detail.is_none() {
                return Err(CoreError::Conflict("Unverified artist identity".into()));
            }
            source.loading_page = true;
            let remote = source.remote_artist_id.clone();
            state.finished = false;
            state.revision = state.revision.wrapping_add(1);
            (remote, page)
        };
        let browse = self.clone();
        let provider = provider.to_owned();
        runtime.spawn(async move {
            let worker = browse.clone();
            let result = tokio::time::timeout(
                SURFACE_DEADLINE,
                browse.plugins.browse_artist_tracks(
                    provider.clone(),
                    remote.clone(),
                    page,
                    move || worker.current(),
                ),
            )
            .await;
            let certified = match &result {
                Ok(Ok(result)) => browse.certified_ids(&provider, &result.tracks),
                _ => BTreeMap::new(),
            };
            browse.update(&provider, |source| {
                if source.remote_artist_id != remote || source.tracks_next_page != Some(page) {
                    return;
                }
                source.loading_page = false;
                match result {
                    Ok(Ok(result)) => {
                        source.status = SourceStatus::Fresh;
                        source.tracks_coverage = result.coverage;
                        source.tracks_incomplete = result.incomplete
                            || result.next_page.is_some()
                            || result.coverage == PluginArtistTracksCoverage::Popular;
                        source.tracks_next_page = result.next_page.filter(|p| *p > page);
                        // A successful published first page replaces the popular
                        // preview so ordering is provider-authored, never guessed.
                        if let Some(detail) = &mut source.detail {
                            if page == 0 && result.coverage == PluginArtistTracksCoverage::Published
                            {
                                detail.tracks.clear();
                                source.local_track_ids.clear();
                            }
                            let mut seen: HashSet<_> =
                                detail.tracks.iter().map(|t| t.remote_id.clone()).collect();
                            detail.tracks.extend(result.tracks.into_iter().filter(|t| {
                                usable_id(&t.remote_id) && seen.insert(t.remote_id.clone())
                            }));
                            source.local_track_ids.extend(certified);
                        }
                    }
                    Err(_) => source.status = SourceStatus::TimedOut,
                    Ok(Err(_)) => source.status = SourceStatus::Unavailable,
                }
            });
        });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::Track;

    #[test]
    fn local_projection_preserves_accented_namesakes_and_exact_album_keys() {
        let library = LibrarySnapshot {
            tracks: vec![
                Track {
                    id: 1,
                    artists: vec!["Mérida".into()],
                    album_key: "exact-A".into(),
                    title: "B".into(),
                    ..Default::default()
                },
                Track {
                    id: 2,
                    artists: vec!["Merida".into()],
                    album_key: "exact-B".into(),
                    title: "B".into(),
                    ..Default::default()
                },
                Track {
                    id: 3,
                    album_artists: vec!["MÉRIDA".into()],
                    album_key: "exact-A".into(),
                    title: "A".into(),
                    ..Default::default()
                },
            ],
            albums: vec![
                Album {
                    album_key: "exact-A".into(),
                    album_artists: vec!["Mérida".into()],
                    ..Default::default()
                },
                Album {
                    album_key: "exact-B".into(),
                    album_artists: vec!["Merida".into()],
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        let artist = project_local_artist(&library, "Mérida");
        assert_eq!(
            artist.tracks.iter().map(|t| t.id).collect::<Vec<_>>(),
            [3, 1]
        );
        assert_eq!(artist.albums.len(), 1);
        assert_eq!(project_local_album(&library, "exact-A").tracks.len(), 2);
        assert!(project_local_album(&library, "exact-a").tracks.is_empty());
    }

    #[test]
    fn explicit_surface_pages_preserve_identity_coverage_and_offline_policy() {
        use crate::contracts::{AppPaths, CoreBootConfig, NullEventSink, SettingsPatch};
        use serde_json::json;
        use std::{
            fs,
            sync::atomic::AtomicUsize,
            time::{Instant, SystemTime, UNIX_EPOCH},
        };

        let calls = Arc::new(AtomicUsize::new(0));
        let count = calls.clone();
        let server = super::super::tests::spawn_test_server(move |path, _, _| {
            count.fetch_add(1, Ordering::Relaxed);
            let body = match path.as_str() {
                "/v1/artists/exact" => json!({
                    "artist":{"remoteId":"exact","name":"Synthetic"},
                    "tracks":[{"remoteId":"preview","title":"Preview"}],
                    "albums":(0..250).map(|n| json!({"remoteId":format!("a{n}"),"title":"Synthetic release"})).collect::<Vec<_>>()
                }),
                "/v1/artists/exact/tracks?page=0" => json!({
                    "tracks":[{"remoteId":"t1","title":"One"},{"remoteId":"t1","title":"Duplicate"},{"remoteId":"t2","title":"Two"}],
                    "coverage":"published","incomplete":false,"nextPage":1
                }),
                "/v1/artists/exact/tracks?page=1" => json!({
                    "tracks":[{"remoteId":"t2","title":"Repeated page boundary"},{"remoteId":"t3","title":"Three"}],
                    "coverage":"published","incomplete":false
                }),
                "/v1/albums/exact-album" => json!({
                    "album":{"remoteId":"exact-album","title":"Synthetic album"},
                    "tracks":[{"remoteId":"t1","title":"First"},{"remoteId":"t1","title":"Repeated occurrence"}],
                    "incomplete":true,"nextPage":1
                }),
                _ => return (404, vec![], vec![]),
            };
            (200, vec![], serde_json::to_vec(&body).unwrap())
        });
        let root = std::env::temp_dir().join(format!(
            "ciacco-hybrid-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let paths = AppPaths::from_root(root.join("profile"), root.join("playlists"));
        let core = CiaccoCore::boot(
            paths,
            CoreBootConfig {
                enable_audio: false,
                enable_agent_api: false,
                enable_sync: false,
            },
            Arc::new(NullEventSink),
        )
        .unwrap();
        core.settings
            .patch(SettingsPatch {
                internet_enabled: Some(true),
                ..Default::default()
            })
            .unwrap();
        let source = root.join("fixture");
        fs::create_dir_all(&source).unwrap();
        fs::write(
            source.join("manifest.json"),
            serde_json::to_vec(&json!({
                "id":"hybrid-fixture","name":"Synthetic fixture","version":"1.0.0","apiVersion":1,
                "runtime":"http","endpoint":server.base_url,"allowLocalhost":true,
                "capabilities":["search","artist_tracks"]
            }))
            .unwrap(),
        )
        .unwrap();
        core.plugins.install_from_dir(&source).unwrap();
        core.plugins
            .set_config("hybrid-fixture", json!({}), Some(true))
            .unwrap();
        let target = ArtistTarget::Remote {
            provider_id: "hybrid-fixture".into(),
            remote_id: "exact".into(),
            name: "Synthetic".into(),
        };
        let browse = core.begin_hybrid_artist(target.clone(), false).unwrap();
        let wait = |browse: &HybridArtistBrowse| {
            let until = Instant::now() + Duration::from_secs(4);
            loop {
                let snapshot = browse.snapshot_after(0).unwrap().unwrap();
                if snapshot.finished {
                    break snapshot;
                }
                assert!(Instant::now() < until, "fixture catalogue timed out");
                std::thread::sleep(Duration::from_millis(10));
            }
        };
        let overview = wait(&browse);
        assert!(
            overview.local.tracks.is_empty(),
            "explicit remote must not guess local by name"
        );
        let source = &overview.sources[0];
        assert_eq!(source.remote_artist_id, "exact");
        assert_eq!(source.detail.as_ref().unwrap().albums.len(), 250);
        assert!(source.albums_incomplete);
        assert_eq!(source.tracks_next_page, Some(0));

        browse.load_more("hybrid-fixture").unwrap();
        let page = wait(&browse);
        assert_eq!(page.sources[0].tracks_next_page, Some(1));
        assert!(page.sources[0].tracks_incomplete);
        assert_eq!(
            page.sources[0]
                .detail
                .as_ref()
                .unwrap()
                .tracks
                .iter()
                .map(|t| t.remote_id.as_str())
                .collect::<Vec<_>>(),
            ["t1", "t2"]
        );
        browse.load_more("hybrid-fixture").unwrap();
        let complete = wait(&browse);
        assert_eq!(complete.sources[0].tracks_next_page, None);
        assert!(!complete.sources[0].tracks_incomplete);
        assert_eq!(
            complete.sources[0]
                .detail
                .as_ref()
                .unwrap()
                .tracks
                .iter()
                .map(|t| t.remote_id.as_str())
                .collect::<Vec<_>>(),
            ["t1", "t2", "t3"]
        );

        let album = core
            .block_on(core.hybrid_remote_album(
                "hybrid-fixture".into(),
                "exact-album".into(),
                || true,
            ))
            .unwrap()
            .unwrap();
        assert!(album.detail.is_partial());
        assert_eq!(album.detail.tracks.len(), 2);
        assert_eq!(album.local_tracks.len(), 2);
        assert!(album.local_tracks.iter().all(Option::is_none));
        let prior_calls = calls.load(Ordering::Acquire);
        core.settings
            .patch(SettingsPatch {
                internet_enabled: Some(false),
                ..Default::default()
            })
            .unwrap();
        assert!(browse.snapshot_after(0).is_err());
        let offline = core.begin_hybrid_artist(target, false).unwrap();
        let state = offline.snapshot_after(0).unwrap().unwrap();
        assert!(state.finished && !state.online && state.sources.is_empty());
        assert!(core
            .certified_album_copies("hybrid-fixture", &["t1".into(), "t1".into()])
            .unwrap()
            .is_empty());
        assert_eq!(calls.load(Ordering::Acquire), prior_calls);
        browse.cancel();
        offline.cancel();
        drop(browse);
        drop(offline);
        core.shutdown();
        drop(core);
        drop(server);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn provider_overview_keeps_all_unique_releases_and_track_ids() {
        let mut detail = PluginArtistDetail::default();
        detail.albums = (0..300)
            .map(|i| super::super::PluginAlbum {
                remote_id: format!("release-{i}"),
                ..Default::default()
            })
            .collect();
        detail.albums.push(detail.albums[0].clone());
        detail.tracks = (0..300)
            .map(|i| super::super::PluginTrack {
                remote_id: format!("track-{i}"),
                ..Default::default()
            })
            .collect();
        detail.tracks.push(detail.tracks[0].clone());
        dedup_artist_detail(&mut detail);
        assert_eq!(detail.albums.len(), 300);
        assert_eq!(detail.tracks.len(), 300);
    }
}
