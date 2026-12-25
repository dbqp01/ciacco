//! Synced lyrics lookup: local sidecars, embedded tags and LRCLIB.

mod local_job;
mod resolution;
mod sidecar;
mod timed;
#[cfg(test)]
mod timed_tests;
mod versions;

pub use local_job::{
    cancel_local_lyrics_alignment, local_lyrics_alignment_job, queue_local_lyrics_alignment,
    run_local_lyrics_alignment, run_local_lyrics_generation_proposal, LocalLyricsAlignRequest,
    LocalLyricsAlignTicket,
};
pub use resolution::{
    resolve_integrations_lyrics, resolve_lyrics, resolve_lyrics_with_backend, LyricsBackend,
    LyricsBackendError, LyricsBackendFuture, LyricsBackendRequest, LyricsBackendResponse,
    LyricsIntent, LyricsPolicy, LyricsRequestToken, LyricsRequestTracker, LyricsResolution,
    LyricsRestriction, LyricsTrackIdentity,
};
pub use versions::{
    apply_lyrics_version, ensure_audio_hash_for_track, previous_lyrics_available,
    restore_lyrics_sidecar_needs_confirmation, restore_lyrics_sidecar_preflight,
    restore_lyrics_version, restore_lyrics_version_confirmed, restore_lyrics_version_explicit,
    save_lyrics_version, save_remote_lyrics_version, LyricsVersionError, LyricsVersionSource,
    RestoreLyricsConsentError, RestoreLyricsOptions, RestoreLyricsSidecarAction,
    RestoreLyricsSidecarConsent, RestoreLyricsSidecarOrigin, RestoreLyricsSidecarPreflight,
    RestoreLyricsSidecarRelation, RestoreLyricsSidecarReport, RestoreLyricsSidecarRequirement,
    RestoredLyricsVersion, SavedLyricsVersion,
};

use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

use lofty::config::ParseOptions;
use lofty::prelude::*;
use lofty::probe::Probe;
use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::db::{Database, StoredLyrics};
use crate::integrations::{json_body, IntegrationsResult, LRCLIB_BASE_URL};
use crate::models::{LyricWord, LyricsCandidate, LyricsLine, LyricsResult, LyricsSource, Track};

/// Required `Lrclib-Client` header value.
pub const LRCLIB_CLIENT_HEADER: &str = concat!(
    "Ciacco/",
    env!("CARGO_PKG_VERSION"),
    " (https://github.com/dbqp01)"
);

/// HTTP timeout for LRCLIB requests.
const LRCLIB_TIMEOUT: Duration = Duration::from_secs(4);

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LrclibResponse {
    #[serde(default)]
    has_word_sync: Option<bool>,
    #[serde(default)]
    lyricsfile: Option<String>,
    #[serde(default)]
    track_name: Option<String>,
    #[serde(default)]
    artist_name: Option<String>,
    #[serde(default)]
    album_name: Option<String>,
    #[serde(default)]
    instrumental: bool,
    #[serde(default)]
    synced_lyrics: Option<String>,
    #[serde(default)]
    plain_lyrics: Option<String>,
    #[serde(default)]
    duration: Option<f64>,
}

/// Compute the local sidecar `.lrc` path for an audio track (`<track_without_ext>.lrc`).
pub fn lrc_path_for_track(track_path: &str) -> Option<PathBuf> {
    let trimmed = track_path.trim();
    if trimmed.is_empty() {
        return None;
    }
    let path = Path::new(trimmed);
    path.file_name()?;
    Some(path.with_extension("lrc"))
}

/// Cap local sidecars at the same size as remote lyrics responses: a corrupt or
/// planted multi-hundred-MB `.lrc` must not be read into memory on every track load.
pub(crate) const MAX_LRC_BYTES: u64 = 2 * 1024 * 1024;

/// Read a `.lrc` sidecar as text: honor a UTF-16 LE/BE BOM (Windows Notepad),
/// otherwise decode as UTF-8 lossily so legacy encodings still yield text.
fn read_lrc_file(path: &Path) -> Option<String> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MAX_LRC_BYTES {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    if bytes.len() as u64 > MAX_LRC_BYTES {
        return None;
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        let units: Vec<u16> = rest
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes(*pair))
            .collect();
        return Some(String::from_utf16_lossy(&units));
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        let units: Vec<u16> = rest
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_be_bytes(*pair))
            .collect();
        return Some(String::from_utf16_lossy(&units));
    }
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

/// Read lyrics embedded in the track's tags (`ItemKey::Lyrics`), if any.
fn read_embedded_lyrics(track_path: &str) -> Option<String> {
    let parse_opts = ParseOptions::new()
        .read_properties(false)
        .read_cover_art(false);
    let tagged_file = Probe::open(track_path)
        .ok()?
        .options(parse_opts)
        .read()
        .ok()?;
    let tag = tagged_file
        .primary_tag()
        .or_else(|| tagged_file.first_tag())?;
    tag.get_string(&ItemKey::Lyrics)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

/// Parse LRC content containing `[mm:ss.xx]` (or `[mm:ss.xxx]` / `[mm:ss]`) timestamps
/// into a sorted `Vec<LyricsLine>`.
///
/// Supports multiple timestamps per line (e.g. `[00:12.00][01:02.50]Chorus`),
/// optional `[offset:ms]` metadata tags, and A2-style `<mm:ss.xx>` word timings
/// (e.g. `[00:12.00]<00:12.00>Hello <00:12.40>world`) for karaoke.
pub fn parse_lrc(content: &str) -> Vec<LyricsLine> {
    let cleaned = content.strip_prefix('\u{feff}').unwrap_or(content);
    let mut offset_ms: i64 = 0;
    let mut parsed: Vec<LyricsLine> = Vec::new();
    let mut expanded_bytes = 0usize;

    for raw_line in cleaned.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }

        if let Some(rest) = line
            .strip_prefix("[offset:")
            .and_then(|s| s.strip_suffix(']'))
        {
            if let Ok(val) = rest.trim().parse::<i64>() {
                offset_ms = val;
            }
            continue;
        }

        let mut cursor = line;
        let mut timestamps: Vec<u64> = Vec::new();

        while cursor.starts_with('[') {
            if let Some(close_idx) = cursor.find(']') {
                let tag = &cursor[1..close_idx];
                if let Some(ts_ms) = parse_lrc_timestamp(tag) {
                    timestamps.push(ts_ms);
                    cursor = &cursor[close_idx + 1..];
                    continue;
                }
            }
            break;
        }

        if timestamps.is_empty() {
            continue;
        }

        // A single long line with thousands of repeated timestamps otherwise
        // multiplies into gigabytes even under the input size cap.
        expanded_bytes =
            expanded_bytes.saturating_add(cursor.len().saturating_mul(timestamps.len()));
        if expanded_bytes > MAX_LRC_BYTES as usize || parsed.len() + timestamps.len() > 16_384 {
            return Vec::new();
        }
        let (text, words) = parse_line_words(cursor);
        let first_ts = timestamps[0] as i64;
        for ts in timestamps {
            let shift = ts as i64 - first_ts;
            let adjusted = (ts as i64).saturating_sub(offset_ms).max(0) as u64;
            parsed.push(LyricsLine {
                time_ms: adjusted,
                text: text.clone(),
                words: words
                    .iter()
                    .map(|word| LyricWord {
                        time_ms: (word.time_ms as i64)
                            .saturating_add(shift)
                            .saturating_sub(offset_ms)
                            .max(0) as u64,
                        end_ms: word.end_ms.map(|end| {
                            (end as i64)
                                .saturating_add(shift)
                                .saturating_sub(offset_ms)
                                .max(0) as u64
                        }),
                        end_inferred: word.end_inferred,
                        text: word.text.clone(),
                        synthetic: false,
                    })
                    .collect(),
            });
        }
    }

    parsed.sort_by_key(|l| l.time_ms);
    synthesize_word_timings(&mut parsed);
    parsed
}

const MAX_LINE_SPAN_MS: u64 = 10_000;
const LAST_LINE_SPAN_MS: u64 = 4_000;

fn synthesize_word_timings(lines: &mut [LyricsLine]) {
    for i in 0..lines.len() {
        if !lines[i].words.is_empty() {
            continue;
        }
        let text = lines[i].text.trim();
        if text.is_empty() || text.chars().all(|c| c == '♪' || c.is_whitespace()) {
            continue;
        }
        let tokens = tokenize_line(text);
        if tokens.len() < 2 {
            continue;
        }
        let start = lines[i].time_ms;
        let end = lines[i + 1..]
            .iter()
            .find(|line| line.time_ms > start)
            .map(|line| line.time_ms)
            .unwrap_or(start.saturating_add(LAST_LINE_SPAN_MS));
        let span = end.saturating_sub(start).min(MAX_LINE_SPAN_MS);
        if span == 0 {
            continue;
        }

        let weights: Vec<u64> = tokens
            .iter()
            .map(|token| token.chars().count().max(1) as u64)
            .collect();
        let total: u64 = weights.iter().sum();
        let mut cumulative = 0u64;
        let mut words: Vec<LyricWord> = tokens
            .into_iter()
            .zip(weights)
            .map(|(token, weight)| {
                let t = start + span.saturating_mul(cumulative) / total;
                cumulative += weight;
                LyricWord {
                    time_ms: t.min(start.saturating_add(span).saturating_sub(1)),
                    end_ms: None,
                    end_inferred: true,
                    text: token,
                    synthetic: true,
                }
            })
            .collect();
        for index in 0..words.len().saturating_sub(1) {
            let next_start = words[index + 1].time_ms;
            words[index].end_ms = Some(next_start);
        }
        lines[i].words = words;
    }
}

