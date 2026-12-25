//! Reusable domain operations for lyrics versions, edits and sidecar safety.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;

use crate::db::{Database, StoredLyrics};
use crate::models::{LyricsResult, Track};
use crate::sync::manifest::compute_partial_sha256;

use super::sidecar;
use super::{
    lrc_path_for_track, lyrics_result_from_content, remote_lyrics_key, save_remote_lyrics,
    MAX_LRC_BYTES,
};

/// Known origins that can be persisted with a lyric version.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LyricsVersionSource {
    Manual,
    Lrclib,
    Plugin,
    Ciacco,
    Agent,
    Lrc,
    Embedded,
}

impl LyricsVersionSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Manual => "manual",
            Self::Lrclib => "lrclib",
            Self::Plugin => "plugin",
            Self::Ciacco => "ciacco",
            Self::Agent => "agent",
            Self::Lrc => "lrc",
            Self::Embedded => "embedded",
        }
    }

    pub fn parse(value: &str) -> Result<Self, LyricsVersionError> {
        match value.trim().to_ascii_lowercase().as_str() {
            "manual" => Ok(Self::Manual),
            "lrclib" => Ok(Self::Lrclib),
            "plugin" => Ok(Self::Plugin),
            "ciacco" => Ok(Self::Ciacco),
            "agent" => Ok(Self::Agent),
            "lrc" => Ok(Self::Lrc),
            "embedded" => Ok(Self::Embedded),
            _ => Err(LyricsVersionError::InvalidSource),
        }
    }

    pub fn remote_storable(self) -> bool {
        matches!(
            self,
            Self::Manual | Self::Lrclib | Self::Plugin | Self::Ciacco
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum LyricsVersionError {
    #[error("La letra supera el tamaño máximo")]
    TooLarge,
    #[error("La versión de letra no es válida")]
    InvalidVersion,
    #[error("La fuente de la letra no es válida")]
    InvalidSource,
    #[error("La pista no existe")]
    TrackNotFound,
    #[error("La pista remota no es válida")]
    InvalidRemotePath,
    #[error("La pista cambió mientras se {operation} la letra")]
    TrackChanged { operation: &'static str },
    #[error("{0}")]
    Storage(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedLyricsVersion {
    pub audio_hash: String,
    pub saved_path: Option<String>,
}

/// Explicit permissions for restoring a previous lyric version.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreLyricsOptions {
    /// Mirrors `settings.saveLyricsToLrc`; when false no `.lrc` is ever written.
    pub write_sidecar: bool,
    /// Legacy flag kept for source compatibility. It no longer authorizes
    /// replacing a divergent `.lrc`; pass the token from
    /// [`restore_lyrics_sidecar_preflight`] to
    /// [`restore_lyrics_version_confirmed`] instead.
    pub confirm_sidecar_overwrite: bool,
}

impl RestoreLyricsOptions {
    pub fn library_only() -> Self {
        Self {
            write_sidecar: false,
            confirm_sidecar_overwrite: false,
        }
    }

    pub fn from_save_setting(save_lyrics_to_lrc: bool) -> Self {
        Self {
            write_sidecar: save_lyrics_to_lrc,
            confirm_sidecar_overwrite: false,
        }
    }

    /// Legacy builder retained for source compatibility. It cannot grant
    /// permission to overwrite a divergent sidecar; confirm with the opaque
    /// token returned by [`restore_lyrics_sidecar_preflight`].
    pub fn confirm_overwrite(mut self) -> Self {
        self.confirm_sidecar_overwrite = true;
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RestoreLyricsSidecarRelation {
    NotApplicable,
    Absent,
    MatchesRestored,
    MatchesActive,
    Divergent,
    Shared,
    Unreadable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RestoreLyricsSidecarOrigin {
    CiaccoGenerated,
    LibraryMirror,
    ExternalFile,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RestoreLyricsSidecarAction {
    Updated,
    NotWritten,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RestoreLyricsSidecarRequirement {
    EnableSidecarSaving,
    ConfirmOverwrite,
    ResolveSharedFile,
    FixUnreadableFile,
}

/// Exact sidecar outcome for a restore so the shell can tell the user what was
/// restored in the app library and what happened to the `.lrc` beside the audio.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreLyricsSidecarReport {
    pub path: Option<String>,
    pub relation: RestoreLyricsSidecarRelation,
    pub origin: Option<RestoreLyricsSidecarOrigin>,
    pub action: RestoreLyricsSidecarAction,
    pub backup: Option<String>,
    pub required: Option<RestoreLyricsSidecarRequirement>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoredLyricsVersion {
    pub lyrics: LyricsResult,
    /// Stored source label of the restored version (`manual`, `lrclib`, ...).
    pub source: String,
    /// Source that was active before the swap and remains available as previous.
    pub replaced_source: Option<String>,
    pub reversible: bool,
    pub sidecar: RestoreLyricsSidecarReport,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct StoredLyricsFingerprint {
    lrc_digest: [u8; 32],
    source: String,
}

/// Opaque proof that the user was shown the exact divergent `.lrc` and the
/// exact library version that would replace it. Only
/// [`restore_lyrics_sidecar_preflight`] can issue one; it is invalidated when
/// the sidecar bytes, track identity or destination version change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestoreLyricsSidecarConsent {
    track_id: i64,
    track_path: String,
    sidecar_path: PathBuf,
    sidecar_digest: [u8; 32],
    version_epoch: u64,
    active: Option<StoredLyricsFingerprint>,
    destination: StoredLyricsFingerprint,
}

impl RestoreLyricsSidecarConsent {
    pub fn track_id(&self) -> i64 {
        self.track_id
    }

    pub fn path(&self) -> &Path {
        &self.sidecar_path
    }

    pub fn track_path(&self) -> &str {
        &self.track_path
    }
}

/// Read-only preview of a restore and the one-shot consent token needed when
/// an external `.lrc` differs from both stored versions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestoreLyricsSidecarPreflight {
    report: RestoreLyricsSidecarReport,
    consent: Option<RestoreLyricsSidecarConsent>,
}

impl RestoreLyricsSidecarPreflight {
    pub fn report(&self) -> &RestoreLyricsSidecarReport {
        &self.report
    }

    pub fn requires_confirmation(&self) -> bool {
        self.consent.is_some()
    }

    pub fn consent(&self) -> Option<&RestoreLyricsSidecarConsent> {
        self.consent.as_ref()
    }

    pub fn into_consent(self) -> Option<RestoreLyricsSidecarConsent> {
        self.consent
    }

    pub fn into_parts(
        self,
    ) -> (
        RestoreLyricsSidecarReport,
        Option<RestoreLyricsSidecarConsent>,
    ) {
        (self.report, self.consent)
    }
}

/// Typed errors for a restore guarded by a preflight consent token.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum RestoreLyricsConsentError {
    #[error(transparent)]
    Version(#[from] LyricsVersionError),
    #[error(
        "El .lrc cambió después de pedir confirmación; vuelve a revisar la letra antes de sobrescribirla."
    )]
    SidecarChanged,
    #[error(
        "La confirmación ya no corresponde a la pista o a la versión que se iba a restaurar; vuelve a revisar antes de confirmar."
    )]
    ConsentMismatch,
}

fn sha256_bytes(bytes: &[u8]) -> [u8; 32] {
    let digest = Sha256::digest(bytes);
    let mut output = [0u8; 32];
    output.copy_from_slice(&digest);
    output
}

fn stored_fingerprint(stored: &StoredLyrics) -> StoredLyricsFingerprint {
    StoredLyricsFingerprint {
        lrc_digest: sha256_bytes(stored.lrc.as_bytes()),
        source: stored.source.clone(),
    }
}

fn storage(error: impl ToString) -> LyricsVersionError {
    LyricsVersionError::Storage(error.to_string())
}

fn validate_content(lrc: &str) -> Result<(), LyricsVersionError> {
    if lrc.len() as u64 > MAX_LRC_BYTES {
        return Err(LyricsVersionError::TooLarge);
    }
    if lrc.trim().is_empty() {
        return Err(LyricsVersionError::InvalidVersion);
    }
    Ok(())
}

fn validate_remote_path(path: &str) -> Result<(), LyricsVersionError> {
    if crate::plugins::parse_plugin_uri(path).is_none() {
        return Err(LyricsVersionError::InvalidRemotePath);
    }
    Ok(())
}

fn local_track(
    db: &Database,
    track_id: i64,
    expected_path: &str,
    operation: &'static str,
) -> Result<Track, LyricsVersionError> {
    let track = db
        .get_track_by_id(track_id)
        .map_err(storage)?
        .ok_or(LyricsVersionError::TrackNotFound)?;
    if !expected_path.is_empty() && track.path != expected_path {
        return Err(LyricsVersionError::TrackChanged { operation });
    }
    Ok(track)
}

/// Reuse the path-independent recording hash cached in the database, or compute
/// and cache it from the track file when the row has no hash yet.
pub fn ensure_audio_hash_for_track(
    db: &Database,
    track: &Track,
) -> Result<String, LyricsVersionError> {
    if let Some(hash) = db
        .get_audio_hash(track.id)
        .ok()
        .flatten()
        .filter(|hash| !hash.is_empty())
    {
        return Ok(hash);
    }
    if track.path.trim().is_empty() {
        return Err(storage("La pista no tiene una ruta de audio válida"));
    }
    let hash = compute_partial_sha256(Path::new(&track.path)).map_err(storage)?;
    let _ = db.set_audio_hash(track.id, &hash);
    Ok(hash)
}

fn persist_local_version(
    track: &Track,
    audio_hash: &str,
    lrc: &str,
    source: LyricsVersionSource,
    save_sidecar: bool,
    store_in_app: impl FnOnce(&str, &str, &str, &str) -> Result<(), LyricsVersionError>,
) -> Result<Option<String>, LyricsVersionError> {
    let saved_path = save_sidecar
        .then(|| lrc_path_for_track(&track.path))
        .flatten();
    let Some(path) = saved_path else {
        store_in_app(audio_hash, &track.path, lrc, source.as_str())?;
        return Ok(None);
    };
    sidecar::save_with_rollback(Path::new(&track.path), &path, lrc, || {
        store_in_app(audio_hash, &track.path, lrc, source.as_str())
            .map_err(|error| error.to_string())
    })
    .map_err(LyricsVersionError::Storage)?;
    Ok(Some(path.to_string_lossy().into_owned()))
}

/// Save a manual edit or a chosen provider version in the app-private DB and,
/// when requested, publish a protected `.lrc` with backup and DB rollback.
pub fn save_lyrics_version(
    db: &Database,
    track_id: i64,
    lrc: &str,
    source: LyricsVersionSource,
    save_sidecar: bool,
) -> Result<SavedLyricsVersion, LyricsVersionError> {
    validate_content(lrc)?;
    let track = db
        .get_track_by_id(track_id)
        .map_err(storage)?
        .ok_or(LyricsVersionError::TrackNotFound)?;
    let audio_hash = ensure_audio_hash_for_track(db, &track)?;
    let saved_path = persist_local_version(
        &track,
        &audio_hash,
        lrc,
        source,
        save_sidecar,
        |hash, path, content, source| {
            db.save_app_lyrics(hash, path, content, source)
                .map_err(storage)
        },
    )?;
    let _ = db.set_has_lyrics(track_id, true);
    Ok(SavedLyricsVersion {
        audio_hash,
        saved_path,
    })
}

/// Save a remote track's lyric version in the app-private store.
pub fn save_remote_lyrics_version(
    db: &Database,
    expected_path: &str,
    lrc: &str,
    source: LyricsVersionSource,
) -> Result<LyricsResult, LyricsVersionError> {
    validate_content(lrc)?;
    validate_remote_path(expected_path)?;
    if !source.remote_storable() {
        return Err(LyricsVersionError::InvalidSource);
    }
    save_remote_lyrics(db, expected_path, lrc, source.as_str()).map_err(storage)
}

/// Apply a compared version only while the target still matches the expected
/// track id/path (local) or plugin URI (remote).
pub fn apply_lyrics_version(
    db: &Database,
    track_id: i64,
    expected_path: &str,
    lrc: &str,
    source: LyricsVersionSource,
) -> Result<LyricsResult, LyricsVersionError> {
    validate_content(lrc)?;
    let parsed = lyrics_result_from_content(lrc, source.as_str())
        .ok_or(LyricsVersionError::InvalidVersion)?;
    if track_id == 0 {
        validate_remote_path(expected_path)?;
        if !source.remote_storable() {
            return Err(LyricsVersionError::InvalidSource);
        }
        return save_remote_lyrics(db, expected_path, lrc, source.as_str()).map_err(storage);
    }
    let track = local_track(db, track_id, expected_path, "aplicaba")?;
    let audio_hash = ensure_audio_hash_for_track(db, &track)?;
    db.save_app_lyrics(&audio_hash, &track.path, lrc, source.as_str())
        .map_err(storage)?;
    let _ = db.set_has_lyrics(track_id, true);
    Ok(parsed)
}

fn normalized_lrc(value: &str) -> String {
    value
        .trim_start_matches('\u{feff}')
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .trim_end()
        .to_string()
}

fn sidecar_matches_lrc(content: &str, track: &Track, lrc: &str) -> bool {
    if normalized_lrc(content) == normalized_lrc(lrc) {
        return true;
    }
    if !super::is_ciacco_sidecar(content) {
        return false;
    }
    let artist = track
        .artists
        .first()
        .or_else(|| track.album_artists.first())
        .map(|value| value.trim())
        .unwrap_or("");
    let generated = super::sidecar_contents(track.title.trim(), artist, lrc);
    normalized_lrc(content) == normalized_lrc(&generated)
}

struct SidecarPlan {
    report: RestoreLyricsSidecarReport,
    path: Option<PathBuf>,
    observed: Option<Vec<u8>>,
    write: bool,
}

fn untouched_sidecar(
    path: Option<String>,
    relation: RestoreLyricsSidecarRelation,
    origin: Option<RestoreLyricsSidecarOrigin>,
    required: Option<RestoreLyricsSidecarRequirement>,
) -> RestoreLyricsSidecarReport {
    RestoreLyricsSidecarReport {
        path,
        relation,
        origin,
        action: RestoreLyricsSidecarAction::NotWritten,
        backup: None,
        required,
    }
}

fn plan_sidecar_restore(
    track: &Track,
    active: Option<&StoredLyrics>,
    restored: &StoredLyrics,
    options: RestoreLyricsOptions,
) -> SidecarPlan {
    let Some(path) = lrc_path_for_track(&track.path) else {
        return SidecarPlan {
            report: untouched_sidecar(None, RestoreLyricsSidecarRelation::Absent, None, None),
            path: None,
            observed: None,
            write: false,
        };
    };
    let path_string = Some(path.to_string_lossy().into_owned());
    let bytes = match sidecar::read_existing(&path) {
        Err(_) => {
            return SidecarPlan {
                report: untouched_sidecar(
                    path_string,
                    RestoreLyricsSidecarRelation::Unreadable,
                    None,
                    Some(RestoreLyricsSidecarRequirement::FixUnreadableFile),
                ),
                path: Some(path),
                observed: None,
                write: false,
            };
        }
        Ok(None) => {
            return SidecarPlan {
                report: untouched_sidecar(
                    path_string,
                    RestoreLyricsSidecarRelation::Absent,
                    None,
                    None,
                ),
                path: Some(path),
                observed: None,
                write: false,
            };
        }
        Ok(Some(bytes)) => bytes,
    };
    if let Err(error) = sidecar::verify_unshared_sidecar(Path::new(&track.path)) {
        let shared = error.kind() == ErrorKind::AlreadyExists;
        return SidecarPlan {
            report: untouched_sidecar(
                path_string,
                if shared {
                    RestoreLyricsSidecarRelation::Shared
                } else {
                    RestoreLyricsSidecarRelation::Unreadable
                },
                None,
                Some(if shared {
                    RestoreLyricsSidecarRequirement::ResolveSharedFile
                } else {
                    RestoreLyricsSidecarRequirement::FixUnreadableFile
                }),
            ),
            path: Some(path),
            observed: None,
            write: false,
        };
    }
    let content = if bytes.starts_with(&[0xFF, 0xFE]) || bytes.starts_with(&[0xFE, 0xFF]) {
        None
    } else {
        Some(String::from_utf8_lossy(&bytes).into_owned())
    };
    let content = content.as_deref();
    let ciacco = content.is_some_and(super::is_ciacco_sidecar);
    let exact_restored = bytes == restored.lrc.as_bytes();
    let exact_active = active.is_some_and(|row| bytes == row.lrc.as_bytes());
    let matches_restored =
        content.is_some_and(|text| sidecar_matches_lrc(text, track, &restored.lrc));
    let matches_active = content
        .is_some_and(|text| active.is_some_and(|row| sidecar_matches_lrc(text, track, &row.lrc)));
    let relation = if matches_restored {
        RestoreLyricsSidecarRelation::MatchesRestored
    } else if matches_active {
        RestoreLyricsSidecarRelation::MatchesActive
    } else {
        RestoreLyricsSidecarRelation::Divergent
    };
    let origin = if ciacco {
        RestoreLyricsSidecarOrigin::CiaccoGenerated
    } else if exact_restored || exact_active {
        RestoreLyricsSidecarOrigin::LibraryMirror
    } else {
        RestoreLyricsSidecarOrigin::ExternalFile
    };
    if matches_restored {
        return SidecarPlan {
            report: untouched_sidecar(path_string, relation, Some(origin), None),
            path: Some(path),
            observed: Some(bytes),
            write: false,
        };
    }
    if !options.write_sidecar {
        return SidecarPlan {
            report: untouched_sidecar(
                path_string,
                relation,
                Some(origin),
                Some(RestoreLyricsSidecarRequirement::EnableSidecarSaving),
            ),
            path: Some(path),
            observed: Some(bytes),
            write: false,
        };
    }
    if relation == RestoreLyricsSidecarRelation::Divergent
        || (origin == RestoreLyricsSidecarOrigin::ExternalFile && bytes != restored.lrc.as_bytes())
    {
        return SidecarPlan {
            report: untouched_sidecar(
                path_string,
                relation,
                Some(origin),
                Some(RestoreLyricsSidecarRequirement::ConfirmOverwrite),
            ),
            path: Some(path),
            observed: Some(bytes),
            write: false,
        };
    }
    SidecarPlan {
        report: RestoreLyricsSidecarReport {
            path: path_string,
            relation,
            origin: Some(origin),
            action: RestoreLyricsSidecarAction::NotWritten,
            backup: None,
            required: None,
        },
        path: Some(path),
        observed: Some(bytes),
        write: true,
    }
}

fn swap_previous_checked(
    db: &Database,
    key: &str,
    track_path: &str,
    expected: &StoredLyrics,
) -> Result<StoredLyrics, LyricsVersionError> {
    match db
        .restore_previous_app_lyrics(key, track_path)
        .map_err(storage)?
    {
        Some(stored) if stored.lrc == expected.lrc && stored.source == expected.source => {
            Ok(stored)
        }
        Some(_) => {
            let _ = db.restore_previous_app_lyrics(key, track_path);
            Err(LyricsVersionError::Storage(
                "La versión anterior cambió mientras se restauraba la letra; vuelve a intentarlo."
                    .into(),
            ))
        }
        None => Err(LyricsVersionError::Storage(
            "No hay una versión anterior para restaurar.".into(),
        )),
    }
}

fn sync_sidecar_with_swap(
    track_path: &Path,
    sidecar_path: &Path,
    restored_lrc: &str,
    expected_existing: &[u8],
    swap: impl FnOnce() -> Result<StoredLyrics, String>,
) -> Result<(StoredLyrics, Option<PathBuf>), RestoreLyricsConsentError> {
    let mut swapped = None;
    let saved = sidecar::save_with_expected_rollback(
        track_path,
        sidecar_path,
        restored_lrc,
        Some(expected_existing),
        || {
            let stored = swap()?;
            swapped = Some(stored);
            Ok(())
        },
    )
    .map_err(|error| match error {
        sidecar::SidecarWriteError::ChangedExternally => RestoreLyricsConsentError::SidecarChanged,
        sidecar::SidecarWriteError::Message(message) => {
            RestoreLyricsConsentError::Version(LyricsVersionError::Storage(message))
        }
    })?;
    let stored = swapped.ok_or_else(|| {
        RestoreLyricsConsentError::Version(LyricsVersionError::Storage(
            "No se restauró la versión anterior de la letra.".into(),
        ))
    })?;
    Ok((stored, saved.backup_path))
}

/// Restore the previous lyric with an explicit report of what was restored in
/// the app library and what happened to the `.lrc` beside local audio.
///
/// The app-private DB always swaps active/previous so the operation is
/// reversible. An existing Ciacco-owned `.lrc` is only updated when
/// `write_sidecar` is enabled and it matches the active library version, or
/// when a matching [`RestoreLyricsSidecarConsent`] from
/// [`restore_lyrics_sidecar_preflight`] confirmed the exact external bytes;
/// shared/unreadable sidecars are never touched. A missing `.lrc` is reported
/// but never created.
///
/// The legacy `confirm_sidecar_overwrite` boolean no longer authorizes a
/// divergent overwrite by itself: use [`restore_lyrics_version_confirmed`]
/// with the token from the preflight so a changed `.lrc` is rejected.
pub fn restore_lyrics_version_explicit(
    db: &Database,
    track_id: i64,
    expected_path: &str,
    options: RestoreLyricsOptions,
) -> Result<Option<RestoredLyricsVersion>, LyricsVersionError> {
    restore_lyrics_version_confirmed(db, track_id, expected_path, options, None).map_err(|error| {
        match error {
            RestoreLyricsConsentError::Version(error) => error,
            other => LyricsVersionError::Storage(other.to_string()),
        }
    })
}

/// Restore the previous lyric and optionally apply the exact divergent `.lrc`
/// overwrite approved by a token from [`restore_lyrics_sidecar_preflight`].
///
/// Without a token the restore is always safe: divergent, shared, unreadable
/// or missing sidecars are reported but never written. With a token the exact
/// observed sidecar bytes, track identity, active version and destination
/// version are verified again before staging any write; a mismatch returns
/// [`RestoreLyricsConsentError::SidecarChanged`] or
/// [`RestoreLyricsConsentError::ConsentMismatch`] without touching the
/// sidecar, database or backups.
pub fn restore_lyrics_version_confirmed(
    db: &Database,
    track_id: i64,
    expected_path: &str,
    options: RestoreLyricsOptions,
    consent: Option<&RestoreLyricsSidecarConsent>,
) -> Result<Option<RestoredLyricsVersion>, RestoreLyricsConsentError> {
    if track_id == 0 {
        validate_remote_path(expected_path)?;
        if consent.is_some() {
            return Err(RestoreLyricsConsentError::ConsentMismatch);
        }
        let key = remote_lyrics_key(expected_path);
        let active = db.get_app_lyrics(&key).map_err(storage)?;
        let previous = db.get_previous_app_lyrics(&key).map_err(storage)?;
        let Some(previous) = previous else {
            return Ok(None);
        };
        if lyrics_result_from_content(&previous.lrc, &previous.source).is_none() {
            return Err(LyricsVersionError::InvalidVersion.into());
        }
        let replaced_source = active.as_ref().map(|row| row.source.clone());
        let reversible = active.is_some();
        let stored = swap_previous_checked(db, &key, expected_path, &previous)?;
        let lyrics = lyrics_result_from_content(&stored.lrc, &stored.source)
            .ok_or(LyricsVersionError::InvalidVersion)?;
        return Ok(Some(RestoredLyricsVersion {
            lyrics,
            source: stored.source,
            replaced_source,
            reversible,
            sidecar: untouched_sidecar(
                None,
                RestoreLyricsSidecarRelation::NotApplicable,
                None,
                None,
            ),
        }));
    }
    let track = local_track(db, track_id, expected_path, "restauraba")?;
    let key = ensure_audio_hash_for_track(db, &track)?;
    let active = db.get_app_lyrics(&key).map_err(storage)?;
    let previous = db.get_previous_app_lyrics(&key).map_err(storage)?;
    let Some(previous) = previous else {
        return Ok(None);
    };
    if lyrics_result_from_content(&previous.lrc, &previous.source).is_none() {
        return Err(LyricsVersionError::InvalidVersion.into());
    }
    let mut plan = plan_sidecar_restore(
        &track,
        active.as_ref(),
        &previous,
        RestoreLyricsOptions {
            write_sidecar: options.write_sidecar,
            confirm_sidecar_overwrite: false,
        },
    );
    if let Some(consent) = consent {
        if consent.track_id != track_id
            || consent.track_path != track.path
            || consent.version_epoch != db.lyrics_version_epoch(&key).map_err(storage)?
            || consent.active != active.as_ref().map(stored_fingerprint)
            || consent.destination != stored_fingerprint(&previous)
        {
            return Err(RestoreLyricsConsentError::ConsentMismatch);
        }
        if !options.write_sidecar || plan.path.as_deref() != Some(consent.sidecar_path.as_path()) {
            return Err(RestoreLyricsConsentError::ConsentMismatch);
        }
        let observed = plan
            .observed
            .as_deref()
            .ok_or(RestoreLyricsConsentError::SidecarChanged)?;
        if plan.report.required != Some(RestoreLyricsSidecarRequirement::ConfirmOverwrite)
            || sha256_bytes(observed) != consent.sidecar_digest
        {
            return Err(RestoreLyricsConsentError::SidecarChanged);
        }
        plan.write = true;
        plan.report.required = None;
    }
    let replaced_source = active.as_ref().map(|row| row.source.clone());
    let reversible = active.is_some();
    let track_path = Path::new(&track.path);
    let (stored, sidecar) = if plan.write {
        let path = plan.path.clone().ok_or_else(|| {
            RestoreLyricsConsentError::Version(LyricsVersionError::Storage(
                "No se pudo determinar el .lrc que se iba a actualizar.".into(),
            ))
        })?;
        let observed = plan
            .observed
            .clone()
            .ok_or(RestoreLyricsConsentError::SidecarChanged)?;
        let preview = previous.clone();
        let (stored, backup) =
            sync_sidecar_with_swap(track_path, &path, &previous.lrc, &observed, || {
                swap_previous_checked(db, &key, &track.path, &preview)
                    .map_err(|error| error.to_string())
            })?;
        let mut report = plan.report;
        report.action = RestoreLyricsSidecarAction::Updated;
        report.backup = backup.map(|path| path.to_string_lossy().into_owned());
        report.required = None;
        (stored, report)
    } else {
        let stored = swap_previous_checked(db, &key, &track.path, &previous)?;
        (stored, plan.report)
    };
    let _ = db.set_has_lyrics(track_id, true);
    let lyrics = lyrics_result_from_content(&stored.lrc, &stored.source)
        .ok_or(LyricsVersionError::InvalidVersion)?;
    Ok(Some(RestoredLyricsVersion {
        lyrics,
        source: stored.source,
        replaced_source,
        reversible,
        sidecar,
    }))
}

/// Read-only preflight used by shells before asking consent to overwrite an
/// external `.lrc`. The report explains what would happen, and the opaque
/// consent token is present only when the restore is blocked specifically by
/// [`RestoreLyricsSidecarRequirement::ConfirmOverwrite`].
pub fn restore_lyrics_sidecar_preflight(
    db: &Database,
    track_id: i64,
    expected_path: &str,
    save_sidecar: bool,
) -> Result<RestoreLyricsSidecarPreflight, LyricsVersionError> {
    if track_id == 0 {
        validate_remote_path(expected_path)?;
        return Ok(RestoreLyricsSidecarPreflight {
            report: untouched_sidecar(
                None,
                RestoreLyricsSidecarRelation::NotApplicable,
                None,
                None,
            ),
            consent: None,
        });
    }
    let track = local_track(db, track_id, expected_path, "comprobaba")?;
    let key = ensure_audio_hash_for_track(db, &track)?;
    let active = db.get_app_lyrics(&key).map_err(storage)?;
    let previous = db.get_previous_app_lyrics(&key).map_err(storage)?;
    let Some(previous) = previous else {
        return Ok(RestoreLyricsSidecarPreflight {
            report: untouched_sidecar(
                None,
                RestoreLyricsSidecarRelation::NotApplicable,
                None,
                None,
            ),
            consent: None,
        });
    };
    if lyrics_result_from_content(&previous.lrc, &previous.source).is_none() {
        return Err(LyricsVersionError::InvalidVersion);
    }
    let options = RestoreLyricsOptions {
        write_sidecar: save_sidecar,
        confirm_sidecar_overwrite: false,
    };
    let plan = plan_sidecar_restore(&track, active.as_ref(), &previous, options);
    let consent = if plan.report.required == Some(RestoreLyricsSidecarRequirement::ConfirmOverwrite)
    {
        let sidecar_path = plan.path.clone().ok_or_else(|| {
            LyricsVersionError::Storage("No se pudo identificar el .lrc a confirmar.".into())
        })?;
        let observed = plan.observed.as_deref().ok_or_else(|| {
            LyricsVersionError::Storage("No se pudo leer el .lrc a confirmar.".into())
        })?;
        Some(RestoreLyricsSidecarConsent {
            track_id,
            track_path: track.path.clone(),
            sidecar_path,
            sidecar_digest: sha256_bytes(observed),
            version_epoch: db.lyrics_version_epoch(&key).map_err(storage)?,
            active: active.as_ref().map(stored_fingerprint),
            destination: stored_fingerprint(&previous),
        })
    } else {
        None
    };
    Ok(RestoreLyricsSidecarPreflight {
        report: plan.report,
        consent,
    })
}

/// Compatibility boolean for older shells; new shells should keep the token
/// returned by [`restore_lyrics_sidecar_preflight`] and pass it to
/// [`restore_lyrics_version_confirmed`].
pub fn restore_lyrics_sidecar_needs_confirmation(
    db: &Database,
    track_id: i64,
    expected_path: &str,
    save_sidecar: bool,
) -> Result<bool, LyricsVersionError> {
    Ok(
        restore_lyrics_sidecar_preflight(db, track_id, expected_path, save_sidecar)?
            .requires_confirmation(),
    )
}

/// Swap the active lyric with the previous saved version, if one exists.
/// Kept for existing shells (Qt/FFI): swaps the app DB only and never touches
/// a `.lrc`; new shells should call [`restore_lyrics_version_explicit`].
pub fn restore_lyrics_version(
    db: &Database,
    track_id: i64,
    expected_path: &str,
) -> Result<Option<LyricsResult>, LyricsVersionError> {
    Ok(restore_lyrics_version_explicit(
        db,
        track_id,
        expected_path,
        RestoreLyricsOptions::library_only(),
    )?
    .map(|restored| restored.lyrics))
}

pub fn previous_lyrics_available(
    db: &Database,
    track_id: i64,
    expected_path: &str,
) -> Result<bool, LyricsVersionError> {
    let key = if track_id == 0 {
        validate_remote_path(expected_path)?;
        remote_lyrics_key(expected_path)
    } else {
        let track = local_track(db, track_id, expected_path, "consultaba")?;
        ensure_audio_hash_for_track(db, &track)?
    };
    Ok(db.get_previous_app_lyrics(&key).map_err(storage)?.is_some())
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::io::Write;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::*;
    use crate::db::indexer::Indexer;

    struct ProfileFixture {
        root: PathBuf,
        profile: PathBuf,
        music: PathBuf,
        wav: PathBuf,
    }

    impl ProfileFixture {
        fn new() -> Self {
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|duration| duration.as_nanos())
                .unwrap_or(0);
            let root = std::env::temp_dir().join(format!(
                "ciacco-lyrics-versions-{}-{nanos}",
                std::process::id()
            ));
            let profile = root.join("profile");
            let music = root.join("music");
            fs::create_dir_all(&music).unwrap();
            let wav = write_test_wav(&music, "Prueba Uno.wav");
            Self {
                root,
                profile,
                music,
                wav,
            }
        }

        fn database_and_track(&self) -> (Database, Track) {
            let db = Database::open_at(self.profile.clone()).unwrap();
            db.add_folder(self.music.to_str().unwrap()).unwrap();
            let indexed = Indexer::new().index_file_sync(&db, &self.wav).unwrap();
            assert_eq!(indexed, 1, "the synthetic WAV must be indexed");
            let track = db.get_tracks(None).unwrap().pop().unwrap();
            (db, track)
        }
    }

    impl Drop for ProfileFixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    fn write_test_wav(dir: &Path, name: &str) -> PathBuf {
        let sample_rate = 8_000u32;
        let channels = 1u16;
        let bits_per_sample = 16u16;
        let num_frames = 800u32;
        let byte_rate = sample_rate * channels as u32 * (bits_per_sample as u32 / 8);
        let block_align = channels * (bits_per_sample / 8);
        let data_size = num_frames * block_align as u32;
        let path = dir.join(name);
        let mut file = fs::File::create(&path).unwrap();
        file.write_all(b"RIFF").unwrap();
        file.write_all(&(36 + data_size).to_le_bytes()).unwrap();
        file.write_all(b"WAVE").unwrap();
        file.write_all(b"fmt ").unwrap();
        file.write_all(&16u32.to_le_bytes()).unwrap();
        file.write_all(&1u16.to_le_bytes()).unwrap();
        file.write_all(&channels.to_le_bytes()).unwrap();
        file.write_all(&sample_rate.to_le_bytes()).unwrap();
        file.write_all(&byte_rate.to_le_bytes()).unwrap();
        file.write_all(&block_align.to_le_bytes()).unwrap();
        file.write_all(&bits_per_sample.to_le_bytes()).unwrap();
        file.write_all(b"data").unwrap();
        file.write_all(&data_size.to_le_bytes()).unwrap();
        for index in 0..num_frames {
            let sample = ((index as f32 * 0.08).sin() * 2_000.0) as i16;
            file.write_all(&sample.to_le_bytes()).unwrap();
        }
        path
    }

    #[test]
    fn audio_hash_reuses_cache_then_recomputes_and_persists_for_the_same_recording() {
        let fixture = ProfileFixture::new();
        let (db, track) = fixture.database_and_track();
        let expected = compute_partial_sha256(&fixture.wav).unwrap();
        assert_eq!(ensure_audio_hash_for_track(&db, &track).unwrap(), expected);
        assert_eq!(
            db.get_audio_hash(track.id).unwrap().as_deref(),
            Some(expected.as_str())
        );
        db.set_audio_hash(track.id, "").unwrap();
        let recomputed = ensure_audio_hash_for_track(&db, &track).unwrap();
        assert_eq!(recomputed, expected);
        assert_eq!(
            db.get_audio_hash(track.id).unwrap().as_deref(),
            Some(expected.as_str())
        );
    }

    #[test]
    fn manual_save_publishes_safe_sidecar_backup_and_persists_after_reopen() {
        let fixture = ProfileFixture::new();
        let (db, track) = fixture.database_and_track();
        let sidecar = fixture.wav.with_extension("lrc");
        let backup = fixture.wav.with_extension("lrc.bak");
        let first = "[00:00.50]Primera\n[00:02.00]Verso dos\n";
        let second = "[00:00.75]Segunda\n";

        let saved_first =
            save_lyrics_version(&db, track.id, first, LyricsVersionSource::Manual, true).unwrap();
        assert_eq!(saved_first.saved_path.as_deref(), sidecar.to_str());
        assert_eq!(fs::read_to_string(&sidecar).unwrap(), first);
        assert_eq!(
            db.get_app_lyrics(&saved_first.audio_hash)
                .unwrap()
                .unwrap()
                .source,
            "manual"
        );
        assert!(!previous_lyrics_available(&db, track.id, &track.path).unwrap());

        let saved_second =
            save_lyrics_version(&db, track.id, second, LyricsVersionSource::Manual, true).unwrap();
        assert_eq!(saved_second.audio_hash, saved_first.audio_hash);
        assert_eq!(fs::read_to_string(&sidecar).unwrap(), second);
        assert_eq!(fs::read_to_string(&backup).unwrap(), first);
        assert_eq!(
            db.get_app_lyrics(&saved_second.audio_hash)
                .unwrap()
                .unwrap()
                .lrc,
            second
        );
        assert_eq!(
            db.get_previous_app_lyrics(&saved_second.audio_hash)
                .unwrap()
                .unwrap()
                .lrc,
            first
        );
        assert!(previous_lyrics_available(&db, track.id, &track.path).unwrap());

        drop(db);
        let reopened = Database::open_at(fixture.profile.clone()).unwrap();
        assert_eq!(
            reopened
                .get_app_lyrics(&saved_second.audio_hash)
                .unwrap()
                .unwrap()
                .lrc,
            second
        );
        assert_eq!(
            reopened
                .get_previous_app_lyrics(&saved_second.audio_hash)
                .unwrap()
                .unwrap()
                .lrc,
            first
        );
        assert!(
            reopened
                .get_track_by_id(track.id)
                .unwrap()
                .unwrap()
                .has_lyrics
        );
    }

    #[test]
    fn restore_swaps_previous_version_and_rejects_a_changed_local_track() {
        let fixture = ProfileFixture::new();
        let (db, track) = fixture.database_and_track();
        let first = "[00:00.50]Primera\n";
        let second = "[00:00.75]Segunda\n";
        let saved =
            save_lyrics_version(&db, track.id, first, LyricsVersionSource::Manual, false).unwrap();
        save_lyrics_version(&db, track.id, second, LyricsVersionSource::Manual, false).unwrap();

        let restored = restore_lyrics_version(&db, track.id, &track.path)
            .unwrap()
            .expect("previous version exists");
        assert_eq!(restored.text, "Primera");
        assert_eq!(
            db.get_app_lyrics(&saved.audio_hash).unwrap().unwrap().lrc,
            first
        );
        assert_eq!(
            db.get_previous_app_lyrics(&saved.audio_hash)
                .unwrap()
                .unwrap()
                .lrc,
            second
        );
        assert!(previous_lyrics_available(&db, track.id, &track.path).unwrap());

        assert_eq!(
            restore_lyrics_version(&db, track.id, "C:\\otra\\pista.wav").unwrap_err(),
            LyricsVersionError::TrackChanged {
                operation: "restauraba",
            }
        );
        assert_eq!(
            db.get_app_lyrics(&saved.audio_hash).unwrap().unwrap().lrc,
            first
        );
        let swapped = restore_lyrics_version(&db, track.id, &track.path)
            .unwrap()
            .expect("restore is reversible");
        assert_eq!(swapped.text, "Segunda");
    }

    #[test]
    fn compared_version_apply_validates_identity_content_source_and_size() {
        let fixture = ProfileFixture::new();
        let (db, track) = fixture.database_and_track();
        let chosen = "[00:01.50]<00:01.50>Hola <00:01.80>mundo\n";
        let applied = apply_lyrics_version(
            &db,
            track.id,
            &track.path,
            chosen,
            LyricsVersionSource::Lrclib,
        )
        .unwrap();
        assert!(applied.is_synced);
        assert!(applied.has_word_timing);
        assert_eq!(applied.source, crate::models::LyricsSource::Lrclib);
        let hash = ensure_audio_hash_for_track(&db, &track).unwrap();
        assert_eq!(db.get_app_lyrics(&hash).unwrap().unwrap().source, "lrclib");
        assert_eq!(
            apply_lyrics_version(
                &db,
                track.id,
                "C:\\otra\\pista.wav",
                "[00:02.00]No",
                LyricsVersionSource::Lrclib,
            )
            .unwrap_err(),
            LyricsVersionError::TrackChanged {
                operation: "aplicaba",
            }
        );
        assert_eq!(
            apply_lyrics_version(
                &db,
                track.id,
                &track.path,
                "   ",
                LyricsVersionSource::Manual,
            )
            .unwrap_err(),
            LyricsVersionError::InvalidVersion
        );
        let oversized = "x".repeat(MAX_LRC_BYTES as usize + 1);
        assert_eq!(
            apply_lyrics_version(
                &db,
                track.id,
                &track.path,
                &oversized,
                LyricsVersionSource::Manual,
            )
            .unwrap_err(),
            LyricsVersionError::TooLarge
        );
        assert_eq!(
            apply_lyrics_version(
                &db,
                9_999_999,
                &track.path,
                "[00:02.00]No",
                LyricsVersionSource::Manual,
            )
            .unwrap_err(),
            LyricsVersionError::TrackNotFound
        );
        assert_eq!(
            LyricsVersionSource::parse("desconocida").unwrap_err(),
            LyricsVersionError::InvalidSource
        );
        assert_eq!(
            LyricsVersionSource::parse("LRCLIB").unwrap(),
            LyricsVersionSource::Lrclib
        );
        assert_eq!(db.get_app_lyrics(&hash).unwrap().unwrap().lrc, chosen);
    }

    #[test]
    fn remote_versions_persist_compare_swap_and_reject_invalid_paths() {
        let fixture = ProfileFixture::new();
        let (db, _) = fixture.database_and_track();
        let path = "plugin://yt-music/dQw4w9WgXcQ";
        let provider = "[00:01.00]Proveedor\n";
        let chosen = "[00:01.50]<00:01.50>Hola <00:01.80>mundo\n";
        let saved =
            save_remote_lyrics_version(&db, path, provider, LyricsVersionSource::Plugin).unwrap();
        assert!(saved.is_synced);
        assert_eq!(saved.text, "Proveedor");
        assert!(!previous_lyrics_available(&db, 0, path).unwrap());

        let applied =
            apply_lyrics_version(&db, 0, path, chosen, LyricsVersionSource::Lrclib).unwrap();
        assert!(applied.has_word_timing);
        assert_eq!(applied.text, "Hola mundo");
        assert!(previous_lyrics_available(&db, 0, path).unwrap());

        let restored = restore_lyrics_version(&db, 0, path)
            .unwrap()
            .expect("provider version exists");
        assert_eq!(restored.text, "Proveedor");
        let swapped = restore_lyrics_version(&db, 0, path)
            .unwrap()
            .expect("chosen version remains");
        assert_eq!(swapped.text, "Hola mundo");
        for invalid in ["https://example.com/x", "file:///tmp/x", ""] {
            assert_eq!(
                previous_lyrics_available(&db, 0, invalid).unwrap_err(),
                LyricsVersionError::InvalidRemotePath
            );
            assert_eq!(
                restore_lyrics_version(&db, 0, invalid).unwrap_err(),
                LyricsVersionError::InvalidRemotePath
            );
        }
        assert_eq!(
            apply_lyrics_version(
                &db,
                0,
                "https://example.com/x",
                "[00:01.00]No",
                LyricsVersionSource::Lrclib,
            )
            .unwrap_err(),
            LyricsVersionError::InvalidRemotePath
        );
    }

    #[test]
    fn shared_sidecar_is_protected_without_touching_db_sidecar_or_backups() {
        let fixture = ProfileFixture::new();
        let (db, track) = fixture.database_and_track();
        let sidecar = fixture.wav.with_extension("lrc");
        let base = "[00:00.50]Base\n";
        let saved =
            save_lyrics_version(&db, track.id, base, LyricsVersionSource::Manual, false).unwrap();
        fs::write(&sidecar, b"letra compartida").unwrap();
        let neighbor = fixture.music.join("Prueba Uno.flac");
        fs::write(&neighbor, b"otra pista").unwrap();

        let error = save_lyrics_version(
            &db,
            track.id,
            "[00:00.75]Edición\n",
            LyricsVersionSource::Manual,
            true,
        )
        .unwrap_err();
        assert!(error.to_string().contains("Otra pista"));
        assert_eq!(fs::read(&sidecar).unwrap(), b"letra compartida");
        assert_eq!(fs::read(&neighbor).unwrap(), b"otra pista");
        assert_eq!(
            db.get_app_lyrics(&saved.audio_hash).unwrap().unwrap().lrc,
            base
        );
        assert!(!fixture.wav.with_extension("lrc.bak").exists());
    }

    #[test]
    fn db_write_failure_rolls_back_a_replaced_or_new_sidecar() {
        let fixture = ProfileFixture::new();
        let (_db, track) = fixture.database_and_track();
        let sidecar = fixture.wav.with_extension("lrc");
        let edited = "[00:00.75]Edición\n";
        let fail = |_: &str, _: &str, _: &str, _: &str| {
            Err(LyricsVersionError::Storage("base ocupada".into()))
        };
        let error = persist_local_version(
            &track,
            "hash",
            edited,
            LyricsVersionSource::Manual,
            true,
            fail,
        )
        .unwrap_err();
        assert!(error.to_string().contains("base ocupada"));
        assert!(!sidecar.exists());

        fs::write(&sidecar, b"original").unwrap();
        let error = persist_local_version(
            &track,
            "hash",
            edited,
            LyricsVersionSource::Manual,
            true,
            fail,
        )
        .unwrap_err();
        assert!(error.to_string().contains("base ocupada"));
        assert_eq!(fs::read(&sidecar).unwrap(), b"original");
        assert!(!fixture.wav.with_extension("lrc.bak").exists());
        assert!(fs::read_dir(&fixture.music).unwrap().all(|entry| {
            let path = entry.unwrap().path();
            path.extension().is_none_or(|ext| ext != "tmp")
        }));
    }

    fn backups_in(dir: &Path) -> Vec<PathBuf> {
        fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "bak"))
            .collect()
    }

    fn sidecar_artist(track: &Track) -> &str {
        track
            .artists
            .first()
            .or_else(|| track.album_artists.first())
            .map(|value| value.trim())
            .unwrap_or("")
    }

    #[test]
    fn explicit_restore_syncs_matching_library_sidecar_with_backup_and_is_reversible() {
        let fixture = ProfileFixture::new();
        let (db, track) = fixture.database_and_track();
        let sidecar = fixture.wav.with_extension("lrc");
        let first = "[00:00.50]Primera\n";
        let second = "[00:00.75]Segunda\n";
        save_lyrics_version(&db, track.id, first, LyricsVersionSource::Manual, true).unwrap();
        save_lyrics_version(&db, track.id, second, LyricsVersionSource::Manual, true).unwrap();
        assert_eq!(fs::read_to_string(&sidecar).unwrap(), second);

        let restored = restore_lyrics_version_explicit(
            &db,
            track.id,
            &track.path,
            RestoreLyricsOptions::from_save_setting(true),
        )
        .unwrap()
        .expect("previous version exists");
        assert_eq!(restored.lyrics.text, "Primera");
        assert_eq!(restored.source, "manual");
        assert_eq!(restored.replaced_source.as_deref(), Some("manual"));
        assert!(restored.reversible);
        assert_eq!(
            restored.sidecar.relation,
            RestoreLyricsSidecarRelation::MatchesActive
        );
        assert_eq!(
            restored.sidecar.origin,
            Some(RestoreLyricsSidecarOrigin::LibraryMirror)
        );
        assert_eq!(restored.sidecar.action, RestoreLyricsSidecarAction::Updated);
        assert!(restored.sidecar.required.is_none());
        let backup = restored.sidecar.backup.as_deref().expect("backup kept");
        assert_eq!(fs::read_to_string(backup).unwrap(), second);
        assert_eq!(fs::read_to_string(&sidecar).unwrap(), first);

        let key = ensure_audio_hash_for_track(&db, &track).unwrap();
        assert_eq!(db.get_app_lyrics(&key).unwrap().unwrap().lrc, first);
        assert_eq!(
            db.get_previous_app_lyrics(&key).unwrap().unwrap().lrc,
            second
        );

        let undone = restore_lyrics_version_explicit(
            &db,
            track.id,
            &track.path,
            RestoreLyricsOptions::from_save_setting(true),
        )
        .unwrap()
        .expect("restore is reversible");
        assert_eq!(undone.lyrics.text, "Segunda");
        assert_eq!(
            undone.sidecar.relation,
            RestoreLyricsSidecarRelation::MatchesActive
        );
        assert_eq!(undone.sidecar.action, RestoreLyricsSidecarAction::Updated);
        assert_eq!(fs::read_to_string(&sidecar).unwrap(), second);
        assert_eq!(db.get_app_lyrics(&key).unwrap().unwrap().lrc, second);
        assert_eq!(
            db.get_previous_app_lyrics(&key).unwrap().unwrap().lrc,
            first
        );
    }

    #[test]
    fn explicit_restore_reports_sidecar_that_already_matches_restored_version() {
        let fixture = ProfileFixture::new();
        let (db, track) = fixture.database_and_track();
        let sidecar = fixture.wav.with_extension("lrc");
        let first = "[00:00.50]Primera\n";
        let second = "[00:00.75]Segunda\n";
        save_lyrics_version(&db, track.id, first, LyricsVersionSource::Manual, true).unwrap();
        save_lyrics_version(&db, track.id, second, LyricsVersionSource::Manual, false).unwrap();
        assert_eq!(fs::read_to_string(&sidecar).unwrap(), first);
        let before = fs::read(&sidecar).unwrap();
        let preflight = restore_lyrics_sidecar_preflight(&db, track.id, &track.path, true).unwrap();
        assert!(!preflight.requires_confirmation());
        assert!(preflight.consent().is_none());
        assert_eq!(
            preflight.report().relation,
            RestoreLyricsSidecarRelation::MatchesRestored
        );
        assert!(preflight.report().required.is_none());
        assert_eq!(fs::read(&sidecar).unwrap(), before);

        let restored = restore_lyrics_version_explicit(
            &db,
            track.id,
            &track.path,
            RestoreLyricsOptions::from_save_setting(true),
        )
        .unwrap()
        .expect("previous version exists");
        assert_eq!(restored.lyrics.text, "Primera");
        assert_eq!(
            restored.sidecar.relation,
            RestoreLyricsSidecarRelation::MatchesRestored
        );
        assert_eq!(
            restored.sidecar.origin,
            Some(RestoreLyricsSidecarOrigin::LibraryMirror)
        );
        assert_eq!(
            restored.sidecar.action,
            RestoreLyricsSidecarAction::NotWritten
        );
        assert!(restored.sidecar.backup.is_none());
        assert!(restored.sidecar.required.is_none());
        assert_eq!(fs::read(&sidecar).unwrap(), before);
        let key = ensure_audio_hash_for_track(&db, &track).unwrap();
        assert_eq!(
            db.get_previous_app_lyrics(&key).unwrap().unwrap().lrc,
            second
        );
    }

    #[test]
    fn divergent_external_sidecar_needs_confirmation_and_legacy_boolean_cannot_overwrite() {
        let fixture = ProfileFixture::new();
        let (db, track) = fixture.database_and_track();
        let sidecar = fixture.wav.with_extension("lrc");
        let first = "[00:00.50]Primera\n";
        let second = "[00:00.75]Segunda\n";
        save_lyrics_version(&db, track.id, first, LyricsVersionSource::Manual, true).unwrap();
        save_lyrics_version(&db, track.id, second, LyricsVersionSource::Manual, true).unwrap();
        let external = "[00:09.00]Editado fuera de Ciacco\n";
        fs::write(&sidecar, external).unwrap();
        let backups_before = backups_in(&fixture.music);
        let key = ensure_audio_hash_for_track(&db, &track).unwrap();

        let preflight = restore_lyrics_sidecar_preflight(&db, track.id, &track.path, true).unwrap();
        assert!(preflight.requires_confirmation());
        let report = preflight.report();
        assert_eq!(report.path.as_deref(), sidecar.to_str());
        assert_eq!(report.relation, RestoreLyricsSidecarRelation::Divergent);
        assert_eq!(
            report.origin,
            Some(RestoreLyricsSidecarOrigin::ExternalFile)
        );
        assert_eq!(
            report.required,
            Some(RestoreLyricsSidecarRequirement::ConfirmOverwrite)
        );
        assert_eq!(report.action, RestoreLyricsSidecarAction::NotWritten);
        assert!(report.backup.is_none());
        assert!(preflight.consent().is_some());
        assert_eq!(db.get_app_lyrics(&key).unwrap().unwrap().lrc, second);
        assert_eq!(
            db.get_previous_app_lyrics(&key).unwrap().unwrap().lrc,
            first
        );
        assert_eq!(fs::read_to_string(&sidecar).unwrap(), external);
        assert_eq!(backups_in(&fixture.music).len(), backups_before.len());

        assert!(
            restore_lyrics_sidecar_needs_confirmation(&db, track.id, &track.path, true).unwrap()
        );
        assert!(
            !restore_lyrics_sidecar_needs_confirmation(&db, track.id, &track.path, false).unwrap()
        );

        let restored = restore_lyrics_version_explicit(
            &db,
            track.id,
            &track.path,
            RestoreLyricsOptions::from_save_setting(true),
        )
        .unwrap()
        .expect("previous version exists");
        assert_eq!(restored.lyrics.text, "Primera");
        assert_eq!(
            restored.sidecar.relation,
            RestoreLyricsSidecarRelation::Divergent
        );
        assert_eq!(
            restored.sidecar.origin,
            Some(RestoreLyricsSidecarOrigin::ExternalFile)
        );
        assert_eq!(
            restored.sidecar.action,
            RestoreLyricsSidecarAction::NotWritten
        );
        assert_eq!(
            restored.sidecar.required,
            Some(RestoreLyricsSidecarRequirement::ConfirmOverwrite)
        );
        assert!(restored.sidecar.backup.is_none());
        assert_eq!(fs::read_to_string(&sidecar).unwrap(), external);
        assert_eq!(backups_in(&fixture.music).len(), backups_before.len());
        assert_eq!(db.get_app_lyrics(&key).unwrap().unwrap().lrc, first);
        assert!(
            restore_lyrics_sidecar_needs_confirmation(&db, track.id, &track.path, true).unwrap()
        );

        let legacy_boolean = RestoreLyricsOptions {
            write_sidecar: true,
            confirm_sidecar_overwrite: true,
        };
        let swapped = restore_lyrics_version_explicit(&db, track.id, &track.path, legacy_boolean)
            .unwrap()
            .expect("restore is reversible");
        assert_eq!(swapped.lyrics.text, "Segunda");
        assert_eq!(
            swapped.sidecar.relation,
            RestoreLyricsSidecarRelation::Divergent
        );
        assert_eq!(
            swapped.sidecar.origin,
            Some(RestoreLyricsSidecarOrigin::ExternalFile)
        );
        assert_eq!(
            swapped.sidecar.action,
            RestoreLyricsSidecarAction::NotWritten
        );
        assert_eq!(
            swapped.sidecar.required,
            Some(RestoreLyricsSidecarRequirement::ConfirmOverwrite)
        );
        assert!(swapped.sidecar.backup.is_none());
        assert_eq!(fs::read_to_string(&sidecar).unwrap(), external);
        assert_eq!(backups_in(&fixture.music).len(), backups_before.len());
        assert_eq!(db.get_app_lyrics(&key).unwrap().unwrap().lrc, second);
        assert_eq!(
            db.get_previous_app_lyrics(&key).unwrap().unwrap().lrc,
            first
        );

        let stale_consent = preflight.into_consent().expect("preflight token");
        let error = restore_lyrics_version_confirmed(
            &db,
            track.id,
            &track.path,
            RestoreLyricsOptions::from_save_setting(true),
            Some(&stale_consent),
        )
        .unwrap_err();
        assert_eq!(error, RestoreLyricsConsentError::ConsentMismatch);
        assert_eq!(fs::read_to_string(&sidecar).unwrap(), external);
        assert_eq!(db.get_app_lyrics(&key).unwrap().unwrap().lrc, second);
        assert_eq!(backups_in(&fixture.music).len(), backups_before.len());
    }

    #[test]
    fn normalized_equal_external_sidecar_requires_consent_and_is_reversible() {
        let fixture = ProfileFixture::new();
        let (db, track) = fixture.database_and_track();
        let sidecar = fixture.wav.with_extension("lrc");
        let first = "[00:00.50]Primera\n";
        let second = "[00:00.75]Segunda\n";
        save_lyrics_version(&db, track.id, first, LyricsVersionSource::Manual, true).unwrap();
        save_lyrics_version(&db, track.id, second, LyricsVersionSource::Manual, true).unwrap();
        let external = format!("\u{feff}{}", second.replace('\n', "\r\n"));
        fs::write(&sidecar, external.as_bytes()).unwrap();
        let observed = fs::read(&sidecar).unwrap();
        let backups_before = backups_in(&fixture.music);
        let key = ensure_audio_hash_for_track(&db, &track).unwrap();

        let preflight = restore_lyrics_sidecar_preflight(&db, track.id, &track.path, true).unwrap();
        assert!(preflight.requires_confirmation());
        assert_eq!(
            preflight.report().relation,
            RestoreLyricsSidecarRelation::MatchesActive
        );
        assert_eq!(
            preflight.report().origin,
            Some(RestoreLyricsSidecarOrigin::ExternalFile)
        );
        assert_eq!(
            preflight.report().required,
            Some(RestoreLyricsSidecarRequirement::ConfirmOverwrite)
        );
        assert_eq!(
            preflight.report().action,
            RestoreLyricsSidecarAction::NotWritten
        );
        assert_eq!(fs::read(&sidecar).unwrap(), observed);
        assert_eq!(backups_in(&fixture.music).len(), backups_before.len());

        let without_token = restore_lyrics_version_explicit(
            &db,
            track.id,
            &track.path,
            RestoreLyricsOptions::from_save_setting(true),
        )
        .unwrap()
        .expect("previous version exists");
        assert_eq!(without_token.lyrics.text, "Primera");
        assert_eq!(
            without_token.sidecar.origin,
            Some(RestoreLyricsSidecarOrigin::ExternalFile)
        );
        assert_eq!(
            without_token.sidecar.required,
            Some(RestoreLyricsSidecarRequirement::ConfirmOverwrite)
        );
        assert_eq!(
            without_token.sidecar.action,
            RestoreLyricsSidecarAction::NotWritten
        );
        assert_eq!(fs::read(&sidecar).unwrap(), observed);
        assert_eq!(backups_in(&fixture.music).len(), backups_before.len());
        assert_eq!(db.get_app_lyrics(&key).unwrap().unwrap().lrc, first);

        let back_preflight =
            restore_lyrics_sidecar_preflight(&db, track.id, &track.path, true).unwrap();
        assert!(!back_preflight.requires_confirmation());
        assert_eq!(
            back_preflight.report().relation,
            RestoreLyricsSidecarRelation::MatchesRestored
        );
        restore_lyrics_version_explicit(
            &db,
            track.id,
            &track.path,
            RestoreLyricsOptions::from_save_setting(true),
        )
        .unwrap()
        .expect("restore back");
        assert_eq!(fs::read(&sidecar).unwrap(), observed);

        let preflight = restore_lyrics_sidecar_preflight(&db, track.id, &track.path, true).unwrap();
        let consent = preflight.into_consent().expect("preflight consent");
        let restored = restore_lyrics_version_confirmed(
            &db,
            track.id,
            &track.path,
            RestoreLyricsOptions::from_save_setting(true),
            Some(&consent),
        )
        .unwrap()
        .expect("previous version exists");
        assert_eq!(restored.lyrics.text, "Primera");
        assert_eq!(
            restored.sidecar.origin,
            Some(RestoreLyricsSidecarOrigin::ExternalFile)
        );
        assert_eq!(restored.sidecar.action, RestoreLyricsSidecarAction::Updated);
        assert!(restored.sidecar.required.is_none());
        let backup = restored
            .sidecar
            .backup
            .as_deref()
            .expect("external sidecar backup");
        assert_eq!(fs::read(backup).unwrap(), observed);
        assert_eq!(fs::read(&sidecar).unwrap(), first.as_bytes());
        assert_eq!(backups_in(&fixture.music).len(), backups_before.len() + 1);
        assert_eq!(db.get_app_lyrics(&key).unwrap().unwrap().lrc, first);
        assert_eq!(
            db.get_previous_app_lyrics(&key).unwrap().unwrap().lrc,
            second
        );

        let undone = restore_lyrics_version_explicit(
            &db,
            track.id,
            &track.path,
            RestoreLyricsOptions::from_save_setting(true),
        )
        .unwrap()
        .expect("restore is reversible");
        assert_eq!(undone.lyrics.text, "Segunda");
        assert_eq!(
            undone.sidecar.origin,
            Some(RestoreLyricsSidecarOrigin::LibraryMirror)
        );
        assert_eq!(undone.sidecar.action, RestoreLyricsSidecarAction::Updated);
        assert_eq!(fs::read(&sidecar).unwrap(), second.as_bytes());
        assert_eq!(db.get_app_lyrics(&key).unwrap().unwrap().lrc, second);
        assert_eq!(
            db.get_previous_app_lyrics(&key).unwrap().unwrap().lrc,
            first
        );
    }

    #[test]
    fn ciacco_generated_sidecar_is_identified_for_sync_and_divergence() {
        let fixture = ProfileFixture::new();
        let (db, track) = fixture.database_and_track();
        let sidecar = fixture.wav.with_extension("lrc");
        let first = "[00:00.50]Primera\n";
        let second = "[00:00.75]Segunda\n";
        let artist = sidecar_artist(&track);
        save_lyrics_version(&db, track.id, first, LyricsVersionSource::Manual, true).unwrap();
        save_lyrics_version(&db, track.id, second, LyricsVersionSource::Manual, false).unwrap();
        let generated = super::super::sidecar_contents(track.title.trim(), artist, second);
        fs::write(&sidecar, &generated).unwrap();

        let restored = restore_lyrics_version_explicit(
            &db,
            track.id,
            &track.path,
            RestoreLyricsOptions::from_save_setting(true),
        )
        .unwrap()
        .expect("previous version exists");
        assert_eq!(
            restored.sidecar.origin,
            Some(RestoreLyricsSidecarOrigin::CiaccoGenerated)
        );
        assert_eq!(
            restored.sidecar.relation,
            RestoreLyricsSidecarRelation::MatchesActive
        );
        assert_eq!(restored.sidecar.action, RestoreLyricsSidecarAction::Updated);
        assert_eq!(fs::read_to_string(&sidecar).unwrap(), first);

        let stale = super::super::sidecar_contents(track.title.trim(), artist, "[00:08.00]Vieja\n");
        fs::write(&sidecar, &stale).unwrap();
        let diverged = restore_lyrics_version_explicit(
            &db,
            track.id,
            &track.path,
            RestoreLyricsOptions::from_save_setting(true),
        )
        .unwrap()
        .expect("restore is reversible");
        assert_eq!(diverged.lyrics.text, "Segunda");
        assert_eq!(
            diverged.sidecar.origin,
            Some(RestoreLyricsSidecarOrigin::CiaccoGenerated)
        );
        assert_eq!(
            diverged.sidecar.relation,
            RestoreLyricsSidecarRelation::Divergent
        );
        assert_eq!(
            diverged.sidecar.action,
            RestoreLyricsSidecarAction::NotWritten
        );
        assert_eq!(
            diverged.sidecar.required,
            Some(RestoreLyricsSidecarRequirement::ConfirmOverwrite)
        );
        assert_eq!(fs::read_to_string(&sidecar).unwrap(), stale);
    }

    #[test]
    fn explicit_restore_without_sidecar_restores_library_only_and_never_creates_lrc() {
        let fixture = ProfileFixture::new();
        let (db, track) = fixture.database_and_track();
        let sidecar = fixture.wav.with_extension("lrc");
        let first = "[00:00.50]Primera\n";
        let second = "[00:00.75]Segunda\n";
        save_lyrics_version(&db, track.id, first, LyricsVersionSource::Manual, false).unwrap();
        save_lyrics_version(&db, track.id, second, LyricsVersionSource::Manual, false).unwrap();
        assert!(!sidecar.exists());
        let preflight = restore_lyrics_sidecar_preflight(&db, track.id, &track.path, true).unwrap();
        assert!(!preflight.requires_confirmation());
        assert!(preflight.consent().is_none());
        assert_eq!(
            preflight.report().relation,
            RestoreLyricsSidecarRelation::Absent
        );
        assert!(preflight.report().required.is_none());
        assert!(!sidecar.exists());

        let restored = restore_lyrics_version_explicit(
            &db,
            track.id,
            &track.path,
            RestoreLyricsOptions::from_save_setting(true),
        )
        .unwrap()
        .expect("previous version exists");
        assert_eq!(restored.lyrics.text, "Primera");
        assert_eq!(restored.sidecar.path.as_deref(), sidecar.to_str());
        assert_eq!(
            restored.sidecar.relation,
            RestoreLyricsSidecarRelation::Absent
        );
        assert!(restored.sidecar.origin.is_none());
        assert_eq!(
            restored.sidecar.action,
            RestoreLyricsSidecarAction::NotWritten
        );
        assert!(restored.sidecar.required.is_none());
        assert!(!sidecar.exists());
        assert!(!fixture.wav.with_extension("lrc.bak").exists());
        let key = ensure_audio_hash_for_track(&db, &track).unwrap();
        assert_eq!(db.get_app_lyrics(&key).unwrap().unwrap().lrc, first);
    }

    #[test]
    fn explicit_restore_respects_sidecar_permission_and_leaves_files_untouched() {
        let fixture = ProfileFixture::new();
        let (db, track) = fixture.database_and_track();
        let sidecar = fixture.wav.with_extension("lrc");
        let first = "[00:00.50]Primera\n";
        let second = "[00:00.75]Segunda\n";
        save_lyrics_version(&db, track.id, first, LyricsVersionSource::Manual, true).unwrap();
        save_lyrics_version(&db, track.id, second, LyricsVersionSource::Manual, true).unwrap();
        let backups_before = backups_in(&fixture.music);

        let restored = restore_lyrics_version_explicit(
            &db,
            track.id,
            &track.path,
            RestoreLyricsOptions::library_only(),
        )
        .unwrap()
        .expect("previous version exists");
        assert_eq!(restored.lyrics.text, "Primera");
        assert_eq!(
            restored.sidecar.relation,
            RestoreLyricsSidecarRelation::MatchesActive
        );
        assert_eq!(
            restored.sidecar.origin,
            Some(RestoreLyricsSidecarOrigin::LibraryMirror)
        );
        assert_eq!(
            restored.sidecar.action,
            RestoreLyricsSidecarAction::NotWritten
        );
        assert_eq!(
            restored.sidecar.required,
            Some(RestoreLyricsSidecarRequirement::EnableSidecarSaving)
        );
        assert_eq!(fs::read_to_string(&sidecar).unwrap(), second);
        assert_eq!(backups_in(&fixture.music).len(), backups_before.len());

        let external = "[00:09.00]Editado fuera de Ciacco\n";
        fs::write(&sidecar, external).unwrap();
        let confirmed_but_disabled = RestoreLyricsOptions {
            write_sidecar: false,
            confirm_sidecar_overwrite: true,
        };
        let undone =
            restore_lyrics_version_explicit(&db, track.id, &track.path, confirmed_but_disabled)
                .unwrap()
                .expect("restore is reversible");
        assert_eq!(undone.lyrics.text, "Segunda");
        assert_eq!(
            undone.sidecar.relation,
            RestoreLyricsSidecarRelation::Divergent
        );
        assert_eq!(
            undone.sidecar.origin,
            Some(RestoreLyricsSidecarOrigin::ExternalFile)
        );
        assert_eq!(
            undone.sidecar.action,
            RestoreLyricsSidecarAction::NotWritten
        );
        assert_eq!(
            undone.sidecar.required,
            Some(RestoreLyricsSidecarRequirement::EnableSidecarSaving)
        );
        assert_eq!(fs::read_to_string(&sidecar).unwrap(), external);
    }

    #[test]
    fn legacy_restore_keeps_swapping_only_the_database() {
        let fixture = ProfileFixture::new();
        let (db, track) = fixture.database_and_track();
        let sidecar = fixture.wav.with_extension("lrc");
        let first = "[00:00.50]Primera\n";
        let second = "[00:00.75]Segunda\n";
        save_lyrics_version(&db, track.id, first, LyricsVersionSource::Manual, true).unwrap();
        save_lyrics_version(&db, track.id, second, LyricsVersionSource::Manual, true).unwrap();
        let backups_before = backups_in(&fixture.music);
        assert_eq!(backups_before.len(), 1);

        let restored = restore_lyrics_version(&db, track.id, &track.path)
            .unwrap()
            .expect("previous version exists");
        assert_eq!(restored.text, "Primera");
        assert_eq!(fs::read_to_string(&sidecar).unwrap(), second);
        assert_eq!(backups_in(&fixture.music).len(), backups_before.len());
        let key = ensure_audio_hash_for_track(&db, &track).unwrap();
        assert_eq!(db.get_app_lyrics(&key).unwrap().unwrap().lrc, first);
    }

    #[test]
    fn managed_sidecar_rolls_back_when_the_database_swap_fails() {
        let fixture = ProfileFixture::new();
        let (db, track) = fixture.database_and_track();
        let sidecar = fixture.wav.with_extension("lrc");
        let first = "[00:00.50]Primera\n";
        let second = "[00:00.75]Segunda\n";
        save_lyrics_version(&db, track.id, first, LyricsVersionSource::Manual, true).unwrap();
        save_lyrics_version(&db, track.id, second, LyricsVersionSource::Manual, true).unwrap();
        let backups_before = backups_in(&fixture.music);
        let key = ensure_audio_hash_for_track(&db, &track).unwrap();
        let observed = fs::read(&sidecar).unwrap();

        let error =
            sync_sidecar_with_swap(Path::new(&track.path), &sidecar, first, &observed, || {
                Err("base ocupada".to_string())
            })
            .unwrap_err();
        match &error {
            RestoreLyricsConsentError::Version(LyricsVersionError::Storage(message)) => {
                assert!(message.contains("base ocupada"));
            }
            other => panic!("error inesperado: {other:?}"),
        }
        assert!(error.to_string().contains("base ocupada"));
        assert_eq!(fs::read_to_string(&sidecar).unwrap(), second);
        assert_eq!(db.get_app_lyrics(&key).unwrap().unwrap().lrc, second);
        assert_eq!(
            db.get_previous_app_lyrics(&key).unwrap().unwrap().lrc,
            first
        );
        assert_eq!(backups_in(&fixture.music).len(), backups_before.len());
        assert!(fs::read_dir(&fixture.music).unwrap().all(|entry| {
            let path = entry.unwrap().path();
            path.extension().is_none_or(|ext| ext != "tmp")
        }));
    }

    #[test]
    fn confirmed_restore_writes_divergent_sidecar_with_backup_and_is_reversible() {
        let fixture = ProfileFixture::new();
        let (db, track) = fixture.database_and_track();
        let sidecar = fixture.wav.with_extension("lrc");
        let first = "[00:00.50]Primera\n";
        let second = "[00:00.75]Segunda\n";
        save_lyrics_version(&db, track.id, first, LyricsVersionSource::Manual, true).unwrap();
        save_lyrics_version(&db, track.id, second, LyricsVersionSource::Manual, true).unwrap();
        let external = "[00:09.00]Editado fuera de Ciacco\n";
        fs::write(&sidecar, external).unwrap();
        let backups_before = backups_in(&fixture.music);

        let preflight = restore_lyrics_sidecar_preflight(&db, track.id, &track.path, true).unwrap();
        let consent = preflight.into_consent().expect("preflight consent");
        let restored = restore_lyrics_version_confirmed(
            &db,
            track.id,
            &track.path,
            RestoreLyricsOptions::from_save_setting(true),
            Some(&consent),
        )
        .unwrap()
        .expect("previous version exists");
        assert_eq!(restored.lyrics.text, "Primera");
        assert_eq!(restored.source, "manual");
        assert_eq!(
            restored.sidecar.relation,
            RestoreLyricsSidecarRelation::Divergent
        );
        assert_eq!(
            restored.sidecar.origin,
            Some(RestoreLyricsSidecarOrigin::ExternalFile)
        );
        assert_eq!(restored.sidecar.action, RestoreLyricsSidecarAction::Updated);
        assert!(restored.sidecar.required.is_none());
        let backup = restored
            .sidecar
            .backup
            .as_deref()
            .expect("external sidecar backup");
        assert_ne!(
            Path::new(backup),
            sidecar.with_extension("lrc.bak").as_path()
        );
        assert_eq!(fs::read_to_string(backup).unwrap(), external);
        assert_eq!(fs::read_to_string(&sidecar).unwrap(), first);
        assert_eq!(backups_in(&fixture.music).len(), backups_before.len() + 1);
        let key = ensure_audio_hash_for_track(&db, &track).unwrap();
        assert_eq!(db.get_app_lyrics(&key).unwrap().unwrap().lrc, first);
        assert_eq!(
            db.get_previous_app_lyrics(&key).unwrap().unwrap().lrc,
            second
        );

        let again = restore_lyrics_sidecar_preflight(&db, track.id, &track.path, true).unwrap();
        assert!(!again.requires_confirmation());
        assert_eq!(
            again.report().relation,
            RestoreLyricsSidecarRelation::MatchesActive
        );
        let undone = restore_lyrics_version_confirmed(
            &db,
            track.id,
            &track.path,
            RestoreLyricsOptions::from_save_setting(true),
            None,
        )
        .unwrap()
        .expect("restore is reversible");
        assert_eq!(undone.lyrics.text, "Segunda");
        assert_eq!(
            undone.sidecar.relation,
            RestoreLyricsSidecarRelation::MatchesActive
        );
        assert_eq!(undone.sidecar.action, RestoreLyricsSidecarAction::Updated);
        let undo_backup = undone
            .sidecar
            .backup
            .as_deref()
            .expect("previous sidecar backup");
        assert_eq!(fs::read_to_string(undo_backup).unwrap(), first);
        assert_eq!(fs::read_to_string(&sidecar).unwrap(), second);
        assert_eq!(db.get_app_lyrics(&key).unwrap().unwrap().lrc, second);
        assert_eq!(
            db.get_previous_app_lyrics(&key).unwrap().unwrap().lrc,
            first
        );
    }

    #[test]
    fn divergent_sidecar_changed_after_preflight_is_rejected_without_writing() {
        let fixture = ProfileFixture::new();
        let (db, track) = fixture.database_and_track();
        let sidecar = fixture.wav.with_extension("lrc");
        let first = "[00:00.50]Primera\n";
        let second = "[00:00.75]Segunda\n";
        save_lyrics_version(&db, track.id, first, LyricsVersionSource::Manual, true).unwrap();
        save_lyrics_version(&db, track.id, second, LyricsVersionSource::Manual, true).unwrap();
        let external = "[00:09.00]Editado fuera de Ciacco\n";
        fs::write(&sidecar, external).unwrap();
        let backups_before = backups_in(&fixture.music);
        let key = ensure_audio_hash_for_track(&db, &track).unwrap();
        let preflight = restore_lyrics_sidecar_preflight(&db, track.id, &track.path, true).unwrap();
        let consent = preflight.into_consent().expect("preflight consent");

        let changed_bytes = external.replace('\n', "\r\n");
        fs::write(&sidecar, &changed_bytes).unwrap();
        let error = restore_lyrics_version_confirmed(
            &db,
            track.id,
            &track.path,
            RestoreLyricsOptions::from_save_setting(true),
            Some(&consent),
        )
        .unwrap_err();
        assert_eq!(error, RestoreLyricsConsentError::SidecarChanged);
        assert_eq!(fs::read_to_string(&sidecar).unwrap(), changed_bytes);
        assert_eq!(backups_in(&fixture.music).len(), backups_before.len());
        assert_eq!(db.get_app_lyrics(&key).unwrap().unwrap().lrc, second);
        assert_eq!(
            db.get_previous_app_lyrics(&key).unwrap().unwrap().lrc,
            first
        );
        assert!(fs::read_dir(&fixture.music).unwrap().all(|entry| {
            let path = entry.unwrap().path();
            path.extension().is_none_or(|ext| ext != "tmp")
        }));

        let updated_external = "[00:10.00]Otro cambio externo\n";
        fs::write(&sidecar, updated_external).unwrap();
        let error = restore_lyrics_version_confirmed(
            &db,
            track.id,
            &track.path,
            RestoreLyricsOptions::from_save_setting(true),
            Some(&consent),
        )
        .unwrap_err();
        assert_eq!(error, RestoreLyricsConsentError::SidecarChanged);
        assert_eq!(fs::read_to_string(&sidecar).unwrap(), updated_external);
        assert_eq!(db.get_app_lyrics(&key).unwrap().unwrap().lrc, second);
        assert_eq!(backups_in(&fixture.music).len(), backups_before.len());

        let fresh = restore_lyrics_sidecar_preflight(&db, track.id, &track.path, true).unwrap();
        assert!(fresh.requires_confirmation());
        let fresh_consent = fresh.into_consent().expect("fresh consent");
        let restored = restore_lyrics_version_confirmed(
            &db,
            track.id,
            &track.path,
            RestoreLyricsOptions::from_save_setting(true),
            Some(&fresh_consent),
        )
        .unwrap()
        .expect("previous version exists");
        assert_eq!(restored.lyrics.text, "Primera");
        assert_eq!(fs::read_to_string(&sidecar).unwrap(), first);
        let backup = restored.sidecar.backup.as_deref().expect("fresh backup");
        assert_eq!(fs::read_to_string(backup).unwrap(), updated_external);
        assert_eq!(backups_in(&fixture.music).len(), backups_before.len() + 1);
        assert_eq!(db.get_app_lyrics(&key).unwrap().unwrap().lrc, first);
    }

    #[test]
    fn confirmed_restore_rejects_mismatched_track_versions_or_options_without_side_effects() {
        let fixture = ProfileFixture::new();
        let (db, track) = fixture.database_and_track();
        let sidecar = fixture.wav.with_extension("lrc");
        let first = "[00:00.50]Primera\n";
        let second = "[00:00.75]Segunda\n";
        let third = "[00:02.00]Tercera\n";
        save_lyrics_version(&db, track.id, first, LyricsVersionSource::Manual, true).unwrap();
        save_lyrics_version(&db, track.id, second, LyricsVersionSource::Manual, true).unwrap();
        let external = "[00:09.00]Editado fuera de Ciacco\n";
        fs::write(&sidecar, external).unwrap();
        let backups_before = backups_in(&fixture.music);
        let key = ensure_audio_hash_for_track(&db, &track).unwrap();
        let preflight = restore_lyrics_sidecar_preflight(&db, track.id, &track.path, true).unwrap();
        let stale = preflight.into_consent().expect("preflight consent");

        save_lyrics_version(&db, track.id, third, LyricsVersionSource::Manual, false).unwrap();
        assert_eq!(db.get_app_lyrics(&key).unwrap().unwrap().lrc, third);
        assert_eq!(
            db.get_previous_app_lyrics(&key).unwrap().unwrap().lrc,
            second
        );
        let error = restore_lyrics_version_confirmed(
            &db,
            track.id,
            &track.path,
            RestoreLyricsOptions::from_save_setting(true),
            Some(&stale),
        )
        .unwrap_err();
        assert_eq!(error, RestoreLyricsConsentError::ConsentMismatch);
        assert_eq!(fs::read_to_string(&sidecar).unwrap(), external);
        assert_eq!(db.get_app_lyrics(&key).unwrap().unwrap().lrc, third);
        assert_eq!(
            db.get_previous_app_lyrics(&key).unwrap().unwrap().lrc,
            second
        );
        assert_eq!(backups_in(&fixture.music).len(), backups_before.len());

        let current = restore_lyrics_sidecar_preflight(&db, track.id, &track.path, true).unwrap();
        let current = current.into_consent().expect("current consent");
        let error = restore_lyrics_version_confirmed(
            &db,
            track.id,
            &track.path,
            RestoreLyricsOptions::library_only(),
            Some(&current),
        )
        .unwrap_err();
        assert_eq!(error, RestoreLyricsConsentError::ConsentMismatch);
        assert_eq!(fs::read_to_string(&sidecar).unwrap(), external);
        assert_eq!(db.get_app_lyrics(&key).unwrap().unwrap().lrc, third);
        assert_eq!(backups_in(&fixture.music).len(), backups_before.len());

        let error = restore_lyrics_version_confirmed(
            &db,
            track.id,
            "C:\\otra\\pista.wav",
            RestoreLyricsOptions::from_save_setting(true),
            Some(&current),
        )
        .unwrap_err();
        assert!(matches!(
            error,
            RestoreLyricsConsentError::Version(LyricsVersionError::TrackChanged {
                operation: "restauraba"
            })
        ));
        assert_eq!(fs::read_to_string(&sidecar).unwrap(), external);
        assert_eq!(db.get_app_lyrics(&key).unwrap().unwrap().lrc, third);
        assert_eq!(backups_in(&fixture.music).len(), backups_before.len());

        let restored = restore_lyrics_version_confirmed(
            &db,
            track.id,
            &track.path,
            RestoreLyricsOptions::from_save_setting(true),
            Some(&current),
        )
        .unwrap()
        .expect("previous version exists");
        assert_eq!(restored.lyrics.text, "Segunda");
        assert_eq!(fs::read_to_string(&sidecar).unwrap(), second);
        let backup = restored.sidecar.backup.as_deref().expect("backup");
        assert_eq!(fs::read_to_string(backup).unwrap(), external);
        assert_eq!(db.get_app_lyrics(&key).unwrap().unwrap().lrc, second);
        assert_eq!(
            db.get_previous_app_lyrics(&key).unwrap().unwrap().lrc,
            third
        );
    }

    #[test]
    fn shared_sidecar_is_reported_and_never_overwritten_by_legacy_confirmation() {
        let fixture = ProfileFixture::new();
        let (db, track) = fixture.database_and_track();
        let sidecar = fixture.wav.with_extension("lrc");
        let first = "[00:00.50]Primera\n";
        let second = "[00:00.75]Segunda\n";
        save_lyrics_version(&db, track.id, first, LyricsVersionSource::Manual, true).unwrap();
        save_lyrics_version(&db, track.id, second, LyricsVersionSource::Manual, true).unwrap();
        let external = "[00:09.00]Editado fuera de Ciacco\n";
        fs::write(&sidecar, external).unwrap();
        let neighbor = fixture.music.join("Prueba Uno.flac");
        fs::write(&neighbor, b"otra pista").unwrap();
        let backups_before = backups_in(&fixture.music);

        let preflight = restore_lyrics_sidecar_preflight(&db, track.id, &track.path, true).unwrap();
        assert!(!preflight.requires_confirmation());
        assert!(preflight.consent().is_none());
        assert_eq!(
            preflight.report().relation,
            RestoreLyricsSidecarRelation::Shared
        );
        assert_eq!(
            preflight.report().required,
            Some(RestoreLyricsSidecarRequirement::ResolveSharedFile)
        );
        assert_eq!(
            preflight.report().action,
            RestoreLyricsSidecarAction::NotWritten
        );

        let legacy_boolean = RestoreLyricsOptions {
            write_sidecar: true,
            confirm_sidecar_overwrite: true,
        };
        let restored = restore_lyrics_version_explicit(&db, track.id, &track.path, legacy_boolean)
            .unwrap()
            .expect("previous version exists");
        assert_eq!(restored.lyrics.text, "Primera");
        assert_eq!(
            restored.sidecar.relation,
            RestoreLyricsSidecarRelation::Shared
        );
        assert!(restored.sidecar.origin.is_none());
        assert_eq!(
            restored.sidecar.action,
            RestoreLyricsSidecarAction::NotWritten
        );
        assert_eq!(
            restored.sidecar.required,
            Some(RestoreLyricsSidecarRequirement::ResolveSharedFile)
        );
        assert!(restored.sidecar.backup.is_none());
        assert_eq!(fs::read_to_string(&sidecar).unwrap(), external);
        assert_eq!(fs::read(&neighbor).unwrap(), b"otra pista");
        assert_eq!(backups_in(&fixture.music).len(), backups_before.len());
        let key = ensure_audio_hash_for_track(&db, &track).unwrap();
        assert_eq!(db.get_app_lyrics(&key).unwrap().unwrap().lrc, first);
    }

    #[test]
    fn unreadable_and_oversized_sidecars_are_reported_and_never_overwritten() {
        let fixture = ProfileFixture::new();
        let (db, track) = fixture.database_and_track();
        let sidecar = fixture.wav.with_extension("lrc");
        let first = "[00:00.50]Primera\n";
        let second = "[00:00.75]Segunda\n";
        save_lyrics_version(&db, track.id, first, LyricsVersionSource::Manual, true).unwrap();
        save_lyrics_version(&db, track.id, second, LyricsVersionSource::Manual, true).unwrap();
        let backups_before = backups_in(&fixture.music);
        let key = ensure_audio_hash_for_track(&db, &track).unwrap();

        fs::remove_file(&sidecar).unwrap();
        fs::create_dir(&sidecar).unwrap();
        let preflight = restore_lyrics_sidecar_preflight(&db, track.id, &track.path, true).unwrap();
        assert!(!preflight.requires_confirmation());
        assert!(preflight.consent().is_none());
        assert_eq!(
            preflight.report().relation,
            RestoreLyricsSidecarRelation::Unreadable
        );
        assert_eq!(
            preflight.report().required,
            Some(RestoreLyricsSidecarRequirement::FixUnreadableFile)
        );
        let restored = restore_lyrics_version_explicit(
            &db,
            track.id,
            &track.path,
            RestoreLyricsOptions::from_save_setting(true),
        )
        .unwrap()
        .expect("previous version exists");
        assert_eq!(restored.lyrics.text, "Primera");
        assert_eq!(
            restored.sidecar.relation,
            RestoreLyricsSidecarRelation::Unreadable
        );
        assert_eq!(
            restored.sidecar.action,
            RestoreLyricsSidecarAction::NotWritten
        );
        assert_eq!(
            restored.sidecar.required,
            Some(RestoreLyricsSidecarRequirement::FixUnreadableFile)
        );
        assert!(sidecar.is_dir());
        assert_eq!(backups_in(&fixture.music).len(), backups_before.len());
        assert_eq!(db.get_app_lyrics(&key).unwrap().unwrap().lrc, first);

        fs::remove_dir(&sidecar).unwrap();
        let oversized = vec![b'a'; MAX_LRC_BYTES as usize + 1];
        fs::write(&sidecar, &oversized).unwrap();
        let preflight = restore_lyrics_sidecar_preflight(&db, track.id, &track.path, true).unwrap();
        assert!(!preflight.requires_confirmation());
        assert_eq!(
            preflight.report().relation,
            RestoreLyricsSidecarRelation::Unreadable
        );
        assert_eq!(
            preflight.report().required,
            Some(RestoreLyricsSidecarRequirement::FixUnreadableFile)
        );
        let restored = restore_lyrics_version_explicit(
            &db,
            track.id,
            &track.path,
            RestoreLyricsOptions::from_save_setting(true),
        )
        .unwrap()
        .expect("restore is reversible");
        assert_eq!(restored.lyrics.text, "Segunda");
        assert_eq!(
            restored.sidecar.relation,
            RestoreLyricsSidecarRelation::Unreadable
        );
        assert_eq!(
            restored.sidecar.action,
            RestoreLyricsSidecarAction::NotWritten
        );
        assert_eq!(fs::read(&sidecar).unwrap(), oversized);
        assert_eq!(fs::metadata(&sidecar).unwrap().len(), MAX_LRC_BYTES + 1);
        assert_eq!(backups_in(&fixture.music).len(), backups_before.len());
        assert_eq!(db.get_app_lyrics(&key).unwrap().unwrap().lrc, second);
    }

    #[test]
    fn discarding_consent_is_safe_and_preflight_has_no_side_effects() {
        let fixture = ProfileFixture::new();
        let (db, track) = fixture.database_and_track();
        let sidecar = fixture.wav.with_extension("lrc");
        let first = "[00:00.50]Primera\n";
        let second = "[00:00.75]Segunda\n";
        save_lyrics_version(&db, track.id, first, LyricsVersionSource::Manual, true).unwrap();
        save_lyrics_version(&db, track.id, second, LyricsVersionSource::Manual, true).unwrap();
        let external = "[00:09.00]Editado fuera de Ciacco\n";
        fs::write(&sidecar, external).unwrap();
        let backups_before = backups_in(&fixture.music);
        let key = ensure_audio_hash_for_track(&db, &track).unwrap();

        let preflight = restore_lyrics_sidecar_preflight(&db, track.id, &track.path, true).unwrap();
        let consent = preflight.into_consent().expect("preflight consent");
        assert_eq!(consent.track_id(), track.id);
        assert_eq!(consent.path(), sidecar.as_path());
        assert_eq!(consent.track_path(), track.path.as_str());
        drop(consent);

        assert_eq!(fs::read_to_string(&sidecar).unwrap(), external);
        assert_eq!(db.get_app_lyrics(&key).unwrap().unwrap().lrc, second);
        assert_eq!(
            db.get_previous_app_lyrics(&key).unwrap().unwrap().lrc,
            first
        );
        assert_eq!(backups_in(&fixture.music).len(), backups_before.len());

        let restored = restore_lyrics_version_explicit(
            &db,
            track.id,
            &track.path,
            RestoreLyricsOptions::from_save_setting(true),
        )
        .unwrap()
        .expect("restore is reversible");
        assert_eq!(restored.lyrics.text, "Primera");
        assert_eq!(
            restored.sidecar.action,
            RestoreLyricsSidecarAction::NotWritten
        );
        assert_eq!(
            restored.sidecar.required,
            Some(RestoreLyricsSidecarRequirement::ConfirmOverwrite)
        );
        assert_eq!(fs::read_to_string(&sidecar).unwrap(), external);
        assert_eq!(db.get_app_lyrics(&key).unwrap().unwrap().lrc, first);
        assert_eq!(backups_in(&fixture.music).len(), backups_before.len());
    }

    #[test]
    fn expected_sidecar_mismatch_prevents_backup_swap_and_database_change() {
        let fixture = ProfileFixture::new();
        let (db, track) = fixture.database_and_track();
        let sidecar = fixture.wav.with_extension("lrc");
        let first = "[00:00.50]Primera\n";
        let second = "[00:00.75]Segunda\n";
        save_lyrics_version(&db, track.id, first, LyricsVersionSource::Manual, true).unwrap();
        save_lyrics_version(&db, track.id, second, LyricsVersionSource::Manual, true).unwrap();
        let backups_before = backups_in(&fixture.music);
        let key = ensure_audio_hash_for_track(&db, &track).unwrap();
        let mut swapped = false;

        let error = sync_sidecar_with_swap(
            Path::new(&track.path),
            &sidecar,
            first,
            b"observado-antes",
            || {
                swapped = true;
                Err("no debe ejecutarse".to_string())
            },
        )
        .unwrap_err();
        assert_eq!(error, RestoreLyricsConsentError::SidecarChanged);
        assert!(!swapped);
        assert_eq!(fs::read_to_string(&sidecar).unwrap(), second);
        assert_eq!(backups_in(&fixture.music).len(), backups_before.len());
        assert_eq!(db.get_app_lyrics(&key).unwrap().unwrap().lrc, second);
        assert_eq!(
            db.get_previous_app_lyrics(&key).unwrap().unwrap().lrc,
            first
        );
        assert!(fs::read_dir(&fixture.music).unwrap().all(|entry| {
            let path = entry.unwrap().path();
            path.extension().is_none_or(|ext| ext != "tmp")
        }));
    }
}
