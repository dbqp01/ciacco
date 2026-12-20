//! Conservative evidence for a completed playback attempt. This is a policy
//! helper, not a decoder or an audio monitor.
//!
//! An adapter must supply a monotonic clock, a separate duration of PCM frames
//! actually consumed by the output callback, and an explicitly clean end.
//! The seekable media position, decoded buffers, and elapsed wall time alone
//! are not those signals. Even qualified evidence cannot prove audibility.

const MIN_TRACK_MS: u64 = 20_000;
const MAX_START_OFFSET_MS: u64 = 125;
const MAX_WINDOW_MS: u64 = 2_000;
const CLOCK_JITTER_MS: u64 = 125;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum ListenSourceKey {
    /// Stable recording identity validated by the library, not a reused row ID.
    Library { recording_key: String },
    /// IDs remain case-sensitive and scoped to their provider.
    Provider {
        plugin_id: String,
        remote_id: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ListenOccurrence {
    pub(super) entry_id: String,
    /// Strictly increasing within a tracker; Loop One and promotions get a
    /// fresh attempt even when the queue entry or source stays unchanged.
    pub(super) attempt_id: u64,
    pub(super) source: ListenSourceKey,
}

impl ListenOccurrence {
    fn has_identity(&self) -> bool {
        !self.entry_id.trim().is_empty()
            && match &self.source {
                ListenSourceKey::Library { recording_key } => !recording_key.trim().is_empty(),
                ListenSourceKey::Provider {
                    plugin_id,
                    remote_id,
                } => !plugin_id.trim().is_empty() && !remote_id.trim().is_empty(),
            }
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct RenderSample {
    /// Milliseconds on one monotonic clock, not a UTC timestamp.
    pub(super) monotonic_ms: u64,
    /// Cumulative independent PCM duration. Do not set this to position_ms.
    pub(super) rendered_ms: u64,
    /// Seekable media position, used only to bound/validate rendered credit.
    pub(super) position_ms: u64,
    /// True only with active output for this attempt and unpaused playback.
    pub(super) rendering: bool,
}

#[derive(Clone, Copy, Debug)]
pub(super) enum ListenDiscontinuity {
    Pause,
    Resume,
    Seek,
    OutputReset,
    Failure,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ListenEnd {
    Clean,
    Stopped,
    Skipped,
    Failed,
    /// The engine indicated completion without a verifiable end reason.
    Unconfirmed,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct CompletedListen {
    pub(super) occurrence: ListenOccurrence,
    pub(super) observed_rendered_ms: u64,
}

struct Attempt {
    key: ListenOccurrence,
    duration_ms: u64,
    anchor: Option<RenderSample>,
    last_sample_ms: Option<u64>,
    observed_ms: u64,
    paused: bool,
    eligible: bool,
}

#[derive(Default)]
pub(super) struct ListenCredit {
    latest_attempt: Option<u64>,
    active: Option<Attempt>,
}

impl ListenCredit {
    /// Start a new attempt. A stale or duplicate start cannot reset credit.
    /// An unknown duration or a restored mid-track start is not eligible.
    pub(super) fn begin(
        &mut self,
        key: ListenOccurrence,
        duration_ms: u64,
        start_position_ms: u64,
    ) {
        if self
            .latest_attempt
            .is_some_and(|latest| key.attempt_id <= latest)
        {
            return;
        }
        self.latest_attempt = Some(key.attempt_id);
        self.active = (key.has_identity()
            && duration_ms >= MIN_TRACK_MS
            && start_position_ms <= MAX_START_OFFSET_MS)
            .then_some(Attempt {
                key,
                duration_ms,
                anchor: None,
                last_sample_ms: None,
                observed_ms: 0,
                paused: false,
                eligible: true,
            });
    }

    pub(super) fn discontinuity(&mut self, key: &ListenOccurrence, event: ListenDiscontinuity) {
        let Some(active) = self.active.as_mut().filter(|active| &active.key == key) else {
            return;
        };
        active.anchor = None;
        match event {
            ListenDiscontinuity::Pause => active.paused = true,
            ListenDiscontinuity::Resume => active.paused = false,
            _ => {
                // A later resume cannot turn a seek or failed stream into a
                // completed listen. A genuine restart has a fresh attempt ID.
                active.eligible = false;
            }
        }
    }

    pub(super) fn observe(&mut self, key: &ListenOccurrence, sample: RenderSample) {
        let Some(active) = self
            .active
            .as_mut()
            .filter(|active| &active.key == key && active.eligible)
        else {
            return;
        };
        // Do not replay previously credited windows after an interruption,
        // or reset the baseline because of a delayed/duplicate observation.
        if active
            .last_sample_ms
            .is_some_and(|last| sample.monotonic_ms <= last)
        {
            return;
        }
        active.last_sample_ms = Some(sample.monotonic_ms);
        if active.paused || !sample.rendering {
            active.anchor = None;
            return;
        }
        let Some(previous) = active.anchor.replace(sample) else {
            return;
        };
        let (Some(elapsed), Some(pcm), Some(media)) = (
            sample.monotonic_ms.checked_sub(previous.monotonic_ms),
            sample.rendered_ms.checked_sub(previous.rendered_ms),
            sample.position_ms.checked_sub(previous.position_ms),
        ) else {
            active.eligible = false;
            return;
        };
        if pcm > elapsed.saturating_add(CLOCK_JITTER_MS)
            || media > pcm.saturating_add(CLOCK_JITTER_MS)
        {
            // Explicit seek/reset hooks are required; also fail closed if
            // the measured window itself contradicts continuous playback.
            active.eligible = false;
            return;
        }
        if elapsed == 0 || elapsed > MAX_WINDOW_MS {
            // Do not extrapolate across a stalled sampler or suspend.
            return;
        }
        let credit = pcm.min(elapsed).min(media);
        active.observed_ms = active
            .observed_ms
            .saturating_add(credit)
            .min(active.duration_ms);
    }

    /// An end can absorb no elapsed time and can be consumed at most once.
    /// Pass Clean only when the decoder/output path established it independently.
    pub(super) fn finish(
        &mut self,
        key: &ListenOccurrence,
        end: ListenEnd,
    ) -> Option<CompletedListen> {
        if self.active.as_ref().map(|active| &active.key) != Some(key) {
            return None;
        }
        let active = self.active.take()?;
        // ceil(90% of the known duration), without multiplying large values.
        let required_ms = active.duration_ms - active.duration_ms / 10;
        let near_end = active.anchor.is_some_and(|last| {
            last.position_ms >= active.duration_ms.saturating_sub(MAX_WINDOW_MS)
        });
        (end == ListenEnd::Clean
            && active.eligible
            && near_end
            && active.observed_ms >= required_ms)
            .then_some(CompletedListen {
                occurrence: active.key,
                observed_rendered_ms: active.observed_ms,
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TRACK_MS: u64 = 20_000;

    fn remote(attempt_id: u64) -> ListenOccurrence {
        ListenOccurrence {
            entry_id: "queue-occurrence-test".into(),
            attempt_id,
            source: ListenSourceKey::Provider {
                plugin_id: "fixture".into(),
                remote_id: "Exact-ID".into(),
            },
        }
    }

    fn sample(at: u64, pcm: u64, position: u64) -> RenderSample {
        RenderSample {
            monotonic_ms: at,
            rendered_ms: pcm,
            position_ms: position,
            rendering: true,
        }
    }

    fn continuous(tracker: &mut ListenCredit, key: &ListenOccurrence, from_ms: u64, to_ms: u64) {
        for time in (from_ms..=to_ms).step_by(1_000) {
            tracker.observe(key, sample(time, time, time));
        }
    }

    #[test]
    fn clean_rendered_coverage_qualifies_once_per_attempt() {
        let mut tracker = ListenCredit::default();
        let key = remote(1);
        tracker.begin(key.clone(), TRACK_MS, 0);
        continuous(&mut tracker, &key, 0, 10_000);
        tracker.begin(key.clone(), TRACK_MS, 0);
        continuous(&mut tracker, &key, 10_000, TRACK_MS);

        assert_eq!(
            tracker.finish(&key, ListenEnd::Clean),
            Some(CompletedListen {
                occurrence: key.clone(),
                observed_rendered_ms: TRACK_MS,
            })
        );
        assert_eq!(tracker.finish(&key, ListenEnd::Clean), None);
        tracker.begin(key.clone(), TRACK_MS, 0);
        continuous(&mut tracker, &key, 0, TRACK_MS);
        assert_eq!(tracker.finish(&key, ListenEnd::Clean), None);

        let repeat = remote(2);
        tracker.begin(repeat.clone(), TRACK_MS, 0);
        continuous(&mut tracker, &repeat, 0, TRACK_MS);
        assert!(tracker.finish(&repeat, ListenEnd::Clean).is_some());
    }

    #[test]
    fn a_different_entry_or_provider_recording_cannot_credit_the_active_attempt() {
        let mut tracker = ListenCredit::default();
        let key = remote(1);
        tracker.begin(key.clone(), TRACK_MS, 0);
        let mut other = key.clone();
        other.source = ListenSourceKey::Provider {
            plugin_id: "fixture".into(),
            remote_id: "exact-id".into(),
        };
        let mut other_provider = key.clone();
        other_provider.source = ListenSourceKey::Provider {
            plugin_id: "another".into(),
            remote_id: "Exact-ID".into(),
        };
        let mut other_entry = key.clone();
        other_entry.entry_id = "another-occurrence".into();
        for wrong in [&other, &other_provider, &other_entry] {
            continuous(&mut tracker, wrong, 0, TRACK_MS);
            tracker.discontinuity(wrong, ListenDiscontinuity::Seek);
            assert_eq!(tracker.finish(wrong, ListenEnd::Clean), None);
        }
        tracker.observe(&key, sample(TRACK_MS, TRACK_MS, TRACK_MS));
        assert_eq!(tracker.finish(&key, ListenEnd::Clean), None);
    }

    #[test]
    fn pauses_do_not_credit_elapsed_time_or_discard_prior_coverage() {
        let mut tracker = ListenCredit::default();
        let key = remote(1);
        tracker.begin(key.clone(), TRACK_MS, 0);
        continuous(&mut tracker, &key, 0, 10_000);
        tracker.discontinuity(&key, ListenDiscontinuity::Pause);
        // Even a sample incorrectly marked rendering cannot override Pause.
        tracker.observe(&key, sample(11_000, 11_000, 11_000));
        tracker.observe(&key, sample(12_000, 12_000, 12_000));
        let mut paused = sample(39_000, 13_000, 10_000);
        paused.rendering = false;
        tracker.observe(&key, paused);
        tracker.discontinuity(&key, ListenDiscontinuity::Resume);
        tracker.observe(&key, sample(8_000, 8_000, 8_000));
        tracker.observe(&key, sample(9_000, 9_000, 9_000));

        for media in (10_000..=TRACK_MS).step_by(1_000) {
            tracker.observe(&key, sample(30_000 + media, 3_000 + media, media));
        }
        assert_eq!(
            tracker
                .finish(&key, ListenEnd::Clean)
                .unwrap()
                .observed_rendered_ms,
            TRACK_MS
        );
    }

    #[test]
    fn seek_and_output_discontinuities_invalidate_even_a_full_attempt() {
        for event in [
            ListenDiscontinuity::Seek,
            ListenDiscontinuity::OutputReset,
            ListenDiscontinuity::Failure,
        ] {
            let mut tracker = ListenCredit::default();
            let key = remote(1);
            tracker.begin(key.clone(), TRACK_MS, 0);
            continuous(&mut tracker, &key, 0, 19_000);
            tracker.discontinuity(&key, event);
            tracker.observe(&key, sample(TRACK_MS, TRACK_MS, TRACK_MS));
            assert_eq!(tracker.finish(&key, ListenEnd::Clean), None);
        }
    }

    #[test]
    fn a_forward_position_jump_is_not_rendered_audio() {
        let mut tracker = ListenCredit::default();
        let key = remote(1);
        tracker.begin(key.clone(), TRACK_MS, 0);
        continuous(&mut tracker, &key, 0, 1_000);
        tracker.observe(&key, sample(2_000, 2_000, TRACK_MS));
        assert_eq!(tracker.finish(&key, ListenEnd::Clean), None);
    }

    #[test]
    fn tolerated_clock_jitter_can_never_exceed_the_window_elapsed_time() {
        let mut tracker = ListenCredit::default();
        let key = remote(1);
        tracker.begin(key.clone(), TRACK_MS, 0);
        tracker.observe(&key, sample(0, 0, 0));
        tracker.observe(&key, sample(1_000, 1_125, 1_075));
        let active = tracker.active.as_ref().unwrap();
        assert!(active.eligible);
        assert_eq!(active.observed_ms, 1_000);
    }

    #[test]
    fn rendered_counter_spikes_and_unsampled_gaps_do_not_qualify() {
        for last in [
            // Implausible even allowing for a jittery callback sample.
            sample(1_000, TRACK_MS, TRACK_MS),
            // A plausible delta, but one large unobserved interval.
            sample(TRACK_MS, TRACK_MS, TRACK_MS),
        ] {
            let mut tracker = ListenCredit::default();
            let key = remote(1);
            tracker.begin(key.clone(), TRACK_MS, 0);
            tracker.observe(&key, sample(0, 0, 0));
            tracker.observe(&key, last);
            assert_eq!(tracker.finish(&key, ListenEnd::Clean), None);
        }
    }

    #[test]
    fn unconfirmed_end_failure_stop_and_skip_are_never_credits() {
        for end in [
            ListenEnd::Unconfirmed,
            ListenEnd::Failed,
            ListenEnd::Stopped,
            ListenEnd::Skipped,
        ] {
            let mut tracker = ListenCredit::default();
            let key = remote(1);
            tracker.begin(key.clone(), TRACK_MS, 0);
            continuous(&mut tracker, &key, 0, TRACK_MS);
            assert_eq!(tracker.finish(&key, end), None);
            assert_eq!(tracker.finish(&key, ListenEnd::Clean), None);
        }
    }

    #[test]
    fn restored_unknown_short_and_headless_attempts_are_not_evidence() {
        let mut tracker = ListenCredit::default();
        let local = ListenOccurrence {
            entry_id: "local-row".into(),
            attempt_id: 1,
            source: ListenSourceKey::Library {
                recording_key: "synthetic-content".into(),
            },
        };
        for (index, (duration, start)) in [(TRACK_MS, 5_000), (0, 0), (1_000, 0)]
            .into_iter()
            .enumerate()
        {
            let mut key = local.clone();
            key.attempt_id = index as u64 + 1;
            tracker.begin(key.clone(), duration, start);
            continuous(&mut tracker, &key, 0, TRACK_MS);
            assert_eq!(tracker.finish(&key, ListenEnd::Clean), None);
        }

        let mut key = local;
        key.attempt_id = 4;
        tracker.begin(key.clone(), TRACK_MS, 0);
        for elapsed in (0..=TRACK_MS).step_by(1_000) {
            let mut progress = sample(elapsed, 0, elapsed);
            progress.rendering = false;
            tracker.observe(&key, progress);
        }
        assert_eq!(tracker.finish(&key, ListenEnd::Clean), None);
    }
}
