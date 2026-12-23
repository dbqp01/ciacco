use super::*;
use crate::player::preferences::{Candidate, TrackPreferences, VoteHint};

fn vote_path_key(path: &str) -> String {
    // POSIX permits two different library files whose paths differ only in
    // case. Opaque provider IDs are case-sensitive on every platform.
    if cfg!(windows) {
        queue_path_key(path)
    } else {
        path.to_owned()
    }
}

pub(super) struct FeedbackSelection {
    sources: HashSet<String>,
    proof: Option<preferences::RecordingProof>,
    preferences: TrackPreferences,
}
impl FeedbackSelection {
    pub(super) fn allows(&self, row: &QueueItem, automatic: bool) -> bool {
        if self.sources.contains(&vote_path_key(&row.path))
            || automatic && self.preferences.veto(Candidate::from(row))
        {
            return false;
        }
        !self.proof.as_ref().is_some_and(|old| {
            preferences::RecordingProof::new(&row.title, &row.artist, &row.album, row.duration_ms)
                .is_some_and(|new| old.corroborates(&new))
        })
    }
}
impl Player {
    fn same_vote_target(&self, path: &str, current: &QueueItem) -> bool {
        let target = vote_path_key(&current.path);
        vote_path_key(path) == target
            || self
                .inner
                .db
                .verified_vote_aliases(path)
                .is_ok_and(|ids| ids.iter().any(|alias| vote_path_key(alias) == target))
    }

    fn reaction_occurrence(&self, path: &str) -> Option<(String, u64, u64)> {
        let generation = self.transport_guard();
        let current = {
            let state = self.lock_state();
            if !state.playing || state.paused {
                return None;
            }
            state.current_item()?.clone()
        };
        self.same_vote_target(path, &current).then(|| {
            (
                current.entry_id,
                *generation,
                self.inner.audio.transport_epoch(),
            )
        })
    }

    /// Commit a dislike against one observed occurrence only. A click handed
    /// off at EOF must never issue an unqualified Next against the new song.
    fn advance_disliked(&self, path: &str, captured: Option<(String, u64, u64)>) {
        let Some((captured, generation, epoch)) = captured else {
            return;
        };
        let mut transport = self.transport_guard();
        if *transport != generation || epoch != self.inner.audio.transport_epoch() {
            return;
        }
        {
            let state = self.lock_state();
            if !state.playing
                || state.paused
                || state.current_item().is_none_or(|r| r.entry_id != captured)
            {
                return;
            }
        }
        // The audio worker can already have promoted while the player is
        // waiting to adopt its EOF. In that case the user's intent is met.
        let Ok(prefs) = self.inner.db.track_preferences() else {
            return;
        };
        let mut sources = HashSet::from([vote_path_key(path)]);
        if let Ok(aliases) = self.inner.db.verified_vote_aliases(path) {
            sources.extend(aliases.iter().map(|alias| vote_path_key(alias)));
        }
        let filter = {
            let state = self.lock_state();
            let Some(current) = state.current_item().filter(|r| r.entry_id == captured) else {
                return;
            };
            FeedbackSelection {
                sources,
                proof: preferences::RecordingProof::new(
                    &current.title,
                    &current.artist,
                    &current.album,
                    current.duration_ms,
                ),
                preferences: prefs,
            }
        };
        if let Ok(Some(promoted)) = self.inner.audio.feedback_handoff() {
            // A different approved successor is already audible; its existing
            // EOF notice owns the handoff. A repeat of the rejected recording
            // must instead be superseded, fencing even a notice in flight.
            let rejected = {
                let state = self.lock_state();
                filter.sources.contains(&vote_path_key(&promoted))
                    || state.queue.iter().any(|r| {
                        vote_path_key(&r.path) == vote_path_key(&promoted)
                            && !filter.allows(r, state.radio.entries.contains(&r.entry_id))
                    })
            };
            if !rejected {
                return;
            }
            let _ = self.inner.audio.stop();
        }
        let select = || {
            let state = self.lock_state();
            let index = state.queue_index?;
            if !state.playing
                || state.paused
                || state.current_item().is_none_or(|r| r.entry_id != captured)
            {
                return None;
            }
            let wrap = if state.loop_mode == LoopMode::All {
                index
            } else {
                0
            };
            (index + 1..state.queue.len()).chain(0..wrap).find_map(|i| {
                let next = &state.queue[i];
                if !filter.allows(next, state.radio.entries.contains(&next.entry_id)) {
                    return None;
                }
                Some((i, next.clone()))
            })
        };
        let selection = select().or_else(|| {
            self.fill_local_station();
            select()
        });
        // Only a real change of transport may supersede another open. Reading
        // a preference or disliking a different song cannot cancel playback.
        *transport = transport.wrapping_add(1);
        let Some((index, item)) = selection else {
            let _ = self.stop();
            return;
        };
        if parse_plugin_uri(&item.path).is_none() {
            if let Err(err) = self.play_next_index(index, transport, false, None) {
                log::debug!("Disliked track successor: {err}");
            }
        } else {
            let _ = self.pause(); // Silence the disliked audio before a slow remote open.
            let epoch = self.inner.audio.transport_epoch();
            let transition = RemoteTransition::new(*transport, epoch, false);
            drop(transport);
            let player = self.clone();
            // No GUI thread waits for the network. The H1 transition enforces
            // transport generation, epoch, occurrence, and provider budgets.
            if let Err(err) = std::thread::Builder::new()
                .name("ciacco-dislike-next".into())
                .spawn(move || {
                    let _ = player.run_remote_transition(
                        transition,
                        index,
                        item.entry_id,
                        TransitionStart::Feedback(Box::new(filter)),
                    );
                })
            {
                log::warn!("Could not start dislike transition: {err}");
            }
        }
    }

