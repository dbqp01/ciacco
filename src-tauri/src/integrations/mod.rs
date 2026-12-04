//! External integrations module (owned by `integrations` worker).
//!
//! Responsibilities:
//! - Discord Rich Presence (`discord-rich-presence` with legacy Client ID `826521040275636325`)
//!   plus Deezer album cover URL lookup with in-memory LRU/TTL cache.
//! - Synced lyrics via local `.lrc` sidecar + LRCLIB (`https://lrclib.net/api`, header
//!   `Lrclib-Client: Dopamine/2.0 (https://github.com/digimezzo/dopamine)`) + `.lrc` auto-save.
//! - Artist Info via Deezer profile/related artists + Wikipedia biography + 14-day local JSON cache.
//! - Album cover dominant accent color extraction (`image`).

pub mod accent;
pub mod artist_info;
pub mod discord;
pub mod lyrics;

use std::path::Path;

use thiserror::Error;

use crate::integrations::artist_info::ArtistInfoCache;
use crate::integrations::discord::DiscordPresence;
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
    http: reqwest::Client,
    discord: DiscordPresence,
    artist_cache: ArtistInfoCache,
}

impl Integrations {
    pub fn new() -> Self {
        let http = reqwest::Client::builder()
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());

        Self {
            http,
            discord: DiscordPresence::new(),
            artist_cache: ArtistInfoCache::new_default(),
        }
    }

    pub fn with_app_data_dir(app_data_dir: &Path) -> Self {
        let http = reqwest::Client::builder()
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());

        Self {
            http,
            discord: DiscordPresence::new(),
            artist_cache: ArtistInfoCache::in_app_data_dir(app_data_dir),
        }
    }

    pub async fn update_discord_presence(
        &self,
        track: &Track,
        is_playing: bool,
        position_ms: u64,
    ) -> IntegrationsResult<()> {
        self.discord
            .update(&self.http, track, is_playing, position_ms)
            .await
            .map_err(IntegrationsError::Message)
    }

    pub async fn clear_discord_presence(&self) -> IntegrationsResult<()> {
        self.discord
            .clear()
            .map_err(IntegrationsError::Message)
    }

    pub async fn get_lyrics(
        &self,
        track: &Track,
        allow_online: bool,
        save_lrc: bool,
    ) -> IntegrationsResult<LyricsResult> {
        lyrics::get_lyrics(&self.http, track, allow_online, save_lrc).await
    }

    pub async fn get_artist_info(&self, artist_name: &str) -> IntegrationsResult<ArtistInfo> {
        artist_info::get_artist_info(&self.http, &self.artist_cache, artist_name).await
    }

    pub fn extract_accent_color(&self, artwork_path: &str) -> IntegrationsResult<Option<String>> {
        accent::extract_accent_color(artwork_path)
    }
}

impl Default for Integrations {
    fn default() -> Self {
        Self::new()
    }
}
