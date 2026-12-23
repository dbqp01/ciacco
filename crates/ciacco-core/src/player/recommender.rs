//! A bounded session model. Provider order only breaks ties; no playback
//! position, artwork, URL, library write or network request is required here.
use std::collections::{HashMap, HashSet, VecDeque};

use super::preferences::{Candidate, TrackPreferences};
use super::{recording_fingerprint, same_recording, Player, RadioBatch, RecordingFingerprint};
use crate::contracts::QueueItem;
use crate::db::radio_features::RadioFeatures;
use crate::models::Track;

const HISTORY: usize = 64;
const SESSION: usize = 5;
const COOLDOWN: usize = 8;
const MAX_ARTIST_RUN: usize = 2;

#[derive(Debug, Clone, Default)]
pub(super) struct TasteTrack {
    /// Source-scoped URI or path derived through an exact indexed mapping.
    pub(super) key: String,
    pub(super) artists: Vec<String>,
    pub(super) genres: Vec<String>,
    /// Present only for a real, measured local analysis (never inferred from age).
    pub(super) sound: Option<(f32, f32)>, // BPM, energy
    pub(super) liked: bool,
    pub(super) reservation: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Signal {
    Completed,
    QuickSkip,
}

#[derive(Debug, Clone, Default)]
pub(super) struct ListeningSession {
    events: VecDeque<(TasteTrack, Signal)>,
}

impl ListeningSession {
    fn record(&mut self, song: TasteTrack, signal: Signal) {
        if song.key.is_empty() {
            return;
        }
        if self.events.len() == HISTORY {
            self.events.pop_front();
        }
        self.events.push_back((song, signal));
    }
}

/// Receives candidate/observation descriptors enriched once, outside player
/// locks. Exact matching is only for recording identity. Credits/genre/DSP
/// are soft affinity evidence and are never used to substitute files.
pub(super) fn rank<T>(
    rows: impl IntoIterator<Item = (T, TasteTrack)>,
    recent: &[(TasteTrack, Signal)],
    previous_artists: &[String],
) -> Vec<T> {
    rank_rows(rows, recent, previous_artists, false)
}

fn rank_rows<T>(
    rows: impl IntoIterator<Item = (T, TasteTrack)>,
    recent: &[(TasteTrack, Signal)],
    previous_artists: &[String],
    tiny_local: bool,
) -> Vec<T> {
    let completed: Vec<_> = recent
        .iter()
        .rev()
        .filter_map(|(t, s)| (*s == Signal::Completed).then_some(t))
        .collect();

    let anchors: Vec<_> = completed.iter().take(SESSION).copied().collect();
    let anchored = anchors.iter().map(|t| &t.key).collect::<HashSet<_>>().len() >= 3
        && anchors.iter().enumerate().any(|(i, a)| {
            anchors[..i]
                .iter()
                .any(|b| a.key != b.key && closeness(a, b) > 0)
        });
    let mut candidates: Vec<_> = rows
        .into_iter()
        .filter_map(|(row, song)| {
            let cooldown_age = completed
                .iter()
                .take(COOLDOWN)
                .position(|t| t.key == song.key);
            if cooldown_age.is_some() && !tiny_local {
                return None;
            }
            let affinity = anchors
                .iter()
                .map(|a| closeness(a, &song))
                .max()
                .unwrap_or(0);
            let mut positive = 0;
            let mut skips = 0;
            for (heard, signal) in recent {
                if heard.key == song.key {
                    match signal {
                        Signal::Completed => positive += 8,
                        Signal::QuickSkip => skips += 2,
                    }
                } else if *signal == Signal::Completed && overlap(&heard.artists, &song.artists) {
                    positive += 3;
                }
            }
            let unsupported = anchored && affinity == 0 && !song.liked && positive == 0;
            let has_genres = |t: &TasteTrack| t.genres.iter().any(|g| !g.trim().is_empty());
            let comparable = anchors.iter().any(|a| {
                has_genres(a) && has_genres(&song) || a.sound.is_some() && song.sound.is_some()
            });
            if unsupported && comparable {
                return None;
            }
            let score = i32::from(song.liked) * 28 + positive.min(24) + affinity
                - skips.min(4)
                - song.reservation
                - i32::from(unsupported) * 9;
            Some((row, song, score, cooldown_age, unsupported))
        })
        .collect();
    // Stable, so equally supported candidates retain source ordering.
    if tiny_local && candidates.iter().any(|(_, _, _, age, _)| age.is_none()) {
        candidates.retain(|(_, _, _, age, _)| age.is_none());
    }
    candidates
        .sort_by_key(|(_, _, score, age, _)| (std::cmp::Reverse(*age), std::cmp::Reverse(*score)));
    // Missing genres/acoustic analysis aren't evidence of an incompatible song.
    // Reserve at most one uncorroborated discovery per eight supported rows (or
    // one when the provider provides only unknowns), rather than accepting a
    // whole page of unlabelled tracks and flooding the session.
    let mut unknown_budget = 1 + candidates
        .iter()
        .filter(|(_, _, _, _, unknown)| !unknown)
        .count()
        / 8;
    candidates.retain(|(_, _, _, _, unknown)| {
        if !unknown {
            return true;
        }
        if unknown_budget == 0 {
            return false;
        }
        unknown_budget -= 1;
        true
    });
    let mut last: VecDeque<String> = previous_artists
        .iter()
        .rev()
        .take(MAX_ARTIST_RUN)
        .rev()
        .cloned()
        .collect();
    let mut out = Vec::with_capacity(candidates.len());
    while !candidates.is_empty() {
        let index = candidates.iter().position(|(_, t, _, _, _)| {
            let primary = t.artists.first().map(String::as_str).unwrap_or("");
            primary.is_empty() || last.len() < MAX_ARTIST_RUN || !last.iter().all(|a| a == primary)
        });
        // No other eligible artist: keep an intentional single-artist station playing.
        let index = index.unwrap_or(0);
        let (row, track, _, _, _) = candidates.remove(index);
        if last.len() == MAX_ARTIST_RUN {
            last.pop_front();
        }
        last.push_back(track.artists.into_iter().next().unwrap_or_default());
        out.push(row);
    }
    out
}

fn overlap(left: &[String], right: &[String]) -> bool {
    left.iter().any(|a| !a.is_empty() && right.contains(a))
}

fn closeness(left: &TasteTrack, right: &TasteTrack) -> i32 {
    let mut evidence = 0;
    if overlap(&left.artists, &right.artists) {
        evidence += 12;
    }
    if overlap(&left.genres, &right.genres) {
        evidence += 8;
    }
    if let (Some((a_bpm, a_energy)), Some((b_bpm, b_energy))) = (left.sound, right.sound) {
        if a_bpm.is_finite()
            && b_bpm.is_finite()
            && a_bpm >= 35.0
            && b_bpm >= 35.0
            && (a_bpm - b_bpm).abs() <= 8.0
            && (a_energy - b_energy).abs() <= 0.12
        {
            evidence += 5;
        }
    }
    evidence
}

fn label(s: &str) -> String {
    s.trim().to_lowercase()
}

fn enriched(song: &TasteTrack, features: &HashMap<String, RadioFeatures>) -> TasteTrack {
    let key = if song.key.starts_with("plugin://") {
        song.key.clone()
    } else {
        crate::db::schema::safe_path(&song.key)
    };
    let Some(local) = features.get(&key) else {
        return song.clone();
    };
    // This is canonical identity for ranking, not permission to replace playback.
    TasteTrack {
        key: crate::db::schema::safe_path(&local.file),
        artists: if local.artists.is_empty() {
            song.artists.clone()
        } else {
            local.artists.iter().map(|s| label(s)).collect()
        },
        genres: local.genres.iter().map(|s| label(s)).collect(),
        sound: local.sound,
        liked: song.liked || local.liked,
        reservation: song.reservation,
    }
}

pub(super) fn tail_artists<'a>(
    rows: impl DoubleEndedIterator<Item = &'a QueueItem>,
) -> Vec<String> {
    rows.rev()
        .take(MAX_ARTIST_RUN)
        .map(|r| label(r.artist.split(", ").next().unwrap_or("")))
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect()
}

