//! Bounded failure handling for queue transitions, never for explicit row selections.
use super::*;

const MAX_FAILED_ROWS: u8 = 3;

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct RecoveryState {
    /// Retain the streak until a clean EOF (or a new manual transport intent),
    /// not merely until a decoder managed to open its first packet.
    failed_before: u8,
    resumed: bool,
}

pub(super) enum TransitionStart {
    Open,
    Feedback(Box<dislike::FeedbackSelection>),
    Decode {
        position_ms: u64,
        recovery: RecoveryState,
    },
}

pub(super) struct RemoteTransition {
    pub(super) generation: u64,
    pub(super) epoch: u64,
    pub(super) cancellation: PluginPlayCancellation,
    pub(super) advance: Option<Box<PluginAdvance>>,
    pub(super) terminal: bool,
}

impl RemoteTransition {
    pub(super) fn new(generation: u64, epoch: u64, terminal: bool) -> Self {
        Self {
            generation,
            epoch,
            cancellation: Default::default(),
            advance: None,
            terminal,
        }
    }

    fn guard<'a>(&self, player: &'a Player) -> CoreResult<MutexGuard<'a, u64>> {
        self.cancellation.check()?;
        let guard = player
            .inner
            .transport
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        if *guard != self.generation || player.inner.audio.transport_epoch() != self.epoch {
            return Err(plugin_play_conflict());
        }
        Ok(guard)
    }
}

impl Player {
    pub(super) fn warn_failed_row(&self, item: &QueueItem, skipped: bool) {
        self.inner.sink.emit(CoreEvent::PlaybackWarning {
            track_id: item.track_id,
            entry_id: item.entry_id.clone(),
            plugin_id: parse_plugin_uri(&item.path).map_or("", |(id, _)| id).into(),
            title: item.title.clone(),
            skipped,
        });
    }

    fn invalidate_prefetch_for(&self, uri: &str) {
        let mut state = self
            .inner
            .plugin_prefetch
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        if state.last_uri == uri {
            state.sequence = state.sequence.wrapping_add(1);
            state.last_uri.clear();
            state.last_started = None;
        }
    }

