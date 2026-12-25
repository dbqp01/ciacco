//! Explicit lyrics resolution policy for shells and other consumers.
//!
//! This module keeps network permission, persistence preference, request intent
//! and response freshness out of the drawing layer. The existing provider
//! lookup remains the single implementation used by [`resolve_lyrics`].

use std::future::Future;
use std::pin::Pin;

use serde::{Deserialize, Serialize};

use crate::db::Database;
use crate::integrations::{Integrations, IntegrationsError};
use crate::models::{AppSettings, LyricsCandidate, LyricsResult, Track};

use super::{compare_lrclib, get_lyrics, SAVED_LYRIC_NOTICE};

/// Stable identity for one track occurrence, including remote tracks with id 0.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricsTrackIdentity {
    pub track_id: i64,
    pub path: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_ms: Option<u64>,
}

impl LyricsTrackIdentity {
    pub fn from_track(track: &Track) -> Self {
        let artist = track
            .artists
            .iter()
            .find(|name| !name.trim().is_empty())
            .or_else(|| {
                track
                    .album_artists
                    .iter()
                    .find(|name| !name.trim().is_empty())
            })
            .map(|name| name.trim().to_string())
            .unwrap_or_default();
        Self {
            track_id: track.id,
            path: track.path.trim().to_string(),
            title: track.title.trim().to_string(),
            artist,
            album: track.album_title.trim().to_string(),
            duration_ms: (track.duration_ms >= 1_000).then_some(track.duration_ms),
        }
    }
}

/// What the caller is asking lyrics for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LyricsIntent {
    /// Normal playback lookup: local references win and a missing reference may
    /// use the configured online provider.
    Playback,
    /// Strict local lookup: never lease the network and never persist.
    LocalOnly,
    /// Explicit refresh: may contact the provider even if local lyrics exist,
    /// without replacing protected user-owned lyrics.
    Refresh,
    /// Compare provider versions without changing the active lyric or writing.
    Compare,
}

/// The two settings and the global Internet permission that bound lyrics work.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LyricsPolicy {
    pub download_lyrics_online: bool,
    pub save_lyrics_to_lrc: bool,
    pub internet_permitted: bool,
}

impl LyricsPolicy {
    pub fn from_settings(settings: &AppSettings, internet_permitted: bool) -> Self {
        Self {
            download_lyrics_online: settings.download_lyrics_online,
            save_lyrics_to_lrc: settings.save_lyrics_to_lrc,
            internet_permitted,
        }
    }

    pub fn network_allowed(self) -> bool {
        self.download_lyrics_online && self.internet_permitted
    }

    fn network_restriction(self) -> Option<LyricsRestriction> {
        if !self.download_lyrics_online {
            Some(LyricsRestriction::NetworkPreferenceDisabled)
        } else if !self.internet_permitted {
            Some(LyricsRestriction::InternetPermissionDenied)
        } else {
            None
        }
    }
}

/// Why a requested lyrics operation cannot reach the result the caller wanted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LyricsRestriction {
    NetworkPreferenceDisabled,
    InternetPermissionDenied,
    ProtectedLocalLyrics,
}

/// A terminal or in-flight lyrics state that a shell can present directly.
///
/// `preserved` keeps the currently displayed lyric available when a refresh is
/// rejected or fails, so an error never turns into an accidental empty screen.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum LyricsResolution {
    Loading {
        identity: LyricsTrackIdentity,
        intent: LyricsIntent,
    },
    Plain {
        identity: LyricsTrackIdentity,
        intent: LyricsIntent,
        lyrics: LyricsResult,
    },
    Synced {
        identity: LyricsTrackIdentity,
        intent: LyricsIntent,
        lyrics: LyricsResult,
    },
    Comparison {
        identity: LyricsTrackIdentity,
        intent: LyricsIntent,
        candidates: Vec<LyricsCandidate>,
    },
    Empty {
        identity: LyricsTrackIdentity,
        intent: LyricsIntent,
    },
    Restricted {
        identity: LyricsTrackIdentity,
        intent: LyricsIntent,
        reason: LyricsRestriction,
        preserved: Option<LyricsResult>,
    },
    Failed {
        identity: LyricsTrackIdentity,
        intent: LyricsIntent,
        message: String,
        preserved: Option<LyricsResult>,
    },
}

impl LyricsResolution {
    pub fn loading(identity: LyricsTrackIdentity, intent: LyricsIntent) -> Self {
        Self::Loading { identity, intent }
    }

    pub fn identity(&self) -> &LyricsTrackIdentity {
        match self {
            Self::Loading { identity, .. }
            | Self::Plain { identity, .. }
            | Self::Synced { identity, .. }
            | Self::Comparison { identity, .. }
            | Self::Empty { identity, .. }
            | Self::Restricted { identity, .. }
            | Self::Failed { identity, .. } => identity,
        }
    }

    pub fn intent(&self) -> LyricsIntent {
        match self {
            Self::Loading { intent, .. }
            | Self::Plain { intent, .. }
            | Self::Synced { intent, .. }
            | Self::Comparison { intent, .. }
            | Self::Empty { intent, .. }
            | Self::Restricted { intent, .. }
            | Self::Failed { intent, .. } => *intent,
        }
    }