#[derive(Debug, Default)]
pub(super) struct TasteContext {
    history: Vec<(TasteTrack, Signal)>,
    features: HashMap<String, RadioFeatures>,
}

impl TasteContext {
    fn protects(&self, song: &TasteTrack) -> bool {
        self.history.iter().any(|(heard, signal)| {
            *signal == Signal::Completed && overlap(&heard.artists, &song.artists)
        })
    }

    /// Local candidates are prefiltered and already sorted by library acoustic
    /// similarity/recency. Use that order as a stable tie-breaker. In a tiny
    /// offline library, soften cooldown only if every viable track is cooling;
    /// never reintroduce vetoed items or a rejected unrelated genre.
    pub(super) fn local<'a>(
        &self,
        rows: Vec<&'a Track>,
        prefs: &TrackPreferences,
        tail: &[String],
    ) -> Vec<&'a Track> {
        if rows.is_empty() {
            return rows;
        }
        let candidates: Vec<_> = rows
            .into_iter()
            .map(|t| {
                let source = TasteTrack {
                    key: t.path.clone(),
                    artists: t.artists.iter().map(|s| label(s)).collect(),
                    genres: t.genres.iter().map(|s| label(s)).collect(),
                    liked: t.love > 0,
                    ..TasteTrack::default()
                };
                let mut song = enriched(&source, &self.features);
                song.reservation = prefs.local_trait_cost(t);
                (t, song)
            })
            .collect();
        rank_rows(candidates, &self.history, tail, true)
    }
}

