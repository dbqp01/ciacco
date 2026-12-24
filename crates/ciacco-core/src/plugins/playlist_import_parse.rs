//! Pure, bounded import of user-supplied playlist descriptions. No file access,
//! network access, credential lookup, playback, or guessed recording identity.

use serde::Serialize;
use serde_json::Value;
use std::fmt;

const MAX_INPUT: usize = 4 * 1024 * 1024;
const MAX_ENTRIES: usize = 10_000;
const MAX_FIELDS: usize = 64;
const MAX_FIELD: usize = 16 * 1024;
const MAX_ARTISTS: usize = 64;
const MAX_DURATION_MS: u64 = 24 * 60 * 60 * 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum PlaylistImportFormat {
    M3u,
    Csv,
    Json,
    PublicUrl,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum PlaylistSourceProvider {
    Spotify,
    YouTube,
    AppleMusic,
    Deezer,
    Tidal,
}

/// A provider-specific track reference is data, never permission to fetch it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum PlaylistProvenance {
    M3u,
    Csv,
    Json,
    PublicUrl {
        provider: PlaylistSourceProvider,
        remote_id: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistImportEntry {
    /// Zero-based occurrence in source order, including unmatched entries.
    pub position: usize,
    pub title: String,
    pub artists: Vec<String>,
    pub album: Option<String>,
    pub duration_ms: Option<u64>,
    pub isrc: Option<String>,
    pub version: Option<String>,
    pub provenance: PlaylistProvenance,
}

/// A syntactically known playlist URL; public accessibility is not verified.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistPublicReference {
    pub provider: PlaylistSourceProvider,
    pub remote_id: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistImport {
    pub title: Option<String>,
    pub entries: Vec<PlaylistImportEntry>,
    pub source: Option<PlaylistPublicReference>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum PlaylistParseError {
    InputTooLarge,
    TooManyEntries,
    FieldTooLarge,
    Malformed,
    MissingMetadataHeaders,
    UnsupportedUrl,
}

impl fmt::Display for PlaylistParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InputTooLarge => "Playlist input exceeds the size limit",
            Self::TooManyEntries => "Playlist exceeds the entry limit",
            Self::FieldTooLarge => "Playlist field exceeds the size limit",
            Self::Malformed => "Malformed playlist description",
            Self::MissingMetadataHeaders => "CSV lacks recognized track metadata headers",
            Self::UnsupportedUrl => "Unsupported or unsafe playlist URL",
        })
    }
}
impl std::error::Error for PlaylistParseError {}

type ParseResult<T> = Result<T, PlaylistParseError>;

pub fn parse_playlist_import(
    input: &str,
    format: PlaylistImportFormat,
) -> ParseResult<PlaylistImport> {
    if input.len() > MAX_INPUT {
        return Err(PlaylistParseError::InputTooLarge);
    }
    let input = input.strip_prefix('\u{feff}').unwrap_or(input);
    match format {
        PlaylistImportFormat::M3u => parse_m3u(input),
        PlaylistImportFormat::Csv => parse_csv(input),
        PlaylistImportFormat::Json => parse_json(input),
        PlaylistImportFormat::PublicUrl => Ok(PlaylistImport {
            source: Some(parse_public_playlist_url(input)?),
            ..Default::default()
        }),
    }
}

fn clean(value: &str) -> ParseResult<String> {
    if value.len() > MAX_FIELD {
        return Err(PlaylistParseError::FieldTooLarge);
    }
    if value.contains('\0') {
        return Err(PlaylistParseError::Malformed);
    }
    Ok(value.trim().to_owned())
}

fn optional(value: &str) -> ParseResult<Option<String>> {
    let value = clean(value)?;
    Ok((!value.is_empty()).then_some(value))
}

fn artists(value: &str) -> ParseResult<Vec<String>> {
    if value.len() > MAX_FIELD {
        return Err(PlaylistParseError::FieldTooLarge);
    }
    let mut result = Vec::new();
    // Exportify uses semicolons. Commas may belong to an actual artist name.
    for artist in value.split(';') {
        if let Some(artist) = optional(artist)? {
            if result.len() == MAX_ARTISTS {
                return Err(PlaylistParseError::FieldTooLarge);
            }
            result.push(artist);
        }
    }
    Ok(result)
}

fn push(result: &mut PlaylistImport, mut entry: PlaylistImportEntry) -> ParseResult<()> {
    if result.entries.len() >= MAX_ENTRIES {
        return Err(PlaylistParseError::TooManyEntries);
    }
    entry.position = result.entries.len();
    result.entries.push(entry);
    Ok(())
}

fn blank(provenance: PlaylistProvenance) -> PlaylistImportEntry {
    PlaylistImportEntry {
        position: 0,
        title: String::new(),
        artists: Vec::new(),
        album: None,
        duration_ms: None,
        isrc: None,
        version: None,
        provenance,
    }
}

/// Normalize an explicit ISRC field only, not arbitrary metadata or URLs.
fn canonical_isrc(value: &str) -> Option<String> {
    let value = value.trim();
    if !matches!(value.len(), 12 | 15) || !value.is_ascii() {
        return None;
    }
    let normalized = if value.len() == 15 {
        let b = value.as_bytes();
        if b[2] != b'-' || b[6] != b'-' || b[9] != b'-' {
            return None;
        }
        value.replace('-', "")
    } else {
        value.to_owned()
    };
    let normalized = normalized.to_ascii_uppercase();
    let b = normalized.as_bytes();
    (b.len() == 12
        && b[..2].iter().all(u8::is_ascii_alphabetic)
        && b[2..5].iter().all(u8::is_ascii_alphanumeric)
        && b[5..].iter().all(u8::is_ascii_digit))
    .then_some(normalized)
}

