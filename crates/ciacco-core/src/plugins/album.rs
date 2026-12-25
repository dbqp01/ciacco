//! Exact, short-lived album catalogue cache and one cancellable album preview.
//! Metadata only: no audio or resolved stream URL is retained here.

use std::{
    collections::{HashMap, HashSet},
    path::Path,
    sync::{Arc, Condvar, Mutex},
    time::{Duration, Instant},
};

use super::{
    artist_work, catalog_artwork_for, catalog_track_artwork, format_plugin_uri, validate_plugin_id,
    PluginAlbumDetail, PluginCapability, PluginManager, PluginWarmupOutcome,
};
use crate::{
    contracts::{CoreError, CoreResult},
    network::InternetLease,
};

const TTL: Duration = Duration::from_secs(120);
const MAX_ENTRIES: usize = 24;
const MAX_BYTES: usize = 8 * 1024 * 1024;
const MAX_FLIGHTS: usize = 8;
const WAIT_SLICE: Duration = Duration::from_millis(50);

type Key = (String, String, u64);
type Current = artist_work::Current;

#[derive(Default)]
pub(super) struct AlbumCache {
    state: Mutex<CacheState>,
    changed: Condvar,
}

#[derive(Default)]
struct CacheState {
    entries: HashMap<Key, Entry>,
    loading: HashSet<Key>,
    bytes: usize,
    sequence: u64,
}

struct Entry {
    detail: Arc<PluginAlbumDetail>,
    expires: Instant,
    lease: InternetLease,
    cost: usize,
    used: u64,
}

impl CacheState {
    fn prune(&mut self, epoch: u64, now: Instant) {
        self.entries.retain(|key, item| {
            let valid = key.2 == epoch && item.expires > now && item.lease.check().is_ok();
            if !valid {
                self.bytes -= item.cost;
            }
            valid
        });
    }

    fn insert(
        &mut self,
        key: Key,
        detail: Arc<PluginAlbumDetail>,
        cost: usize,
        lease: InternetLease,
    ) {
        if cost > MAX_BYTES {
            return;
        }
        while self.entries.len() >= MAX_ENTRIES || self.bytes + cost > MAX_BYTES {
            let Some(evict) = self
                .entries
                .iter()
                .min_by_key(|(_, entry)| entry.used)
                .map(|(key, _)| key.clone())
            else {
                return;
            };
            if let Some(old) = self.entries.remove(&evict) {
                self.bytes -= old.cost;
            }
        }
        self.sequence = self.sequence.wrapping_add(1);
        let entry = Entry {
            detail,
            expires: Instant::now() + TTL,
            lease,
            cost,
            used: self.sequence,
        };
        if let Some(old) = self.entries.insert(key, entry) {
            self.bytes -= old.cost;
        }
        self.bytes += cost;
    }
}

// Charge in-memory string/vector capacities rather than only serialized bytes.
// This is a conservative bound on retained catalogue payload, not RSS.
fn detail_cost(detail: &PluginAlbumDetail) -> usize {
    use std::mem::size_of;
    let string_vec = |values: &Vec<String>| {
        values.capacity().saturating_mul(size_of::<String>())
            + values.iter().map(String::capacity).sum::<usize>()
    };
    let optional = |value: &Option<String>| value.as_ref().map_or(0, String::capacity);
    size_of::<Entry>()
        + 2048
        + detail.album.remote_id.capacity()
        + detail.album.title.capacity()
        + string_vec(&detail.album.artists)
        + optional(&detail.album.artwork_url)
        + detail
            .tracks
            .capacity()
            .saturating_mul(size_of::<super::PluginTrack>())
        + detail
            .tracks
            .iter()
            .map(|track| {
                track.remote_id.capacity()
                    + track.title.capacity()
                    + string_vec(&track.artists)
                    + track.album.capacity()
                    + optional(&track.artwork_url)
                    + optional(&track.mime_type)
            })
            .sum::<usize>()
}