fn describe(row: &QueueItem) -> TasteTrack {
    TasteTrack {
        key: row.path.clone(),
        // Flattened legacy labels are soft evidence, never recording identity.
        artists: row
            .artist
            .split(", ")
            .map(label)
            .filter(|s| !s.is_empty())
            .collect(),
        ..TasteTrack::default()
    }
}

impl RadioBatch {
    // Plan against the real visible queue *before* spending an artist slot or
    // discovery budget. Deliberately do not mutate the batch: rows beyond its
    // quota stay eligible in the pending cursor on the next refill.
    fn unrepresented(&self, rows: Vec<(QueueItem, TasteTrack)>) -> Vec<(QueueItem, TasteTrack)> {
        let mut paths = HashSet::new();
        let mut ids = HashSet::new();
        let mut proofs: HashMap<String, Vec<(RecordingFingerprint, usize)>> = HashMap::new();
        let mut out: Vec<(QueueItem, TasteTrack)> = Vec::new();
        for (row, song) in rows {
            if self.paths.contains(&row.path) || !paths.insert(row.path.clone()) {
                continue;
            }
            let alias = self.local_aliases.get(&row.path).copied();
            if alias.is_some_and(|id| self.local_ids.contains(&id) || ids.contains(&id)) {
                continue;
            }
            let f = recording_fingerprint(&row.title, &row.artist, row.duration_ms);
            if self
                .recordings
                .get(&f.title)
                .into_iter()
                .flatten()
                .any(|old| same_recording(old, &f))
            {
                continue;
            }
            let others = proofs.entry(f.title.clone()).or_default();
            if let Some((_, existing_idx)) = others.iter().find(|(old, _)| same_recording(old, &f))
            {
                // Prefer a verified downloaded copy over an unmapped duplicate
                // sharing the same folded recording fingerprint in this batch.
                if let Some(id) = alias {
                    if !self.local_aliases.contains_key(&out[*existing_idx].0.path) {
                        out[*existing_idx] = (row, song);
                        ids.insert(id);
                    }
                }
                continue;
            }
            if let Some(id) = alias {
                ids.insert(id);
            }
            let slot = out.len();
            others.push((f, slot));
            out.push((row, song));
        }
        out
    }
}

impl Player {
    pub(super) fn local_taste_context(
        &self,
        candidates: &[Track],
    ) -> crate::contracts::CoreResult<TasteContext> {
        let paths: Vec<String> = self
            .lock_state()
            .radio
            .local_pool
            .iter()
            .map(|track| track.path.clone())
            .collect();
        let keys: Vec<_> = candidates
            .iter()
            .map(|t| t.path.as_str())
            .chain(paths.iter().map(String::as_str))
            .collect();
        self.taste_context(&keys)
    }
    pub(super) fn taste_context(
        &self,
        keys: &[&str],
    ) -> crate::contracts::CoreResult<TasteContext> {
        let session = self.lock_state().listening.clone();
        let keys: Vec<_> = keys
            .iter()
            .copied()
            .chain(session.events.iter().map(|(t, _)| t.key.as_str()))
            .collect();
        let mut features = self.inner.db.radio_features(&keys)?;
        // Weak imports and changed/missing files cannot donate identity, genres,
        // or preference evidence. Filesystem probes run *after* releasing SQLite.
        features.retain(|key, local| {
            !key.starts_with("plugin://")
                || crate::db::Database::indexed_copy_is_current(
                    &local.file,
                    local.file_size,
                    local.file_mtime,
                )
        });
        let history = session
            .events
            .iter()
            .map(|(t, s)| (enriched(t, &features), *s))
            .collect();
        Ok(TasteContext { history, features })
    }

    /// Called on the provider worker *after* explicit veto filtering. Never
    /// called under the transport/state lock. Do not resolve a URL for ranking.
    pub(super) fn rerank_radio_pool(
        &self,
        rows: Vec<QueueItem>,
        prefs: &TrackPreferences,
        previous_artists: &[String],
        batch: &mut RadioBatch,
    ) -> crate::contracts::CoreResult<Vec<QueueItem>> {
        let candidates: Vec<_> = rows
            .into_iter()
            .take(256)
            .map(|row| {
                let mut descriptor = describe(&row);
                descriptor.liked = prefs.liked.contains(&row.path);
                (row, descriptor)
            })
            .collect();
        let keys: Vec<_> = candidates.iter().map(|(_, t)| t.key.as_str()).collect();
        let context = self.taste_context(&keys)?;
        for (row, _) in &candidates {
            if row.path.starts_with("plugin://") {
                if let Some(local) = context.features.get(&row.path) {
                    batch.local_aliases.insert(row.path.clone(), local.local_id);
                }
            }
        }
        Ok(rank(
            batch.unrepresented(candidates).into_iter().map(|(row, t)| {
                let mut song = enriched(&t, &context.features);
                song.reservation =
                    prefs.negative_cost(Candidate::from(&row), context.protects(&song));
                (row, song)
            }),
            &context.history,
            previous_artists,
        ))
    }