fn millis(value: f64) -> Option<u64> {
    (value.is_finite() && value > 0.0 && value <= MAX_DURATION_MS as f64)
        .then(|| value.round() as u64)
        .filter(|ms| *ms > 0)
}

fn duration(value: &str, milliseconds: bool) -> Option<u64> {
    let value = value.trim();
    if value.len() > 32 {
        return None;
    }
    if !milliseconds && value.contains(':') {
        let fields: Vec<_> = value.split(':').collect();
        if !(2..=3).contains(&fields.len()) {
            return None;
        }
        let mut seconds = 0.0;
        for (index, field) in fields.iter().enumerate() {
            let n: f64 = field.parse().ok()?;
            if !n.is_finite()
                || n < 0.0
                || (index > 0 && n >= 60.0)
                || (index + 1 < fields.len() && n.fract() != 0.0)
            {
                return None;
            }
            seconds = seconds * 60.0 + n;
        }
        return millis(seconds * 1000.0);
    }
    let n: f64 = value.parse().ok()?;
    millis(if milliseconds { n } else { n * 1000.0 })
}

fn parse_m3u(input: &str) -> ParseResult<PlaylistImport> {
    let mut result = PlaylistImport::default();
    let mut entry = blank(PlaylistProvenance::M3u);
    let mut pending_label = None;
    let mut pending_metadata = false;
    let mut seen_isrc = false;
    for raw in input.lines() {
        let line = raw.trim();
        if line.len() > MAX_FIELD {
            return Err(PlaylistParseError::FieldTooLarge);
        }
        if line.contains('\0') {
            return Err(PlaylistParseError::Malformed);
        }
        if line.is_empty() {
            continue;
        }
        if line
            .get(..7)
            .is_some_and(|tag| tag.eq_ignore_ascii_case("#EXT-X-"))
        {
            // HLS segments are not playlist recording occurrences, even if
            // the manifest's case violates the HLS specification.
            return Err(PlaylistParseError::Malformed);
        }
        if let Some(name) = line.strip_prefix("#PLAYLIST:") {
            result.title = optional(name)?;
        } else if let Some(info) = line.strip_prefix("#EXTINF:") {
            if pending_label.is_some() {
                return Err(PlaylistParseError::Malformed);
            }
            pending_metadata = true;
            let (length, label) = info.split_once(',').ok_or(PlaylistParseError::Malformed)?;
            entry.duration_ms = duration(length, false);
            // Delay decoding the label until the location: EXTART may occur
            // before or after EXTINF. A conflicting title prefix must not
            // silently overwrite the explicit artist or lop off song text.
            pending_label = Some(label);
        } else if let Some(artist) = line.strip_prefix("#EXTART:") {
            pending_metadata = true;
            entry.artists = artists(artist)?;
        } else if let Some(album) = line.strip_prefix("#EXTALB:") {
            pending_metadata = true;
            entry.album = optional(album)?;
        } else if let Some(isrc) = line.strip_prefix("#EXTISRC:") {
            if seen_isrc {
                return Err(PlaylistParseError::Malformed);
            }
            seen_isrc = true;
            pending_metadata = true;
            entry.isrc = canonical_isrc(isrc);
        } else if let Some(version) = line.strip_prefix("#EXTVERSION:") {
            pending_metadata = true;
            entry.version = optional(version)?;
        } else if !line.starts_with('#') {
            if let Some(label) = pending_label.take() {
                entry.title = clean(label)?;
                if let Some((artist, title)) = label.split_once(" - ") {
                    let label_artists = artists(artist)?;
                    if !label_artists.is_empty() && entry.artists.is_empty() {
                        entry.artists = label_artists;
                        entry.title = clean(title)?;
                    } else if !label_artists.is_empty() && entry.artists == label_artists {
                        entry.title = clean(title)?;
                    }
                }
            }
            // Location text is deliberately discarded (local paths, private
            // URLs and credentials are not titles or matching evidence). An
            // exact known public track reference is distinct from a local path.
            if let Some(reference) = public_track_reference(line) {
                entry.provenance = reference;
            }
            push(&mut result, entry)?;
            entry = blank(PlaylistProvenance::M3u);
            pending_metadata = false;
            seen_isrc = false;
        }
    }
    if pending_metadata {
        return Err(PlaylistParseError::Malformed);
    }
    Ok(result)
}

fn header_key(value: &str) -> String {
    value
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .flat_map(char::to_lowercase)
        .collect()
}