    pub fn preserved_lyrics(&self) -> Option<&LyricsResult> {
        match self {
            Self::Restricted { preserved, .. } | Self::Failed { preserved, .. } => {
                preserved.as_ref()
            }
            _ => None,
        }
    }

    pub fn is_terminal(&self) -> bool {
        !matches!(self, Self::Loading { .. })
    }
}

/// One backend call derived by the policy layer.
///
/// Flags are authoritative. `intent` preserves the caller's original goal so
/// adapters can log or route it without reinterpreting policy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LyricsBackendRequest {
    pub identity: LyricsTrackIdentity,
    pub intent: LyricsIntent,
    pub allow_online: bool,
    pub save_to_lrc: bool,
    pub force: bool,
}

#[derive(Debug)]
pub enum LyricsBackendResponse {
    Lyrics(LyricsResult),
    Candidates(Vec<LyricsCandidate>),
}

/// A typed backend rejection so policy can preserve user-owned lyrics instead
/// of confusing that case with an HTTP or storage failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LyricsBackendError {
    ProtectedLocalLyrics,
    InternetPermissionDenied,
    Message(String),
}

pub type LyricsBackendFuture<'a> =
    Pin<Box<dyn Future<Output = Result<LyricsBackendResponse, LyricsBackendError>> + Send + 'a>>;

pub trait LyricsBackend {
    fn resolve<'a>(&'a self, request: LyricsBackendRequest) -> LyricsBackendFuture<'a>;
}

struct ExistingLyricsBackend<'a> {
    http: &'a reqwest::Client,
    track: &'a Track,
    db: Option<&'a Database>,
}

impl LyricsBackend for ExistingLyricsBackend<'_> {
    fn resolve<'a>(&'a self, request: LyricsBackendRequest) -> LyricsBackendFuture<'a> {
        Box::pin(async move {
            if request.intent == LyricsIntent::Compare && request.allow_online {
                return compare_lrclib(self.http, self.track)
                    .await
                    .map(LyricsBackendResponse::Candidates)
                    .map_err(map_integrations_error);
            }
            match get_lyrics(
                self.http,
                self.track,
                self.db,
                request.allow_online,
                request.save_to_lrc,
                request.force,
            )
            .await
            {
                Ok(lyrics) => Ok(LyricsBackendResponse::Lyrics(lyrics)),
                Err(error) => Err(map_integrations_error(error)),
            }
        })
    }
}

fn map_integrations_error(error: IntegrationsError) -> LyricsBackendError {
    match error {
        IntegrationsError::Message(message) if message == SAVED_LYRIC_NOTICE => {
            LyricsBackendError::ProtectedLocalLyrics
        }
        other => LyricsBackendError::Message(other.to_string()),
    }
}

struct IntegrationLyricsBackend<'a> {
    integrations: &'a Integrations,
    track: &'a Track,
    db: Option<&'a Database>,
}

impl LyricsBackend for IntegrationLyricsBackend<'_> {
    fn resolve<'a>(&'a self, request: LyricsBackendRequest) -> LyricsBackendFuture<'a> {
        let http = self.integrations.http_client();
        let track = self.track;
        let db = self.db;
        let compare = request.intent == LyricsIntent::Compare;
        let save_to_lrc = request.save_to_lrc;
        let force = request.force;
        if request.allow_online {
            let Ok(lease) = self.integrations.internet.lease() else {
                return Box::pin(async { Err(LyricsBackendError::InternetPermissionDenied) });
            };
            if compare {
                return Box::pin(async move {
                    match lease.run(compare_lrclib(http, track)).await {
                        Ok(Ok(candidates)) => Ok(LyricsBackendResponse::Candidates(candidates)),
                        Ok(Err(error)) => Err(map_integrations_error(error)),
                        Err(_) => Err(LyricsBackendError::InternetPermissionDenied),
                    }
                });
            }
            return Box::pin(async move {
                match lease
                    .run(get_lyrics(http, track, db, true, save_to_lrc, force))
                    .await
                {
                    Ok(Ok(lyrics)) => Ok(LyricsBackendResponse::Lyrics(lyrics)),
                    Ok(Err(error)) => Err(map_integrations_error(error)),
                    Err(_) => Err(LyricsBackendError::InternetPermissionDenied),
                }
            });
        }
        Box::pin(async move {
            get_lyrics(http, track, db, false, false, force)
                .await
                .map(LyricsBackendResponse::Lyrics)
                .map_err(map_integrations_error)
        })
    }
}