struct Flight<'a> {
    cache: &'a AlbumCache,
    key: Key,
}
impl Drop for Flight<'_> {
    fn drop(&mut self) {
        self.cache
            .state
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .loading
            .remove(&self.key);
        self.cache.changed.notify_all();
    }
}

fn cancelled() -> CoreError {
    CoreError::Conflict("Consulta de álbum reemplazada".into())
}

fn validate_album(plugin_id: &str, remote_id: &str) -> CoreResult<()> {
    validate_plugin_id(plugin_id)?;
    if remote_id.is_empty()
        || remote_id.trim() != remote_id
        || remote_id.len() > 1024
        || remote_id.chars().any(char::is_control)
    {
        return Err(CoreError::InvalidArgument(
            "Identidad de álbum no válida".into(),
        ));
    }
    Ok(())
}

#[derive(Default)]
pub(super) struct AlbumWarmup {
    state: Mutex<WarmupState>,
}
#[derive(Default)]
struct WarmupState {
    sequence: u64,
    target: Option<WarmupTarget>,
}
#[derive(Clone)]
struct WarmupTarget {
    token: u64,
    plugin_id: String,
    remote_id: String,
    epoch: u64,
    lease: InternetLease,
    running: bool,
    handoff: Option<WarmupHandoff>,
}

#[derive(Clone)]
struct WarmupHandoff {
    generation: u64,
    current: Current,
}

/// The exact foreground album request owns this only while preparing its
/// first row. Dropping it cancels any leftover speculative HTTP work.
pub(crate) struct AlbumWarmupHandoff {
    manager: Arc<PluginManager>,
    token: u64,
    generation: u64,
}

impl Drop for AlbumWarmupHandoff {
    fn drop(&mut self) {
        let mut state = self
            .manager
            .album_warmup
            .state
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        if state.target.as_ref().is_some_and(|target| {
            target.token == self.token
                && target
                    .handoff
                    .as_ref()
                    .is_some_and(|owner| owner.generation == self.generation)
        }) {
            state.target = None;
        }
    }
}

impl PluginManager {
    /// Cached corroborating evidence only; never launches or waits for a
    /// provider request. A session-only or unpermitted source cannot reuse it.
    pub(crate) fn cached_album_detail(
        &self,
        plugin_id: &str,
        remote_id: &str,
    ) -> CoreResult<Option<Arc<PluginAlbumDetail>>> {
        validate_album(plugin_id, remote_id)?;
        let epoch = self.artist_source_epoch();
        let lease = self.settings.internet().lease()?;
        let operation = self.authorize_operation(plugin_id, PluginCapability::Search, false)?;
        if operation.manifest.session_only {
            return Ok(None);
        }
        let key = (plugin_id.to_owned(), remote_id.to_owned(), epoch);
        let mut state = self
            .album_cache
            .state
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        if !self.artist_source_epoch_current(epoch) || lease.check().is_err() {
            return Ok(None);
        }
        state.prune(epoch, Instant::now());
        state.sequence = state.sequence.wrapping_add(1);
        let sequence = state.sequence;
        let detail = state.entries.get_mut(&key).map(|entry| {
            entry.used = sequence;
            Arc::clone(&entry.detail)
        });
        Ok(detail)
    }

    /// An album preview outranks next-track speculation. The epoch changes
    /// monotonically on every reservation, including if that preview ends
    /// before the next-track worker gets a chance to observe it.
    pub(crate) fn available_album_preview_epoch(&self) -> Option<u64> {
        let state = self
            .album_warmup
            .state
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        state.target.is_none().then_some(state.sequence)
    }

    pub(crate) fn album_preview_epoch_current(&self, epoch: u64) -> bool {
        self.available_album_preview_epoch() == Some(epoch)
    }

