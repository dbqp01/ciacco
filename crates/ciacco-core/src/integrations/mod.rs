//! External integrations module: synced lyrics, artist info, AutoEQ, accent colorimetry,
//! and Windows on-device lyric alignment.

pub mod accent;
pub mod artist_info;
pub mod autoeq;
#[cfg(target_os = "windows")]
pub mod local_align;
pub mod lyrics;

use std::path::Path;
use std::sync::OnceLock;

use serde::de::DeserializeOwned;
use thiserror::Error;

use crate::integrations::artist_info::ArtistInfoCache;
use crate::integrations::autoeq::AutoEqStore;
use crate::models::{
    AccentPalette, ArtistInfo, AutoEqModel, AutoEqProfile, LyricsCandidate, LyricsResult, Track,
};
use crate::network::InternetAccess;

#[cfg(target_os = "windows")]
pub use local_align::{align_track_local, align_track_local_detached, request_cancel};

/// Propagates this profile's permission to a model task. Inference with files
/// already on disk does not take a lease; only the downloader does.
pub async fn with_internet_access<T>(
    internet: &InternetAccess,
    task: impl std::future::Future<Output = T>,
) -> T {
    #[cfg(target_os = "windows")]
    {
        local_align::with_internet(internet.clone(), task).await
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = internet;
        task.await
    }
}

#[cfg(not(target_os = "windows"))]
#[allow(clippy::too_many_arguments)]
pub async fn align_track_local(
    _app_data: &Path,
    _db: &crate::db::Database,
    _track: Track,
    _lyrics_text: String,
    _lyrics_lines: Vec<crate::models::LyricsLine>,
    _save_lrc: bool,
    _plan: crate::models::LocalSyncPlan,
    _repair: bool,
    _selected_whisper_model: &str,
) -> Result<LyricsResult, String> {
    Err("Local lyric alignment is only available on Windows".into())
}

#[cfg(not(target_os = "windows"))]
#[allow(clippy::too_many_arguments)]
pub async fn align_track_local_detached(
    _app_data: &Path,
    _track: Track,
    _lyrics_text: String,
    _lyrics_lines: Vec<crate::models::LyricsLine>,
    _plan: crate::models::LocalSyncPlan,
    _repair: bool,
    _selected_whisper_model: &str,
) -> Result<LyricsResult, String> {
    Err("Local lyric alignment is only available on Windows".into())
}

/// LRCLIB API base URL.
pub const LRCLIB_BASE_URL: &str = "https://lrclib.net/api";

/// Default cache TTL for artist info JSON files (monthly).
pub const ARTIST_INFO_CACHE_TTL_DAYS: u64 = 30;

#[derive(Debug, Error)]
pub enum IntegrationsError {
    #[error("HTTP error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Integration error: {0}")]
    Message(String),
}

pub type IntegrationsResult<T> = Result<T, IntegrationsError>;

/// RFC-3986 percent-encoding for a single URL path segment.
pub(crate) fn encode_url_segment(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*byte as char);
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// Maximum accepted JSON response body from a remote integration API (2 MiB).
const MAX_JSON_RESPONSE_BYTES: usize = 2 * 1024 * 1024;

pub(crate) use crate::http_util::body_limited;

/// Parse a JSON response body, reading it in chunks so an oversized or
/// chunked body cannot exhaust memory.
pub(crate) async fn json_body<T: DeserializeOwned>(resp: reqwest::Response) -> Option<T> {
    let body = body_limited(resp, MAX_JSON_RESPONSE_BYTES).await?;
    serde_json::from_slice(&body).ok()
}

pub struct Integrations {
    http: OnceLock<reqwest::Client>,
    internet: InternetAccess,
    artist_cache: ArtistInfoCache,
    autoeq: AutoEqStore,
}

impl Integrations {
    pub fn with_app_data_dir(app_data_dir: &Path, internet: InternetAccess) -> Self {
        let artist_cache = ArtistInfoCache::in_app_data_dir(app_data_dir);
        artist_cache.spawn_portrait_sweep();
        Self {
            http: OnceLock::new(),
            internet,
            artist_cache,
            autoeq: AutoEqStore::in_app_data_dir(app_data_dir),
        }
    }

    fn http_client(&self) -> &reqwest::Client {
        self.http.get_or_init(|| {
            // Fixed API endpoints never redirect; refusing redirects also keeps the
            // query (title/artist) from being bounced to another host.
            reqwest::Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .build()
                .unwrap_or_else(|_| reqwest::Client::new())
        })
    }

    pub async fn get_lyrics(
        &self,
        track: &Track,
        db: Option<&crate::db::Database>,
        allow_online: bool,
        save_lrc: bool,
        force: bool,
    ) -> IntegrationsResult<LyricsResult> {
        if allow_online {
            if let Ok(lease) = self.internet.lease() {
                if let Ok(result) = lease
                    .run(lyrics::get_lyrics(
                        self.http_client(),
                        track,
                        db,
                        true,
                        save_lrc,
                        force,
                    ))
                    .await
                {
                    return result;
                }
            }
        }
        lyrics::get_lyrics(self.http_client(), track, db, false, false, force).await
    }

    /// `refresh_days`: 0 forces a refetch, `None` uses the monthly default.
    pub async fn get_artist_info(
        &self,
        artist_name: &str,
        refresh_days: Option<u32>,
    ) -> IntegrationsResult<ArtistInfo> {
        if let Ok(lease) = self.internet.lease() {
            if let Ok(result) = lease
                .run(artist_info::get_artist_info(
                    self.http_client(),
                    &self.artist_cache,
                    artist_name,
                    refresh_days,
                ))
                .await
            {
                return result;
            }
        }
        Ok(self.artist_cache.offline(artist_name))
    }

    pub async fn compare_lyrics(&self, track: &Track) -> IntegrationsResult<Vec<LyricsCandidate>> {
        self.internet
            .lease()
            .map_err(offline)?
            .run(lyrics::compare_lrclib(self.http_client(), track))
            .await
            .map_err(offline)?
    }

    pub async fn search_autoeq_models(&self, query: &str) -> IntegrationsResult<Vec<AutoEqModel>> {
        self.internet
            .lease()
            .map_err(offline)?
            .run(self.autoeq.search(self.http_client(), query))
            .await
            .map_err(offline)?
    }

    pub async fn get_autoeq_profile(&self, model_path: &str) -> IntegrationsResult<AutoEqProfile> {
        self.internet
            .lease()
            .map_err(offline)?
            .run(self.autoeq.profile(self.http_client(), model_path))
            .await
            .map_err(offline)?
    }

    pub fn extract_accent_palette(
        &self,
        artwork_path: &str,
    ) -> IntegrationsResult<Option<AccentPalette>> {
        accent::extract_accent_palette(artwork_path)
    }
}

fn offline(error: crate::contracts::CoreError) -> IntegrationsError {
    IntegrationsError::Message(error.to_string())
}