fn is_cjk(c: char) -> bool {
    matches!(
        c as u32,
        0x3040..=0x30FF
            | 0x3400..=0x4DBF
            | 0x4E00..=0x9FFF
            | 0xF900..=0xFAFF
            | 0x20000..=0x2FA1F
    )
}

fn is_cjk_punctuation(c: char) -> bool {
    matches!(c as u32, 0x3000..=0x303F | 0xFF01..=0xFF65)
}

fn tokenize_line(text: &str) -> Vec<String> {
    let mut tokens: Vec<String> = Vec::new();
    let mut current = String::new();
    for c in text.chars() {
        if c.is_whitespace() {
            if !current.is_empty() {
                tokens.push(std::mem::take(&mut current));
            }
        } else if is_cjk(c) {
            if !current.is_empty() {
                tokens.push(std::mem::take(&mut current));
            }
            tokens.push(c.to_string());
        } else if is_cjk_punctuation(c) {
            if let Some(last) = tokens.last_mut() {
                last.push(c);
            } else {
                current.push(c);
            }
        } else {
            current.push(c);
        }
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    tokens
}

pub fn lrc_has_word_timings(content: &str) -> bool {
    let cleaned = content.strip_prefix('\u{feff}').unwrap_or(content);
    cleaned.lines().any(|raw| {
        let mut cursor = raw.trim();
        while let Some(rest) = cursor.strip_prefix('[') {
            let Some((tag, tail)) = rest.split_once(']') else {
                break;
            };
            if parse_lrc_timestamp(tag).is_none() {
                break;
            }
            cursor = tail.trim_start();
        }
        leading_word_tag(cursor).is_some() && !parse_line_words(cursor).1.is_empty()
    })
}

/// Stable, collision-free app-private key for lyrics that belong to a
/// `plugin://` queue row rather than an indexed local file.
pub fn remote_lyrics_key(track_path: &str) -> String {
    let digest = Sha256::digest(track_path.as_bytes());
    let mut key = String::with_capacity(7 + digest.len() * 2);
    key.push_str("plugin:");
    for byte in digest {
        use std::fmt::Write;
        let _ = write!(&mut key, "{byte:02x}");
    }
    key
}

pub fn lyrics_result_from_content(lrc: &str, source: &str) -> Option<LyricsResult> {
    let parsed_source = match source {
        "lrclib" => LyricsSource::Lrclib,
        "plugin" => LyricsSource::Plugin,
        _ => LyricsSource::Lrc,
    };
    let lines = parse_lrc(lrc);
    if lines.is_empty() {
        let text = lrc.trim();
        if text.is_empty() {
            return None;
        }
        return Some(LyricsResult {
            source: parsed_source,
            text: text.to_string(),
            is_synced: false,
            lines: Vec::new(),
            saved_lrc_path: None,
            has_word_timing: false,
            alignment_quality: None,
            created_lyrics: source == "ciacco",
            used_plan: None,
            raw_lrc: Some(lrc.to_string()),
        });
    }
    let text = lines
        .iter()
        .map(|line| line.text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    Some(LyricsResult {
        source: parsed_source,
        text,
        is_synced: true,
        lines,
        saved_lrc_path: None,
        has_word_timing: lrc_has_word_timings(lrc),
        alignment_quality: None,
        created_lyrics: source == "ciacco",
        used_plan: None,
        raw_lrc: Some(lrc.to_string()),
    })
}

fn stored_lyrics_result(stored: &StoredLyrics) -> Option<LyricsResult> {
    lyrics_result_from_content(&stored.lrc, &stored.source)
}

pub fn load_remote_lyrics(db: &Database, track_path: &str) -> Option<LyricsResult> {
    let stored = db
        .get_app_lyrics(&remote_lyrics_key(track_path))
        .ok()
        .flatten()?;
    stored_lyrics_result(&stored)
}

pub fn save_remote_lyrics(
    db: &Database,
    track_path: &str,
    lrc: &str,
    source: &str,
) -> Result<LyricsResult, String> {
    if !track_path.starts_with("plugin://") {
        return Err("La pista remota no es válida".into());
    }
    if lrc.trim().is_empty() || lrc.len() as u64 > MAX_LRC_BYTES {
        return Err("La letra necesita contenido y no puede superar 2 MiB".into());
    }
    let source = match source {
        "lrclib" | "ciacco" | "manual" | "plugin" => source,
        _ => "manual",
    };
    let key = remote_lyrics_key(track_path);
    db.save_app_lyrics(&key, track_path, lrc, source)
        .map_err(|error| error.to_string())?;
    lyrics_result_from_content(lrc, source)
        .ok_or_else(|| "La letra guardada está vacía".to_string())
}

pub fn delete_remote_lyrics(db: &Database, track_path: &str) -> Result<(), String> {
    db.delete_app_lyrics(&remote_lyrics_key(track_path))
        .map_err(|error| error.to_string())
}

fn format_lrc_time(ms: u64) -> String {
    let centis = (ms + 5) / 10;
    format!(
        "{:02}:{:02}.{:02}",
        centis / 6000,
        (centis / 100) % 60,
        centis % 100
    )
}

/// Serialize aligned lyrics back to the interchange format so generated remote
/// lyrics keep their line and word timing without needing a local sidecar.
pub fn lyrics_result_to_lrc(result: &LyricsResult) -> Option<String> {
    if let Some(raw) = result
        .raw_lrc
        .as_deref()
        .filter(|raw| !raw.trim().is_empty())
    {
        return Some(raw.to_string());
    }
    if result.lines.is_empty() {
        let text = result.text.trim();
        return (!text.is_empty()).then(|| text.to_string());
    }
    let mut output = String::new();
    for line in &result.lines {
        let text = line.text.trim();
        if text.is_empty() && line.words.is_empty() {
            continue;
        }
        output.push('[');
        output.push_str(&format_lrc_time(line.time_ms));
        output.push(']');
        if line.words.is_empty() {
            output.push_str(text);
        } else {
            for (index, word) in line.words.iter().enumerate() {
                if index > 0 {
                    output.push(' ');
                }
                output.push('<');
                output.push_str(&format_lrc_time(word.time_ms));
                output.push('>');
                output.push_str(&word.text);
                if let Some(end_ms) = word.end_ms {
                    output.push('<');
                    output.push_str(&format_lrc_time(end_ms));
                    output.push('>');
                }
            }
        }
        output.push('\n');
    }
    (!output.trim().is_empty()).then_some(output)
}

fn parse_line_words(body: &str) -> (String, Vec<LyricWord>) {
    let body = body.trim();
    let Some((first_time, mut rest)) = leading_word_tag(body) else {
        return (body.to_string(), Vec::new());
    };

    let mut text = String::new();
    let mut words: Vec<LyricWord> = Vec::new();
    let mut pending = first_time;

    loop {
        let (chunk, next_tag) = split_at_word_tag(rest);
        text.push_str(chunk);
        let piece = chunk.trim();
        if piece.is_empty() {
            if let Some(last) = words
                .last_mut()
                .filter(|w| w.end_ms.is_none() && pending > w.time_ms)
            {
                last.end_ms = Some(pending);
            }
        } else {
            words.push(LyricWord {
                time_ms: pending,
                end_ms: None,
                end_inferred: false,
                text: piece.to_string(),
                synthetic: false,
            });
        }
        match next_tag {
            Some((time, remainder)) => {
                pending = time;
                rest = remainder;
            }
            None => break,
        }
    }

    for index in 0..words.len().saturating_sub(1) {
        let next_start = words[index + 1].time_ms;
        if words[index].end_ms.is_none() && next_start > words[index].time_ms {
            words[index].end_ms = Some(next_start);
            words[index].end_inferred = true;
        }
    }

    (text.trim().to_string(), words)
}

fn leading_word_tag(body: &str) -> Option<(u64, &str)> {
    let after = body.strip_prefix('<')?;
    let (tag, rest) = after.split_once('>')?;
    Some((parse_lrc_timestamp(tag)?, rest))
}

fn split_at_word_tag(text: &str) -> (&str, Option<(u64, &str)>) {
    let mut search_from = 0;
    while let Some(open_rel) = text[search_from..].find('<') {
        let open = search_from + open_rel;
        let Some(close_rel) = text[open..].find('>') else {
            break;
        };
        let close = open + close_rel;
        // Only the innermost '<' can open a valid timestamp. Avoid rescanning
        // the entire suffix for each stray '<' in a malformed remote line.
        let open = open + text[open..close].rfind('<').unwrap_or(0);
        if let Some(ts) = parse_lrc_timestamp(&text[open + 1..close]) {
            return (&text[..open], Some((ts, &text[close + 1..])));
        }
        search_from = close + 1;
    }
    (text, None)
}

fn parse_lrc_timestamp(tag: &str) -> Option<u64> {
    let (min_str, rest) = tag.trim().split_once(':')?;
    if min_str.is_empty() || !min_str.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let minutes: u64 = min_str.parse().ok()?;

    let (sec_str, frac_str) = if let Some((s, f)) = rest.split_once('.') {
        (s, Some(f))
    } else if let Some((s, f)) = rest.split_once(':') {
        (s, Some(f))
    } else {
        (rest, None)
    };

    if sec_str.is_empty() || !sec_str.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let seconds: u64 = sec_str.parse().ok()?;

    let millis: u64 = match frac_str {
        None | Some("") => 0,
        Some(f) => {
            if !f.chars().all(|c| c.is_ascii_digit()) {
                return None;
            }
            match f.len() {
                1 => f.parse::<u64>().ok()? * 100,
                2 => f.parse::<u64>().ok()? * 10,
                3 => f.parse::<u64>().ok()?,
                _ => f[..3].parse::<u64>().ok()?,
            }
        }
    };

    let ts = minutes
        .checked_mul(60_000)?
        .checked_add(seconds.checked_mul(1_000)?)?
        .checked_add(millis)?;
    if ts > i64::MAX as u64 {
        return None;
    }
    Some(ts)
}

const LRC_EDITOR: &str = "Ciacco";

fn lrc_metadata_value<'a>(content: &'a str, key: &str) -> Option<&'a str> {
    content.lines().find_map(|line| {
        let (tag_key, tag_value) = line.trim().strip_prefix('[')?.split_once(':')?;
        let tag_value = tag_value.strip_suffix(']')?.trim();
        tag_key.eq_ignore_ascii_case(key).then_some(tag_value)
    })
}

