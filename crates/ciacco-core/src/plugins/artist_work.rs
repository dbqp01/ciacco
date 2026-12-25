//! Bound the whole local-artist lookup (or explicit provider read) across navigation
//! generations. The permit belongs to the synchronous worker until it actually exits.
use std::{
    future::Future,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::Duration,
};

use super::PluginManager;
use crate::contracts::{CoreError, CoreResult};

pub(super) const SLOTS: usize = 2;
const CHECK_INTERVAL: Duration = Duration::from_millis(50);
pub(super) type Current = Arc<dyn Fn() -> bool + Send + Sync>;

// Provider calls are synchronous but bridge HTTP to a dedicated async runtime.
// Capture only the artist worker's scope before that hop. sync_scope restores
// the previous value on return/unwind; unrelated searches/playback have none.
tokio::task_local! { static ARTIST: Current; }

pub(super) fn transport_scope() -> Option<Current> {
    ARTIST.try_with(Arc::clone).ok()
}

pub(super) fn scope<T>(current: Current, operation: impl FnOnce() -> T) -> T {
    ARTIST.sync_scope(current, operation)
}

fn cancelled() -> CoreError {
    CoreError::Conflict("Consulta de artista reemplazada".into())
}

pub(super) async fn while_current<T>(
    current: &Current,
    operation: impl Future<Output = T>,
) -> CoreResult<T> {
    tokio::pin!(operation);
    loop {
        if !current() {
            return Err(cancelled());
        }
        tokio::select! {
            biased;
            result = &mut operation => return if current() { Ok(result) } else { Err(cancelled()) },
            _ = tokio::time::sleep(CHECK_INTERVAL) => {}
        }
    }
}

// Dropping the caller (including a task abort) also invalidates blocking work.
struct CallerLifetime(Arc<AtomicBool>);
impl Drop for CallerLifetime {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

/// Explicit transport preparation takes priority over speculative identity
/// metadata. A generation invalidates queued and running corroboration, while
/// the counter denies new speculation only until preparation has completed.
pub(crate) struct ForegroundPlayback(Arc<PluginManager>);
impl Drop for ForegroundPlayback {
    fn drop(&mut self) {
        self.0
            .foreground_playback_active
            .fetch_sub(1, Ordering::SeqCst);
    }
}

impl PluginManager {
    pub(crate) fn foreground_playback(self: &Arc<Self>) -> ForegroundPlayback {
        self.foreground_playback_active
            .fetch_add(1, Ordering::SeqCst);
        self.foreground_playback_epoch
            .fetch_add(1, Ordering::SeqCst);
        ForegroundPlayback(self.clone())
    }

    pub(super) fn foreground_playback_epoch(&self) -> u64 {
        self.foreground_playback_epoch.load(Ordering::SeqCst)
    }

    pub(crate) fn foreground_preparing(&self) -> bool {
        self.foreground_playback_active.load(Ordering::SeqCst) != 0
    }

    pub(super) fn speculative_artist_current(&self, epoch: u64) -> bool {
        !self.foreground_preparing() && self.foreground_playback_epoch() == epoch
    }

    pub(super) async fn with_speculative_artist_budget<T: Send + 'static>(
        self: &Arc<Self>,
        epoch: u64,
        navigation_current: impl Fn() -> bool + Send + Sync + 'static,
        job: impl FnOnce(&Self, &Current) -> CoreResult<T> + Send + 'static,
    ) -> CoreResult<T> {
        let owner = self.clone();
        self.with_artist_budget(
            move || navigation_current() && owner.speculative_artist_current(epoch),
            job,
        )
        .await
    }
}

impl PluginManager {
    pub(super) async fn with_artist_budget<T: Send + 'static>(
        self: &Arc<Self>,
        navigation_current: impl Fn() -> bool + Send + Sync + 'static,
        job: impl FnOnce(&Self, &Current) -> CoreResult<T> + Send + 'static,
    ) -> CoreResult<T> {
        let owner = Arc::clone(self);
        let epoch = self.artist_source_epoch();
        let internet = self.settings.internet().clone();
        let online = internet.lease().ok();
        let needs_slot = online.is_some();
        let lifetime = CallerLifetime(Arc::new(AtomicBool::new(true)));
        let caller_alive = lifetime.0.clone();
        let current: Current = Arc::new(move || {
            caller_alive.load(Ordering::Acquire)
                && navigation_current()
                && owner.artist_source_epoch_current(epoch)
                && online
                    .as_ref()
                    .map_or_else(|| !internet.enabled(), |lease| lease.check().is_ok())
        });
        // The pinned FIFO acquire survives polling; obsolete waiters never allocate a worker.
        let permit = if needs_slot {
            Some(
                while_current(&current, self.artist_source_slots.clone().acquire_owned())
                    .await?
                    .map_err(|_| cancelled())?,
            )
        } else {
            None // offline cache reads should never wait for a network slot
        };
        let owner = Arc::clone(self);
        tokio::task::spawn_blocking(move || {
            let _permit = permit;
            if !current() {
                return Err(cancelled());
            }
            let result = ARTIST.sync_scope(current.clone(), || job(&owner, &current));
            if !current() {
                return Err(cancelled());
            }
            result
        })
        .await
        .map_err(|e| CoreError::Internal(format!("artist source task failed: {e}")))?
    }

    /// Explicit artist pages share the same budget as identity and catalogue lookups.
    pub async fn browse_artist_tracks(
        self: &Arc<Self>,
        provider: String,
        artist: String,
        page: u32,
        current: impl Fn() -> bool + Send + Sync + 'static,
    ) -> CoreResult<super::PluginArtistTracksPage> {
        self.with_artist_budget(current, move |p, _| {
            p.get_artist_tracks(&provider, &artist, page)
        })
        .await
    }

    pub async fn browse_artist(
        self: &Arc<Self>,
        provider: String,
        artist: String,
        current: impl Fn() -> bool + Send + Sync + 'static,
    ) -> CoreResult<super::PluginArtistDetail> {
        self.with_artist_budget(current, move |p, _| p.get_artist(&provider, &artist))
            .await
    }
}