    /// Preserve only an already-running preview of the same album's first
    /// occurrence. The provider shares resolve/prefix locks with playback;
    /// there is intentionally no wait for the warmup receipt in foreground.
    pub(crate) fn handoff_album_warmup(
        self: &Arc<Self>,
        plugin_id: &str,
        remote_id: &str,
        index: usize,
        generation: u64,
        current: Current,
    ) -> Option<AlbumWarmupHandoff> {
        let mut state = self
            .album_warmup
            .state
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        let target = state.target.as_mut()?;
        if index != 0
            || target.plugin_id != plugin_id
            || target.remote_id != remote_id
            || !target.running
            || target.handoff.is_some()
            || !self.artist_source_epoch_current(target.epoch)
            || target.lease.check().is_err()
        {
            state.target = None;
            return None;
        }
        target.handoff = Some(WarmupHandoff {
            generation,
            current,
        });
        Some(AlbumWarmupHandoff {
            manager: Arc::clone(self),
            token: target.token,
            generation,
        })
    }

    /// A different foreground transport must not retain a preview of a
    /// previous album. The nested request for the same handed-off transport
    /// keeps it alive, including if its UI already left the screen.
    pub(crate) fn cancel_unrelated_album_warmup(&self, generation: u64) {
        let mut state = self
            .album_warmup
            .state
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        if !state
            .target
            .as_ref()
            .and_then(|target| target.handoff.as_ref())
            .is_some_and(|owner| owner.generation == generation)
        {
            state.target = None;
        }
    }

    pub(crate) fn album_detail(
        &self,
        plugin_id: &str,
        remote_id: &str,
        current: Current,
    ) -> CoreResult<Arc<PluginAlbumDetail>> {
        validate_album(plugin_id, remote_id)?;
        let epoch = self.artist_source_epoch();
        let lease = self.settings.internet().lease()?;
        let valid =
            || current() && self.artist_source_epoch_current(epoch) && lease.check().is_ok();
        // Respect source capability/enabled state even on cache hits, without
        // starting a stopped service. Session-only sources never cache.
        let operation = self.authorize_operation(plugin_id, PluginCapability::Search, false)?;
        let cache_allowed = !operation.manifest.session_only;
        let mut flight = None;
        let key = (plugin_id.to_owned(), remote_id.to_owned(), epoch);
        let timing = crate::playback_timing::start();
        if cache_allowed {
            let cache = &self.album_cache;
            let mut state = cache.state.lock().unwrap_or_else(|p| p.into_inner());
            loop {
                if !valid() {
                    return Err(cancelled());
                }
                state.prune(epoch, Instant::now());
                state.sequence = state.sequence.wrapping_add(1);
                let sequence = state.sequence;
                if let Some(hit) = state.entries.get_mut(&key) {
                    hit.used = sequence;
                    let detail = Arc::clone(&hit.detail);
                    crate::playback_timing::mark(timing, "album_cache_hit");
                    return Ok(detail);
                }
                if !state.loading.contains(&key) {
                    if state.loading.len() >= MAX_FLIGHTS {
                        return Err(CoreError::Conflict(
                            "Demasiadas consultas de álbum en curso".into(),
                        ));
                    }
                    state.loading.insert(key.clone());
                    flight = Some(Flight {
                        cache,
                        key: key.clone(),
                    });
                    break;
                }
                state = cache
                    .changed
                    .wait_timeout(state, WAIT_SLICE)
                    .unwrap_or_else(|p| p.into_inner())
                    .0;
            }
        }
        if !valid() {
            return Err(cancelled());
        }
        let provider = self
            .prepare_operation(plugin_id, PluginCapability::Search)?
            .into_provider()?;
        let mut detail = artist_work::scope(current.clone(), || provider.get_album(remote_id))?;
        if !valid() {
            return Err(cancelled());
        }
        if detail.album.remote_id != remote_id {
            return Err(CoreError::Conflict(
                "El álbum recibido no corresponde al solicitado".into(),
            ));
        }
        catalog_artwork_for(
            provider.manifest(),
            provider.public_base_url(),
            &mut detail.album.artwork_url,
        );
        catalog_track_artwork(
            provider.manifest(),
            provider.public_base_url(),
            &mut detail.tracks,
        );
        let detail = Arc::new(detail);
        if flight.is_some() && !detail.is_partial() && !detail.tracks.is_empty() && valid() {
            let cost = detail_cost(&detail);
            let mut state = self
                .album_cache
                .state
                .lock()
                .unwrap_or_else(|p| p.into_inner());
            state.prune(epoch, Instant::now());
            if valid() {
                state.insert(key, Arc::clone(&detail), cost, lease.clone());
            }
        }
        crate::playback_timing::mark(timing, "album_detail_fetched");
        if !valid() {
            return Err(cancelled());
        }
        Ok(detail)
    }

