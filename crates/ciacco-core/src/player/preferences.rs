use std::collections::{HashMap, HashSet};

use crate::{contracts::QueueItem, models::Track};

/// Minimal public catalog evidence. No paths/URLs/auth, artwork or request state.
#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct VoteHint {
    pub title: String,
    pub artists: Vec<String>,
    pub album: String,
    pub duration_ms: u64,
}

impl VoteHint {
    pub(crate) fn usable(&self) -> bool {
        let valid =
            |s: &str| s.len() <= 512 && !s.contains("://") && !s.chars().any(char::is_control);
        !self.title.trim().is_empty()
            && valid(&self.title)
            && valid(&self.album)
            && self.artists.len() <= 16
            && self.artists.iter().all(|s| valid(s))
    }
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(crate) struct RecordingProof {
    pub(crate) title: String,
    pub(crate) credit: String,
    pub(crate) album: String,
    pub(crate) duration_ms: u64,
    pub(crate) remaster: bool,
}

fn normalized(raw: &str) -> String {
    raw.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn remaster_marker(s: &str) -> bool {
    let mut saw_marker = false;
    let mut saw_year = false;
    for token in s.split_whitespace() {
        match token {
            "remaster" | "remastered" | "remasterizado" | "remasterizada" if !saw_marker => {
                saw_marker = true
            }
            year if !saw_year
                && year.len() == 4
                && year.as_bytes().iter().all(u8::is_ascii_digit) =>
            {
                saw_year = true
            }
            _ => return false,
        }
    }
    saw_marker
}

fn recording_title(raw: &str) -> (String, bool) {
    let full = normalized(raw);
    let split = full
        .strip_suffix(')')
        .and_then(|s| s.rsplit_once('('))
        .or_else(|| full.strip_suffix(']').and_then(|s| s.rsplit_once('[')))
        .or_else(|| full.rsplit_once(" - "))
        .or_else(|| full.rsplit_once(" – "))
        .or_else(|| full.rsplit_once(" — "));
    if let Some((base, mark)) = split {
        if !base.trim().is_empty() && remaster_marker(mark.trim()) {
            return (base.trim().to_owned(), true);
        }
    }
    (full, false)
}

impl RecordingProof {
    pub(crate) fn new(
        title: &str,
        full_credit: &str,
        album: &str,
        duration_ms: u64,
    ) -> Option<Self> {
        if duration_ms < 3_000
            || title.len() > 2_048
            || full_credit.len() > 4_096
            || album.len() > 2_048
        {
            return None;
        }
        let (title, remaster) = recording_title(title);
        let credit = normalized(full_credit);
        if title.is_empty() || credit.is_empty() {
            return None;
        }
        Some(Self {
            title,
            credit,
            album: normalized(album),
            duration_ms,
            remaster,
        })
    }

    pub(crate) fn corroborates(&self, candidate: &Self) -> bool {
        self.title == candidate.title
            && self.credit == candidate.credit
            && self.duration_ms.abs_diff(candidate.duration_ms) <= 2_000
            // An unmarked, same-titled recording in another source is not
            // a proved duplicate solely from matching display metadata.
            && (self.remaster || candidate.remaster)
    }
}

/// A weak, bounded ranking adjustment, never a veto. Counts must represent
/// distinct rejected recordings, not repeated clicks or duplicate editions.
pub(crate) fn artist_penalty(rejected_recordings: usize, positive_evidence: bool) -> i32 {
    if positive_evidence {
        0
    } else {
        rejected_recordings.saturating_sub(1).min(3) as i32
    }
}

pub(crate) fn trait_penalty<'a>(
    tags: impl IntoIterator<Item = &'a str>,
    rejected: &HashSet<String>,
) -> i32 {
    i32::from(
        tags.into_iter()
            .any(|tag| !tag.is_empty() && rejected.contains(&normalized(tag))),
    )
}

#[derive(Default)]
pub(crate) struct TrackPreferences {
    pub(crate) rejected: HashSet<String>,
    pub(crate) liked: HashSet<String>,
    recordings: HashMap<String, Vec<RecordingProof>>,
    negative_by_credit: HashMap<(String, String), HashSet<String>>,
    positive_by_credit: HashSet<(String, String)>,
    pub(crate) library_credits: HashSet<String>,
    negative_tags: HashSet<String>,
}

#[derive(Copy, Clone)]
pub(crate) struct Candidate<'a> {
    pub path: &'a str,
    pub title: &'a str,
    pub credit: &'a str,
    pub album: &'a str,
    pub duration_ms: u64,
}
impl<'a> From<&'a QueueItem> for Candidate<'a> {
    fn from(row: &'a QueueItem) -> Self {
        Self {
            path: &row.path,
            title: &row.title,
            credit: &row.artist,
            album: &row.album,
            duration_ms: row.duration_ms,
        }
    }
}
impl<'a> Candidate<'a> {
    pub(crate) fn from_track(t: &'a Track, full_credit: &'a str) -> Self {
        Self {
            path: &t.path,
            title: &t.title,
            credit: full_credit,
            album: &t.album_title,
            duration_ms: t.duration_ms,
        }
    }
}
impl TrackPreferences {
    pub(crate) fn vote(&mut self, row: Candidate<'_>, positive: bool, genres: &[String]) {
        let scope = crate::plugins::parse_plugin_uri(row.path).map_or("", |(p, _)| p);
        let credit = normalized(row.credit);
        if positive {
            self.liked.insert(row.path.to_string());
            if !credit.is_empty() {
                self.positive_by_credit.insert((scope.to_string(), credit));
            }
            return;
        }
        self.rejected.insert(row.path.to_string());
        self.negative_tags.extend(
            genres
                .iter()
                .map(|s| normalized(s))
                .filter(|s| !s.is_empty()),
        );
        if !credit.is_empty() && !row.title.trim().is_empty() {
            self.negative_by_credit
                .entry((scope.to_string(), credit))
                .or_default()
                .insert(recording_title(row.title).0);
        }
        if let Some(proof) = RecordingProof::new(row.title, row.credit, row.album, row.duration_ms)
        {
            self.recordings
                .entry(proof.title.clone())
                .or_default()
                .push(proof);
        }
    }