    pub fn set_recommendation_exclusion(
        &self,
        kind: &str,
        provider: &str,
        target: &str,
        credit: &str,
        excluded: bool,
    ) -> CoreResult<()> {
        let dislike = kind == "track" && provider.is_empty() && excluded;
        let occurrence = if dislike {
            self.reaction_occurrence(target)
        } else {
            None
        };
        let changed = self
            .inner
            .db
            .set_recommendation_exclusion(kind, provider, target, credit, excluded)?;
        if !changed {
            return Ok(());
        }
        // Cross-source aliases/recordings can invalidate any pending query.
        self.invalidate_queue_extension();
        if kind == "artist" && !provider.is_empty() {
            let mut state = self.lock_state();
            if state
                .radio
                .cursor
                .as_ref()
                .is_some_and(|c| c.plugin_id == provider)
            {
                state.radio.cursor = None;
            }
        }
        if dislike {
            self.advance_disliked(target, occurrence);
        }
        Ok(())
    }

    pub fn set_plugin_track_reaction(
        &self,
        provider: &str,
        remote_id: &str,
        reaction: PluginTrackReaction,
    ) -> CoreResult<()> {
        self.set_plugin_track_reaction_with_hint(provider, remote_id, reaction, None)
    }

    pub fn set_plugin_track_reaction_with_hint(
        &self,
        provider: &str,
        remote_id: &str,
        reaction: PluginTrackReaction,
        hint: Option<&VoteHint>,
    ) -> CoreResult<()> {
        let path = format!("plugin://{provider}/{remote_id}");
        let occurrence = if reaction == PluginTrackReaction::Dislike {
            self.reaction_occurrence(&path)
        } else {
            None
        };
        let known = if hint.is_none() {
            let state = self.lock_state();
            state
                .queue
                .iter()
                .find(|r| r.path == path)
                .map(|r| VoteHint {
                    title: r.title.clone(),
                    artists: vec![r.artist.clone()],
                    album: r.album.clone(),
                    duration_ms: r.duration_ms,
                })
        } else {
            None
        };
        let write = self.inner.db.write_track_reaction(
            provider,
            remote_id,
            reaction,
            hint.or(known.as_ref()),
        )?;
        if write.reaction_changed || write.evidence_changed {
            self.invalidate_queue_extension();
        }
        if write.reaction_changed && reaction == PluginTrackReaction::Dislike {
            self.advance_disliked(&path, occurrence);
        }
        Ok(())
    }
}

pub(super) fn rank_auto_rows(prefs: &TrackPreferences, rows: Vec<QueueItem>) -> Vec<QueueItem> {
    if prefs.rejected.is_empty() && prefs.liked.is_empty() {
        return rows;
    }
    let mut ranked: Vec<_> = rows
        .into_iter()
        .enumerate()
        .filter(|(_, row)| !prefs.veto(Candidate::from(row)))
        .map(|(n, row)| {
            let cost = prefs.negative_cost(Candidate::from(&row), false) as usize;
            (
                (
                    !prefs.liked.contains(&row.path),
                    n.saturating_add(cost),
                    cost,
                    n,
                ),
                row,
            )
        })
        .collect();
    ranked.sort_by_key(|(key, _)| *key);
    ranked.into_iter().map(|(_, row)| row).collect()
}

pub(super) fn soften_local_traits(prefs: &TrackPreferences, tracks: &mut Vec<&Track>) {
    if !prefs.has_negative_traits() {
        return;
    }
    let mut rows: Vec<_> = tracks
        .drain(..)
        .enumerate()
        .map(|(n, t)| {
            let cost = prefs.local_trait_cost(t) as usize;
            ((n.saturating_add(cost), cost, n), t)
        })
        .collect();
    rows.sort_by_key(|(k, _)| *k);
    tracks.extend(rows.into_iter().map(|(_, t)| t));
}
