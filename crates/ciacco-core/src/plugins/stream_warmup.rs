//! Optional, bounded provider-side audio prefix preparation. This is a worker
//! API, not part of ordinary stream resolution or foreground playback.

use super::{parse_plugin_uri, PluginCapability, PluginManager, PluginServiceState};
use crate::contracts::{CoreError, CoreResult};
use std::{future::Future, sync::Arc, time::Duration};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginWarmupOutcome {
    /// Validated provider prefix size; zero is a completed provider cache hit.
    Warmed { warmed_bytes: u64 },
    /// Legacy provider, missing permission for the capability probe, or no extension.
    Unsupported,
    /// Warmup unavailable, saturated, rate-limited, timed out or rejected.
    Unavailable,
    /// Caller no longer current, source changed, or another warmup is in flight.
    Skipped,
}

/// Cheap, nonblocking predicate. Returning false cancels an HTTP warmup in
/// progress; it must not become true again for the same request generation.
pub type PluginWarmupCurrent = Arc<dyn Fn() -> bool + Send + Sync + 'static>;

pub(super) async fn while_current<T>(
    current: &PluginWarmupCurrent,
    operation: impl Future<Output = T>,
) -> Option<T> {
    tokio::pin!(operation);
    loop {
        if !current() {
            return None;
        }
        tokio::select! {
            biased;
            result = &mut operation => return current().then_some(result),
            _ = tokio::time::sleep(Duration::from_millis(50)) => {}
        }
    }
}

impl PluginManager {
    /// Call on a dedicated background prefetch worker, not the playback/UI
    /// thread. No service is started speculatively and no requests are queued
    /// waiting for a warmup slot. The caller may continue with its ordinary
    /// resolve/Range path on Unsupported or Unavailable, if still current.
    pub fn warmup_uri(
        self: &Arc<Self>,
        plugin_uri: &str,
        quality: Option<&str>,
        current: PluginWarmupCurrent,
    ) -> CoreResult<PluginWarmupOutcome> {
        self.warmup_uri_inner(plugin_uri, quality, current, false)
    }

    /// An explicitly opened album may take the existing speculation slot
    /// from a canceled next-track request. Retry the local slot only briefly;
    /// foreground playback never waits for this worker or receipt.
    pub(super) fn warmup_album_uri(
        self: &Arc<Self>,
        plugin_uri: &str,
        quality: Option<&str>,
        current: PluginWarmupCurrent,
    ) -> CoreResult<PluginWarmupOutcome> {
        self.warmup_uri_inner(plugin_uri, quality, current, true)
    }

    fn warmup_uri_inner(
        self: &Arc<Self>,
        plugin_uri: &str,
        quality: Option<&str>,
        current: PluginWarmupCurrent,
        wait_for_speculative_slot: bool,
    ) -> CoreResult<PluginWarmupOutcome> {
        if !current() {
            return Ok(PluginWarmupOutcome::Skipped);
        }
        let (plugin_id, remote_id) = parse_plugin_uri(plugin_uri)
            .ok_or_else(|| CoreError::InvalidArgument("Invalid warmup plugin URI".into()))?;
        if remote_id.len() > 512
            || remote_id.chars().any(char::is_control)
            || quality.is_some_and(|q| q.len() > 64 || q.chars().any(char::is_control))
        {
            return Err(CoreError::InvalidArgument(
                "Invalid stream warmup metadata".into(),
            ));
        }
        let started = std::time::Instant::now();
        let _slot = loop {
            if !current() {
                return Ok(PluginWarmupOutcome::Skipped);
            }
            if let Ok(slot) = self.stream_warmup_slot.try_acquire() {
                break slot;
            }
            if !wait_for_speculative_slot || started.elapsed() >= Duration::from_millis(350) {
                return Ok(PluginWarmupOutcome::Skipped);
            }
            // This runs on a dedicated synchronous background worker. Only
            // the user-selected preview retries; automated Next never queues.
            std::thread::sleep(Duration::from_millis(25));
        };
        // Reuse the existing mutation revision, which becomes stale even after
        // a disable/enable or account/config change is immediately reversed.
        let epoch = self.artist_source_epoch();
        let manager = Arc::clone(self);
        let current: PluginWarmupCurrent =
            Arc::new(move || current() && manager.artist_source_epoch_current(epoch));
        if !current() {
            return Ok(PluginWarmupOutcome::Skipped);
        }
        let operation = self.authorize_operation(plugin_id, PluginCapability::Stream, false)?;
        if operation.manifest.session_only
            || !operation
                .manifest
                .capabilities
                .contains(&PluginCapability::Health)
        {
            return Ok(PluginWarmupOutcome::Unsupported);
        }
        if operation.manifest.service.is_some()
            && !self
                .services
                .status(&operation.manifest)
                .is_some_and(|status| status.state == PluginServiceState::Running)
        {
            return Ok(PluginWarmupOutcome::Unavailable);
        }
        if !current() {
            return Ok(PluginWarmupOutcome::Skipped);
        }
        let provider = operation.into_provider()?;
        let result = provider.warmup_stream(remote_id, quality, Arc::clone(&current))?;
        Ok(if current() {
            result
        } else {
            PluginWarmupOutcome::Skipped
        })
    }
}
