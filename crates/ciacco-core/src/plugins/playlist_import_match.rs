//! Read-only playlist import matching. Scores are metadata evidence, not
//! calibrated probabilities. A match is a preview; no mapping or playlist is
//! persisted and no stream, media, download or source URL is resolved here.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};

use serde::Serialize;

use super::{
    artist_identity::evidence_key,
    normalize_artist_key,
    playlist_import_parse::{PlaylistImportEntry, PlaylistProvenance},
    validate_plugin_id, PluginCapability, PluginManager, PluginSearchItem, PluginTrack,
};
use crate::{
    contracts::{CoreError, CoreResult},
    models::Track,
};

const EXACT_THRESHOLD: u8 = 94;
const PROBABLE_THRESHOLD: u8 = 70;
const MAX_ALTERNATIVES: usize = 8;
const MAX_LOCAL_CANDIDATES: usize = 128;
const MAX_REMOTE_PROVIDERS: usize = 4;
const MAX_REMOTE_QUERIES: usize = 64;
const MAX_REMOTE_CANDIDATES: usize = 32;
const MAX_REMOTE_CACHE_BYTES: usize = 4 * 1024 * 1024;
const MAX_IMPORT_ENTRIES: usize = 10_000;

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum PlaylistMatchSource {
    Local {
        track_id: i64,
    },
    Remote {
        plugin_id: String,
        remote_id: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistMatchCandidate {
    pub source: PlaylistMatchSource,
    pub title: String,
    pub artists: Vec<String>,
    pub album: Option<String>,
    pub duration_ms: Option<u64>,
    pub isrc: Option<String>,
    pub version: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum PlaylistMatchReason {
    ExactIsrc,
    DifferentIsrc,
    ExactTitle,
    SimilarTitle,
    ExactArtistCredits,
    PartialArtistCredits,
    DifferentLeadArtist,
    ExactAlbum,
    CloseDuration,
    SimilarDuration,
    ConflictingDuration,
    VersionConflict,
    ConflictingIdentity,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistMatchEvidence {
    /// Evidence score in [0, 1], not a probability of identity.
    pub score: f32,
    /// Only an authoritative identity signal may set this flag.
    pub exact_eligible: bool,
    pub high_metadata_confidence: bool,
    pub reasons: Vec<PlaylistMatchReason>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RankedPlaylistCandidate {
    pub candidate: PlaylistMatchCandidate,
    pub evidence: PlaylistMatchEvidence,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum PlaylistMatchKind {
    ExactLocal,
    ExactRemote,
    ProbableMatch,
    Unmatched,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistMatchRow {
    pub position: usize,
    pub provenance: PlaylistProvenance,
    pub kind: PlaylistMatchKind,
    /// Only one high-confidence, unambiguous candidate can be proposed.
    /// Even an exact result never authorizes persistence or playback.
    pub selected: Option<PlaylistMatchSource>,
    pub alternatives: Vec<RankedPlaylistCandidate>,
    pub local_candidates_truncated: bool,
    pub remote_candidates_partial: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistMatchPreview {
    pub rows: Vec<PlaylistMatchRow>,
    pub cancelled: bool,
    pub offline: bool,
    pub permission_changed: bool,
    pub remote_queries: usize,
    pub remote_cache_hits: usize,
    pub remote_attempts: usize,
    pub remote_failures: usize,
    pub remote_budget_exhausted: bool,
}

fn metadata_key(value: &str) -> String {
    let folded = evidence_key(value);
    folded
        .chars()
        .map(|ch| {
            if matches!(
                ch,
                '.' | ',' | '-' | '_' | ':' | ';' | '!' | '?' | '(' | ')' | '[' | ']'
            ) {
                ' '
            } else {
                ch
            }
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn qualifier_key(value: &str) -> String {
    // Restrict width/separator folding to explicit qualifiers; do not
    // transliterate titles or conflate punctuation in an artist's name.
    let width_folded: String = value
        .chars()
        .map(|ch| match ch {
            '\u{ff01}'..='\u{ff5e}' => char::from_u32(ch as u32 - 0xfee0).unwrap_or(ch),
            '\u{3000}' => ' ',
            _ => ch,
        })
        .map(|ch| {
            if matches!(ch, '+' | '\u{2010}' | '\u{2011}' | '\u{2013}' | '\u{2014}') {
                ' '
            } else {
                ch
            }
        })
        .collect();
    metadata_key(&width_folded)
}

fn version_marker(value: &str) -> bool {
    let key = qualifier_key(value);
    let words: HashSet<&str> = key.split_whitespace().collect();
    [
        "live",
        "remix",
        "acoustic",
        "cover",
        "karaoke",
        "slowed",
        "instrumental",
        "remaster",
        "remastered",
        "demo",
        "acustico",
        "regrabado",
    ]
    .iter()
    .any(|word| words.contains(word))
        || [
            "sped up",
            "en vivo",
            "en directo",
            "radio edit",
            "re recorded",
        ]
        .iter()
        .any(|phrase| format!(" {key} ").contains(&format!(" {phrase} ")))
}

fn is_feature_marker(word: &str) -> bool {
    matches!(
        word.strip_suffix('.').unwrap_or(word),
        "feat" | "ft" | "featuring"
    )
}

fn feature_suffix(value: &str) -> Option<String> {
    let key = evidence_key(value);
    let (marker, name) = key.split_once(' ')?;
    (is_feature_marker(marker) && !name.is_empty()).then(|| name.to_owned())
}

#[derive(Debug, PartialEq, Eq)]
struct TitleIdentity {
    title: String,
    versions: Vec<String>,
    featured: Vec<String>,
}

fn title_suffix(base: &str) -> Option<(usize, &str)> {
    // Bracket positions are byte indices; use each opener's UTF-8 width.
    for (open, close) in [
        ('(', ')'),
        ('[', ']'),
        ('（', '）'),
        ('［', '］'),
        ('【', '】'),
    ] {
        if let Some(prefix) = base.strip_suffix(close) {
            return prefix
                .rfind(open)
                .map(|index| (index, &prefix[index + open.len_utf8()..]));
        }
    }
    let delimited = [" - ", " – ", " — ", " － "]
        .iter()
        .filter_map(|separator| {
            base.rfind(separator)
                .map(|index| (index, &base[index + separator.len()..]))
        })
        .max_by_key(|(index, _)| *index);
    // Explicit feature abbreviations can also appear without brackets.
    // ASCII folding preserves the original UTF-8 byte positions.
    let lower = base.to_ascii_lowercase();
    let featured = [" feat. ", " ft. ", " featuring "]
        .iter()
        .filter_map(|marker| lower.rfind(marker).map(|index| (index, &base[index + 1..])))
        .max_by_key(|(index, _)| *index);
    match (delimited, featured) {
        (Some(a), Some(b)) => Some(if a.0 > b.0 { a } else { b }),
        (a, b) => a.or(b),
    }
}

fn title_identity(title: &str, explicit_version: Option<&str>) -> TitleIdentity {
    let mut base = title.trim();
    let mut versions = Vec::new();
    let mut featured = Vec::new();
    // Only remove recognizable qualifiers and explicit feature credits.
    // "Live Forever" is a song title, not the live edition of "Forever".
    while let Some((index, qualifier)) = title_suffix(base) {
        if base[..index].trim().is_empty() {
            break;
        }
        if let Some(guest) = feature_suffix(qualifier) {
            featured.push(guest);
        } else if version_marker(qualifier) {
            versions.push(qualifier_key(qualifier));
        } else {
            break;
        }
        base = base[..index].trim_end();
    }
    if let Some(version) = explicit_version
        .map(qualifier_key)
        .filter(|key| !key.is_empty())
    {
        versions.push(version);
    }
    versions.sort();
    versions.dedup();
    featured.sort();
    featured.dedup();
    TitleIdentity {
        title: metadata_key(base),
        versions,
        featured,
    }
}

#[derive(Default)]
struct ArtistIdentity {
    lead: Option<String>,
    credits: HashSet<String>,
}

fn add_artist_credit(identity: &mut ArtistIdentity, artist: &str, may_set_lead: bool) {
    // Strip presentation-only Unicode consistently with title evidence.
    // Split only whole-word explicit feature markers; names such as
    // "A & B", "AC/DC" and names containing commas remain single credits.
    let folded = evidence_key(artist);
    let words: Vec<_> = folded.split_whitespace().collect();
    let mut insert_credit = |part: &[&str]| {
        let credit = normalize_artist_key(&part.join(" "));
        if !credit.is_empty() {
            if may_set_lead && identity.lead.is_none() {
                identity.lead = Some(credit.clone());
            }
            identity.credits.insert(credit);
        }
    };
    let mut start = 0;
    for (index, word) in words.iter().enumerate() {
        if is_feature_marker(word) && index > start && index + 1 < words.len() {
            insert_credit(&words[start..index]);
            start = index + 1;
        }
    }
    if start < words.len() {
        insert_credit(&words[start..]);
    }
}

fn artist_identity(artists: &[String], featured: &[String]) -> ArtistIdentity {
    let mut identity = ArtistIdentity::default();
    for artist in artists {
        add_artist_credit(&mut identity, artist, true);
    }
    // A featured-only title never creates an invented lead artist.
    for guest in featured {
        add_artist_credit(&mut identity, guest, false);
    }
    identity
}

fn normalized_isrc(raw: Option<&str>) -> Option<String> {
    let raw = raw?.trim();
    if !raw.is_ascii() {
        return None;
    }
    let compact = if raw.len() == 15
        && raw.as_bytes()[2] == b'-'
        && raw.as_bytes()[6] == b'-'
        && raw.as_bytes()[9] == b'-'
    {
        raw.replace('-', "")
    } else {
        raw.to_owned()
    }
    .to_ascii_uppercase();
    let bytes = compact.as_bytes();
    (bytes.len() == 12
        && bytes[..2].iter().all(u8::is_ascii_alphabetic)
        && bytes[2..5].iter().all(u8::is_ascii_alphanumeric)
        && bytes[5..].iter().all(u8::is_ascii_digit))
    .then_some(compact)
}

fn similar_title(left: &str, right: &str) -> bool {
    let left: HashSet<&str> = left.split_whitespace().collect();
    let right: HashSet<&str> = right.split_whitespace().collect();
    let common = left.intersection(&right).count();
    let union = left.union(&right).count();
    common >= 2 && common * 4 >= union * 3
}

/// Pure weighted evidence. Exact ISRC evidence dominates, but contradictory
/// known editions or materially different metadata are never auto-proposed.
pub fn score_playlist_candidate(
    entry: &PlaylistImportEntry,
    candidate: &PlaylistMatchCandidate,
) -> PlaylistMatchEvidence {
    use PlaylistMatchReason::*;
    let incoming = title_identity(&entry.title, entry.version.as_deref());
    let observed = title_identity(&candidate.title, candidate.version.as_deref());
    let exact_title = !incoming.title.is_empty() && incoming.title == observed.title;
    let title_similar = similar_title(&incoming.title, &observed.title);
    let artist = artist_identity(&entry.artists, &incoming.featured);
    let observed_artists = artist_identity(&candidate.artists, &observed.featured);
    let exact_artists = artist.lead.is_some()
        && artist.lead == observed_artists.lead
        && artist.credits == observed_artists.credits;
    let overlapping_artists = artist
        .credits
        .intersection(&observed_artists.credits)
        .next()
        .is_some();
    let differing_lead = overlapping_artists
        && artist.lead.is_some()
        && observed_artists.lead.is_some()
        && artist.lead != observed_artists.lead;
    let album = entry
        .album
        .as_deref()
        .map(metadata_key)
        .filter(|key| !key.is_empty());
    let other_album = candidate
        .album
        .as_deref()
        .map(metadata_key)
        .filter(|key| !key.is_empty());
    let album_match = album.is_some() && album == other_album;
    let known_duration = entry
        .duration_ms
        .filter(|duration| *duration > 0)
        .zip(candidate.duration_ms.filter(|duration| *duration > 0));
    // Retain the familiar song-length tolerances, but a fixed 2/5-second
    // floor cannot make a 1-second clip the same recording as a 5-second clip.
    let duration_close = known_duration.is_some_and(|(a, b)| {
        a.abs_diff(b) <= 2_000.max(a.max(b) / 100).min((a.min(b) / 10).max(1))
    });
    let duration_similar = known_duration.is_some_and(|(a, b)| {
        a.abs_diff(b)
            <= 5_000
                .max(a.max(b).saturating_mul(3) / 100)
                .min((a.min(b) / 5).max(1))
    });
    let duration_conflict = known_duration.is_some() && !duration_similar;
    let version_conflict = incoming.versions != observed.versions;
    let paired_isrc =
        normalized_isrc(entry.isrc.as_deref()).zip(normalized_isrc(candidate.isrc.as_deref()));
    let equal_isrc = paired_isrc.as_ref().is_some_and(|(a, b)| a == b);
    let different_isrc = paired_isrc.as_ref().is_some_and(|(a, b)| a != b);

    let mut points = 0u8;
    let mut reasons = Vec::new();
    if exact_title {
        points += 55;
        reasons.push(ExactTitle);
    } else if title_similar {
        points += 40;
        reasons.push(SimilarTitle);
    }
    if exact_artists {
        points += 35;
        reasons.push(ExactArtistCredits);
    } else if overlapping_artists {
        points += 20;
        reasons.push(PartialArtistCredits);
    }
    if differing_lead {
        reasons.push(DifferentLeadArtist);
    }
    if album_match {
        points += 4;
        reasons.push(ExactAlbum);
    }
    if duration_close {
        points += 6;
        reasons.push(CloseDuration);
    } else if duration_similar {
        points += 3;
        reasons.push(SimilarDuration);
    }
    if duration_conflict {
        reasons.push(ConflictingDuration);
    }
    if version_conflict {
        reasons.push(VersionConflict);
    }
    if different_isrc {
        reasons.push(DifferentIsrc);
    }
    let conflicting_known_credits = !artist.credits.is_empty()
        && !observed_artists.credits.is_empty()
        && (!overlapping_artists
            || (!artist.credits.is_subset(&observed_artists.credits)
                && !observed_artists.credits.is_subset(&artist.credits)));
    let identity_conflict = conflicting_known_credits
        || (!incoming.title.is_empty()
            && !observed.title.is_empty()
            && !exact_title
            && !title_similar);
    if identity_conflict {
        reasons.push(ConflictingIdentity);
    }
    if equal_isrc {
        points = 100;
        reasons.push(ExactIsrc);
    }
    if duration_conflict || version_conflict || identity_conflict {
        points = points.min(65);
    }
    if different_isrc {
        points = points.min(35);
    }
    let no_conflict =
        !different_isrc && !version_conflict && !duration_conflict && !identity_conflict;
    let exact_eligible = no_conflict && equal_isrc;
    let high_metadata_confidence = no_conflict
        && exact_title
        && exact_artists
        && (duration_close || album_match)
        && (known_duration.is_none() || duration_close)
        && points >= EXACT_THRESHOLD;
    PlaylistMatchEvidence {
        score: f32::from(points) / 100.0,
        exact_eligible,
        high_metadata_confidence,
        reasons,
    }
}

fn rank<'a>(
    entry: &PlaylistImportEntry,
    candidates: impl IntoIterator<Item = &'a PlaylistMatchCandidate>,
) -> Vec<RankedPlaylistCandidate> {
    let mut distinct = HashMap::new();
    let mut conflicting = HashSet::new();
    for candidate in candidates {
        if let Some(previous) = distinct.insert(candidate.source.clone(), candidate) {
            if previous != candidate {
                conflicting.insert(candidate.source.clone());
            }
        }
    }
    let mut ranked: Vec<_> = distinct
        .into_iter()
        .filter(|(source, _)| !conflicting.contains(source))
        .map(|(_, candidate)| RankedPlaylistCandidate {
            evidence: score_playlist_candidate(entry, candidate),
            candidate: candidate.clone(),
        })
        .filter(|candidate| candidate.evidence.score >= 0.50)
        .collect();
    ranked.sort_by(|a, b| {
        b.evidence
            .score
            .total_cmp(&a.evidence.score)
            .then_with(|| a.candidate.source.cmp(&b.candidate.source))
    });
    ranked
}

fn has_unique_exact(candidates: &[RankedPlaylistCandidate]) -> bool {
    candidates.first().is_some_and(|top| {
        top.evidence.exact_eligible
            && candidates.get(1).is_none_or(|other| {
                !other.evidence.exact_eligible || top.evidence.score - other.evidence.score >= 0.04
            })
    })
}

fn classify(
    entry: &PlaylistImportEntry,
    mut ranked: Vec<RankedPlaylistCandidate>,
    local_truncated: bool,
    remote_partial: bool,
) -> PlaylistMatchRow {
    let exact = !local_truncated && has_unique_exact(&ranked);
    let (kind, selected) = if exact {
        let source = ranked[0].candidate.source.clone();
        let kind = match &source {
            PlaylistMatchSource::Local { .. } => PlaylistMatchKind::ExactLocal,
            PlaylistMatchSource::Remote { .. } => PlaylistMatchKind::ExactRemote,
        };
        (kind, Some(source))
    } else if ranked
        .first()
        .is_some_and(|top| top.evidence.score >= f32::from(PROBABLE_THRESHOLD) / 100.0)
    {
        (PlaylistMatchKind::ProbableMatch, None)
    } else {
        (PlaylistMatchKind::Unmatched, None)
    };
    ranked.truncate(MAX_ALTERNATIVES);
    PlaylistMatchRow {
        position: entry.position,
        provenance: entry.provenance.clone(),
        kind,
        selected,
        alternatives: ranked,
        local_candidates_truncated: local_truncated,
        remote_candidates_partial: remote_partial,
    }
}

/// Pure cascade: exact ISRC first, then a unique high-confidence local
/// recording, then remote recordings. Ambiguous ties are proposals only.
pub fn match_playlist_entry(
    entry: &PlaylistImportEntry,
    local: &[PlaylistMatchCandidate],
    remote: &[PlaylistMatchCandidate],
) -> PlaylistMatchRow {
    let local_ranked = rank(
        entry,
        local
            .iter()
            .filter(|candidate| matches!(candidate.source, PlaylistMatchSource::Local { .. })),
    );
    let remote_ranked = rank(
        entry,
        remote
            .iter()
            .filter(|candidate| matches!(candidate.source, PlaylistMatchSource::Remote { .. })),
    );
    let exact_isrc = |item: &RankedPlaylistCandidate| {
        item.evidence.exact_eligible
            && item
                .evidence
                .reasons
                .contains(&PlaylistMatchReason::ExactIsrc)
    };
    if local_ranked.iter().any(exact_isrc) {
        return classify(entry, local_ranked, false, false);
    }
    if remote_ranked.iter().any(exact_isrc) {
        return classify(entry, remote_ranked, false, false);
    }
    if local_ranked
        .iter()
        .any(|item| item.evidence.high_metadata_confidence)
    {
        return classify(entry, local_ranked, false, false);
    }
    let mut combined = local_ranked;
    combined.extend(remote_ranked);
    combined.sort_by(|a, b| {
        b.evidence
            .score
            .total_cmp(&a.evidence.score)
            .then_with(|| a.candidate.source.cmp(&b.candidate.source))
    });
    classify(entry, combined, false, false)
}

fn is_local_filesystem_path(path: &str) -> bool {
    fn drive_absolute(path: &str) -> bool {
        let bytes = path.as_bytes();
        bytes.len() > 3
            && bytes[0].is_ascii_alphabetic()
            && bytes[1] == b':'
            && matches!(bytes[2], b'/' | b'\\')
            && !path[2..].starts_with("//")
            && path[3..].split(['/', '\\']).any(|part| !part.is_empty())
    }

    fn unc_file(path: &str) -> bool {
        let mut components = path.split(['/', '\\']);
        let (Some(server), Some(share)) = (components.next(), components.next()) else {
            return false;
        };
        !server.is_empty()
            && !share.is_empty()
            && !matches!(server, "." | "?" | "..")
            && !matches!(share, "." | "..")
            && !server.contains(':')
            && !share.contains(':')
            && components.any(|part| !part.is_empty())
    }

    if path.chars().any(char::is_control) {
        return false;
    }
    if let Some(extended) = path.strip_prefix("\\\\?\\") {
        if extended
            .get(..4)
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case("UNC\\"))
        {
            return unc_file(&extended[4..]);
        }
        return drive_absolute(extended);
    }
    if let Some(unc) = path.strip_prefix("\\\\") {
        return unc_file(unc);
    }
    if path.starts_with('/') {
        // Protocol-relative URLs are ambiguous; actual Windows UNC paths
        // are handled above using their native backslash prefix.
        return path.len() > 1 && !path.starts_with("//");
    }
    drive_absolute(path)
}

fn local_candidate(track: Track) -> Option<PlaylistMatchCandidate> {
    if track.id <= 0 || !is_local_filesystem_path(&track.path) {
        return None;
    }
    Some(PlaylistMatchCandidate {
        source: PlaylistMatchSource::Local { track_id: track.id },
        title: track.title,
        artists: track.artists,
        album: (!track.album_title.is_empty()).then_some(track.album_title),
        duration_ms: (track.duration_ms > 0).then_some(track.duration_ms),
        // Current Track schema exposes no ISRC. Do not infer one.
        isrc: None,
        version: None,
    })
}

fn remote_candidate(plugin_id: &str, track: PluginTrack) -> Option<PlaylistMatchCandidate> {
    if track.remote_id.is_empty()
        || track.remote_id.trim() != track.remote_id
        || track.remote_id.len() > 1024
        || track.remote_id.chars().any(char::is_control)
    {
        return None;
    }
    Some(PlaylistMatchCandidate {
        source: PlaylistMatchSource::Remote {
            plugin_id: plugin_id.to_owned(),
            remote_id: track.remote_id,
        },
        title: track.title,
        artists: track.artists,
        album: (!track.album.is_empty()).then_some(track.album),
        duration_ms: (track.duration_ms > 0).then_some(track.duration_ms),
        // Current PluginTrack wire schema also exposes no ISRC.
        isrc: None,
        version: None,
    })
}

fn candidate_metadata_bytes(candidate: &PlaylistMatchCandidate) -> usize {
    let source_bytes = match &candidate.source {
        PlaylistMatchSource::Local { .. } => 0,
        PlaylistMatchSource::Remote {
            plugin_id,
            remote_id,
        } => plugin_id.len().saturating_add(remote_id.len()),
    };
    let mut bytes = source_bytes.saturating_add(candidate.title.len());
    for value in candidate
        .artists
        .iter()
        .chain(candidate.album.iter())
        .chain(candidate.isrc.iter())
        .chain(candidate.version.iter())
    {
        bytes = bytes.saturating_add(value.len());
    }
    bytes
}

#[derive(Clone)]
struct PreviewSearchResult {
    candidates: Vec<PlaylistMatchCandidate>,
    partial: bool,
}

fn search_query(entry: &PlaylistImportEntry) -> Option<String> {
    let artist = entry
        .artists
        .iter()
        .find(|value| !value.trim().is_empty())?;
    if entry.title.trim().is_empty() {
        return None;
    }
    // A public provider receives only explicitly supplied track metadata,
    // never source URLs, credential-bearing URLs or absolute local paths.
    let unsafe_metadata = |value: &str| {
        let value = value.trim();
        let lower = value.to_ascii_lowercase();
        value.contains("://")
            || value.starts_with('/')
            || value.starts_with('\\')
            || value.as_bytes().get(1) == Some(&b':')
            || ["file:", "spotify:", "plugin:", "bearer "]
                .iter()
                .any(|prefix| lower.starts_with(prefix))
    };
    if unsafe_metadata(&entry.title) || unsafe_metadata(artist) {
        return None;
    }
    let query = format!("{} {}", entry.title, artist);
    Some(
        query
            .chars()
            .filter(|ch| !ch.is_control())
            .take(256)
            .collect(),
    )
}

impl PluginManager {
    /// Worker-side read-only preview. One local DB snapshot, optional bounded
    /// metadata searches only on explicitly selected, enabled connectors.
    /// Never starts stopped managed services, resolves audio, or writes data.
    /// Cancellation is checked between blocking provider calls; an in-flight
    /// provider call obeys its own timeout and Internet permission lease.
    pub fn preview_playlist_import_matches(
        &self,
        entries: &[PlaylistImportEntry],
        provider_ids: &[String],
        cancel: &AtomicBool,
    ) -> CoreResult<PlaylistMatchPreview> {
        if entries.len() > MAX_IMPORT_ENTRIES || provider_ids.len() > MAX_REMOTE_PROVIDERS {
            return Err(CoreError::InvalidArgument(
                "Playlist matching budget exceeded".into(),
            ));
        }
        for provider in provider_ids {
            validate_plugin_id(provider)?;
        }
        let mut preview = PlaylistMatchPreview {
            offline: !self.settings.internet().enabled(),
            ..Default::default()
        };
        if cancel.load(Ordering::Acquire) {
            preview.cancelled = true;
            return Ok(preview);
        }

        let mut local_index: HashMap<String, Vec<PlaylistMatchCandidate>> = HashMap::new();
        for track in self.db.get_tracks(None).map_err(CoreError::from)? {
            if cancel.load(Ordering::Acquire) {
                preview.cancelled = true;
                return Ok(preview);
            }
            if let Some(candidate) = local_candidate(track) {
                let key = title_identity(&candidate.title, None).title;
                if !key.is_empty() {
                    let bucket = local_index.entry(key).or_default();
                    if bucket.len() <= MAX_LOCAL_CANDIDATES {
                        bucket.push(candidate);
                    }
                }
            }
        }

        let epoch = self.artist_source_epoch();
        let lease = (!provider_ids.is_empty())
            .then(|| self.settings.internet().lease().ok())
            .flatten();
        let mut providers = Vec::new();
        if lease.is_some() {
            let installed = self.list_plugins()?;
            for id in provider_ids {
                if !providers.contains(id)
                    && installed.iter().any(|info| {
                        info.manifest.id == *id
                            && info.enabled
                            && !self.effective_session_only(&info.manifest)
                            && info
                                .manifest
                                .capabilities
                                .contains(&PluginCapability::Search)
                            && info
                                .manifest
                                .capabilities
                                .contains(&PluginCapability::Stream)
                    })
                {
                    providers.push(id.clone());
                }
            }
        }
        let permission_current = || {
            lease.as_ref().is_some_and(|lease| lease.check().is_ok())
                && self.artist_source_epoch_current(epoch)
        };
        let mut local_rows = Vec::new();
        // Metadata reuse is scoped to this preview, its exact provider/query
        // and original Internet lease. Each occurrence is still ranked alone.
        let mut remote_cache: HashMap<(String, String), PreviewSearchResult> = HashMap::new();
        let mut remote_cache_bytes = 0usize;
        for entry in entries {
            if cancel.load(Ordering::Acquire) {
                preview.cancelled = true;
                break;
            }
            let key = title_identity(&entry.title, entry.version.as_deref()).title;
            let local = local_index.get(&key).map(Vec::as_slice).unwrap_or_default();
            let truncated = local.len() > MAX_LOCAL_CANDIDATES;
            let local_ranked = rank(entry, local.iter().take(MAX_LOCAL_CANDIDATES));
            let local_high = local_ranked
                .iter()
                .any(|item| item.evidence.high_metadata_confidence || item.evidence.exact_eligible);
            let mut local_row = classify(entry, local_ranked, truncated, false);
            local_row.remote_candidates_partial = !provider_ids.is_empty() && !local_high;
            let mut row = local_row.clone();
            if !local_high && !providers.is_empty() && permission_current() {
                let mut remote = Vec::new();
                let mut partial =
                    providers.len() != provider_ids.iter().collect::<HashSet<_>>().len();
                if let Some(query) = search_query(entry) {
                    for id in &providers {
                        if cancel.load(Ordering::Acquire) || !permission_current() {
                            partial = true;
                            break;
                        }
                        let cache_key = (id.clone(), query.clone());
                        if let Some(cached) = remote_cache.get(&cache_key) {
                            preview.remote_cache_hits += 1;
                            partial |= cached.partial;
                            remote.extend(cached.candidates.iter().cloned());
                            continue;
                        }
                        if preview.remote_attempts >= MAX_REMOTE_QUERIES {
                            preview.remote_budget_exhausted = true;
                            partial = true;
                            // Other selected providers may still have a hit.
                            continue;
                        }
                        preview.remote_attempts += 1;
                        // No capability escalation, auto-start, download or
                        // playback. Recheck Stream and Search for each call.
                        let provider = self
                            .authorize_operation(id, PluginCapability::Stream, false)
                            .and_then(|stream| {
                                if self.effective_session_only(&stream.manifest) {
                                    return Err(CoreError::Conflict(
                                        "Session-only provider".into(),
                                    ));
                                }
                                self.authorize_operation(id, PluginCapability::Search, false)
                            })
                            .and_then(|search| search.into_provider());
                        let Ok(provider) = provider else {
                            preview.remote_failures += 1;
                            partial = true;
                            continue;
                        };
                        preview.remote_queries += 1;
                        match provider.search(&query, "track", 1) {
                            Ok(result) => {
                                if cancel.load(Ordering::Acquire) || !permission_current() {
                                    partial = true;
                                    break;
                                }
                                let source_partial = result.next_page.is_some()
                                    || result.items.len() > MAX_REMOTE_CANDIDATES;
                                partial |= source_partial;
                                let candidates: Vec<_> = result
                                    .items
                                    .into_iter()
                                    .take(MAX_REMOTE_CANDIDATES)
                                    .filter_map(|item| match item {
                                        PluginSearchItem::Track(track) => {
                                            remote_candidate(id, track)
                                        }
                                        _ => None,
                                    })
                                    .collect();
                                let bytes = candidates.iter().fold(
                                    cache_key.0.len().saturating_add(cache_key.1.len()),
                                    |total, candidate| {
                                        total.saturating_add(candidate_metadata_bytes(candidate))
                                    },
                                );
                                if remote_cache_bytes.saturating_add(bytes)
                                    <= MAX_REMOTE_CACHE_BYTES
                                {
                                    remote_cache_bytes += bytes;
                                    remote_cache.insert(
                                        cache_key,
                                        PreviewSearchResult {
                                            candidates: candidates.clone(),
                                            partial: source_partial,
                                        },
                                    );
                                }
                                remote.extend(candidates);
                            }
                            Err(_) => {
                                preview.remote_failures += 1;
                                partial = true;
                            }
                        }
                    }
                } else {
                    partial = true;
                }
                if !cancel.load(Ordering::Acquire) && permission_current() {
                    row = match_playlist_entry(
                        entry,
                        &local[..local.len().min(MAX_LOCAL_CANDIDATES)],
                        &remote,
                    );
                    row.remote_candidates_partial = partial;
                    row.local_candidates_truncated = truncated;
                    if truncated && row.selected.is_some() {
                        row.kind = PlaylistMatchKind::ProbableMatch;
                        row.selected = None;
                    }
                }
            }
            local_rows.push(local_row);
            preview.rows.push(row);
        }
        preview.cancelled |= cancel.load(Ordering::Acquire);
        preview.permission_changed = lease.is_some() && !permission_current();
        preview.offline = !self.settings.internet().enabled();
        if preview.permission_changed || preview.cancelled {
            // Never publish provider results from a revoked/cancelled
            // preview; completed local proposals remain available.
            preview.rows = local_rows;
        }
        Ok(preview)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn entry(title: &str, artists: &[&str]) -> PlaylistImportEntry {
        PlaylistImportEntry {
            position: 2,
            title: title.into(),
            artists: artists.iter().map(|s| s.to_string()).collect(),
            album: Some("Fixture album".into()),
            duration_ms: Some(180_000),
            isrc: None,
            version: None,
            provenance: PlaylistProvenance::Csv,
        }
    }
    fn candidate(
        source: PlaylistMatchSource,
        title: &str,
        artists: &[&str],
    ) -> PlaylistMatchCandidate {
        PlaylistMatchCandidate {
            source,
            title: title.into(),
            artists: artists.iter().map(|s| s.to_string()).collect(),
            album: Some("Fixture album".into()),
            duration_ms: Some(180_000),
            isrc: None,
            version: None,
        }
    }
    fn local(id: i64, title: &str, artists: &[&str]) -> PlaylistMatchCandidate {
        candidate(PlaylistMatchSource::Local { track_id: id }, title, artists)
    }
    fn remote(id: &str, title: &str, artists: &[&str]) -> PlaylistMatchCandidate {
        candidate(
            PlaylistMatchSource::Remote {
                plugin_id: "fixture".into(),
                remote_id: id.into(),
            },
            title,
            artists,
        )
    }
    #[test]
    fn local_path_guard_rejects_uri_like_rows_and_accepts_native_absolute_paths() {
        for path in [
            r"C:\Music\fixture.flac",
            "C:/Music/fixture.flac",
            "/home/music/fixture.flac",
            "/tmp/song:version.flac",
            r"\\server\share\fixture.flac",
            r"\\?\C:\Music\fixture.flac",
            r"\\?\UNC\server\share\fixture.flac",
        ] {
            assert!(
                local_candidate(Track {
                    id: 1,
                    path: path.into(),
                    ..Default::default()
                })
                .is_some(),
                "{path}"
            );
        }
        for path in [
            "",
            "relative.flac",
            "C:relative.flac",
            "plugin://",
            "plugin://broken",
            "plugin://fixture/id",
            "https://example.test/track",
            "http://example.test/track",
            "file:///tmp/song",
            "spotify:track:id",
            "x://example.test/track",
            "//example.test/track",
            r"\\.\PIPE\fixture",
            r"\\?\GLOBALROOT\fixture",
            "/",
        ] {
            assert!(
                local_candidate(Track {
                    id: 1,
                    path: path.into(),
                    ..Default::default()
                })
                .is_none(),
                "{path}"
            );
        }
    }

    #[test]
    fn exact_local_first_and_no_artist_only_or_title_only_identity() {
        let e = entry("Fictitious melody", &["Mérida", "Guest"]);
        let l = local(1, "Fictitious melody", &["Merida", "Guest"]);
        let r = remote("R", "Fictitious melody", &["Merida", "Guest"]);
        let row = match_playlist_entry(&e, &[l], &[r]);
        assert_eq!(row.kind, PlaylistMatchKind::ProbableMatch);
        assert_eq!(row.selected, None);
        assert_eq!(
            row.alternatives[0].candidate.source,
            PlaylistMatchSource::Local { track_id: 1 }
        );
        assert!(row.alternatives[0].evidence.high_metadata_confidence);
        assert_eq!(row.position, 2);
        assert_eq!(row.provenance, PlaylistProvenance::Csv);
        assert_eq!(
            match_playlist_entry(
                &e,
                &[local(2, "Different title", &["Merida", "Guest"])],
                &[]
            )
            .kind,
            PlaylistMatchKind::Unmatched
        );
        assert_eq!(
            match_playlist_entry(&e, &[local(2, "Fictitious melody", &["Other"])], &[]).kind,
            PlaylistMatchKind::Unmatched
        );
    }
    #[test]
    fn unicode_features_and_script_sensitive_credit_evidence() {
        let input = entry("Canción de prueba (feat. Invitáda)", &["Mérida\u{2060}"]);
        let candidate = local(1, "Cancion de prueba", &["Merida ft. Invitada"]);
        let evidence = score_playlist_candidate(&input, &candidate);
        assert!(evidence.high_metadata_confidence);
        assert!(!evidence.exact_eligible);
        assert!(evidence.reasons.contains(&PlaylistMatchReason::ExactTitle));
        assert!(evidence
            .reasons
            .contains(&PlaylistMatchReason::ExactArtistCredits));

        let input = entry("Canción de prueba FEAT. Invitada", &["Mérida"]);
        assert!(score_playlist_candidate(&input, &candidate).high_metadata_confidence);
        let input = entry("Fictitious title", &["Artist featuring Guest"]);
        assert!(
            score_playlist_candidate(&input, &local(1, "Fictitious title", &["Artist", "Guest"]))
                .high_metadata_confidence
        );

        let cjk = entry("テストの曲（ＬＩＶＥ）", &["架空歌手"]);
        let same = local(2, "テストの曲 [Live]", &["架空歌手"]);
        assert!(score_playlist_candidate(&cjk, &same).high_metadata_confidence);
        let studio = local(2, "テストの曲", &["架空歌手"]);
        assert!(score_playlist_candidate(&cjk, &studio)
            .reasons
            .contains(&PlaylistMatchReason::VersionConflict));
        assert!(
            !score_playlist_candidate(&cjk, &local(2, "テストの曲 [Live]", &["別の歌手"]))
                .high_metadata_confidence
        );

        let cyrillic = entry("ПЕСНЯ", &["ИСПОЛНИТЕЛЬ"]);
        assert!(
            score_playlist_candidate(&cyrillic, &local(3, "песня", &["исполнитель"]))
                .high_metadata_confidence
        );
        // A Latin lookalike is not a Cyrillic letter.
        let confusable = local(3, "ПECНЯ", &["исполнитель"]);
        assert!(!score_playlist_candidate(&cyrillic, &confusable).high_metadata_confidence);

        for (joined, split) in [
            ("A & B", vec!["A", "B"]),
            ("AC/DC", vec!["AC", "DC"]),
            ("Name, Other", vec!["Name", "Other"]),
            ("Name/feat/Other", vec!["Name", "Other"]),
        ] {
            assert!(
                !score_playlist_candidate(
                    &entry("Fixture", &[joined]),
                    &local(4, "Fixture", &split)
                )
                .high_metadata_confidence
            );
        }
        let lead = entry("Fixture", &["A feat. B"]);
        let swapped = score_playlist_candidate(&lead, &local(5, "Fixture", &["B", "A"]));
        assert!(swapped
            .reasons
            .contains(&PlaylistMatchReason::DifferentLeadArtist));
        assert!(!swapped.high_metadata_confidence);
        let feature_only = entry("Fixture (feat. Guest)", &[]);
        assert!(
            !score_playlist_candidate(&feature_only, &local(5, "Fixture", &["Guest"]))
                .high_metadata_confidence
        );
        assert_eq!(title_identity("Feat. Forever", None).title, "feat forever");
        assert_eq!(title_identity("Live Forever", None).title, "live forever");
    }

    #[test]
    fn explicit_version_qualifiers_and_short_duration_conflict_block_isrc_certification() {
        let mut input = entry("Fixture", &["Artist feat. Guest"]);
        input.isrc = Some("USABC2412345".into());
        let mut candidate = local(1, "Fixture", &["Artist", "Guest"]);
        candidate.isrc = input.isrc.clone();
        assert!(score_playlist_candidate(&input, &candidate).exact_eligible);

        for variant in [
            "Fixture（Live）",
            "Fixture【Remix】",
            "Fixture［Acoustic］",
            "Fixture (Cover)",
            "Fixture (Karaoke)",
            "Fixture (Sped-up)",
            "Fixture (Slowed+Reverb)",
            "Fixture (Instrumental)",
            "Fixture — Live at Test Hall",
            "Fixture (Remastered 2024)",
        ] {
            candidate.title = variant.into();
            let evidence = score_playlist_candidate(&input, &candidate);
            assert!(
                evidence
                    .reasons
                    .contains(&PlaylistMatchReason::VersionConflict),
                "{variant}"
            );
            assert!(!evidence.exact_eligible, "{variant}");
            assert!(evidence.score <= 0.65);
        }
        assert_eq!(
            title_identity("Fixture (Slowed+Reverb)", None).versions,
            title_identity("Fixture [Slowed + Reverb]", None).versions
        );
        candidate.title = "Fixture".into();
        input.duration_ms = Some(1_000);
        candidate.duration_ms = Some(5_000);
        let evidence = score_playlist_candidate(&input, &candidate);
        assert!(evidence
            .reasons
            .contains(&PlaylistMatchReason::ConflictingDuration));
        assert!(!evidence.exact_eligible);
        candidate.duration_ms = Some(1_050);
        assert!(score_playlist_candidate(&input, &candidate).exact_eligible);

        input.duration_ms = Some(180_000);
        candidate.duration_ms = Some(181_500);
        assert!(score_playlist_candidate(&input, &candidate)
            .reasons
            .contains(&PlaylistMatchReason::CloseDuration));
        candidate.duration_ms = Some(184_000);
        assert!(score_playlist_candidate(&input, &candidate)
            .reasons
            .contains(&PlaylistMatchReason::SimilarDuration));
        candidate.artists = vec!["Artist".into(), "Other Guest".into()];
        let conflict = score_playlist_candidate(&input, &candidate);
        assert!(conflict
            .reasons
            .contains(&PlaylistMatchReason::ConflictingIdentity));
        assert!(!conflict.exact_eligible);
    }

    #[test]
    fn serialized_preview_retains_occurrence_provenance_and_evidence_without_local_path() {
        use super::super::playlist_import_parse::PlaylistSourceProvider;
        let mut input = entry("Fixture", &["Artist"]);
        input.position = 7;
        input.provenance = PlaylistProvenance::PublicUrl {
            provider: PlaylistSourceProvider::Spotify,
            remote_id: "FixturePublicId".into(),
        };
        let candidate = local_candidate(Track {
            id: 9,
            path: "/private/synthetic-only-fixture.flac".into(),
            title: "Fixture".into(),
            artists: vec!["Artist".into()],
            album_title: "Fixture album".into(),
            duration_ms: 180_000,
            ..Default::default()
        })
        .unwrap();
        let row = match_playlist_entry(&input, &[candidate], &[]);
        let preview = PlaylistMatchPreview {
            rows: vec![row],
            ..Default::default()
        };
        let json = serde_json::to_value(&preview).unwrap();
        let row = &json["rows"][0];
        assert_eq!(row["position"], 7);
        assert_eq!(
            row["provenance"],
            serde_json::json!({
                "kind": "publicUrl", "provider": "spotify", "remoteId": "FixturePublicId"
            })
        );
        assert_eq!(row["kind"], "probableMatch");
        assert!(row["selected"].is_null());
        let candidate = &row["alternatives"][0];
        assert_eq!(
            candidate["candidate"]["source"],
            serde_json::json!({"kind":"local", "trackId":9})
        );
        assert!(candidate["evidence"]["reasons"]
            .as_array()
            .unwrap()
            .contains(&serde_json::json!("exactTitle")));
        assert_eq!(candidate["evidence"]["highMetadataConfidence"], true);
        assert_eq!(candidate["evidence"]["exactEligible"], false);
        let text = json.to_string();
        assert!(!text.contains("synthetic-only-fixture.flac"));
        assert!(!text.contains("\"path\""));
        assert!(!text.contains("\"token\""));
    }

    #[test]
    fn isrc_validity_priority_and_conflicts() {
        let mut e = entry("Fixture title", &["Artist"]);
        e.isrc = Some("US-ABC-24-12345".into());
        let mut l = local(1, "Fixture title", &["Artist"]);
        let mut r = remote("id", "Fixture title", &["Artist"]);
        r.isrc = Some("usabc2412345".into());
        assert_eq!(
            match_playlist_entry(&e, &[l.clone()], &[r.clone()]).kind,
            PlaylistMatchKind::ExactRemote
        );
        l.isrc = Some("USABC2412345".into());
        assert_eq!(
            match_playlist_entry(&e, &[l.clone()], &[r.clone()]).kind,
            PlaylistMatchKind::ExactLocal
        );
        l.isrc = Some("USABC2412346".into());
        assert!(score_playlist_candidate(&e, &l)
            .reasons
            .contains(&PlaylistMatchReason::DifferentIsrc));
        r.title = "Fixture title (Live)".into();
        assert!(!score_playlist_candidate(&e, &r).exact_eligible);
        assert!(normalized_isrc(Some("US ABC 24 12345")).is_none());
        assert!(normalized_isrc(Some("12ABC2412345")).is_none());
        assert!(normalized_isrc(Some("USABC24ABCDE")).is_none());
    }
    #[test]
    fn versions_duration_and_partial_credits_never_auto_match() {
        let e = entry("Fixture title", &["Artist", "Guest"]);
        for version in [
            "Live",
            "Remix",
            "Acoustic",
            "Cover",
            "Karaoke",
            "Sped Up",
            "Slowed",
            "Instrumental",
        ] {
            let item = local(
                1,
                &format!("Fixture title ({version})"),
                &["Artist", "Guest"],
            );
            let evidence = score_playlist_candidate(&e, &item);
            assert!(evidence
                .reasons
                .contains(&PlaylistMatchReason::VersionConflict));
            assert!(!evidence.exact_eligible);
            assert!(evidence.score <= 0.65);
        }
        let mut item = local(1, "Fixture title", &["Artist", "Guest"]);
        item.duration_ms = Some(240_000);
        assert!(!score_playlist_candidate(&e, &item).exact_eligible);
        let item = local(1, "Fixture title", &["Artist"]);
        assert_eq!(
            match_playlist_entry(&e, &[item], &[]).kind,
            PlaylistMatchKind::ProbableMatch
        );
        assert_eq!(title_identity("Live Forever", None).title, "live forever");
        assert_ne!(
            title_identity("Fixture (Live at Hall A)", None),
            title_identity("Fixture (Live at Hall B)", None)
        );
    }
    #[test]
    fn ambiguous_duplicates_no_silent_selection_and_remote_identity_remains_opaque() {
        let mut e = entry("Fixture", &["Artist"]);
        let row = match_playlist_entry(
            &e,
            &[
                local(1, "Fixture", &["Artist"]),
                local(2, "Fixture", &["Artist"]),
            ],
            &[],
        );
        assert_eq!(row.kind, PlaylistMatchKind::ProbableMatch);
        assert_eq!(row.selected, None);
        e.isrc = Some("USABC2412345".into());
        let mut r = remote("CaseSensitive", "Fixture", &["Artist"]);
        r.isrc = e.isrc.clone();
        let duplicate = r.clone();
        let row = match_playlist_entry(&e, &[], &[r, duplicate]);
        assert_eq!(row.kind, PlaylistMatchKind::ExactRemote);
        assert_eq!(
            row.selected,
            Some(PlaylistMatchSource::Remote {
                plugin_id: "fixture".into(),
                remote_id: "CaseSensitive".into()
            })
        );
        assert_eq!(row.alternatives.len(), 1);

        let mut first = local(1, "Fixture", &["Artist"]);
        let mut second = local(2, "Fixture", &["Artist"]);
        first.isrc = e.isrc.clone();
        second.isrc = e.isrc.clone();
        let ambiguous = match_playlist_entry(&e, &[first, second], &[]);
        assert_eq!(ambiguous.kind, PlaylistMatchKind::ProbableMatch);
        assert_eq!(ambiguous.selected, None);

        let mut first = remote("SharedOpaqueId", "Fixture", &["Artist"]);
        first.isrc = e.isrc.clone();
        let mut second = first.clone();
        second.source = PlaylistMatchSource::Remote {
            plugin_id: "different-provider".into(),
            remote_id: "SharedOpaqueId".into(),
        };
        let cross_provider = match_playlist_entry(&e, &[], &[first, second]);
        assert_eq!(cross_provider.alternatives.len(), 2);
        assert_eq!(cross_provider.kind, PlaylistMatchKind::ProbableMatch);
        assert_eq!(cross_provider.selected, None);
    }
}