fn delimiter(input: &str) -> char {
    let mut counts = [0; 3];
    let delimiters = [',', ';', '\t'];
    let mut quoted = false;
    for c in input.trim_start().chars() {
        if c == '"' {
            quoted = !quoted;
        } else if !quoted {
            if c == '\r' || c == '\n' {
                break;
            }
            if let Some(index) = delimiters.iter().position(|d| *d == c) {
                counts[index] += 1;
            }
        }
    }
    let index = (0..3).max_by_key(|i| (counts[*i], 2 - *i)).unwrap();
    delimiters[index]
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CsvState {
    Start,
    Bare,
    Quoted,
    Closed,
}

fn csv_field(row: &mut Vec<String>, field: &mut String) -> ParseResult<()> {
    if row.len() == MAX_FIELDS || field.len() > MAX_FIELD {
        return Err(PlaylistParseError::FieldTooLarge);
    }
    if field.contains('\0') {
        return Err(PlaylistParseError::Malformed);
    }
    row.push(std::mem::take(field));
    Ok(())
}

/// CSV records with escaped quotes, quoted delimiters/newlines, CRLF and LF;
/// limits checked incrementally, without a dependency or lossy splitting.
fn csv_rows(input: &str) -> ParseResult<Vec<Vec<String>>> {
    let delimiter = delimiter(input);
    let mut chars = input.chars().peekable();
    let mut state = CsvState::Start;
    let mut row = Vec::new();
    let mut field = String::new();
    let mut rows = Vec::new();
    while let Some(c) = chars.next() {
        if state == CsvState::Quoted {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    field.push('"');
                } else {
                    state = CsvState::Closed;
                }
            } else {
                field.push(c);
            }
        } else if c == delimiter || c == '\n' || c == '\r' {
            csv_field(&mut row, &mut field)?;
            state = CsvState::Start;
            if c != delimiter {
                if c == '\r' && chars.peek() == Some(&'\n') {
                    chars.next();
                }
                if row.iter().any(|f| !f.trim().is_empty()) {
                    if rows.len() > MAX_ENTRIES {
                        return Err(PlaylistParseError::TooManyEntries);
                    }
                    rows.push(std::mem::take(&mut row));
                } else {
                    row.clear();
                }
            }
        } else {
            match state {
                CsvState::Start if c == '"' => state = CsvState::Quoted,
                CsvState::Closed if c == ' ' => {}
                CsvState::Closed => return Err(PlaylistParseError::Malformed),
                _ if c == '"' => return Err(PlaylistParseError::Malformed),
                _ => {
                    field.push(c);
                    state = CsvState::Bare;
                }
            }
        }
        if field.len() > MAX_FIELD {
            return Err(PlaylistParseError::FieldTooLarge);
        }
    }
    if state == CsvState::Quoted {
        return Err(PlaylistParseError::Malformed);
    }
    if !row.is_empty() || !field.is_empty() || state == CsvState::Closed {
        csv_field(&mut row, &mut field)?;
        if row.iter().any(|f| !f.trim().is_empty()) {
            if rows.len() > MAX_ENTRIES {
                return Err(PlaylistParseError::TooManyEntries);
            }
            rows.push(row);
        }
    }
    Ok(rows)
}

fn column(headers: &[String], aliases: &[&str]) -> ParseResult<Option<usize>> {
    let mut matches = headers
        .iter()
        .enumerate()
        .filter(|(_, h)| aliases.contains(&h.as_str()))
        .map(|(i, _)| i);
    let first = matches.next();
    if matches.next().is_some() {
        return Err(PlaylistParseError::Malformed);
    }
    Ok(first)
}

fn parse_csv(input: &str) -> ParseResult<PlaylistImport> {
    let mut rows = csv_rows(input)?.into_iter();
    let headers: Vec<_> = rows
        .next()
        .ok_or(PlaylistParseError::MissingMetadataHeaders)?
        .iter()
        .map(|h| header_key(h))
        .collect();
    let title = column(
        &headers,
        &[
            "title",
            "trackname",
            "tracktitle",
            "songname",
            "song",
            "name",
        ],
    )?;
    let artist = column(
        &headers,
        &[
            "artist",
            "artists",
            "artistname",
            "artistnames",
            "trackartist",
            "trackartists",
        ],
    )?;
    let album = column(&headers, &["album", "albumname", "albumtitle"])?;
    let ms = column(
        &headers,
        &["durationms", "durationmilliseconds", "lengthms"],
    )?;
    let seconds = column(
        &headers,
        &["duration", "durationseconds", "length", "lengthseconds"],
    )?;
    let isrc = column(&headers, &["isrc", "trackisrc"])?;
    let version = column(&headers, &["version", "trackversion"])?;
    let reference = column(&headers, &["trackuri", "trackurl", "uri", "url"])?;
    if title.is_none() && isrc.is_none() && reference.is_none() {
        return Err(PlaylistParseError::MissingMetadataHeaders);
    }
    let mut result = PlaylistImport::default();
    for row in rows {
        if row.len() > headers.len() && row[headers.len()..].iter().any(|f| !f.trim().is_empty()) {
            return Err(PlaylistParseError::Malformed);
        }
        let value = |index: Option<usize>| {
            index
                .and_then(|i| row.get(i))
                .map(String::as_str)
                .unwrap_or("")
        };
        let mut entry = blank(PlaylistProvenance::Csv);
        entry.title = clean(value(title))?;
        entry.artists = artists(value(artist))?;
        entry.album = optional(value(album))?;
        entry.duration_ms = duration(value(ms), true).or_else(|| duration(value(seconds), false));
        entry.isrc = canonical_isrc(value(isrc));
        entry.version = optional(value(version))?;
        if let Some(reference) = public_track_reference(value(reference)) {
            entry.provenance = reference;
        }
        push(&mut result, entry)?;
    }
    Ok(result)
}

fn json_text<'a>(object: &'a Value, names: &[&str]) -> &'a str {
    names
        .iter()
        .find_map(|n| object.get(*n).and_then(Value::as_str))
        .unwrap_or("")
}

fn json_duration(object: &Value, names: &[&str], milliseconds: bool) -> Option<u64> {
    let field = names.iter().find_map(|n| object.get(*n))?;
    if let Some(value) = field.as_f64() {
        millis(if milliseconds { value } else { value * 1000.0 })
    } else {
        duration(field.as_str()?, milliseconds)
    }
}

fn json_artists(object: &Value) -> ParseResult<Vec<String>> {
    let Some(field) = object.get("artists").or_else(|| object.get("artist")) else {
        return Ok(vec![]);
    };
    if let Some(value) = field.as_str() {
        return artists(value);
    }
    let Some(array) = field.as_array() else {
        return Ok(vec![]);
    };
    if array.len() > MAX_ARTISTS {
        return Err(PlaylistParseError::FieldTooLarge);
    }
    array
        .iter()
        .map(|value| {
            optional(
                value
                    .as_str()
                    .or_else(|| value.get("name").and_then(Value::as_str))
                    .unwrap_or(""),
            )
        })
        .filter_map(|value| match value {
            Ok(None) => None,
            Ok(Some(v)) => Some(Ok(v)),
            Err(err) => Some(Err(err)),
        })
        .collect()
}