    pub(super) fn run_remote_transition(
        &self,
        mut transition: RemoteTransition,
        mut index: usize,
        first_entry: String,
        start: TransitionStart,
    ) -> CoreResult<PlayerSnapshot> {
        // Automatic or manual remote transitions also take priority over
        // speculative catalogue verification for the lifetime of their open.
        let _foreground = {
            let _guard = transition.guard(self)?;
            let manager = self
                .inner
                .plugins
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .clone();
            manager.map(|manager| {
                manager.cancel_unrelated_album_warmup(transition.generation);
                manager.foreground_playback()
            })
        };
        let wait_slot = transition.terminal || matches!(&start, TransitionStart::Feedback(_));
        let (mut failures, mut resume, mut already_failed, wrap, feedback) = match start {
            TransitionStart::Open => (0, None, false, true, None),
            TransitionStart::Feedback(selection) => (0, None, false, true, Some(selection)),
            TransitionStart::Decode {
                position_ms,
                recovery,
            } => {
                let resume = (position_ms > 0 && !recovery.resumed).then_some(position_ms);
                (
                    recovery.failed_before,
                    resume,
                    resume.is_none(),
                    false,
                    None,
                )
            }
        };
        let mut expected_entry = first_entry;
        // Only the active transition can commit, even while a slow provider is
        // opening on the caller/EOF thread. Never hold transport across HTTP.
        let _slot = loop {
            if let Some(slot) = PluginPreparation::try_reserve(&self.inner.plugin_preparations) {
                break slot;
            }
            if !wait_slot {
                return Err(plugin_play_conflict());
            }
            // Unlike a click, a terminal notice has no later owner. Wait for one
            // of the two obsolete opens to drain, but yield to a new transport.
            drop(transition.guard(self)?);
            std::thread::sleep(Duration::from_millis(15));
        };
        let mut visited = Vec::with_capacity(MAX_FAILED_ROWS as usize);
        loop {
            let guard = transition.guard(self)?;
            let item = self
                .lock_state()
                .queue
                .get(index)
                .filter(|row| row.entry_id == expected_entry)
                .cloned()
                .ok_or_else(plugin_play_conflict)?;
            drop(guard);
            let track = self.resolve_track(&item);
            let remote = parse_plugin_uri(&track.path).is_some();
            if !already_failed {
                // A resumed occurrence has only the fresh attempt. An unopened
                // successor gets one ordinary open and at most one refresh.
                let attempts: &[bool] = match (remote, resume) {
                    (false, _) => &[false],
                    (true, Some(_)) => &[true],
                    (true, None) => &[false, true],
                };
                for &fresh in attempts {
                    drop(transition.guard(self)?);
                    if fresh {
                        self.invalidate_prefetch_for(&item.path);
                    }
                    if remote {
                        self.inner.audio.prepare_remote_output(
                            transition.epoch,
                            crate::playback_timing::start(),
                            self.remote_output_prime_current(
                                transition.generation,
                                transition.cancellation.clone(),
                            ),
                        );
                    }
                    let opened = (|| {
                        let (track, options, quality) =
                            self.resolve_playback_input(track.clone(), fresh)?;
                        drop(transition.guard(self)?);
                        let media =
                            PreparedPlayback::open_at(&track.path, options, resume.unwrap_or(0))
                                .map_err(|e| CoreError::Internal(e.to_string()))?;
                        Ok::<_, CoreError>((track, media, quality))
                    })();
                    drop(transition.guard(self)?);
                    if let Ok((track, mut media, quality)) = opened {
                        media.terminal_handoff = transition.terminal;
                        let plan = PluginPlayPlan::Existing {
                            index,
                            entry_id: item.entry_id,
                            advance: transition.advance.take(),
                        };
                        return self.commit_plugin_play(
                            transition.generation,
                            transition.epoch,
                            plan,
                            track,
                            media,
                            quality,
                            transition.cancellation,
                            RecoveryState {
                                failed_before: failures,
                                resumed: resume.is_some(),
                            },
                        );
                    }
                }
            }
            let mut guard = transition.guard(self)?;
            visited.push(index);
            failures += 1;
            let successor = {
                let state = self.lock_state();
                let wrap_end = if wrap && state.loop_mode == LoopMode::All {
                    index
                } else {
                    0
                };
                let mut following = (index + 1..state.queue.len()).chain(0..wrap_end);
                let next = if failures >= MAX_FAILED_ROWS {
                    None
                } else if let Some(selection) = &feedback {
                    following.find(|&i| {
                        let r = &state.queue[i];
                        !visited.contains(&i)
                            && selection.allows(r, state.radio.entries.contains(&r.entry_id))
                    })
                } else if state.loop_mode == LoopMode::One {
                    None
                } else {
                    following.next().filter(|i| !visited.contains(i))
                };
                next.map(|next| (next, state.queue[next].clone()))
            };
            self.warn_failed_row(&item, successor.is_some());
            if let Some((next, next_item)) = successor {
                if parse_plugin_uri(&self.resolve_track(&next_item).path).is_some() {
                    index = next;
                    expected_entry = next_item.entry_id;
                    resume = None;
                    already_failed = false;
                    continue;
                }
                // Preserve the established local fallback and local error policy.
                transition.cancellation.claim_commit()?;
                *guard = guard.wrapping_add(1);
                if let Some(a) = transition.advance.take() {
                    self.record_transition(&a.previous.path, a.previous.track_id, a.count_as_play);
                }
                return self.play_index(next);
            }
            transition.cancellation.claim_commit()?;
            *guard = guard.wrapping_add(1);
            if let Some(a) = transition.advance.take() {
                self.record_transition(&a.previous.path, a.previous.track_id, a.count_as_play);
            }
            self.lock_state().queue_index = Some(index);
            return self.stop();
        }
    }
}
