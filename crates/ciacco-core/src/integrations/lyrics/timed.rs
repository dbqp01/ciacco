//! Read Lyricsfile 1.0 and a local TTML sidecar into the existing enhanced-LRC
//! path. No remote document is ever saved as YAML/XML or interpreted as markup.
use super::{credit_key, recording_key, LrclibResponse, MAX_LRC_BYTES};
use serde::Deserialize;
use std::fmt::Write;

mod ttml;

pub(super) fn read_ttml(path: &std::path::Path, duration: u64) -> Option<super::LyricsResult> {
    if duration == 0 {
        return None;
    }
    let path = path.with_extension("ttml");
    if !std::fs::symlink_metadata(&path).ok()?.is_file() {
        return None;
    }
    let raw = super::read_lrc_file(&path)?;
    let lrc = ttml::parse(&raw, duration)?;
    let lines = super::parse_lrc(&lrc);
    if lines.is_empty() {
        return None;
    }
    Some(super::LyricsResult {
        source: super::LyricsSource::Lrc,
        text: lines
            .iter()
            .map(|l| l.text.as_str())
            .collect::<Vec<_>>()
            .join("\n"),
        is_synced: true,
        has_word_timing: super::lrc_has_word_timings(&lrc),
        lines,
        // Never hand a TTML path to code that writes .lrc edits.
        ..Default::default()
    })
}

// https://github.com/tranxuanthang/lyricsfile/blob/main/SPECIFICATION.md
#[derive(Deserialize)]
struct Document {
    version: String,
    metadata: Metadata,
    #[serde(default)]
    lines: Vec<Line>,
    plain: Option<String>,
}

#[derive(Deserialize)]
struct Metadata {
    title: String,
    artist: String,
    album: Option<String>,
    duration_ms: Option<u64>,
    offset_ms: Option<i64>,
    #[serde(default)]
    instrumental: bool,
}

#[derive(Deserialize, Default)]
struct Line {
    text: String,
    start_ms: u64,
    end_ms: Option<u64>,
    #[serde(default)]
    words: Vec<Word>,
}

#[derive(Deserialize, Default)]
struct Word {
    text: String,
    start_ms: u64,
    end_ms: Option<u64>,
}

const MAX_DOCUMENT: usize = 512 * 1024;
const MAX_LINES: usize = 4096;
const MAX_WORDS_PER_LINE: usize = 512;

fn parse_document(raw: &str) -> Option<Document> {
    if raw.len() > MAX_DOCUMENT {
        return None;
    }
    let mut limits = serde_saphyr::Budget::default();
    limits.max_documents = 1;
    limits.max_total_scalar_bytes = MAX_DOCUMENT;
    limits.max_nodes = 80_000;
    limits.max_events = 120_000;
    limits.max_depth = 12;
    limits.max_aliases = 0;
    limits.max_anchors = 0;
    let mut options = serde_saphyr::Options::default();
    options.budget = Some(limits);
    options.merge_keys = serde_saphyr::MergeKeyPolicy::Error;
    options.duplicate_keys = serde_saphyr::DuplicateKeyPolicy::Error;
    options.reject_unsupported_tags = true;
    options.reject_tagged_field_names = true;
    let doc: Document = serde_saphyr::from_str_with_options(raw, options).ok()?;
    (doc.version == "1.0" && !doc.metadata.instrumental).then_some(doc)
}

fn stamp(ms: u64) -> String {
    format!("{:02}:{:02}.{:03}", ms / 60_000, ms / 1000 % 60, ms % 1000)
}

fn valid_span(start: u64, end: Option<u64>, limit: u64) -> bool {
    start <= limit && end.is_none_or(|e| start < e && e <= limit)
}