/// Resolve lyrics through the existing core provider with an explicit intent
/// and policy. Tests and alternative adapters can supply [`LyricsBackend`].
pub async fn resolve_lyrics_with_backend<B: LyricsBackend + ?Sized>(
    identity: LyricsTrackIdentity,
    policy: LyricsPolicy,
    intent: LyricsIntent,
    backend: &B,
) -> LyricsResolution {
    if intent == LyricsIntent::Compare {
        let local_request = LyricsBackendRequest {
            identity: identity.clone(),
            intent,
            allow_online: false,
            save_to_lrc: false,
            force: false,
        };
        let local = match backend.resolve(local_request).await {
            Ok(LyricsBackendResponse::Lyrics(lyrics)) if has_lyrics(&lyrics) => Some(lyrics),
            _ => None,
        };
        if let Some(reason) = policy.network_restriction() {
            return LyricsResolution::Restricted {
                identity,
                intent,
                reason,
                preserved: local,
            };
        }
        let request = LyricsBackendRequest {
            identity: identity.clone(),
            intent,
            allow_online: true,
            save_to_lrc: false,
            force: false,
        };
        return match backend.resolve(request).await {
            Ok(LyricsBackendResponse::Candidates(candidates)) => LyricsResolution::Comparison {
                identity,
                intent,
                candidates,
            },
            Ok(LyricsBackendResponse::Lyrics(_)) => LyricsResolution::Failed {
                identity,
                intent,
                message: "El backend devolvió letras donde se esperaban versiones.".to_string(),
                preserved: local,
            },
            Err(LyricsBackendError::ProtectedLocalLyrics) => LyricsResolution::Restricted {
                identity,
                intent,
                reason: LyricsRestriction::ProtectedLocalLyrics,
                preserved: local,
            },
            Err(LyricsBackendError::InternetPermissionDenied) => LyricsResolution::Restricted {
                identity,
                intent,
                reason: LyricsRestriction::InternetPermissionDenied,
                preserved: local,
            },
            Err(LyricsBackendError::Message(message)) => LyricsResolution::Failed {
                identity,
                intent,
                message,
                preserved: local,
            },
        };
    }

    let local_request = LyricsBackendRequest {
        identity: identity.clone(),
        intent,
        allow_online: false,
        save_to_lrc: false,
        force: false,
    };
    let mut local = match backend.resolve(local_request).await {
        Ok(LyricsBackendResponse::Lyrics(lyrics)) if has_lyrics(&lyrics) => Some(lyrics),
        Ok(LyricsBackendResponse::Lyrics(_)) | Ok(LyricsBackendResponse::Candidates(_)) => None,
        Err(LyricsBackendError::Message(message)) => {
            return LyricsResolution::Failed {
                identity,
                intent,
                message,
                preserved: None,
            };
        }
        Err(LyricsBackendError::ProtectedLocalLyrics) => {
            return LyricsResolution::Restricted {
                identity,
                intent,
                reason: LyricsRestriction::ProtectedLocalLyrics,
                preserved: None,
            };
        }
        Err(LyricsBackendError::InternetPermissionDenied) => {
            return LyricsResolution::Restricted {
                identity,
                intent,
                reason: LyricsRestriction::InternetPermissionDenied,
                preserved: None,
            };
        }
    };

    if intent == LyricsIntent::LocalOnly {
        return finish_lyrics(identity, intent, local);
    }
    if intent == LyricsIntent::Playback && local.is_some() {
        return finish_lyrics(identity, intent, local);
    }
    if let Some(reason) = policy.network_restriction() {
        return LyricsResolution::Restricted {
            identity,
            intent,
            reason,
            preserved: local,
        };
    }

    let remote_request = LyricsBackendRequest {
        identity: identity.clone(),
        intent,
        allow_online: true,
        save_to_lrc: policy.save_lyrics_to_lrc,
        force: intent == LyricsIntent::Refresh,
    };
    match backend.resolve(remote_request).await {
        Ok(LyricsBackendResponse::Lyrics(lyrics)) => {
            if has_lyrics(&lyrics) {
                finish_lyrics(identity, intent, Some(lyrics))
            } else {
                finish_lyrics(identity, intent, local.take())
            }
        }
        Ok(LyricsBackendResponse::Candidates(_)) => LyricsResolution::Failed {
            identity,
            intent,
            message: "El backend devolvió versiones donde se esperaban letras.".to_string(),
            preserved: local,
        },
        Err(LyricsBackendError::ProtectedLocalLyrics) => LyricsResolution::Restricted {
            identity,
            intent,
            reason: LyricsRestriction::ProtectedLocalLyrics,
            preserved: local,
        },
        Err(LyricsBackendError::InternetPermissionDenied) => LyricsResolution::Restricted {
            identity,
            intent,
            reason: LyricsRestriction::InternetPermissionDenied,
            preserved: local,
        },
        Err(LyricsBackendError::Message(message)) => LyricsResolution::Failed {
            identity,
            intent,
            message,
            preserved: local,
        },
    }
}

/// Production entry point. It derives track identity from the same domain
/// object and delegates provider policy to the existing integration.
pub async fn resolve_lyrics(
    http: &reqwest::Client,
    track: &Track,
    db: Option<&Database>,
    policy: LyricsPolicy,
    intent: LyricsIntent,
) -> LyricsResolution {
    let identity = LyricsTrackIdentity::from_track(track);
    let backend = ExistingLyricsBackend { http, track, db };
    resolve_lyrics_with_backend(identity, policy, intent, &backend).await
}

/// Core-owned entry point that uses the integration's HTTP client and holds an
/// [`InternetAccess`] lease for every remote lookup. Revoking Internet drops the
/// pending provider future and resolves to an explicit permission restriction.
///
/// Compare uses the same global permission and the same `download_lyrics_online`
/// preference as playback/refresh, but never writes or selects a version.
pub async fn resolve_integrations_lyrics(
    integrations: &Integrations,
    track: &Track,
    db: Option<&Database>,
    settings: &AppSettings,
    intent: LyricsIntent,
) -> LyricsResolution {
    let internet_permitted = integrations.internet.lease().is_ok();
    let policy = LyricsPolicy::from_settings(settings, internet_permitted);
    let identity = LyricsTrackIdentity::from_track(track);
    let backend = IntegrationLyricsBackend {
        integrations,
        track,
        db,
    };
    resolve_lyrics_with_backend(identity, policy, intent, &backend).await
}