    /// Capture navigation generation before scheduling any work. Only one
    /// preview target exists per manager and stale/duplicate workers cannot run.
    pub fn begin_album_warmup(&self, plugin_id: &str, remote_id: &str) -> CoreResult<u64> {
        validate_album(plugin_id, remote_id)?;
        let epoch = self.artist_source_epoch();
        let lease = self.settings.internet().lease()?;
        self.check_capability(plugin_id, PluginCapability::Search)?;
        if self.foreground_preparing() {
            return Err(cancelled());
        }
        let mut state = self
            .album_warmup
            .state
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        // Recheck under the preview lock: an accepted foreground action
        // may have started between authorization and this reservation.
        if self.foreground_preparing() {
            return Err(cancelled());
        }
        state.sequence = state.sequence.wrapping_add(1);
        let token = state.sequence;
        state.target = Some(WarmupTarget {
            token,
            plugin_id: plugin_id.to_owned(),
            remote_id: remote_id.to_owned(),
            epoch,
            lease,
            running: false,
            handoff: None,
        });
        Ok(token)
    }

    pub fn cancel_album_warmup(&self, token: u64) -> bool {
        let mut state = self
            .album_warmup
            .state
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        if state
            .target
            .as_ref()
            .is_some_and(|target| target.token == token && target.handoff.is_none())
        {
            state.target = None;
            true
        } else {
            false
        }
    }