    /// Always scoped, byte-sensitive IDs before corroboration. Do not use
    /// radio's intentionally permissive variety fingerprint as an exclusion.
    pub(crate) fn veto(&self, row: Candidate<'_>) -> bool {
        if self.rejected.contains(row.path) {
            return true;
        }
        if self.recordings.is_empty() {
            return false;
        }
        RecordingProof::new(row.title, row.credit, row.album, row.duration_ms).is_some_and(
            |proof| {
                self.recordings
                    .get(&proof.title)
                    .is_some_and(|set| set.iter().any(|old| old.corroborates(&proof)))
            },
        )
    }

    pub(crate) fn veto_local(&self, t: &Track) -> bool {
        if self.rejected.is_empty() {
            return false;
        }
        self.veto(Candidate::from_track(t, &t.artists.join(", ")))
    }

    pub(crate) fn negative_cost(&self, row: Candidate<'_>, positive_listen: bool) -> i32 {
        if self.negative_by_credit.is_empty() {
            return 0;
        }
        let scope = crate::plugins::parse_plugin_uri(row.path).map_or("", |(p, _)| p);
        let credit = normalized(row.credit);
        let library_positive = scope.is_empty() || self.library_credits.contains(&credit);
        let key = (scope.to_string(), credit);
        artist_penalty(
            self.negative_by_credit.get(&key).map_or(0, HashSet::len),
            positive_listen || library_positive || self.positive_by_credit.contains(&key),
        )
    }

    pub(crate) fn has_negative_traits(&self) -> bool {
        !self.negative_tags.is_empty()
    }

    pub(crate) fn local_trait_cost(&self, t: &Track) -> i32 {
        if self.negative_tags.is_empty() {
            return 0;
        }
        trait_penalty(t.genres.iter().map(String::as_str), &self.negative_tags)
    }

    pub(crate) fn needs_library_credits(&self) -> bool {
        self.negative_by_credit
            .iter()
            .any(|((scope, _), titles)| !scope.is_empty() && titles.len() >= 2)
    }

    pub(crate) fn credit_library(&mut self, artists: &[String]) {
        self.library_credits.insert(normalized(&artists.join(", ")));
        self.library_credits
            .extend(artists.iter().map(|v| normalized(v)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remasters_require_full_credits_and_near_duration_and_preserve_versions() {
        let proof =
            |title, artist, album, ms| RecordingProof::new(title, artist, album, ms).unwrap();
        let base = proof("Volver (Parte II)", "Luz, Arena", "Ruta", 200_000);
        assert!(base.corroborates(&proof(
            "Volver (Parte II) - 2024 Remaster",
            "Luz, Arena",
            "Otro disco",
            201_000
        )));
        assert!(!base.corroborates(&proof("Volver (Parte II)", "Luz, Arena", "Ruta", 199_800)));
        for title in [
            "Volver",
            "Volver (Parte II) (Live)",
            "Volver (Parte II) - Remix",
            "Volver (Parte II) (Live Remastered 2024)",
        ] {
            assert!(!base.corroborates(&proof(title, "Luz, Arena", "Ruta", 200_000)));
        }
        assert!(!base.corroborates(&proof(
            "Volver (Parte II) - Remastered",
            "Luz",
            "Ruta",
            200_000
        )));
        assert!(!base.corroborates(&proof(
            "Volver (Parte II) - Remaster",
            "Luz, Arena",
            "Ruta",
            210_000
        )));
        assert!(!base.corroborates(&proof(
            "Volver (Parte II)",
            "Luz, Arena",
            "Sin corroborar",
            200_000
        )));
        assert!(RecordingProof::new("Volver", "", "Ruta", 200_000).is_none());
        assert!(RecordingProof::new("Volver", "Luz", "Ruta", 0).is_none());
    }

    #[test]
    fn one_rejection_or_positive_artist_does_not_reduce_affinity_and_tags_never_veto() {
        assert_eq!(artist_penalty(1, false), 0);
        assert_eq!(artist_penalty(4, true), 0);
        assert_eq!(artist_penalty(2, false), 1);
        assert_eq!(artist_penalty(90, false), 3);
        let rejected = ["ska".to_string(), "indie".to_string()]
            .into_iter()
            .collect();
        assert_eq!(trait_penalty(["ska", "indie", "ska"], &rejected), 1);
        assert_eq!(trait_penalty(["jazz"], &rejected), 0);
    }
}