fn has_lyrics(lyrics: &LyricsResult) -> bool {
    !lyrics.text.trim().is_empty() || !lyrics.lines.is_empty()
}

fn finish_lyrics(
    identity: LyricsTrackIdentity,
    intent: LyricsIntent,
    lyrics: Option<LyricsResult>,
) -> LyricsResolution {
    let Some(lyrics) = lyrics else {
        return LyricsResolution::Empty { identity, intent };
    };
    if lyrics.is_synced && !lyrics.lines.is_empty() {
        LyricsResolution::Synced {
            identity,
            intent,
            lyrics,
        }
    } else {
        LyricsResolution::Plain {
            identity,
            intent,
            lyrics,
        }
    }
}

/// Identifies one in-flight request. The generation is separate from track
/// identity so A -> B -> A cannot accidentally accept the first response for A.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LyricsRequestToken {
    identity: LyricsTrackIdentity,
    generation: u64,
}

impl LyricsRequestToken {
    pub fn identity(&self) -> &LyricsTrackIdentity {
        &self.identity
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }
}

/// Monotonic request gate owned by the UI or adapter thread.
#[derive(Debug, Default)]
pub struct LyricsRequestTracker {
    generation: u64,
    current: Option<LyricsTrackIdentity>,
}

impl LyricsRequestTracker {
    pub fn begin(
        &mut self,
        identity: LyricsTrackIdentity,
        intent: LyricsIntent,
    ) -> (LyricsRequestToken, LyricsResolution) {
        self.generation = self.generation.wrapping_add(1);
        self.current = Some(identity.clone());
        let token = LyricsRequestToken {
            identity: identity.clone(),
            generation: self.generation,
        };
        (token, LyricsResolution::Loading { identity, intent })
    }

    pub fn is_current(&self, token: &LyricsRequestToken) -> bool {
        self.current.as_ref() == Some(&token.identity) && self.generation == token.generation
    }

    /// Accept a response only once, for the current generation and identity.
    pub fn accept(
        &mut self,
        token: &LyricsRequestToken,
        resolution: LyricsResolution,
    ) -> Option<LyricsResolution> {
        if !self.is_current(token) || resolution.identity() != &token.identity {
            return None;
        }
        self.current = None;
        Some(resolution)
    }

    pub fn cancel(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.current = None;
    }