fn sidecar_matches_track(content: &str, title: &str, artist: &str) -> bool {
    let Some(editor) = lrc_metadata_value(content, "re") else {
        return true;
    };
    if !editor.eq_ignore_ascii_case(LRC_EDITOR) {
        return true;
    }
    let title_ok = title.is_empty()
        || lrc_metadata_value(content, "ti").is_none_or(|value| text_matches(title, value));
    let artist_ok = artist.is_empty()
        || lrc_metadata_value(content, "ar").is_none_or(|value| text_matches(artist, value));
    title_ok && artist_ok
}

fn lrc_tag_value(value: &str) -> String {
    value
        .chars()
        .map(|c| {
            if c == '\r' || c == '\n' || c == ']' {
                ' '
            } else {
                c
            }
        })
        .collect()
}

fn sidecar_contents(title: &str, artist: &str, synced: &str) -> String {
    format!(
        "[ti:{}]\n[ar:{}]\n[re:{}]\n{}",
        lrc_tag_value(title),
        lrc_tag_value(artist),
        LRC_EDITOR,
        synced
    )
}

fn is_ciacco_sidecar(content: &str) -> bool {
    lrc_metadata_value(content, "re").is_some_and(|value| value.eq_ignore_ascii_case(LRC_EDITOR))
}

fn sidecar_timing_collapsed(lines: &[LyricsLine]) -> bool {
    const STACK_TOLERANCE_MS: u64 = 20;
    lines.iter().any(|line| {
        let mut starts: Vec<u64> = line
            .words
            .iter()
            .filter(|word| !word.synthetic)
            .map(|word| word.time_ms)
            .collect();
        if starts.len() < 3 {
            return false;
        }
        starts.sort_unstable();
        starts
            .windows(3)
            .any(|run| run[2] - run[0] <= STACK_TOLERANCE_MS)
    })
}

fn read_app_lyrics(db: Option<&Database>, track: &Track) -> Option<LyricsResult> {
    let db = db?;
    let hash = db.get_audio_hash(track.id).ok().flatten()?;
    let stored = db.get_app_lyrics(&hash).ok().flatten()?;
    lyrics_result_from_content(&stored.lrc, &stored.source)
}

fn store_app_lyrics(db: Option<&Database>, track: &Track, lrc: &str, source: &str) -> bool {
    let Some(db) = db else {
        return false;
    };
    let Some(hash) = db.get_audio_hash(track.id).ok().flatten() else {
        return false;
    };
    if db.save_app_lyrics(&hash, &track.path, lrc, source).is_err() {
        return false;
    }
    let _ = db.set_has_lyrics(track.id, true);
    true
}

fn sidecar_replaceable(path: &Path) -> bool {
    match read_lrc_file(path) {
        Some(existing) => existing.trim().is_empty() || is_ciacco_sidecar(&existing),
        None => !path.exists(),
    }
}

/// True when a hand-edited sidecar would make an alignment result be discarded.
pub(crate) fn sidecar_blocks_generated_lrc(track: &Track) -> bool {
    lrc_path_for_track(&track.path)
        .filter(|path| path.parent().map(|parent| parent.is_dir()).unwrap_or(false))
        .is_some_and(|path| !sidecar_replaceable(&path))
}

/// Persist locally generated word-synced lyrics beside the track, or in the
/// app-private store when the sidecar directory is not writable.
#[cfg(any(target_os = "windows", test))]
pub(crate) fn save_generated_lrc(
    track: &Track,
    lrc: &str,
    save: bool,
    db: Option<&Database>,
) -> Option<String> {
    if !save {
        return None;
    }
    let title = track.title.trim();
    let artist = track
        .artists
        .first()
        .or_else(|| track.album_artists.first())
        .map(|value| value.trim())
        .unwrap_or("");
    if let Some(path) = lrc_path_for_track(&track.path) {
        if path.parent().map(|parent| parent.is_dir()).unwrap_or(false) {
            if !sidecar_replaceable(&path) {
                return None;
            }
            let contents = sidecar_contents(title, artist, lrc);
            if write_lrc_atomic(&path, &contents) {
                return Some(path.to_string_lossy().into_owned());
            }
        }
    }
    store_app_lyrics(db, track, lrc, "ciacco");
    None
}

/// Writes agent-supplied LRC after validating its timestamps. Replacing an
/// existing sidecar requires `overwrite` and always leaves a `.bak` copy.
pub(crate) fn write_agent_lrc(
    track: &Track,
    lrc: &str,
    overwrite: bool,
    db: Option<&Database>,
) -> Result<String, String> {
    if parse_lrc(lrc).is_empty() {
        return Err("invalid_lrc".to_string());
    }
    if let Some(path) = lrc_path_for_track(&track.path) {
        if path.parent().map(|parent| parent.is_dir()).unwrap_or(false) {
            if path.exists() {
                if !overwrite {
                    return Err("sidecar_exists".to_string());
                }
                let Some(file_name) = path.file_name().and_then(|name| name.to_str()) else {
                    return Err("sidecar_exists".to_string());
                };
                let direct = path.with_file_name(format!("{file_name}.bak"));
                let backup = if direct.exists() {
                    path.with_file_name(format!("{file_name}.{}.bak", unix_millis()))
                } else {
                    direct
                };
                if std::fs::copy(&path, &backup).is_err() {
                    return Err("backup_failed".to_string());
                }
            }
            if write_lrc_atomic(&path, lrc) {
                if let Some(db) = db {
                    let _ = db.set_has_lyrics(track.id, true);
                }
                return Ok("sidecar".to_string());
            }
        }
    }
    if store_app_lyrics(db, track, lrc, "agent") {
        Ok("app-private".to_string())
    } else {
        Err("no_writable_store".to_string())
    }
}

fn unix_millis() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis())
        .unwrap_or(0)
}

fn write_lrc_atomic(path: &Path, contents: &str) -> bool {
    publish_lrc(path, contents, true)
}

/// Export a separate file; even an absent active sidecar may not be the target.
/// The library, the active lyric, and any existing file are never changed.
pub fn export_lrc_copy(track: &Track, destination: &Path, lrc: &str) -> Result<(), String> {
    if !destination.is_absolute()
        || !destination
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("lrc"))
    {
        return Err("Elige una ruta absoluta con extensión .lrc.".into());
    }
    if lrc.len() as u64 > MAX_LRC_BYTES
        || !parse_lrc(lrc)
            .iter()
            .any(|line| !line.text.trim().is_empty())
    {
        return Err("La copia necesita al menos una línea válida con marcas de tiempo.".into());
    }
    let normalize = |path: &Path| -> Option<PathBuf> {
        Some(path.parent()?.canonicalize().ok()?.join(path.file_name()?))
    };
    let destination = normalize(destination)
        .ok_or_else(|| "No se encontró la carpeta de destino.".to_string())?;
    if lrc_path_for_track(&track.path)
        .as_deref()
        .and_then(normalize)
        .is_some_and(|sidecar| {
            if cfg!(windows) {
                sidecar.to_string_lossy().to_lowercase()
                    == destination.to_string_lossy().to_lowercase()
            } else {
                sidecar == destination
            }
        })
    {
        return Err(
            "Elige otro nombre: el destino corresponde a la letra activa de la pista.".into(),
        );
    }
    let contents = sidecar_contents(
        &track.title,
        track
            .artists
            .first()
            .map(String::as_str)
            .unwrap_or_default(),
        lrc,
    );
    if contents.len() as u64 > MAX_LRC_BYTES || !publish_lrc(&destination, &contents, false) {
        return Err("No se pudo crear la copia. Elige un archivo nuevo en una carpeta con permiso de escritura.".into());
    }
    Ok(())
}