fn encode_words(line: &Line, limit: u64) -> Option<String> {
    let mut out = String::new();
    let mut remaining = line.text.trim();
    let mut previous = None;
    if line.words.len() > MAX_WORDS_PER_LINE
        || (line.words.len() == 1 && line.text.split_whitespace().nth(1).is_some())
        || line
            .words
            .windows(3)
            .any(|w| w[2].start_ms.saturating_sub(w[0].start_ms) <= 20)
    {
        return None;
    }
    for word in &line.words {
        let token = word.text.trim();
        if token.is_empty()
            || word.start_ms < line.start_ms
            || previous.is_some_and(|t| word.start_ms <= t)
            || !valid_span(word.start_ms, word.end_ms, limit)
        {
            return None;
        }
        // Keep inter-word whitespace from the line, not an inferred space
        // between every two timestamps (syllables and CJK have no separator).
        let next = remaining.trim_start();
        out.push_str(&remaining[..remaining.len() - next.len()]);
        remaining = next.strip_prefix(token)?;
        write!(out, "<{}>{token}", stamp(word.start_ms)).ok()?;
        if let Some(end) = word.end_ms {
            write!(out, "<{}>", stamp(end)).ok()?;
        }
        previous = Some(word.start_ms);
    }
    remaining.is_empty().then_some(out)
}

/// Encode only explicit intervals. A broken segment drops that line back to
/// its original text and line time; it never moves a word to make it fit.
fn encode_lines(lines: &[Line], duration: u64, word_sync: bool) -> Option<String> {
    if lines.is_empty() || lines.len() > MAX_LINES {
        return None;
    }
    let mut out = String::new();
    let mut previous = 0;
    for line in lines {
        let text = line.text.trim();
        if line.start_ms < previous
            || !valid_span(line.start_ms, line.end_ms, duration)
            || text.contains(['\n', '\r', '\0'])
            || super::split_at_word_tag(text).1.is_some()
            || text
                .strip_prefix('[')
                .and_then(|s| s.split_once(']'))
                .is_some_and(|(s, _)| super::parse_lrc_timestamp(s).is_some())
        {
            return None;
        }
        let segments = if word_sync && !line.words.is_empty() {
            encode_words(line, line.end_ms.unwrap_or(duration))
        } else {
            None
        };
        writeln!(
            out,
            "[{}]{}",
            stamp(line.start_ms),
            segments.as_deref().unwrap_or(text)
        )
        .ok()?;
        if out.len() > MAX_LRC_BYTES as usize {
            return None;
        }
        previous = line.start_ms;
    }
    Some(out)
}

/// Called *after* matching the outer record. A contradictory nested identity
/// cannot promote a different performance. Legacy line/plain fields remain
/// available even if the richer payload is malformed or unsupported.
pub(super) fn promote_lyricsfile(hit: &mut LrclibResponse, duration: Option<u64>) {
    let Some(raw) = hit.lyricsfile.take() else {
        return;
    };
    if hit.has_word_sync == Some(false)
        && hit
            .synced_lyrics
            .as_deref()
            .is_some_and(|s| !s.trim().is_empty())
    {
        return;
    }
    let Some(doc) = parse_document(&raw) else {
        return;
    };
    let meta = &doc.metadata;
    let album = meta.album.as_deref().unwrap_or_default();
    let record_album = hit.album_name.as_deref().unwrap_or_default();
    if recording_key(&meta.title) != recording_key(hit.track_name.as_deref().unwrap_or_default())
        || credit_key(&meta.artist) != credit_key(hit.artist_name.as_deref().unwrap_or_default())
        || (!album.is_empty()
            && !record_album.is_empty()
            && recording_key(album) != recording_key(record_album))
        || meta
            .duration_ms
            .zip(duration)
            .is_some_and(|(a, b)| a.abs_diff(b) > 2000)
    {
        return;
    }
    if hit
        .plain_lyrics
        .as_deref()
        .is_none_or(|s| s.trim().is_empty())
    {
        hit.plain_lyrics = doc.plain;
    }
    // Nonzero offsets have no defined semantics in the 1.0 draft.
    let Some(duration) = duration.filter(|_| meta.offset_ms.unwrap_or(0) == 0) else {
        return;
    };
    let Some(lrc) = encode_lines(&doc.lines, duration, hit.has_word_sync != Some(false)) else {
        return;
    };
    if super::lrc_has_word_timings(&lrc)
        || hit
            .synced_lyrics
            .as_deref()
            .is_none_or(|s| s.trim().is_empty())
    {
        hit.synced_lyrics = Some(lrc);
    }
}