    pub fn current_identity(&self) -> Option<&LyricsTrackIdentity> {
        self.current.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;
    use std::path::PathBuf;
    use std::sync::Mutex;
    use std::time::Duration;

    use super::*;
    use crate::models::{AppSettings, LyricWord, LyricsLine, LyricsSource};
    use crate::network::InternetAccess;

    #[derive(Default)]
    struct FakeBackend {
        responses: Mutex<VecDeque<Result<LyricsBackendResponse, LyricsBackendError>>>,
        requests: Mutex<Vec<LyricsBackendRequest>>,
    }

    impl FakeBackend {
        fn new(
            responses: impl IntoIterator<Item = Result<LyricsBackendResponse, LyricsBackendError>>,
        ) -> Self {
            Self {
                responses: Mutex::new(responses.into_iter().collect()),
                requests: Mutex::new(Vec::new()),
            }
        }

        fn requests(&self) -> Vec<LyricsBackendRequest> {
            self.requests.lock().unwrap().clone()
        }
    }

    impl LyricsBackend for FakeBackend {
        fn resolve<'a>(&'a self, request: LyricsBackendRequest) -> LyricsBackendFuture<'a> {
            self.requests.lock().unwrap().push(request);
            let response = self
                .responses
                .lock()
                .unwrap()
                .pop_front()
                .unwrap_or_else(|| {
                    Err(LyricsBackendError::Message(
                        "respuesta de prueba agotada".into(),
                    ))
                });
            Box::pin(async move { response })
        }
    }

    struct FileBackend {
        output: PathBuf,
    }

    impl LyricsBackend for FileBackend {
        fn resolve<'a>(&'a self, request: LyricsBackendRequest) -> LyricsBackendFuture<'a> {
            let should_save = request.save_to_lrc;
            let output = self.output.clone();
            Box::pin(async move {
                if request.allow_online {
                    if should_save {
                        std::fs::write(&output, "[00:01.00]Remota\n")
                            .expect("la prueba debe poder escribir el archivo falso");
                    }
                    Ok(LyricsBackendResponse::Lyrics(synced_lyrics(
                        "Remota",
                        LyricsSource::Lrclib,
                    )))
                } else {
                    Ok(LyricsBackendResponse::Lyrics(LyricsResult::default()))
                }
            })
        }
    }

    fn sample_track() -> Track {
        Track {
            id: 17,
            path: r"C:\Music\song.flac".into(),
            title: "Canción".into(),
            artists: vec!["Artista".into()],
            album_title: "Álbum".into(),
            duration_ms: 192_000,
            ..Track::default()
        }
    }

    fn policy() -> LyricsPolicy {
        LyricsPolicy {
            download_lyrics_online: true,
            save_lyrics_to_lrc: true,
            internet_permitted: true,
        }
    }

    fn plain_lyrics(text: &str, source: LyricsSource) -> LyricsResult {
        LyricsResult {
            source,
            text: text.into(),
            ..LyricsResult::default()
        }
    }

    fn synced_lyrics(text: &str, source: LyricsSource) -> LyricsResult {
        LyricsResult {
            source,
            text: text.into(),
            is_synced: true,
            lines: vec![LyricsLine {
                time_ms: 1_000,
                text: text.into(),
                words: Vec::<LyricWord>::new(),
            }],
            ..LyricsResult::default()
        }
    }

    fn lyrics_response(lyrics: LyricsResult) -> Result<LyricsBackendResponse, LyricsBackendError> {
        Ok(LyricsBackendResponse::Lyrics(lyrics))
    }

    #[test]
    fn identity_distinguishes_remote_occurrences_with_zero_id() {
        let first = Track {
            id: 0,
            path: "plugin://radio/session/one".into(),
            title: "Misma canción".into(),
            artists: vec!["Mismo artista".into()],
            duration_ms: 180_000,
            ..Track::default()
        };
        let second = Track {
            path: "plugin://radio/session/two".into(),
            ..first.clone()
        };
        let first_identity = LyricsTrackIdentity::from_track(&first);
        let second_identity = LyricsTrackIdentity::from_track(&second);
        assert_ne!(first_identity, second_identity);
        assert_eq!(first_identity.path, "plugin://radio/session/one");
        assert_eq!(first_identity.duration_ms, Some(180_000));
    }

    #[test]
    fn policy_maps_preferences_and_global_permission_explicitly() {
        let settings = AppSettings {
            download_lyrics_online: true,
            save_lyrics_to_lrc: false,
            ..AppSettings::default()
        };
        let policy = LyricsPolicy::from_settings(&settings, false);
        assert_eq!(
            policy.network_restriction(),
            Some(LyricsRestriction::InternetPermissionDenied)
        );
        assert!(!policy.network_allowed());
        assert!(!policy.save_lyrics_to_lrc);

        let disabled = LyricsPolicy {
            download_lyrics_online: false,
            ..policy
        };
        assert_eq!(
            disabled.network_restriction(),
            Some(LyricsRestriction::NetworkPreferenceDisabled)
        );
    }

    #[tokio::test]
    async fn playback_returns_local_synced_without_network_or_write() {
        let track = sample_track();
        let backend =
            FakeBackend::new([lyrics_response(synced_lyrics("Local", LyricsSource::Lrc))]);
        let identity = LyricsTrackIdentity::from_track(&track);
        let resolution = resolve_lyrics_with_backend(
            identity.clone(),
            policy(),
            LyricsIntent::Playback,
            &backend,
        )
        .await;
        assert!(matches!(
            resolution,
            LyricsResolution::Synced { ref lyrics, .. } if lyrics.text == "Local"
        ));
        assert_eq!(resolution.identity(), &identity);
        let requests = backend.requests();
        assert_eq!(requests.len(), 1);
        assert!(!requests[0].allow_online);
        assert!(!requests[0].save_to_lrc);
        assert!(!requests[0].force);
    }

    #[tokio::test]
    async fn playback_without_local_separates_preference_and_permission_restrictions() {
        let identity = LyricsTrackIdentity::from_track(&sample_track());
        for (policy, expected) in [
            (
                LyricsPolicy {
                    download_lyrics_online: false,
                    ..policy()
                },
                LyricsRestriction::NetworkPreferenceDisabled,
            ),
            (
                LyricsPolicy {
                    internet_permitted: false,
                    ..policy()
                },
                LyricsRestriction::InternetPermissionDenied,
            ),
        ] {
            let backend = FakeBackend::new([lyrics_response(LyricsResult::default())]);
            let resolution = resolve_lyrics_with_backend(
                identity.clone(),
                policy,
                LyricsIntent::Playback,
                &backend,
            )
            .await;
            assert!(matches!(
                resolution,
                LyricsResolution::Restricted { reason, preserved: None, .. } if reason == expected
            ));
            assert_eq!(backend.requests().len(), 1);
        }
    }

    #[tokio::test]
    async fn playback_remote_respects_save_preference() {
        let identity = LyricsTrackIdentity::from_track(&sample_track());
        for save in [false, true] {
            let backend = FakeBackend::new([
                lyrics_response(LyricsResult::default()),
                lyrics_response(synced_lyrics("Remota", LyricsSource::Lrclib)),
            ]);
            let policy = LyricsPolicy {
                save_lyrics_to_lrc: save,
                ..policy()
            };
            let resolution = resolve_lyrics_with_backend(
                identity.clone(),
                policy,
                LyricsIntent::Playback,
                &backend,
            )
            .await;
            assert!(matches!(resolution, LyricsResolution::Synced { .. }));
            let requests = backend.requests();
            assert_eq!(requests.len(), 2);
            assert!(requests[1].allow_online);
            assert_eq!(requests[1].save_to_lrc, save);
            assert!(!requests[1].force);
        }
    }

    #[tokio::test]
    async fn disabled_save_never_writes_the_backend_output() {
        let unique = format!(
            "ciacco-lyrics-policy-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        let output = std::env::temp_dir().join(unique).with_extension("lrc");
        let _ = std::fs::remove_file(&output);
        let backend = FileBackend {
            output: output.clone(),
        };
        let identity = LyricsTrackIdentity::from_track(&sample_track());
        let resolution = resolve_lyrics_with_backend(
            identity.clone(),
            LyricsPolicy {
                save_lyrics_to_lrc: false,
                ..policy()
            },
            LyricsIntent::Playback,
            &backend,
        )
        .await;
        assert!(matches!(resolution, LyricsResolution::Synced { .. }));
        assert!(!output.exists());

        let resolution =
            resolve_lyrics_with_backend(identity, policy(), LyricsIntent::Playback, &backend).await;
        assert!(matches!(resolution, LyricsResolution::Synced { .. }));
        assert_eq!(
            std::fs::read_to_string(&output).unwrap(),
            "[00:01.00]Remota\n"
        );
        let _ = std::fs::remove_file(&output);
    }

    #[tokio::test]
    async fn local_only_never_consults_the_provider() {
        let backend = FakeBackend::new([lyrics_response(LyricsResult::default())]);
        let identity = LyricsTrackIdentity::from_track(&sample_track());
        let resolution =
            resolve_lyrics_with_backend(identity, policy(), LyricsIntent::LocalOnly, &backend)
                .await;
        assert!(matches!(resolution, LyricsResolution::Empty { .. }));
        let requests = backend.requests();
        assert_eq!(requests.len(), 1);
        assert!(!requests[0].allow_online);
        assert!(!requests[0].save_to_lrc);
    }

    #[tokio::test]
    async fn refresh_preserves_protected_local_lyrics_on_rejection() {
        let local = plain_lyrics("Tu letra", LyricsSource::Lrc);
        let backend = FakeBackend::new([
            lyrics_response(local.clone()),
            Err(LyricsBackendError::ProtectedLocalLyrics),
        ]);
        let identity = LyricsTrackIdentity::from_track(&sample_track());
        let resolution =
            resolve_lyrics_with_backend(identity, policy(), LyricsIntent::Refresh, &backend).await;
        let (reason, preserved) = match resolution {
            LyricsResolution::Restricted {
                reason, preserved, ..
            } => (reason, preserved),
            other => panic!("estado inesperado: {other:?}"),
        };
        assert_eq!(reason, LyricsRestriction::ProtectedLocalLyrics);
        assert_eq!(preserved.unwrap().text, "Tu letra");
        let requests = backend.requests();
        assert_eq!(requests.len(), 2);
        assert!(requests[1].allow_online);
        assert!(requests[1].save_to_lrc);
        assert!(requests[1].force);
    }

    #[tokio::test]
    async fn offline_refresh_reports_restriction_with_the_current_lyric() {
        let local = synced_lyrics("Local", LyricsSource::Lrc);
        let backend = FakeBackend::new([lyrics_response(local.clone())]);
        let identity = LyricsTrackIdentity::from_track(&sample_track());
        let resolution = resolve_lyrics_with_backend(
            identity,
            LyricsPolicy {
                download_lyrics_online: false,
                ..policy()
            },
            LyricsIntent::Refresh,
            &backend,
        )
        .await;
        assert!(matches!(
            resolution,
            LyricsResolution::Restricted {
                reason: LyricsRestriction::NetworkPreferenceDisabled,
                ref preserved,
                ..
            } if preserved.as_ref().is_some_and(|lyrics| lyrics.text == "Local")
        ));
        assert_eq!(backend.requests().len(), 1);
    }

    #[tokio::test]
    async fn compare_is_read_only_and_requires_both_permissions() {
        let identity = LyricsTrackIdentity::from_track(&sample_track());
        let denied = FakeBackend::new([lyrics_response(LyricsResult::default())]);
        let resolution = resolve_lyrics_with_backend(
            identity.clone(),
            LyricsPolicy {
                internet_permitted: false,
                ..policy()
            },
            LyricsIntent::Compare,
            &denied,
        )
        .await;
        assert!(matches!(
            resolution,
            LyricsResolution::Restricted {
                reason: LyricsRestriction::InternetPermissionDenied,
                ..
            }
        ));
        let requests = denied.requests();
        assert_eq!(requests.len(), 1);
        assert!(!requests[0].allow_online);
        assert!(!requests[0].save_to_lrc);
        assert!(!requests[0].force);

        let candidate = LyricsCandidate {
            title: "Canción".into(),
            artist: "Artista".into(),
            album: "Álbum".into(),
            duration_ms: Some(192_000),
            lrc: Some("[00:01.00]Versión\n".into()),
            lyrics: synced_lyrics("Versión", LyricsSource::Lrclib),
        };
        let backend = FakeBackend::new([
            lyrics_response(LyricsResult::default()),
            Ok(LyricsBackendResponse::Candidates(vec![candidate])),
        ]);
        let resolution =
            resolve_lyrics_with_backend(identity, policy(), LyricsIntent::Compare, &backend).await;
        assert!(matches!(
            resolution,
            LyricsResolution::Comparison { ref candidates, .. } if candidates.len() == 1
        ));
        let requests = backend.requests();
        assert_eq!(requests.len(), 2);
        assert!(!requests[0].allow_online);
        assert!(!requests[0].save_to_lrc);
        assert!(!requests[0].force);
        assert!(requests[1].allow_online);
        assert!(!requests[1].save_to_lrc);
        assert!(!requests[1].force);
    }

    #[tokio::test]
    async fn compare_preserves_local_lyrics_when_internet_is_denied_or_backend_fails() {
        let identity = LyricsTrackIdentity::from_track(&sample_track());
        let local = synced_lyrics("Local", LyricsSource::Lrc);

        let denied = FakeBackend::new([lyrics_response(local.clone())]);
        let resolution = resolve_lyrics_with_backend(
            identity.clone(),
            LyricsPolicy {
                internet_permitted: false,
                ..policy()
            },
            LyricsIntent::Compare,
            &denied,
        )
        .await;
        let (reason, preserved) = match resolution {
            LyricsResolution::Restricted {
                reason, preserved, ..
            } => (reason, preserved),
            other => panic!("estado inesperado: {other:?}"),
        };
        assert_eq!(reason, LyricsRestriction::InternetPermissionDenied);
        assert_eq!(preserved.expect("letra local conservada").text, "Local");
        let requests = denied.requests();
        assert_eq!(requests.len(), 1);
        assert!(!requests[0].allow_online);
        assert!(!requests[0].save_to_lrc);
        assert!(!requests[0].force);

        let failed = FakeBackend::new([
            lyrics_response(local),
            Err(LyricsBackendError::Message("sin conexión".into())),
        ]);
        let resolution =
            resolve_lyrics_with_backend(identity, policy(), LyricsIntent::Compare, &failed).await;
        let (message, preserved) = match resolution {
            LyricsResolution::Failed {
                message, preserved, ..
            } => (message, preserved),
            other => panic!("estado inesperado: {other:?}"),
        };
        assert_eq!(message, "sin conexión");
        assert_eq!(preserved.expect("letra local conservada").text, "Local");
        let requests = failed.requests();
        assert_eq!(requests.len(), 2);
        assert!(!requests[0].allow_online);
        assert!(requests[1].allow_online);
        assert!(!requests[0].save_to_lrc);
        assert!(!requests[1].save_to_lrc);
    }

    #[tokio::test]
    async fn failure_is_distinct_and_retry_invokes_the_backend_again() {
        let backend = FakeBackend::new([
            lyrics_response(LyricsResult::default()),
            Err(LyricsBackendError::Message("sin conexión".into())),
            lyrics_response(LyricsResult::default()),
            lyrics_response(synced_lyrics("Al reintentar", LyricsSource::Lrclib)),
        ]);
        let identity = LyricsTrackIdentity::from_track(&sample_track());
        let first = resolve_lyrics_with_backend(
            identity.clone(),
            policy(),
            LyricsIntent::Playback,
            &backend,
        )
        .await;
        assert!(matches!(
            first,
            LyricsResolution::Failed { ref message, preserved: None, .. }
                if message == "sin conexión"
        ));
        let second =
            resolve_lyrics_with_backend(identity, policy(), LyricsIntent::Playback, &backend).await;
        assert!(matches!(
            second,
            LyricsResolution::Synced { ref lyrics, .. } if lyrics.text == "Al reintentar"
        ));
        assert_eq!(backend.requests().len(), 4);
    }

    struct CancellableBackend {
        internet: InternetAccess,
        entered: Mutex<Option<tokio::sync::oneshot::Sender<()>>>,
    }

    impl LyricsBackend for CancellableBackend {
        fn resolve<'a>(&'a self, request: LyricsBackendRequest) -> LyricsBackendFuture<'a> {
            let internet = self.internet.clone();
            let entered = if request.allow_online {
                self.entered.lock().unwrap().take()
            } else {
                None
            };
            Box::pin(async move {
                if !request.allow_online {
                    return Ok(LyricsBackendResponse::Lyrics(LyricsResult::default()));
                }
                let lease = internet
                    .lease()
                    .map_err(|_| LyricsBackendError::InternetPermissionDenied)?;
                if let Some(entered) = entered {
                    let _ = entered.send(());
                }
                lease
                    .run(std::future::pending::<LyricsBackendResponse>())
                    .await
                    .map_err(|_| LyricsBackendError::InternetPermissionDenied)
            })
        }
    }

    #[tokio::test]
    async fn revoking_global_permission_cancels_remote_resolution_with_a_fake_backend() {
        let internet = InternetAccess::new(true);
        let (entered, started) = tokio::sync::oneshot::channel();
        let backend = CancellableBackend {
            internet: internet.clone(),
            entered: Mutex::new(Some(entered)),
        };
        let identity = LyricsTrackIdentity::from_track(&sample_track());
        let policy = LyricsPolicy::from_settings(&AppSettings::default(), internet.lease().is_ok());
        let resolution =
            resolve_lyrics_with_backend(identity, policy, LyricsIntent::Playback, &backend);
        tokio::pin!(resolution);
        tokio::select! {
            result = &mut resolution => panic!("la resolución terminó antes de la cancelación: {result:?}"),
            entered = started => entered.expect("el backend falso debe arrancar"),
        }
        internet.set_enabled(false);
        let result = tokio::time::timeout(Duration::from_secs(1), &mut resolution)
            .await
            .expect("la revocación debe cancelar en menos de un segundo");
        assert!(matches!(
            result,
            LyricsResolution::Restricted {
                reason: LyricsRestriction::InternetPermissionDenied,
                preserved: None,
                ..
            }
        ));
    }

    #[tokio::test]
    async fn plain_and_empty_are_distinct_states() {
        let identity = LyricsTrackIdentity::from_track(&sample_track());
        let plain = FakeBackend::new([lyrics_response(plain_lyrics(
            "Sin tiempos",
            LyricsSource::Lrc,
        ))]);
        let resolution =
            resolve_lyrics_with_backend(identity.clone(), policy(), LyricsIntent::Playback, &plain)
                .await;
        assert!(matches!(
            resolution,
            LyricsResolution::Plain { ref lyrics, .. } if lyrics.text == "Sin tiempos"
        ));
        let empty = FakeBackend::new([lyrics_response(LyricsResult::default())]);
        let resolution =
            resolve_lyrics_with_backend(identity, policy(), LyricsIntent::LocalOnly, &empty).await;
        assert!(matches!(resolution, LyricsResolution::Empty { .. }));
    }

    #[test]
    fn tracker_discards_a_b_a_stale_mismatched_and_duplicate_responses() {
        let first = LyricsTrackIdentity::from_track(&sample_track());
        let second = LyricsTrackIdentity::from_track(&Track {
            id: 18,
            path: r"C:\Music\other.flac".into(),
            title: "Otra".into(),
            ..Track::default()
        });
        let mut tracker = LyricsRequestTracker::default();
        let (token_a1, loading_a1) = tracker.begin(first.clone(), LyricsIntent::Playback);
        assert_eq!(loading_a1.intent(), LyricsIntent::Playback);
        assert!(!loading_a1.is_terminal());
        let (token_b, _) = tracker.begin(second.clone(), LyricsIntent::Playback);
        let (token_a3, _) = tracker.begin(first.clone(), LyricsIntent::Playback);
        assert_ne!(token_a1.generation(), token_a3.generation());

        let late_a = LyricsResolution::Synced {
            identity: first.clone(),
            intent: LyricsIntent::Playback,
            lyrics: synced_lyrics("A vieja", LyricsSource::Lrclib),
        };
        let late_b = LyricsResolution::Synced {
            identity: second.clone(),
            intent: LyricsIntent::Playback,
            lyrics: synced_lyrics("B", LyricsSource::Lrclib),
        };
        assert!(tracker.accept(&token_a1, late_a).is_none());
        assert!(tracker.accept(&token_b, late_b).is_none());
        let mismatched = LyricsResolution::Empty {
            identity: second,
            intent: LyricsIntent::Playback,
        };
        assert!(tracker.accept(&token_a3, mismatched).is_none());
        assert!(tracker.is_current(&token_a3));

        let current = LyricsResolution::Synced {
            identity: first,
            intent: LyricsIntent::Playback,
            lyrics: synced_lyrics("A nueva", LyricsSource::Lrclib),
        };
        assert!(tracker.accept(&token_a3, current).is_some());
        assert!(!tracker.is_current(&token_a3));
        assert!(tracker.current_identity().is_none());
        let duplicate = LyricsResolution::Empty {
            identity: token_a3.identity().clone(),
            intent: LyricsIntent::Playback,
        };
        assert!(tracker.accept(&token_a3, duplicate).is_none());

        let (token_cancel, _) = tracker.begin(
            LyricsTrackIdentity::from_track(&sample_track()),
            LyricsIntent::Refresh,
        );
        tracker.cancel();
        assert!(!tracker.is_current(&token_cancel));
        assert!(tracker.current_identity().is_none());
    }

    #[tokio::test]
    async fn offline_production_resolution_reads_sidecar_without_network_or_new_files() {
        let unique = format!(
            "ciacco-lyrics-offline-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        let dir = std::env::temp_dir().join(unique);
        std::fs::create_dir_all(&dir).unwrap();
        let sidecar = dir.join("song.lrc");
        let original = "[00:01.50]Verso local\n[00:04.00]Otro verso\n";
        std::fs::write(&sidecar, original).unwrap();
        let track = Track {
            id: 91,
            path: dir.join("song.flac").to_string_lossy().into_owned(),
            title: "Song".into(),
            artists: vec!["Artist".into()],
            duration_ms: 8_000,
            ..Track::default()
        };
        let client = reqwest::Client::builder()
            .no_proxy()
            .resolve("lrclib.net", "127.0.0.1:9".parse().unwrap())
            .timeout(std::time::Duration::from_millis(100))
            .build()
            .unwrap();
        let resolution = resolve_lyrics(
            &client,
            &track,
            None,
            LyricsPolicy {
                download_lyrics_online: false,
                save_lyrics_to_lrc: false,
                internet_permitted: false,
            },
            LyricsIntent::Playback,
        )
        .await;
        assert!(matches!(
            resolution,
            LyricsResolution::Synced { ref lyrics, .. }
                if lyrics.source == LyricsSource::Lrc && lyrics.lines.len() == 2
        ));
        assert_eq!(std::fs::read_to_string(&sidecar).unwrap(), original);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn resolution_contract_serializes_state_and_reason_in_camel_case() {
        let identity = LyricsTrackIdentity::from_track(&sample_track());
        let value = serde_json::to_value(LyricsResolution::Restricted {
            identity,
            intent: LyricsIntent::Refresh,
            reason: LyricsRestriction::InternetPermissionDenied,
            preserved: Some(plain_lyrics("Actual", LyricsSource::Lrc)),
        })
        .unwrap();
        assert_eq!(value["state"], "restricted");
        assert_eq!(value["intent"], "refresh");
        assert_eq!(value["reason"], "internetPermissionDenied");
        assert_eq!(value["preserved"]["text"], "Actual");
    }
}