fn parse_json(input: &str) -> ParseResult<PlaylistImport> {
    let value: Value = serde_json::from_str(input).map_err(|_| PlaylistParseError::Malformed)?;
    let array = value
        .as_array()
        .or_else(|| value.get("entries").and_then(Value::as_array))
        .or_else(|| value.get("tracks").and_then(Value::as_array))
        .ok_or(PlaylistParseError::Malformed)?;
    if array.len() > MAX_ENTRIES {
        return Err(PlaylistParseError::TooManyEntries);
    }
    let mut result = PlaylistImport {
        title: optional(json_text(&value, &["title", "name"]))?,
        ..Default::default()
    };
    // Source URL is accepted only as known playlist reference; arbitrary links
    // are never fetched or stored. Unknown links don't invalidate track rows.
    let source = json_text(&value, &["sourceUrl", "playlistUrl"]);
    if !source.is_empty() {
        result.source = parse_public_playlist_url(source).ok();
    }
    for raw in array {
        let object = raw.get("track").unwrap_or(raw);
        let mut entry = blank(PlaylistProvenance::Json);
        entry.title = clean(json_text(object, &["title", "name", "trackName"]))?;
        entry.artists = json_artists(object)?;
        let album = json_text(object, &["albumName", "album"]);
        entry.album = optional(if album.is_empty() {
            object
                .get("album")
                .and_then(|x| x.get("name"))
                .and_then(Value::as_str)
                .unwrap_or("")
        } else {
            album
        })?;
        entry.duration_ms = json_duration(object, &["durationMs", "duration_ms"], true)
            .or_else(|| json_duration(object, &["duration", "durationSeconds"], false));
        entry.isrc = canonical_isrc(json_text(object, &["isrc", "ISRC"])).or_else(|| {
            object
                .get("external_ids")
                .and_then(|ids| ids.get("isrc"))
                .and_then(Value::as_str)
                .and_then(canonical_isrc)
        });
        entry.version = optional(json_text(object, &["version", "trackVersion"]))?;
        if let Some(reference) =
            public_track_reference(json_text(object, &["trackUrl", "trackUri", "url", "uri"]))
        {
            entry.provenance = reference;
        }
        push(&mut result, entry)?;
    }
    Ok(result)
}

fn safe_public_url(input: &str) -> ParseResult<reqwest::Url> {
    if input.len() > MAX_FIELD {
        return Err(PlaylistParseError::FieldTooLarge);
    }
    let input = input.trim();
    if !input.starts_with("https://")
        || input
            .chars()
            .any(|c| c.is_control() || c.is_whitespace() || c == '\\')
    {
        return Err(PlaylistParseError::UnsupportedUrl);
    }
    // Inspect the original authority/path before WHATWG URL normalization.
    // `Url::parse` may erase empty userinfo, an explicit default port, and
    // literal/encoded dot segments, obscuring a malformed/ambiguous reference.
    let rest = input
        .strip_prefix("https://")
        .ok_or(PlaylistParseError::UnsupportedUrl)?;
    let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..authority_end];
    if authority.is_empty()
        || !authority
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-'))
    {
        return Err(PlaylistParseError::UnsupportedUrl);
    }
    let raw_path = rest[authority_end..].split(['?', '#']).next().unwrap_or("");
    if let Some(path) = raw_path.strip_prefix('/') {
        let path = path.strip_suffix('/').unwrap_or(path);
        for segment in path.split('/') {
            let lower = segment.to_ascii_lowercase();
            let dots = lower.replace("%2e", ".");
            if segment.is_empty()
                || matches!(dots.as_str(), "." | "..")
                || lower.contains("%2f")
                || lower.contains("%5c")
            {
                return Err(PlaylistParseError::UnsupportedUrl);
            }
        }
    }
    let url = reqwest::Url::parse(input).map_err(|_| PlaylistParseError::UnsupportedUrl)?;
    if url.scheme() != "https"
        || !url.username().is_empty()
        || url.password().is_some()
        || url.port().is_some()
        || url.fragment().is_some()
    {
        return Err(PlaylistParseError::UnsupportedUrl);
    }
    Ok(url)
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn share_query(url: &reqwest::Url, identity_key: Option<&str>) -> bool {
    url.query_pairs().all(|(key, _)| {
        matches!(
            key.as_ref(),
            "si" | "utm_source" | "utm_medium" | "utm_campaign"
        ) || identity_key == Some(key.as_ref())
    })
}

fn public_track_reference(input: &str) -> Option<PlaylistProvenance> {
    let spotify_id = |id: &str| id.len() == 22 && id.bytes().all(|b| b.is_ascii_alphanumeric());
    if let Some(id) = input
        .trim()
        .strip_prefix("spotify:track:")
        .filter(|id| spotify_id(id))
    {
        return Some(PlaylistProvenance::PublicUrl {
            provider: PlaylistSourceProvider::Spotify,
            remote_id: id.into(),
        });
    }
    let url = safe_public_url(input).ok()?;
    let parts: Vec<_> = url
        .path_segments()?
        .filter(|part| !part.is_empty())
        .collect();
    let numeric = |id: &str| valid_id(id) && id.bytes().all(|b| b.is_ascii_digit());
    let (provider, id) = match (url.host_str(), parts.as_slice()) {
        (Some("open.spotify.com"), ["track", id]) if spotify_id(id) => {
            (PlaylistSourceProvider::Spotify, (*id).to_owned())
        }
        (Some("www.youtube.com" | "youtube.com" | "music.youtube.com"), ["watch"]) => {
            let mut ids = url
                .query_pairs()
                .filter(|(key, _)| key == "v")
                .map(|(_, id)| id.into_owned());
            let id = ids.next()?;
            if ids.next().is_some() || id.len() != 11 || !valid_id(&id) {
                return None;
            }
            (PlaylistSourceProvider::YouTube, id)
        }
        (Some("www.deezer.com" | "deezer.com"), ["track", id]) if numeric(id) => {
            (PlaylistSourceProvider::Deezer, (*id).to_owned())
        }
        (Some("tidal.com" | "www.tidal.com"), ["browse", "track", id]) if numeric(id) => {
            (PlaylistSourceProvider::Tidal, (*id).to_owned())
        }
        _ => return None,
    };
    if !share_query(
        &url,
        (provider == PlaylistSourceProvider::YouTube).then_some("v"),
    ) {
        return None;
    }
    Some(PlaylistProvenance::PublicUrl {
        provider,
        remote_id: id,
    })
}