    pub fn finish_album_warmup(self: &Arc<Self>, token: u64) -> CoreResult<PluginWarmupOutcome> {
        let timing = crate::playback_timing::start();
        let target = {
            let mut state = self
                .album_warmup
                .state
                .lock()
                .unwrap_or_else(|p| p.into_inner());
            let Some(target) = state
                .target
                .as_mut()
                .filter(|target| target.token == token && !target.running)
            else {
                return Ok(PluginWarmupOutcome::Skipped);
            };
            if self.foreground_preparing() && target.handoff.is_none() {
                state.target = None;
                crate::playback_timing::mark(timing, "album_warmup_foreground_busy");
                return Ok(PluginWarmupOutcome::Skipped);
            }
            target.running = true;
            target.clone()
        };
        let manager = Arc::clone(self);
        let epoch = target.epoch;
        let lease = target.lease;
        let current: Current = Arc::new(move || {
            manager.artist_source_epoch_current(epoch)
                && lease.check().is_ok()
                && manager.album_warmup.state.lock().is_ok_and(|state| {
                    state.target.as_ref().is_some_and(|target| {
                        target.token == token
                            && target
                                .handoff
                                .as_ref()
                                .is_none_or(|owner| (owner.current)())
                    })
                })
        });
        let result = (|| {
            if !current() {
                return Ok(PluginWarmupOutcome::Skipped);
            }
            let operation =
                self.authorize_operation(&target.plugin_id, PluginCapability::Stream, false)?;
            if operation.manifest.session_only
                || !operation
                    .manifest
                    .capabilities
                    .contains(&PluginCapability::Health)
            {
                return Ok(PluginWarmupOutcome::Unsupported);
            }
            crate::playback_timing::mark(timing, "album_warmup_begin");
            let detail =
                self.album_detail(&target.plugin_id, &target.remote_id, Arc::clone(&current))?;
            crate::playback_timing::mark(timing, "album_warmup_catalogue_ready");
            if !current() {
                return Ok(PluginWarmupOutcome::Skipped);
            }
            let Some(first) = detail.tracks.first() else {
                return Ok(PluginWarmupOutcome::Skipped);
            };
            let uri = format_plugin_uri(&target.plugin_id, first.remote_id.trim());
            // Never ask a provider for a remote prefix when a certified local
            // copy is available, or when the first identity is malformed.
            if first.remote_id.is_empty()
                || first.remote_id.trim() != first.remote_id
                || first.remote_id.len() > 512
                || first.remote_id.chars().any(char::is_control)
                || self
                    .db
                    .verified_plugin_track(&uri)
                    .ok()
                    .flatten()
                    .is_some_and(|track| Path::new(&track.path).is_file())
            {
                return Ok(PluginWarmupOutcome::Skipped);
            }
            let quality = self
                .get_plugin(&target.plugin_id)
                .ok()
                .filter(|info| info.manifest.lossless)
                .map(|_| "lossless");
            self.warmup_album_uri(&uri, quality, Arc::clone(&current))
        })();
        let active = current();
        // Worker completion retires its token even if a foreground request
        // owns the handoff. UI cancellation cannot retire that ownership.
        let mut state = self
            .album_warmup
            .state
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        if state
            .target
            .as_ref()
            .is_some_and(|target| target.token == token)
        {
            state.target = None;
        }
        drop(state);
        let result = if active {
            result
        } else {
            Ok(PluginWarmupOutcome::Skipped)
        };
        let stage = match &result {
            Ok(PluginWarmupOutcome::Warmed { .. }) => "album_warmup_warmed",
            Ok(PluginWarmupOutcome::Unsupported) => "album_warmup_unsupported",
            Ok(PluginWarmupOutcome::Unavailable) => "album_warmup_unavailable",
            Ok(PluginWarmupOutcome::Skipped) => "album_warmup_skipped",
            Err(_) => "album_warmup_failed",
        };
        crate::playback_timing::mark(timing, stage);
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::network::InternetAccess;

    #[test]
    fn album_cache_lru_bytes_ttl_and_epoch() {
        let mut state = CacheState::default();
        let access = InternetAccess::new(true);
        let detail = Arc::new(PluginAlbumDetail::default());
        let key = |id: usize| ("source".to_owned(), id.to_string(), 1);
        for id in 0..MAX_ENTRIES {
            state.insert(key(id), detail.clone(), 1024, access.lease().unwrap());
        }
        state.entries.get_mut(&key(0)).unwrap().used = MAX_ENTRIES as u64 + 1;
        state.insert(
            key(MAX_ENTRIES),
            detail.clone(),
            1024,
            access.lease().unwrap(),
        );
        assert_eq!(state.entries.len(), MAX_ENTRIES);
        assert!(state.entries.contains_key(&key(0)));
        assert!(!state.entries.contains_key(&key(1)));
        state.insert(
            key(MAX_ENTRIES + 1),
            detail.clone(),
            MAX_BYTES,
            access.lease().unwrap(),
        );
        assert_eq!(state.entries.len(), 1);
        assert_eq!(state.bytes, MAX_BYTES);
        state.insert(
            key(MAX_ENTRIES + 2),
            detail.clone(),
            MAX_BYTES + 1,
            access.lease().unwrap(),
        );
        assert_eq!(state.entries.len(), 1);
        state.prune(1, Instant::now() + TTL + Duration::from_secs(1));
        assert_eq!(state.bytes, 0);
        state.insert(key(0), detail.clone(), 512, access.lease().unwrap());
        state.prune(2, Instant::now());
        assert_eq!(state.bytes, 0);
        state.insert(key(0), detail, 512, access.lease().unwrap());
        access.set_enabled(false);
        access.set_enabled(true);
        state.prune(1, Instant::now());
        assert!(state.entries.is_empty());
        assert_eq!(state.bytes, 0);
    }
}