/// A web lookup may publish a new file, but never replace an editor's file
/// even if it appeared while the HTTP lookup was in flight.
fn publish_lrc(path: &Path, contents: &str, replace: bool) -> bool {
    static LRC_TMP_COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let Some(file_name) = path.file_name().and_then(|name| name.to_str()) else {
        return false;
    };
    let seq = LRC_TMP_COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let tmp = path.with_file_name(format!(".{file_name}.{}.{seq}.tmp", std::process::id()));
    let Ok(mut file) = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)
    else {
        return false;
    };
    let wrote = file.write_all(contents.as_bytes()).is_ok();
    drop(file);
    let result = wrote
        && if replace {
            std::fs::rename(&tmp, path).is_ok()
        } else {
            // Atomically publish only if the name is still free. On filesystems
            // without hard links the caller can keep an app-private cache.
            std::fs::hard_link(&tmp, path).is_ok()
        };
    if !replace || !result {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

fn cache_remote_lyrics(db: Option<&Database>, track: &Track, lrc: &str) {
    if let Some(db) = db {
        if let Some(hash) = db.get_audio_hash(track.id).ok().flatten() {
            if db
                .cache_lrclib_lyrics(&hash, &track.path, lrc)
                .unwrap_or(false)
            {
                let _ = db.set_has_lyrics(track.id, true);
            }
        }
    }
}

fn read_sidecar(path: &Path, title: &str, artist: &str) -> Option<LyricsResult> {
    if !path.is_file() {
        return None;
    }
    let content = read_lrc_file(path)?;
    if !sidecar_matches_track(&content, title, artist) {
        return None;
    }

    let lines = parse_lrc(&content);
    if !lines.is_empty() {
        let text = lines
            .iter()
            .map(|l| l.text.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        if is_ciacco_sidecar(&content) && sidecar_timing_collapsed(&lines) {
            return Some(LyricsResult {
                source: LyricsSource::Lrc,
                text,
                is_synced: false,
                lines: Vec::new(),
                saved_lrc_path: Some(path.to_string_lossy().into_owned()),
                has_word_timing: false,
                alignment_quality: None,
                created_lyrics: false,
                used_plan: None,
                raw_lrc: Some(content.clone()),
            });
        }
        return Some(LyricsResult {
            source: LyricsSource::Lrc,
            text,
            is_synced: true,
            lines,
            saved_lrc_path: Some(path.to_string_lossy().into_owned()),
            has_word_timing: lrc_has_word_timings(&content),
            alignment_quality: None,
            created_lyrics: false,
            used_plan: None,
            raw_lrc: Some(content.clone()),
        });
    }

    let trimmed = content.trim();
    if trimmed.is_empty() {
        return None;
    }
    Some(LyricsResult {
        source: LyricsSource::Lrc,
        text: trimmed.to_string(),
        is_synced: false,
        lines: Vec::new(),
        saved_lrc_path: Some(path.to_string_lossy().into_owned()),
        has_word_timing: false,
        alignment_quality: None,
        created_lyrics: false,
        used_plan: None,
        raw_lrc: Some(content.clone()),
    })
}

fn read_embedded_result(track_path: &str) -> Option<LyricsResult> {
    if let Some(embedded) = read_embedded_lyrics(track_path) {
        let lines = parse_lrc(&embedded);
        if !lines.is_empty() {
            let text = lines
                .iter()
                .map(|l| l.text.as_str())
                .collect::<Vec<_>>()
                .join("\n");
            return Some(LyricsResult {
                source: LyricsSource::Embedded,
                text,
                is_synced: true,
                lines,
                saved_lrc_path: None,
                has_word_timing: lrc_has_word_timings(&embedded),
                alignment_quality: None,
                created_lyrics: false,
                used_plan: None,
                raw_lrc: Some(embedded.clone()),
            });
        }
        return Some(LyricsResult {
            source: LyricsSource::Embedded,
            raw_lrc: Some(embedded.clone()),
            text: embedded,
            is_synced: false,
            lines: Vec::new(),
            saved_lrc_path: None,
            has_word_timing: false,
            alignment_quality: None,
            created_lyrics: false,
            used_plan: None,
        });
    }

    None
}

/// Retrieve lyrics for a track from app-private DB, sidecar `.lrc`, embedded
/// tags, or online via LRCLIB.
const SAVED_LYRIC_NOTICE: &str =
    "Conservé tu letra guardada. Ábrela en Lyrics Studio para editarla o cambiar sus tiempos.";

fn has_protected_local_lyrics(
    db: Option<&Database>,
    track: &Track,
    sidecar: Option<&Path>,
) -> bool {
    // Older apps did not distinguish a fetched .lrc from a generated or
    // hand-edited one. Do not try to infer consent from [re:Ciacco].
    if sidecar.is_some_and(|path| match std::fs::symlink_metadata(path) {
        Ok(_) => true,
        Err(error) => error.kind() != std::io::ErrorKind::NotFound,
    }) {
        return true;
    }
    let saved = db.and_then(|db| {
        let hash = db.get_audio_hash(track.id).ok().flatten()?;
        db.get_app_lyrics(&hash).ok().flatten()
    });
    saved.is_some_and(|row| row.source != "lrclib")
}

pub async fn get_lyrics(
    http: &reqwest::Client,
    track: &Track,
    db: Option<&Database>,
    allow_online: bool,
    save_lrc: bool,
    force: bool,
) -> IntegrationsResult<LyricsResult> {
    let title = track.title.trim().to_string();
    let artist = track
        .artists
        .first()
        .or_else(|| track.album_artists.first())
        .map(|s| s.trim().to_string())
        .unwrap_or_default();

    let stored = read_app_lyrics(db, track);
    let local_reference = if stored
        .as_ref()
        .is_some_and(|lyrics| lyrics.source == LyricsSource::Lrc)
    {
        // Studio may intentionally save only to the app database.
        stored
    } else {
        let track_path = track.path.clone();
        let title_for_local = title.clone();
        let artist_for_local = artist.clone();
        let cached_online = stored.is_some();
        let duration = track.duration_ms;
        let local = tokio::task::spawn_blocking(move || {
            // A manually supplied sidecar always beats the online cache.
            let path = lrc_path_for_track(&track_path)?;
            read_sidecar(&path, &title_for_local, &artist_for_local)
                .or_else(|| timed::read_ttml(&path, duration))
                .or_else(|| {
                    if cached_online {
                        None
                    } else {
                        read_embedded_result(&track_path)
                    }
                })
        })
        .await
        .ok()
        .flatten();
        local.or(stored)
    };
    if !force && local_reference.is_some() {
        return Ok(local_reference.unwrap_or_default());
    }
    let lrc_path = lrc_path_for_track(&track.path);

    if !allow_online {
        return Ok(local_reference.unwrap_or_default());
    }

    let protected = || {
        local_reference
            .as_ref()
            .is_some_and(|local| local.source == LyricsSource::Lrc)
            || has_protected_local_lyrics(db, track, lrc_path.as_deref())
    };
    // This API has no separate candidate preview. Returning the remote
    // result would replace the active Studio reference and could trigger
    // search-then-align. Keep it on screen and give the existing UI a notice.
    if force && protected() {
        return Err(crate::integrations::IntegrationsError::Message(
            SAVED_LYRIC_NOTICE.into(),
        ));
    }
    let Some(identity) = LyricsIdentity::for_track(track, &title, &artist) else {
        return Ok(local_reference.unwrap_or_default());
    };
    let lrclib_hit = fetch_lrclib(
        http,
        LRCLIB_BASE_URL,
        &LRCLIB_GATE,
        &title,
        &artist,
        &identity,
    )
    .await;

    // A save may have raced the lookup. The database and sidecar writes
    // below also protect against changes after this check.
    if protected() {
        return Err(crate::integrations::IntegrationsError::Message(
            SAVED_LYRIC_NOTICE.into(),
        ));
    }

    let Some(hit) = lrclib_hit else {
        return Ok(local_reference.unwrap_or_default());
    };

    if let Some((synced, lines)) = hit.valid_lrc(identity.duration_ms) {
        if local_reference
            .as_ref()
            .is_some_and(|local| local.has_word_timing)
            && !lrc_has_word_timings(synced)
        {
            return Ok(local_reference.unwrap_or_default());
        }
        let mut saved_path: Option<String> = None;
        if save_lrc && !force {
            let mut existing_sidecar = false;
            if let Some(path) = lrc_path {
                // Use local track metadata on the new sidecar; the match
                // already verified remote identity, not display spelling.
                let contents = sidecar_contents(&title, &artist, synced);
                let saved = tokio::task::spawn_blocking(move || {
                    if !path.exists()
                        && !path.with_extension("ttml").exists()
                        && publish_lrc(&path, &contents, false)
                    {
                        (Some(path.to_string_lossy().into_owned()), false)
                    } else {
                        (None, path.exists())
                    }
                })
                .await
                .unwrap_or((None, true));
                saved_path = saved.0;
                existing_sidecar = saved.1;
            }
            if saved_path.is_none() && !existing_sidecar {
                cache_remote_lyrics(db, track, synced);
            }
        }

        let text = lines
            .iter()
            .map(|l| l.text.as_str())
            .collect::<Vec<_>>()
            .join("\n");

        return Ok(LyricsResult {
            source: LyricsSource::Lrclib,
            text,
            is_synced: true,
            lines,
            saved_lrc_path: saved_path,
            has_word_timing: lrc_has_word_timings(synced),
            alignment_quality: None,
            created_lyrics: false,
            used_plan: None,
            raw_lrc: Some(synced.to_string()),
        });
    }

    if let Some(plain) = hit
        .plain_lyrics
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        if local_reference
            .as_ref()
            .is_some_and(|local| local.is_synced)
        {
            return Ok(local_reference.unwrap_or_default());
        }
        return Ok(LyricsResult {
            source: LyricsSource::Lrclib,
            text: plain.to_string(),
            is_synced: false,
            lines: Vec::new(),
            saved_lrc_path: None,
            has_word_timing: false,
            alignment_quality: None,
            created_lyrics: false,
            used_plan: None,
            raw_lrc: Some(plain.to_string()),
        });
    }

    Ok(local_reference.unwrap_or_default())
}

/// Match a recording before comparing timing richness. A title prefix, an
/// album disagreement, or a version suffix is not an identity match.
struct LyricsIdentity<'a> {
    title: String,
    credits: String,
    album: &'a str,
    album_key: String,
    duration_ms: Option<u64>,
}

fn recording_key(value: &str) -> String {
    let mut key = String::with_capacity(value.len());
    let mut space = false;
    for c in value.chars().flat_map(char::to_lowercase).map(fold_ascii) {
        if c.is_alphanumeric() || matches!(c, '+' | '&' | '#') {
            if space && !key.is_empty() {
                key.push(' ');
            }
            key.push(c);
            space = false;
        } else if !matches!(c, '\u{0300}'..='\u{036f}') {
            space = true;
        }
    }
    key
}

fn credit_key(value: &str) -> String {
    recording_key(value)
        .split_whitespace()
        .filter(|word| !matches!(*word, "feat" | "ft" | "featuring"))
        .collect::<Vec<_>>()
        .join(" ")
}