    pub(super) fn observe_radio_signal(&self, row: QueueItem, signal: Signal) {
        if row.path.contains("://") && crate::plugins::parse_plugin_uri(&row.path).is_none() {
            return;
        }
        self.lock_state().listening.record(describe(&row), signal);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song(key: &str, artist: &str, genre: &str) -> TasteTrack {
        TasteTrack {
            key: key.into(),
            artists: vec![artist.into()],
            genres: vec![genre.into()],
            ..TasteTrack::default()
        }
    }

    #[test]
    fn rejects_drift_not_discovery_and_cools_recent_recordings() {
        let history: Vec<_> = (1..=3)
            .map(|i| (song(&i.to_string(), "a", "jazz"), Signal::Completed))
            .collect();
        let mut near = song("n", "other", "");
        near.sound = Some((98.0, 0.4));
        let mut history = history;
        history[2].0.sound = Some((101.0, 0.41));
        let songs = vec![
            ("drift", song("x", "u", "metal")),
            ("new jazz", song("z", "z", "jazz")),
            ("same", song("a", "a", "")),
            ("cool", song("2", "a", "jazz")),
            ("similar sound", near),
        ];
        assert_eq!(
            rank(songs, &history, &[]),
            ["same", "new jazz", "similar sound"]
        );
    }

    #[test]
    fn unfamiliar_age_or_sparse_metadata_do_not_create_false_negatives() {
        let history = vec![
            (song("1", "a", ""), Signal::Completed),
            (song("2", "b", ""), Signal::Completed),
            (song("3", "c", ""), Signal::Completed),
        ];
        assert_eq!(rank(vec![(7, song("u", "x", ""))], &history, &[]), [7]);
        let mut liked = song("old", "x", "unknown");
        liked.liked = true;
        let history = vec![
            (song("1", "a", "pop"), Signal::Completed),
            (song("2", "b", "pop"), Signal::Completed),
            (song("3", "c", "pop"), Signal::Completed),
        ];
        assert_eq!(
            rank(
                vec![(1, song("unrelated", "y", "metal")), (2, liked)],
                &history,
                &[]
            ),
            [2]
        );
    }

    #[test]
    fn incomplete_remote_metadata_leaves_a_bounded_discovery_without_invented_genres() {
        let history: Vec<_> = (1..=3)
            .map(|i| (song(&i.to_string(), "a", "jazz"), Signal::Completed))
            .collect();
        let songs = vec![
            (1, song("a", "new A", "")),
            (2, song("b", "new B", "")),
            (3, song("c", "new C", "")),
        ];
        assert_eq!(rank(songs, &history, &[]), [1]);
    }

    #[test]
    fn small_offline_library_falls_back_to_oldest_only_after_new_options() {
        let history = vec![
            (song("old", "a", "jazz"), Signal::Completed),
            (song("recent", "b", "jazz"), Signal::Completed),
        ];
        let make = || {
            vec![
                (2, song("recent", "b", "jazz")),
                (1, song("old", "a", "jazz")),
            ]
        };
        assert_eq!(rank_rows(make(), &history, &[], true), [1, 2]);
        let mut songs = make();
        songs.push((3, song("fresh", "b", "jazz")));
        assert_eq!(rank_rows(songs, &history, &[], true), [3]);
        assert!(rank(make(), &history, &[]).is_empty());
    }

    #[test]
    fn old_completed_tracks_and_artist_history_protect_affinity_after_a_quick_skip() {
        let a = song("same", "p", "g");
        let unrelated = song("unrelated", "new", "x");
        let mut history = vec![
            (a.clone(), Signal::Completed),
            (song("other", "p", ""), Signal::QuickSkip),
        ];
        for i in 0..9 {
            history.push((song(&i.to_string(), "s", "jazz"), Signal::Completed));
        }
        let peer = song("new-p", "p", "");
        let result = rank(vec![(0, unrelated), (1, a), (2, peer)], &history, &[]);
        assert_eq!(result, [1, 2]);
    }

    #[test]
    fn early_skips_are_soft_and_consecutive_artist_limit_spans_batches() {
        let recent = vec![(song("skipped", "q", ""), Signal::QuickSkip)];
        let songs = vec![
            ("third", song("3", "a", "")),
            ("skipped", song("skipped", "q", "")),
            ("neutral", song("b", "b", "")),
        ];
        assert_eq!(
            rank(songs, &recent, &["a".into(), "a".into()]),
            ["neutral", "third", "skipped"]
        );
    }
}