/// Recognize a small public URL syntax allowlist. No DNS or HTTP; no original
/// URL (query, fragment, credentials, local paths) is returned or persisted.
pub fn parse_public_playlist_url(input: &str) -> ParseResult<PlaylistPublicReference> {
    let url = safe_public_url(input)?;
    let parts: Vec<_> = url
        .path_segments()
        .ok_or(PlaylistParseError::UnsupportedUrl)?
        .filter(|part| !part.is_empty())
        .collect();
    let (provider, id) = match (url.host_str(), parts.as_slice()) {
        (Some("open.spotify.com"), ["playlist", id])
            if id.len() == 22 && id.bytes().all(|b| b.is_ascii_alphanumeric()) =>
        {
            (PlaylistSourceProvider::Spotify, (*id).to_owned())
        }
        (Some("www.youtube.com" | "youtube.com" | "music.youtube.com"), ["playlist"]) => {
            let mut ids = url
                .query_pairs()
                .filter(|(key, _)| key == "list")
                .map(|(_, id)| id.into_owned());
            let id = ids.next().ok_or(PlaylistParseError::UnsupportedUrl)?;
            if ids.next().is_some()
                || !valid_id(&id)
                || id.len() < 10
                || id.starts_with("RD")
                || id.starts_with("LL")
                || id.starts_with("WL")
            {
                return Err(PlaylistParseError::UnsupportedUrl);
            }
            (PlaylistSourceProvider::YouTube, id)
        }
        (Some("music.apple.com"), [region, "playlist", _, id])
            if region.len() == 2
                && region.bytes().all(|b| b.is_ascii_alphabetic())
                && id.starts_with("pl.")
                && valid_id(&id[3..]) =>
        {
            (PlaylistSourceProvider::AppleMusic, (*id).to_owned())
        }
        (Some("www.deezer.com" | "deezer.com"), ["playlist", id])
            if valid_id(id) && id.bytes().all(|b| b.is_ascii_digit()) =>
        {
            (PlaylistSourceProvider::Deezer, (*id).to_owned())
        }
        (Some("www.deezer.com" | "deezer.com"), [locale, "playlist", id])
            if locale.len() == 2
                && locale.bytes().all(|b| b.is_ascii_alphabetic())
                && valid_id(id)
                && id.bytes().all(|b| b.is_ascii_digit()) =>
        {
            (PlaylistSourceProvider::Deezer, (*id).to_owned())
        }
        (Some("tidal.com" | "www.tidal.com"), ["browse", "playlist", id]) if valid_id(id) => {
            (PlaylistSourceProvider::Tidal, (*id).to_owned())
        }
        _ => return Err(PlaylistParseError::UnsupportedUrl),
    };
    // Known share tracking parameters are discarded; reject credentials and
    // unexpected routing parameters regardless of whether they would be used.
    if !share_query(
        &url,
        (provider == PlaylistSourceProvider::YouTube).then_some("list"),
    ) {
        return Err(PlaylistParseError::UnsupportedUrl);
    }
    Ok(PlaylistPublicReference {
        provider,
        remote_id: id,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const SPOTIFY: &str = "0123456789ABCDEFGHIJKL";

    #[test]
    fn m3u_keeps_occurrences_metadata_and_no_local_paths() {
        let data = "\u{feff}#EXTM3U\r\n#PLAYLIST:Fixture\r\n#EXTINF:123.5,Artist - Title (Live)\r\n#EXTALB:Album\r\nX:\\Private\\track.flac\r\n#EXTINF:123.5,Artist - Title (Live)\r\nX:\\Private\\track.flac\r\nhttps://untrusted.invalid/secret?token=hidden\r\n";
        let parsed = parse_playlist_import(data, PlaylistImportFormat::M3u).unwrap();
        assert_eq!(parsed.title.as_deref(), Some("Fixture"));
        assert_eq!(parsed.entries.len(), 3);
        assert_eq!(parsed.entries[0].title, "Title (Live)");
        assert_eq!(parsed.entries[0].artists, ["Artist"]);
        assert_eq!(parsed.entries[0].album.as_deref(), Some("Album"));
        assert_eq!(parsed.entries[0].duration_ms, Some(123_500));
        assert_eq!(parsed.entries[1].title, parsed.entries[0].title);
        assert_eq!(parsed.entries[1].position, 1);
        assert!(parsed.entries[2].title.is_empty());
        assert!(parsed.entries[2].artists.is_empty());
        assert!(!format!("{parsed:?}").contains("Private"));
        assert!(!format!("{parsed:?}").contains("token=hidden"));
        let data = format!("#EXTM3U\nhttps://open.spotify.com/track/{SPOTIFY}?si=discard\n");
        let parsed = parse_playlist_import(&data, PlaylistImportFormat::M3u).unwrap();
        assert_eq!(
            parsed.entries[0].provenance,
            PlaylistProvenance::PublicUrl {
                provider: PlaylistSourceProvider::Spotify,
                remote_id: SPOTIFY.into()
            }
        );
        assert!(parsed.entries[0].title.is_empty());
    }

    #[test]
    fn csv_exportify_quoted_fields_bom_versions_and_explicit_isrc() {
        let data = format!("\u{feff}Track URI,Track Name,Album Name,Artist Name(s),Duration (ms),ISRC,Version\r\nspotify:track:{SPOTIFY},\"Title, \"\"Live\"\"\",Album,\"One;Two, Jr.\",183456,us-abc-24-00001,Live\r\n,,Album,,0,invalid,\r\n");
        let parsed = parse_playlist_import(&data, PlaylistImportFormat::Csv).unwrap();
        assert_eq!(parsed.entries.len(), 2);
        let entry = &parsed.entries[0];
        assert_eq!(entry.title, "Title, \"Live\"");
        assert_eq!(entry.artists, ["One", "Two, Jr."]);
        assert_eq!(entry.duration_ms, Some(183456));
        assert_eq!(entry.isrc.as_deref(), Some("USABC2400001"));
        assert_eq!(entry.version.as_deref(), Some("Live"));
        assert_eq!(
            entry.provenance,
            PlaylistProvenance::PublicUrl {
                provider: PlaylistSourceProvider::Spotify,
                remote_id: SPOTIFY.into()
            }
        );
        assert_eq!(parsed.entries[1].position, 1);
        assert!(parsed.entries[1].title.is_empty());
        assert_eq!(parsed.entries[1].isrc, None);
        assert_eq!(parsed.entries[1].duration_ms, None);
    }

    #[test]
    fn csv_generic_delimiters_quoted_newlines_and_duplicates() {
        let data = "Title;Artist;Duration\n\"First\nLine\";Artist;3:07.5\nSame;Artist;60\nSame;Artist;60\n";
        let parsed = parse_playlist_import(data, PlaylistImportFormat::Csv).unwrap();
        assert_eq!(parsed.entries[0].title, "First\nLine");
        assert_eq!(parsed.entries[0].duration_ms, Some(187_500));
        assert_eq!(parsed.entries[1].title, parsed.entries[2].title);
        assert_eq!(parsed.entries[2].position, 2);
        let parsed = parse_playlist_import(
            "title\tartist\tdurationMs\nA\tB\t1000",
            PlaylistImportFormat::Csv,
        )
        .unwrap();
        assert_eq!(parsed.entries[0].duration_ms, Some(1000));
    }

    #[test]
    fn structured_json_metadata_and_unknown_rows() {
        let data = json!({"name":"Fixture", "sourceUrl": format!("https://open.spotify.com/playlist/{SPOTIFY}?si=discard"), "tracks":[
            {"track":{"name":"Title (Remaster)", "artists":[{"name":"Artist"},"Guest"], "album":{"name":"Album"}, "duration_ms":123_000, "external_ids":{"isrc":"USABC2400001"}, "version":"Remaster"}},
            {"title":"ISRC-looking USABC2400001 but not explicit", "artists":"Artist", "duration":"2:03"},
            null,
            {"title":"Title (Remaster)", "artists":["Artist","Guest"]}
        ]}).to_string();
        let parsed = parse_playlist_import(&data, PlaylistImportFormat::Json).unwrap();
        assert_eq!(parsed.title.as_deref(), Some("Fixture"));
        assert_eq!(parsed.source.unwrap().remote_id, SPOTIFY);
        assert_eq!(parsed.entries.len(), 4);
        assert_eq!(parsed.entries[0].album.as_deref(), Some("Album"));
        assert_eq!(parsed.entries[0].artists, ["Artist", "Guest"]);
        assert_eq!(parsed.entries[0].version.as_deref(), Some("Remaster"));
        assert_eq!(parsed.entries[0].isrc.as_deref(), Some("USABC2400001"));
        assert_eq!(parsed.entries[1].isrc, None);
        assert_eq!(parsed.entries[1].duration_ms, Some(123_000));
        assert!(parsed.entries[2].title.is_empty());
        assert_eq!(parsed.entries[3].position, 3);
    }

    #[test]
    fn playlist_urls_strict_allowlist_returns_metadata_only() {
        let value = parse_playlist_import(
            &format!("https://open.spotify.com/playlist/{SPOTIFY}?si=ignored"),
            PlaylistImportFormat::PublicUrl,
        )
        .unwrap();
        assert!(value.entries.is_empty());
        assert_eq!(
            value.source.unwrap(),
            PlaylistPublicReference {
                provider: PlaylistSourceProvider::Spotify,
                remote_id: SPOTIFY.into()
            }
        );
        for url in [
            "https://music.youtube.com/playlist?list=PL123456789_abc&si=ignored",
            "https://music.apple.com/us/playlist/sample/pl.123abc",
            "https://www.deezer.com/en/playlist/123456",
            "https://tidal.com/browse/playlist/12345678-1234-1234-1234-123456789012",
        ] {
            assert!(parse_public_playlist_url(url).is_ok(), "{url}");
        }
        for url in [
            "http://music.youtube.com/playlist?list=PL123456789_abc",
            "https://127.0.0.1/playlist/123456",
            "https://[::1]/playlist/123456",
            "https://www.youtube.com.invalid/playlist?list=PL123456789_abc",
            "https://user:secret@www.youtube.com/playlist?list=PL123456789_abc",
            "https://www.youtube.com:8443/playlist?list=PL123456789_abc",
            "https://www.youtube.com/playlist?list=PL123456789_abc&list=PL987654321_abc",
            "https://www.youtube.com/playlist?list=PL123456789_abc&access_token=secret",
            "https://www.youtube.com/playlist?list=WL",
            "https://www.youtube.com/playlist?list=LL123456789_abc",
            "https://www.youtube.com/playlist?list=RD123456789_abc",
            "https://www.youtube.com/playlist?list=../../etc",
            "https://www.youtube.com/playlist?list=PL123456789_abc#secret",
            "https://www.youtube.com/watch?v=PL123456789_abc",
            "https:\\www.youtube.com\\playlist?list=PL123456789_abc",
        ] {
            assert_eq!(
                parse_public_playlist_url(url),
                Err(PlaylistParseError::UnsupportedUrl),
                "{url}"
            );
        }
    }

    #[test]
    fn malformed_and_limits_are_bounded() {
        assert_eq!(
            parse_playlist_import(&"x".repeat(MAX_INPUT + 1), PlaylistImportFormat::M3u),
            Err(PlaylistParseError::InputTooLarge)
        );
        assert_eq!(
            parse_playlist_import(
                &format!("title\n{}", "x".repeat(MAX_FIELD + 1)),
                PlaylistImportFormat::Csv
            ),
            Err(PlaylistParseError::FieldTooLarge)
        );
        assert_eq!(
            parse_playlist_import(
                &format!("title\n{}", "a\n".repeat(MAX_ENTRIES + 1)),
                PlaylistImportFormat::Csv
            ),
            Err(PlaylistParseError::TooManyEntries)
        );
        assert_eq!(
            parse_playlist_import(
                &format!("title{}", ",x".repeat(MAX_FIELDS)),
                PlaylistImportFormat::Csv
            ),
            Err(PlaylistParseError::FieldTooLarge)
        );
        assert_eq!(
            parse_playlist_import("title,artist\n\"open,B", PlaylistImportFormat::Csv),
            Err(PlaylistParseError::Malformed)
        );
        assert_eq!(
            parse_playlist_import("title,trackname\na,b", PlaylistImportFormat::Csv),
            Err(PlaylistParseError::Malformed)
        );
        assert_eq!(
            parse_playlist_import("#EXTINF:1,A - B", PlaylistImportFormat::M3u),
            Err(PlaylistParseError::Malformed)
        );
        assert_eq!(
            parse_playlist_import(
                "#EXTM3U\n#EXT-X-TARGETDURATION:10\nsegment.ts",
                PlaylistImportFormat::M3u
            ),
            Err(PlaylistParseError::Malformed)
        );
        assert_eq!(
            parse_playlist_import("{\"tracks\":", PlaylistImportFormat::Json),
            Err(PlaylistParseError::Malformed)
        );
        assert_eq!(
            parse_playlist_import("{\"tracks\":{}}", PlaylistImportFormat::Json),
            Err(PlaylistParseError::Malformed)
        );
    }

    #[test]
    fn unicode_csv_and_json_preserve_exact_text_credits_and_occurrence_order() {
        // Keep composed/decomposed accents and scripts literal in the parse
        // result; normalization is a separate matching concern.
        let first = "Caf\u{e9}, \u{6771}\u{4eac}";
        let second = "Cafe\u{301}\n\"\u{0417}\u{0432}\u{0443}\u{043a}\"";
        let latin = "Beyonc\u{e9}";
        let cjk = "\u{97f3}\u{697d}";
        let cyrillic = "\u{041c}\u{0443}\u{0437}\u{044b}\u{043a}\u{0430}";
        let csv = format!(
            "\u{feff}Track Name,Artist Name(s),Duration (ms)\r\n\"{first}\",\"{latin};{cjk}\",1000\r\n\"{}\",\"{cyrillic}\",2000\r\n\"{first}\",\"{latin};{cjk}\",1000\r\n",
            second.replace('"', "\"\"")
        );
        let json = json!({"tracks":[
            {"title":first,"artists":[latin,cjk],"durationMs":1000},
            {"title":second,"artists":[cyrillic],"durationMs":2000},
            {"title":first,"artists":[latin,cjk],"durationMs":1000},
        ]})
        .to_string();
        for (data, format, provenance) in [
            (csv, PlaylistImportFormat::Csv, PlaylistProvenance::Csv),
            (json, PlaylistImportFormat::Json, PlaylistProvenance::Json),
        ] {
            let parsed = parse_playlist_import(&data, format).unwrap();
            assert_eq!(parsed.entries.len(), 3);
            for (position, entry) in parsed.entries.iter().enumerate() {
                assert_eq!(entry.position, position);
                assert_eq!(entry.provenance, provenance);
            }
            assert_eq!(parsed.entries[0].title, first);
            assert_eq!(parsed.entries[0].artists, [latin, cjk]);
            assert_eq!(parsed.entries[1].title, second);
            assert_eq!(parsed.entries[1].artists, [cyrillic]);
            assert_eq!(parsed.entries[1].duration_ms, Some(2000));
            assert_eq!(parsed.entries[2].title, first);
            assert_eq!(parsed.entries[2].artists, parsed.entries[0].artists);
        }
    }

    #[test]
    fn m3u_explicit_artist_is_independent_of_tag_order_and_location_is_never_metadata() {
        let artist = "\u{4f8b}\u{97f3}";
        let title = "Cancion - \u{96e8}";
        let data = format!(
            "\u{feff}#EXTM3U\r\n#EXTART:{artist}\r\n#EXTINF:1,{title}\r\nX:\\Private\\opaque.bin\r\n#EXTINF:1,{title}\r\n#EXTART:{artist}\r\nhttps://example.invalid/download?token=secret\r\n#EXTINF:1,{artist} - {title}\r\n#EXTART:{artist}\r\n../opaque.bin\r\nX:\\Private\\opaque.bin\r\n"
        );
        let parsed = parse_playlist_import(&data, PlaylistImportFormat::M3u).unwrap();
        assert_eq!(parsed.entries.len(), 4);
        for (position, entry) in parsed.entries.iter().take(3).enumerate() {
            assert_eq!(entry.position, position);
            assert_eq!(entry.title, title);
            assert_eq!(entry.artists, [artist]);
            assert_eq!(entry.provenance, PlaylistProvenance::M3u);
        }
        assert_eq!(parsed.entries[3].position, 3);
        assert!(parsed.entries[3].title.is_empty());
        assert!(parsed.entries[3].artists.is_empty());
        let debug = format!("{parsed:?}");
        assert!(!debug.contains("opaque.bin"));
        assert!(!debug.contains("token=secret"));
    }

    #[test]
    fn raw_url_ambiguities_are_rejected_before_canonicalization() {
        for url in [
            "https://@www.youtube.com/playlist?list=PL123456789_abc",
            "https://www.youtube.com:443/playlist?list=PL123456789_abc",
            "https://%77ww.youtube.com/playlist?list=PL123456789_abc",
            "https:///www.youtube.com/playlist?list=PL123456789_abc",
            "https://www.youtube.com/elsewhere/../playlist?list=PL123456789_abc",
            "https://www.youtube.com/elsewhere/%2e%2E/playlist?list=PL123456789_abc",
            "https://www.youtube.com/elsewhere/.%2e/playlist?list=PL123456789_abc",
            "https://www.youtube.com/./playlist?list=PL123456789_abc",
            "https://www.youtube.com//playlist?list=PL123456789_abc",
            "https://www.youtube.com/playlist?list=PL123456789_abc&%61ccess_token=secret",
            "https://music.apple.com/us/playlist/hidden%2froute/pl.123abc",
            "https://music.apple.com/us/playlist/hidden%5Croute/pl.123abc",
            "https://www.youtube.com@127.0.0.1/playlist?list=PL123456789_abc",
            "https://[::ffff:127.0.0.1]/playlist?list=PL123456789_abc",
            "https://2130706433/playlist?list=PL123456789_abc",
        ] {
            assert_eq!(
                parse_public_playlist_url(url),
                Err(PlaylistParseError::UnsupportedUrl),
                "{url}"
            );
        }
        assert!(parse_public_playlist_url(
            "https://music.apple.com/us/playlist/caf%C3%A9-%E9%9F%B3%E6%A5%BD/pl.123abc"
        )
        .is_ok());
        let raw = "https://www.youtube.com/hidden/%2E%2e/watch?v=0123456789A";
        assert!(public_track_reference(raw).is_none());
        let m3u = parse_playlist_import(raw, PlaylistImportFormat::M3u).unwrap();
        assert!(m3u.entries[0].title.is_empty());
        assert_eq!(m3u.entries[0].provenance, PlaylistProvenance::M3u);
    }

    #[test]
    fn utf8_byte_limits_and_malformed_m3u_json_are_bounded() {
        let wide = "\u{6771}".repeat(MAX_FIELD / 3 + 1);
        let csv = format!("title,artist\n\"{wide}\",Fixture");
        let json = json!({"tracks":[{"title":wide}]}).to_string();
        assert_eq!(
            parse_playlist_import(&csv, PlaylistImportFormat::Csv),
            Err(PlaylistParseError::FieldTooLarge)
        );
        assert_eq!(
            parse_playlist_import(&json, PlaylistImportFormat::Json),
            Err(PlaylistParseError::FieldTooLarge)
        );
        let excessive_artists =
            json!({"tracks":[{"title":"Fixture","artists":vec!["Artist"; MAX_ARTISTS + 1]}]})
                .to_string();
        assert_eq!(
            parse_playlist_import(&excessive_artists, PlaylistImportFormat::Json),
            Err(PlaylistParseError::FieldTooLarge)
        );
        let many_json_rows = json!(vec![Value::Null; MAX_ENTRIES + 1]).to_string();
        assert_eq!(
            parse_playlist_import(&many_json_rows, PlaylistImportFormat::Json),
            Err(PlaylistParseError::TooManyEntries)
        );
        let many_m3u_rows = "opaque-fixture.bin\n".repeat(MAX_ENTRIES + 1);
        assert_eq!(
            parse_playlist_import(&many_m3u_rows, PlaylistImportFormat::M3u),
            Err(PlaylistParseError::TooManyEntries)
        );
        for data in [
            "#EXTM3U\n#ext-x-targetduration:10\nopaque.ts",
            "#EXTM3U\nopaque\0.bin",
            "#EXTM3U\n#EXTART:Orphan",
            "#EXTM3U\n#EXTALB:Orphan",
            "#EXTM3U\n#EXTISRC:USABC2400001\n#EXTISRC:USABC2400002\nopaque.bin",
        ] {
            assert_eq!(
                parse_playlist_import(data, PlaylistImportFormat::M3u),
                Err(PlaylistParseError::Malformed)
            );
        }
        assert_eq!(
            parse_playlist_import(&" ".repeat(MAX_INPUT + 1), PlaylistImportFormat::Json),
            Err(PlaylistParseError::InputTooLarge)
        );
    }

    #[test]
    fn serialize_only_preview_data_keeps_camel_case_and_no_original_url() {
        let data = format!("#EXTM3U\n#EXTINF:1,Fixture - Title\nhttps://open.spotify.com/track/{SPOTIFY}?si=discarded\n");
        let parsed = parse_playlist_import(&data, PlaylistImportFormat::M3u).unwrap();
        let preview = serde_json::to_value(parsed).unwrap();
        let row = &preview["entries"][0];
        assert_eq!(row["durationMs"], json!(1000));
        assert_eq!(row["position"], json!(0));
        assert_eq!(
            row["provenance"],
            json!({"kind":"publicUrl","provider":"spotify","remoteId":SPOTIFY})
        );
        let serial = preview.to_string();
        assert!(!serial.contains("https://"));
        assert!(!serial.contains("discarded"));
        assert_eq!(
            serde_json::to_value(PlaylistImportFormat::PublicUrl).unwrap(),
            json!("publicUrl")
        );
        assert_eq!(
            serde_json::to_value(PlaylistSourceProvider::AppleMusic).unwrap(),
            json!("appleMusic")
        );
    }
}