impl<'a> LyricsIdentity<'a> {
    fn for_track(track: &'a Track, title: &str, artist: &str) -> Option<Self> {
        let title = recording_key(title);
        // The HTTP query uses the primary artist. A returned record with
        // different explicitly credited collaborators is not interchangeable.
        let credits = if track
            .artists
            .iter()
            .filter(|s| !s.trim().is_empty())
            .count()
            > 1
        {
            credit_key(&track.artists.join(", "))
        } else {
            credit_key(artist)
        };
        if title.is_empty() || credits.is_empty() {
            return None;
        }
        Some(Self {
            title,
            credits,
            album: track.album_title.trim(),
            album_key: recording_key(&track.album_title),
            duration_ms: (track.duration_ms >= 1000).then_some(track.duration_ms),
        })
    }

    fn evidence(&self, item: &LrclibResponse) -> Option<(bool, u64)> {
        if item.instrumental
            || recording_key(item.track_name.as_deref()?) != self.title
            || credit_key(item.artist_name.as_deref()?) != self.credits
        {
            return None;
        }
        let album = recording_key(item.album_name.as_deref().unwrap_or_default());
        if !album.is_empty() && !self.album_key.is_empty() && album != self.album_key {
            return None;
        }
        let album_matches = !album.is_empty() && album == self.album_key;
        let duration_ms = item
            .duration
            .filter(|d| d.is_finite() && *d > 0.0)
            .map(|duration| (duration * 1000.0).round() as u64);
        let distance = match self.duration_ms {
            Some(expected) => {
                let delta = expected.abs_diff(duration_ms?);
                if delta > 2_000 {
                    return None;
                }
                delta
            }
            None => 0,
        };
        Some((album_matches, distance))
    }
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
enum LyricsTiming {
    Plain,
    Line,
    Word,
}

impl LrclibResponse {
    fn valid_lrc(&self, duration_ms: Option<u64>) -> Option<(&str, Vec<LyricsLine>)> {
        let duration_ms = duration_ms?;
        let synced = self.synced_lyrics.as_deref()?.trim();
        let mut lines = parse_lrc(synced);
        // Trailing empty LRC markers are not lyrics. A nonempty line or
        // explicit word starting outside the recording is a broken result.
        lines.retain(|line| !line.text.trim().is_empty() || line.time_ms <= duration_ms);
        if !lines.iter().any(|line| !line.text.trim().is_empty())
            || lines.iter().any(|line| {
                line.time_ms > duration_ms
                    || line.words.iter().any(|word| {
                        !word.synthetic
                            && (word.time_ms < line.time_ms
                                || word.time_ms > duration_ms
                                || word
                                    .end_ms
                                    .is_some_and(|end| end <= word.time_ms || end > duration_ms))
                    })
                    || line
                        .words
                        .windows(2)
                        .any(|p| !p[0].synthetic && p[1].time_ms <= p[0].time_ms)
            })
            || sidecar_timing_collapsed(&lines)
        {
            return None;
        }
        Some((synced, lines))
    }

    fn timing(&self, duration_ms: Option<u64>) -> Option<LyricsTiming> {
        if let Some((synced, _)) = self.valid_lrc(duration_ms) {
            return Some(if lrc_has_word_timings(synced) {
                LyricsTiming::Word
            } else {
                LyricsTiming::Line
            });
        }
        self.plain_lyrics
            .as_deref()
            .filter(|text| !text.trim().is_empty())
            .map(|_| LyricsTiming::Plain)
    }
}

fn select_lrclib_hit(
    items: impl IntoIterator<Item = LrclibResponse>,
    identity: &LyricsIdentity<'_>,
) -> Option<LrclibResponse> {
    items
        .into_iter()
        .filter_map(|item| rank_lrclib_hit(item, identity))
        .max_by(|(rank, _), (other, _)| rank.cmp(other))
        .map(|(_, item)| item)
}

type LrclibRank = (
    bool,
    std::cmp::Reverse<u64>,
    LyricsTiming,
    std::cmp::Reverse<u64>,
);

fn rank_lrclib_hit(
    mut item: LrclibResponse,
    identity: &LyricsIdentity<'_>,
) -> Option<(LrclibRank, LrclibResponse)> {
    use std::cmp::Reverse;
    let (album_matches, duration_delta) = identity.evidence(&item)?;
    timed::promote_lyricsfile(&mut item, identity.duration_ms);
    let timing = item.timing(identity.duration_ms)?;
    // Prefer precision only inside a matching edition and duration tier.
    Some((
        (
            album_matches,
            Reverse((duration_delta + 499) / 1000),
            timing,
            Reverse(duration_delta),
        ),
        item,
    ))
}

fn comparison_candidates(
    items: Vec<LrclibResponse>,
    identity: &LyricsIdentity<'_>,
) -> Vec<LyricsCandidate> {
    let mut scored: Vec<_> = items
        .into_iter()
        .filter_map(|item| rank_lrclib_hit(item, identity))
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0));
    let mut seen = std::collections::HashSet::new();
    scored
        .into_iter()
        .filter_map(|(_, item)| {
            let (content, text, lines, has_word_timing) =
                if let Some((synced, lines)) = item.valid_lrc(identity.duration_ms) {
                    let text = lines
                        .iter()
                        .map(|line| line.text.as_str())
                        .collect::<Vec<_>>()
                        .join("\n");
                    (synced, text, lines, lrc_has_word_timings(synced))
                } else {
                    let plain = item.plain_lyrics.as_deref()?.trim();
                    (plain, plain.to_owned(), vec![], false)
                };
            if !seen.insert(content.to_owned()) {
                return None;
            }
            let lrc = (!lines.is_empty()).then(|| content.to_owned());
            Some(LyricsCandidate {
                title: item.track_name.unwrap_or_default(),
                artist: item.artist_name.unwrap_or_default(),
                album: item.album_name.unwrap_or_default(),
                duration_ms: item.duration.map(|d| (d * 1000.0).round() as u64),
                lrc,
                lyrics: LyricsResult {
                    source: LyricsSource::Lrclib,
                    text,
                    is_synced: !lines.is_empty(),
                    lines,
                    has_word_timing,
                    ..Default::default()
                },
            })
        })
        .take(6)
        .collect()
}

pub(super) async fn compare_lrclib(
    http: &reqwest::Client,
    track: &Track,
) -> IntegrationsResult<Vec<LyricsCandidate>> {
    let title = track.title.trim();
    let artist = track
        .artists
        .first()
        .or_else(|| track.album_artists.first())
        .map(|name| name.trim())
        .unwrap_or_default();
    let Some(identity) = LyricsIdentity::for_track(track, title, artist) else {
        return Ok(vec![]);
    };
    let request = lrclib_request::<Vec<LrclibResponse>>(
        http,
        &format!("{LRCLIB_BASE_URL}/search"),
        &LRCLIB_GATE,
        &[("track_name", title), ("artist_name", artist)],
    )
    .await;
    match request {
        Some(Reply::Data(items)) if items.len() <= 20 => {
            Ok(comparison_candidates(items, &identity))
        }
        Some(Reply::NotFound) => Ok(vec![]),
        _ => Err(crate::integrations::IntegrationsError::Message(
            "No se pudo consultar versiones en LRCLIB. Vuelve a intentarlo.".into(),
        )),
    }
}

// A single gate also covers simultaneous requests for different tracks. Do
// not block the UI (or sleep for minutes) on a server-requested cooldown.
#[derive(Default)]
struct LrclibGate(tokio::sync::Mutex<Option<tokio::time::Instant>>);

static LRCLIB_GATE: LrclibGate = LrclibGate(tokio::sync::Mutex::const_new(None));
const REQUEST_GAP: Duration = Duration::from_millis(250);

enum Reply<T> {
    NotFound,
    Data(T),
}

async fn lrclib_request<T: serde::de::DeserializeOwned>(
    http: &reqwest::Client,
    url: &str,
    gate: &LrclibGate,
    params: &[(&str, &str)],
) -> Option<Reply<T>> {
    use tokio::time::{sleep_until, Instant};
    let mut next = gate.0.lock().await;
    if let Some(deadline) = *next {
        if deadline > Instant::now() + REQUEST_GAP {
            return None;
        }
        sleep_until(deadline).await;
    }
    let response = http
        .get(url)
        .header("Lrclib-Client", LRCLIB_CLIENT_HEADER)
        .header("User-Agent", LRCLIB_CLIENT_HEADER)
        .timeout(LRCLIB_TIMEOUT)
        .query(params)
        .send()
        .await;
    *next = Some(Instant::now() + REQUEST_GAP);
    let resp = response.ok()?;
    match resp.status().as_u16() {
        429 | 503 => {
            let delay = resp
                .headers()
                .get(reqwest::header::RETRY_AFTER)
                .and_then(|v| v.to_str().ok())
                .and_then(|s| s.trim().parse::<u32>().ok())
                .unwrap_or(60);
            let jitter = Duration::from_millis((unix_millis() % 251) as u64);
            *next = Some(Instant::now() + Duration::from_secs(delay as u64) + REQUEST_GAP + jitter);
            None
        }
        404 => Some(Reply::NotFound),
        200 if resp
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .is_some_and(|v| {
                v.split(';')
                    .next()
                    .unwrap_or_default()
                    .trim()
                    .eq_ignore_ascii_case("application/json")
            }) =>
        {
            // Finish the bounded body before allowing a second request.
            let result = json_body(resp).await;
            *next = Some(Instant::now() + REQUEST_GAP);
            result.map(Reply::Data)
        }
        _ => None,
    }
}

