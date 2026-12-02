//! External integrations module (owned by `integrations` worker).
//!
//! Responsibilities:
//! - Discord Rich Presence (`discord-rich-presence` with legacy Client ID `826521040275636325`)
//!   plus Deezer album cover URL lookup.
//! - Synced lyrics via LRCLIB (`https://lrclib.net/api`, header
//!   `Lrclib-Client: Dopamine/4.0.0 (https://github.com/digimezzo/dopamine)`) + `.lrc` auto-save.
//! - Artist Info via Deezer profile/related artists + Wikipedia biography + 14-day local JSON cache.
//! - Album cover dominant accent color extraction (`image`).

use thiserror::Error;

use crate::models::{ArtistInfo, LyricsResult, Track};

/// Legacy Dopamine Discord Application Client ID.
pub const DISCORD_CLIENT_ID: &str = "826521040275636325";

/// LRCLIB API base URL.
pub const LRCLIB_BASE_URL: &str = "https://lrclib.net/api";

/// Cache TTL for artist info JSON files (14 days).
pub const ARTIST_INFO_CACHE_TTL_DAYS: u64 = 14;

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

pub struct Integrations {
    _http: reqwest::Client,
}

impl Integrations {
    pub fn new() -> Self {
        Self {
            _http: reqwest::Client::new(),
        }
    }

    pub async fn update_discord_presence(
        &self,
        _track: &Track,
        _is_playing: bool,
        _position_ms: u64,
    ) -> IntegrationsResult<()> {
        Ok(())
    }

    pub async fn clear_discord_presence(&self) -> IntegrationsResult<()> {
        Ok(())
    }

    pub async fn get_lyrics(
        &self,
        _track: &Track,
        _allow_online: bool,
        _save_lrc: bool,
    ) -> IntegrationsResult<LyricsResult> {
        Ok(LyricsResult::default())
    }

    pub async fn get_artist_info(&self, artist_name: &str) -> IntegrationsResult<ArtistInfo> {
        Ok(ArtistInfo {
            name: artist_name.to_string(),
            ..ArtistInfo::default()
        })
    }

    pub fn extract_accent_color(&self, _artwork_path: &str) -> IntegrationsResult<Option<String>> {
        Ok(None)
    }
}

impl Default for Integrations {
    fn default() -> Self {
        Self::new()
    }
}