async fn fetch_lrclib(
    http: &reqwest::Client,
    base: &str,
    gate: &LrclibGate,
    title: &str,
    artist: &str,
    identity: &LyricsIdentity<'_>,
) -> Option<LrclibResponse> {
    let search = [("track_name", title), ("artist_name", artist)];
    let mut params = search.to_vec();
    if !identity.album.is_empty() {
        params.push(("album_name", identity.album));
    }
    let seconds;
    if let Some(duration_ms) = identity.duration_ms {
        seconds = ((duration_ms.saturating_add(500)) / 1000).to_string();
        params.push(("duration", &seconds));
    }
    let exact = match lrclib_request(http, &format!("{base}/get"), gate, &params).await? {
        Reply::NotFound => None,
        Reply::Data(hit) => select_lrclib_hit([hit], identity),
    };
    if exact.as_ref().is_some_and(|hit| {
        hit.timing(identity.duration_ms) == Some(LyricsTiming::Word)
            && identity.evidence(hit).is_some_and(|(album, delta)| {
                (album || identity.album_key.is_empty()) && delta <= 500
            })
    }) {
        return exact;
    }
    // /get can return only line timings even if a second record for the
    // same edition has actual words. One bounded search, never a fan-out.
    let Some(Reply::Data(items)) =
        lrclib_request::<Vec<LrclibResponse>>(http, &format!("{base}/search"), gate, &search).await
    else {
        return exact;
    };
    if items.len() > 20 {
        return exact;
    }
    // On a tie prefer the /get result. In particular, a bad search response
    // cannot make an already usable fallback disappear.
    select_lrclib_hit(items.into_iter().chain(exact), identity)
}

/// Folds common Latin accents so tags and LRCLIB metadata still compare equal.
pub(crate) fn fold_ascii(c: char) -> char {
    match c {
        'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' => 'a',
        'ç' => 'c',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ñ' => 'n',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ý' | 'ÿ' => 'y',
        other => other,
    }
}

fn normalize_for_match(value: &str) -> String {
    value
        .split(['(', '['])
        .next()
        .unwrap_or(value)
        .chars()
        .flat_map(char::to_lowercase)
        .map(fold_ascii)
        .filter(|c| c.is_ascii_alphanumeric())
        .collect()
}

fn text_matches(target: &str, candidate: &str) -> bool {
    let target = normalize_for_match(target);
    let candidate = normalize_for_match(candidate);
    if target.is_empty() || candidate.is_empty() {
        return false;
    }
    if target == candidate {
        return true;
    }
    let (shorter, longer) = if target.len() <= candidate.len() {
        (target, candidate)
    } else {
        (candidate, target)
    };
    shorter.len() >= 4 && longer.starts_with(shorter.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comparison_keeps_distinct_matching_versions_without_accepting_other_recordings() {
        let track = Track {
            title: "Demo".into(),
            artists: vec!["Luz".into()],
            album_title: "Disco".into(),
            duration_ms: 5_000,
            ..Track::default()
        };
        let identity = LyricsIdentity::for_track(&track, "Demo", "Luz").unwrap();
        let row = |title: &str, album: &str, duration: u64, synced: &str| -> LrclibResponse {
            serde_json::from_value(serde_json::json!({"trackName": title, "artistName":"Luz", "albumName":album, "duration":duration,"syncedLyrics":synced})).unwrap()
        };
        let line = "[00:01.00]Una línea\n[00:02.00]Otra línea";
        let word = "[00:01.00]<00:01.10>Una <00:01.50>palabra\n[00:02.00]Otra frase";
        let versions = comparison_candidates(
            vec![
                row("Demo", "Disco", 5, line),
                row("Demo", "Disco", 5, word),
                row("Demo", "Disco", 5, line),
                row("Demo en vivo", "Disco", 5, line),
                row("Demo", "Otro", 5, line),
                row("Demo", "Disco", 9, line),
            ],
            &identity,
        );
        assert_eq!(versions.len(), 2);
        assert!(versions[0].lyrics.has_word_timing);
        assert_eq!(versions[1].lyrics.text, "Una línea\nOtra línea");
        assert!(versions
            .iter()
            .all(|version| version.lyrics.saved_lrc_path.is_none()));
    }

    #[test]
    fn copy_export_is_reopenable_and_does_not_write_the_active_sidecar_or_overwrite() {
        let dir = std::env::temp_dir().join(format!(
            "ciacco-lyrics-export-{}-{}",
            std::process::id(),
            unix_millis()
        ));
        std::fs::create_dir(&dir).unwrap();
        let audio = dir.join("sample.flac");
        let copy = dir.join("new-copy.lrc");
        let track = Track {
            path: audio.to_string_lossy().into_owned(),
            title: "Café".into(),
            ..Track::default()
        };
        let active = audio.with_extension("lrc");
        let input = "[00:01.00]Una palabra\n[00:02.00]Otra frase";
        assert!(export_lrc_copy(&track, &active, input).is_err());
        assert!(!active.exists());
        export_lrc_copy(&track, &copy, input).unwrap();
        assert_eq!(
            parse_lrc(&std::fs::read_to_string(&copy).unwrap())[0].text,
            "Una palabra"
        );
        let saved = std::fs::read(&copy).unwrap();
        assert!(export_lrc_copy(&track, &copy, "[00:03.00]Intento de reemplazo").is_err());
        assert_eq!(std::fs::read(&copy).unwrap(), saved);
        std::fs::remove_file(copy).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn parses_standard_and_multi_timestamp_lrc() {
        let sample = "\u{feff}[ar:Test Artist]
[ti:Test Song]
[00:12.50]First line
[00:25.125]Second line
[00:05.00][01:02.30]Repeated chorus
[00:18]No fraction line
";
        let lines = parse_lrc(sample);
        assert_eq!(lines.len(), 5);
        assert_eq!(lines[0].time_ms, 5_000);
        assert_eq!(lines[0].text, "Repeated chorus");
        assert_eq!(lines[1].time_ms, 12_500);
        assert_eq!(lines[1].text, "First line");
        assert_eq!(lines[2].time_ms, 18_000);
        assert_eq!(lines[2].text, "No fraction line");
        assert_eq!(lines[3].time_ms, 25_125);
        assert_eq!(lines[3].text, "Second line");
        assert_eq!(lines[4].time_ms, 62_300);
        assert_eq!(lines[4].text, "Repeated chorus");
    }

    #[test]
    fn parses_lrc_with_offset() {
        let sample = "[offset:500]\n[00:01.00]Hello\n[00:00.20]Clamped";
        let lines = parse_lrc(sample);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].time_ms, 0);
        assert_eq!(lines[0].text, "Clamped");
        assert_eq!(lines[1].time_ms, 500);
        assert_eq!(lines[1].text, "Hello");
    }

    #[test]
    fn parses_enhanced_lrc_word_timings() {
        let sample = "[00:10.00]<00:10.00>Hola <00:10.50>mundo <00:11.20>cruel";
        let lines = parse_lrc(sample);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].text, "Hola mundo cruel");
        let times: Vec<u64> = lines[0].words.iter().map(|w| w.time_ms).collect();
        assert_eq!(times, vec![10_000, 10_500, 11_200]);
        assert_eq!(lines[0].words[2].text, "cruel");
    }

    #[test]
    fn detects_real_word_timing_tags_only() {
        assert!(lrc_has_word_timings(
            "[00:10.00]<00:10.00>Hola <00:10.50>mundo"
        ));
        assert!(!lrc_has_word_timings("[00:10.00]Hola mundo"));
        assert!(!lrc_has_word_timings("[ti:Song]\n[00:10.00]I <3 you"));
    }

    #[test]
    fn parses_word_end_tags_for_sustained_vowels() {
        let lines = parse_lrc("[00:10.00]<00:10.00>Hola<00:13.50> <00:13.50>mundo<00:14.00>");
        assert_eq!(lines[0].words[0].end_ms, Some(13_500));
        assert!(lines[0].words.iter().all(|word| !word.end_inferred));
        assert_eq!(lines[0].words[1].end_ms, Some(14_000));
        assert!(lines[0].words.iter().all(|word| !word.synthetic));
    }

    #[test]
    fn infers_missing_word_ends_from_the_next_word() {
        let lines = parse_lrc("[00:10.00]<00:10.00>Hola <00:12.00>mundo");
        assert_eq!(lines[0].words[0].end_ms, Some(12_000));
        assert!(lines[0].words[0].end_inferred);
        assert_eq!(lines[0].words[1].end_ms, None);
    }

    #[test]
    fn preserves_silence_between_explicit_markers() {
        let lines = parse_lrc("[01:01.000]<01:01.000>hola<01:03.010> <01:04.050>que<01:04.350>");
        let words = &lines[0].words;
        assert_eq!((words[0].time_ms, words[0].end_ms), (61_000, Some(63_010)));
        assert_eq!((words[1].time_ms, words[1].end_ms), (64_050, Some(64_350)));
        assert!(!words[0].end_inferred && !words[1].end_inferred);
    }

    #[test]
    fn plain_lrc_synthesizes_word_timings() {
        let lines = parse_lrc("[00:01.00]Plain line");
        assert_eq!(lines[0].text, "Plain line");
        assert_eq!(lines[0].words.len(), 2);
        assert_eq!(lines[0].words[0].time_ms, 1_000);
        assert!(lines[0].words[1].time_ms > lines[0].words[0].time_ms);
        assert!(lines[0].words.iter().all(|word| word.synthetic));
    }

    #[test]
    fn synthesized_words_span_until_the_next_line() {
        let lines = parse_lrc("[00:10.00]one two three\n[00:15.00]next");
        let words = &lines[0].words;
        assert_eq!(words.len(), 3);
        assert_eq!(words[0].time_ms, 10_000);
        assert!(words.iter().all(|w| w.time_ms < 15_000));
        assert!(words
            .windows(2)
            .all(|pair| pair[0].time_ms <= pair[1].time_ms));
        let joined = words
            .iter()
            .map(|w| w.text.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        assert_eq!(joined, "one two three");
    }

    #[test]
    fn synthesized_words_cap_long_instrumental_gaps() {
        let lines = parse_lrc("[00:00.00]one two\n[01:00.00]next");
        assert!(lines[0].words.iter().all(|w| w.time_ms < 10_000));
    }

    #[test]
    fn last_line_uses_a_four_second_span() {
        let lines = parse_lrc("[00:10.00]one two three four");
        assert_eq!(lines[0].words.len(), 4);
        assert!(lines[0].words.iter().all(|w| w.time_ms < 14_000));
    }

    #[test]
    fn instrumental_lines_are_skipped() {
        let lines = parse_lrc("[00:01.00]♪\n[00:02.00]sing me");
        assert!(lines[0].words.is_empty());
        assert_eq!(lines[1].words.len(), 2);
    }

    #[test]
    fn cjk_lines_split_per_character() {
        let lines = parse_lrc("[00:01.00]こんにちは");
        let words = &lines[0].words;
        assert_eq!(words.len(), 5);
        assert_eq!(
            words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>(),
            vec!["こ", "ん", "に", "ち", "は"]
        );
    }

    #[test]
    fn rtl_words_keep_logical_order() {
        let lines = parse_lrc("[00:01.00]שלום עולם");
        assert_eq!(lines[0].words[0].text, "שלום");
        assert_eq!(lines[0].words[1].text, "עולם");
    }

    #[test]
    fn synthesized_words_respect_offset() {
        let lines = parse_lrc("[offset:500]\n[00:01.00]one two");
        assert_eq!(lines[0].time_ms, 500);
        assert_eq!(lines[0].words[0].time_ms, 500);
    }

    #[test]
    fn enhanced_lrc_applies_offset_to_words() {
        let lines = parse_lrc("[offset:250]\n[00:02.00]<00:02.00>Hi <00:02.40>there");
        assert_eq!(lines[0].time_ms, 1_750);
        assert_eq!(lines[0].words[0].time_ms, 1_750);
        assert_eq!(lines[0].words[1].time_ms, 2_150);
    }

    #[test]
    fn multi_timestamp_a2_words_are_reanchored() {
        let lines = parse_lrc("[00:05.00][00:20.00]<00:05.00>Hola <00:05.50>mundo");
        assert_eq!(lines[0].time_ms, 5_000);
        assert_eq!(lines[0].words[0].time_ms, 5_000);
        assert_eq!(lines[0].words[1].time_ms, 5_500);
        assert_eq!(lines[1].time_ms, 20_000);
        assert_eq!(lines[1].words[0].time_ms, 20_000);
        assert_eq!(lines[1].words[1].time_ms, 20_500);
    }

    #[test]
    fn non_timestamp_angle_brackets_stay_literal() {
        let lines = parse_lrc("[00:01.00]I <3 you");
        assert_eq!(lines[0].text, "I <3 you");
        assert_eq!(lines[0].words.len(), 3);
        assert_eq!(lines[0].words[0].time_ms, 1_000);
    }

    #[tokio::test]
    async fn loads_local_lrc_sidecar_offline() {
        let dir = std::env::temp_dir().join(format!("ciacco_lrc_test_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let audio_path = dir.join("song.flac");
        let lrc_path = dir.join("song.lrc");
        std::fs::write(&lrc_path, "[00:01.50]Line one\n[00:04.00]Line two\n")
            .expect("failed to write test lrc");

        let track = Track {
            path: audio_path.to_string_lossy().into_owned(),
            title: "Song".to_string(),
            artists: vec!["Artist".to_string()],
            ..Track::default()
        };

        let client = reqwest::Client::new();
        let res = get_lyrics(&client, &track, None, false, false, false)
            .await
            .unwrap();

        let _ = std::fs::remove_file(&lrc_path);
        let _ = std::fs::remove_dir(&dir);

        assert_eq!(res.source, LyricsSource::Lrc);
        assert!(res.is_synced);
        assert_eq!(res.lines.len(), 2);
        assert_eq!(res.lines[0].time_ms, 1500);
        assert_eq!(res.lines[1].text, "Line two");
    }

    #[tokio::test]
    async fn forced_online_search_notices_saved_sidecar_without_rewriting_it() {
        let dir = std::env::temp_dir().join(format!(
            "ciacco_lrc_preview_{}_{}",
            std::process::id(),
            unix_millis()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let sidecar = dir.join("Demo.lrc");
        let saved = b"\xef\xbb\xbf[re:Ciacco]\r\n[00:00.10]Mi letra\r\n";
        std::fs::write(&sidecar, saved).unwrap();
        let track = Track {
            path: dir.join("Demo.wav").to_string_lossy().into_owned(),
            title: "Demo".into(),
            artists: vec!["Luz".into()],
            duration_ms: 4000,
            ..Track::default()
        };
        // Even a future regression cannot send this fixture to a provider.
        let client = reqwest::Client::builder()
            .no_proxy()
            .resolve("lrclib.net", "127.0.0.1:9".parse().unwrap())
            .timeout(Duration::from_millis(150))
            .build()
            .unwrap();
        let err = get_lyrics(&client, &track, None, true, true, true)
            .await
            .unwrap_err();
        assert!(err.to_string().contains(SAVED_LYRIC_NOTICE));
        assert_eq!(std::fs::read(&sidecar).unwrap(), saved);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        let local = get_lyrics(&client, &track, None, false, true, true)
            .await
            .unwrap();
        assert_eq!(local.lines[0].text, "Mi letra");
        assert_eq!(local.lines[0].time_ms, 100);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn forced_refresh_keeps_synced_local_lyrics_without_online() {
        let dir = std::env::temp_dir().join(format!("ciacco_lrc_force_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let audio_path = dir.join("song.flac");
        let lrc_path = dir.join("song.lrc");
        std::fs::write(
            &lrc_path,
            "[ti:Song]\n[ar:Artist]\n[re:Ciacco]\n[00:01.00]<00:01.00>Hola <00:01.40>mundo\n",
        )
        .expect("failed to write test lrc");

        let track = Track {
            path: audio_path.to_string_lossy().into_owned(),
            title: "Song".to_string(),
            artists: vec!["Artist".to_string()],
            ..Track::default()
        };

        let client = reqwest::Client::new();
        let res = get_lyrics(&client, &track, None, false, false, true)
            .await
            .unwrap();

        let kept = lrc_path.exists();
        let _ = std::fs::remove_file(&lrc_path);
        let _ = std::fs::remove_dir(&dir);

        assert_eq!(res.source, LyricsSource::Lrc);
        assert!(res.is_synced);
        assert_eq!(res.lines.len(), 1);
        assert!(kept, "a forced refresh must not retire a synced sidecar");
    }

    #[tokio::test]
    async fn ignores_ciacco_sidecar_for_a_different_track_offline() {
        let dir = std::env::temp_dir().join(format!("ciacco_lrc_wrong_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let audio_path = dir.join("song.flac");
        let lrc_path = dir.join("song.lrc");
        std::fs::write(
            &lrc_path,
            "[ti:Otra Canción]\n[ar:Artist]\n[re:Ciacco]\n[00:01.50]Wrong lyrics\n",
        )
        .expect("failed to write test lrc");

        let track = Track {
            path: audio_path.to_string_lossy().into_owned(),
            title: "Song".to_string(),
            artists: vec!["Artist".to_string()],
            ..Track::default()
        };

        let client = reqwest::Client::new();
        let res = get_lyrics(&client, &track, None, false, false, false)
            .await
            .unwrap();

        let _ = std::fs::remove_file(&lrc_path);
        let _ = std::fs::remove_dir(&dir);

        assert_eq!(res.source, LyricsSource::None);
        assert!(res.lines.is_empty());
    }

    #[test]
    fn remote_lookup_can_publish_a_new_sidecar_but_never_replace_one() {
        let dir = std::env::temp_dir().join(format!(
            "ciacco_lrc_no_clobber_{}_{}",
            std::process::id(),
            unix_millis()
        ));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("song.lrc");
        let remote = sidecar_contents("Song", "Artist", "[00:01.00]Verso\n");
        assert!(publish_lrc(&path, &remote, false));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), remote);
        for content in [
            "user lyrics\n",
            "[ti:Other]\n[re:Ciacco]\n[00:01.00]Borrador\n",
            "",
        ] {
            std::fs::write(&path, content).unwrap();
            assert!(!publish_lrc(&path, &remote, false));
            assert_eq!(std::fs::read_to_string(&path).unwrap(), content);
        }
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn stored_manual_lrc_preserves_untimed_lines_for_the_editor() {
        let raw = "[00:01.00]Hola\n\nmarca uno\n";
        let parsed = lyrics_result_from_content(raw, "manual").expect("timed lyric");
        assert!(parsed.is_synced);
        assert_eq!(parsed.lines.len(), 1);
        assert_eq!(parsed.raw_lrc.as_deref(), Some(raw));
        assert_eq!(lyrics_result_to_lrc(&parsed).as_deref(), Some(raw));

        let mut legacy = parsed;
        legacy.raw_lrc = None;
        assert_eq!(
            lyrics_result_to_lrc(&legacy).as_deref(),
            Some("[00:01.00]Hola\n")
        );
        assert!(lyrics_result_from_content("   \n", "manual").is_none());
    }

    #[test]
    fn remote_cache_updates_itself_but_cannot_replace_local_work() {
        let dir = std::env::temp_dir().join(format!(
            "ciacco_lrc_cache_{}_{}",
            std::process::id(),
            unix_millis()
        ));
        let db = Database::open_in_memory(dir.clone(), dir.join("Playlists")).unwrap();
        let hash = "synthetic-track";
        let path = "synthetic.wav";
        assert!(db
            .cache_lrclib_lyrics(hash, path, "[00:01.000]Uno")
            .unwrap());
        assert!(db
            .cache_lrclib_lyrics(hash, path, "[00:01.000]Dos")
            .unwrap());
        assert!(db
            .get_app_lyrics(hash)
            .unwrap()
            .unwrap()
            .lrc
            .ends_with("Dos"));
        for source in ["manual", "ciacco"] {
            db.save_app_lyrics(hash, path, "[00:03.000]Mía", source)
                .unwrap();
            assert!(!db
                .cache_lrclib_lyrics(hash, path, "[00:01.000]Tercera")
                .unwrap());
            let kept = db.get_app_lyrics(hash).unwrap().unwrap();
            assert_eq!(kept.source, source);
            assert!(kept.lrc.ends_with("Mía"));
        }
        drop(db);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn generated_lyrics_replace_ciacco_sidecars_but_not_user_files() {
        let dir = std::env::temp_dir().join(format!("ciacco_lrc_generated_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let audio_path = dir.join("song.flac");
        let track = Track {
            path: audio_path.to_string_lossy().into_owned(),
            title: "Song".to_string(),
            artists: vec!["Artist".to_string()],
            ..Track::default()
        };
        let lrc = "[00:01.00]<00:01.00>Hola<00:01.40> <00:02.00>mundo";

        assert!(save_generated_lrc(&track, lrc, true, None).is_some());
        let saved = std::fs::read_to_string(dir.join("song.lrc")).unwrap();
        assert!(saved.contains(&format!("[re:{LRC_EDITOR}]")));
        assert!(saved.contains("<00:01.00>Hola"));

        std::fs::write(dir.join("song.lrc"), "user lyrics\n").unwrap();
        assert!(save_generated_lrc(&track, lrc, true, None).is_none());
        assert_eq!(
            std::fs::read_to_string(dir.join("song.lrc")).unwrap(),
            "user lyrics\n"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn agent_lrc_is_validated_and_backs_up_user_sidecars() {
        let dir = std::env::temp_dir().join(format!("ciacco_lrc_agent_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::create_dir_all(&dir);
        let track = Track {
            path: dir.join("song.flac").to_string_lossy().into_owned(),
            title: "Song".to_string(),
            artists: vec!["Artist".to_string()],
            ..Track::default()
        };

        assert_eq!(
            write_agent_lrc(&track, "sin timestamps", false, None).unwrap_err(),
            "invalid_lrc"
        );

        std::fs::write(dir.join("song.lrc"), "user lyrics\n").unwrap();
        assert!(sidecar_blocks_generated_lrc(&track));
        assert_eq!(
            write_agent_lrc(&track, "[00:01.00]Hola", false, None).unwrap_err(),
            "sidecar_exists"
        );
        assert_eq!(
            std::fs::read_to_string(dir.join("song.lrc")).unwrap(),
            "user lyrics\n"
        );

        assert_eq!(
            write_agent_lrc(&track, "[00:01.00]Hola", true, None).unwrap(),
            "sidecar"
        );
        assert_eq!(
            std::fs::read_to_string(dir.join("song.lrc")).unwrap(),
            "[00:01.00]Hola"
        );
        assert_eq!(
            std::fs::read_to_string(dir.join("song.lrc.bak")).unwrap(),
            "user lyrics\n"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn collapsed_word_times_in_ciacco_sidecar_fall_back_to_plain_text() {
        let dir = std::env::temp_dir().join(format!("ciacco_lrc_collapsed_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("song.lrc");
        std::fs::write(
            &path,
            "[ti:Song]\n[ar:Artist]\n[re:Ciacco]\n\
             [00:10.00]<00:10.00>Hola <00:10.00>mundo <00:10.00>cruel\n\
             [00:20.00]<00:20.00>Otra <00:20.00>linea\n",
        )
        .expect("failed to write collapsed lrc");

        let collapsed = read_sidecar(&path, "Song", "Artist").expect("sidecar");
        assert!(!collapsed.is_synced);
        assert!(!collapsed.has_word_timing);
        assert!(collapsed.lines.is_empty());
        assert_eq!(collapsed.text, "Hola mundo cruel\nOtra linea");

        std::fs::write(
            &path,
            "[ti:Song]\n[ar:Artist]\n[re:Ciacco]\n\
             [00:10.00]<00:10.00>Hola <00:10.50>mundo <00:11.00>cruel\n",
        )
        .expect("failed to write healthy lrc");
        let healthy = read_sidecar(&path, "Song", "Artist").expect("sidecar");
        assert!(healthy.is_synced);
        assert!(healthy.has_word_timing);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ignores_overflowing_and_out_of_range_lrc_timestamps() {
        let sample = "[999999999999999:00]Huge\n[00:01.00]Fine";
        let lines = parse_lrc(sample);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].text, "Fine");
    }

    #[test]
    fn reads_utf16_le_lrc_sidecar() {
        let path =
            std::env::temp_dir().join(format!("ciacco_lrc_utf16_{}.lrc", std::process::id()));
        let mut bytes = vec![0xFF, 0xFE];
        for unit in "[00:01.00]Hola\n".encode_utf16() {
            bytes.extend_from_slice(&unit.to_le_bytes());
        }
        std::fs::write(&path, bytes).expect("failed to write utf16 lrc");

        let content = read_lrc_file(&path).expect("expected utf16 lrc to be read");
        let _ = std::fs::remove_file(&path);

        let lines = parse_lrc(&content);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].text, "Hola");
    }

    fn fixture_record(
        title: &str,
        artist: &str,
        album: Option<&str>,
        duration: f64,
        word: bool,
    ) -> LrclibResponse {
        LrclibResponse {
            has_word_sync: None,
            lyricsfile: None,
            track_name: Some(title.into()),
            artist_name: Some(artist.into()),
            album_name: album.map(str::to_string),
            instrumental: false,
            duration: Some(duration),
            plain_lyrics: Some("Luz del sur".into()),
            synced_lyrics: Some(if word {
                "[00:03.100]<00:03.100>Luz <00:03.500>del <00:03.900>sur".into()
            } else {
                "[00:03.10]Luz del sur".into()
            }),
        }
    }

    #[test]
    fn remote_word_timing_only_wins_inside_a_verified_recording() {
        let track = Track {
            title: "Café de Medianoche".into(),
            artists: vec!["Dúo Calle".into(), "Lucía Paz".into()],
            album_title: "Edición del Sur".into(),
            duration_ms: 192_000,
            ..Track::default()
        };
        let identity = LyricsIdentity::for_track(&track, &track.title, &track.artists[0]).unwrap();
        let candidate = |title: &str, artist: &str, album: &str, secs: f64| {
            fixture_record(title, artist, Some(album), secs, true)
        };
        let artist = "Duo Calle feat. Lucia Paz";
        let album = "Edicion del Sur";
        let title = "Cafe de Medianoche";
        for bad in [
            candidate("Café de Medianoche II", artist, album, 192.0),
            candidate("Cafe de Medianoche (En vivo)", artist, album, 192.0),
            candidate("Cafe de Medianoche - Radio Edit", artist, album, 192.0),
            candidate(title, "Duo Calle feat. Lucia Pazos", album, 192.0),
            candidate(title, "Duo Calle feat. Otro", album, 192.0),
            candidate(title, artist, "Edición del Sur (En vivo)", 192.0),
            candidate(title, artist, album, 194.001),
            candidate(title, artist, album, f64::NAN),
            candidate(title, artist, album, f64::INFINITY),
        ] {
            assert!(select_lrclib_hit([bad], &identity).is_none());
        }
        let no_album = fixture_record(title, artist, None, 192.0, true);
        let exact = fixture_record(title, artist, Some(album), 192.0, false);
        let matched = select_lrclib_hit([no_album, exact], &identity).unwrap();
        assert_eq!(
            matched.timing(identity.duration_ms),
            Some(LyricsTiming::Line)
        );
        let matched = select_lrclib_hit(
            [
                fixture_record(title, artist, Some(album), 192.1, true),
                fixture_record(title, artist, Some(album), 192.0, false),
            ],
            &identity,
        )
        .unwrap();
        assert_eq!(
            matched.timing(identity.duration_ms),
            Some(LyricsTiming::Word)
        );
    }

    #[test]
    fn recording_identity_keeps_non_latin_letters_and_bounds_timing() {
        let track = Track {
            title: "月の光".into(),
            artists: vec!["空の音".into()],
            duration_ms: 16_500,
            ..Track::default()
        };
        let identity = LyricsIdentity::for_track(&track, &track.title, &track.artists[0]).unwrap();
        let mut out_of_range = fixture_record("月の光", "空の音", None, 16.5, true);
        out_of_range.synced_lyrics = Some("[00:03.10]<00:30.00>Luz".into());
        let matched = select_lrclib_hit([out_of_range], &identity).unwrap();
        assert_eq!(
            matched.timing(identity.duration_ms),
            Some(LyricsTiming::Plain)
        );
        assert!(select_lrclib_hit(
            [fixture_record("月の風", "空の音", None, 16.5, true)],
            &identity
        )
        .is_none());
    }

    #[test]
    fn validates_lrclib_search_hits_by_title_and_artist() {
        assert!(text_matches(
            "Natural",
            "Natural (Directo en el Cuartito de la Lavadora)"
        ));
        assert!(text_matches(
            "Árboles en el Tejado",
            "Arboles en el Tejado - Directo en el Cuartito de la Lavadora"
        ));
        assert!(!text_matches(
            "El Cuartito de la Lavadora",
            "Mi Refugio Chiquitito (Directo en el Cuartito de la Lavadora)"
        ));
        assert!(text_matches("Rupatrupa", "Rupatrupa"));
        assert!(!text_matches("Rupatrupa", "Otra Banda"));
    }
}
