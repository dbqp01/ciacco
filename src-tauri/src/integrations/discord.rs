//! Discord Rich Presence (`discord-rich-presence`) with Deezer album cover lookup,
//! in-memory LRU/TTL cache, and non-blocking background IPC handling.

use std::collections::HashMap;
use std::sync::mpsc::{self, Sender};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use discord_rich_presence::activity::{Activity, ActivityType, Assets, Timestamps};
use discord_rich_presence::{DiscordIpc, DiscordIpcClient};
use serde::Deserialize;

use crate::integrations::DISCORD_CLIENT_ID;
use crate::models::Track;

const COVER_CACHE_MAX_ENTRIES: usize = 200;
const COVER_HIT_TTL: Duration = Duration::from_secs(24 * 60 * 60);
const COVER_MISS_TTL: Duration = Duration::from_secs(10 * 60);
const DEEZER_TIMEOUT: Duration = Duration::from_secs(3);
const RECONNECT_BACKOFF: Duration = Duration::from_secs(15);
const FALLBACK_ICON: &str = "icon";

enum DiscordCommand {
    Update {
        title: String,
        artist: String,
        album: String,
        cover_url: String,
        is_playing: bool,
        position_ms: u64,
        duration_ms: u64,
    },
    Clear,
}

struct CoverCacheEntry {
    url: String,
    is_hit: bool,
    inserted_at: Instant,
    last_used: Instant,
}

/// Non-blocking Discord Rich Presence controller with a background IPC thread
/// and an in-memory LRU/TTL cache for Deezer album cover URLs.
pub struct DiscordPresence {
    tx: Mutex<Option<Sender<DiscordCommand>>>,
    cover_cache: Mutex<HashMap<String, CoverCacheEntry>>,
}

impl DiscordPresence {
    pub fn new() -> Self {
        Self {
            tx: Mutex::new(None),
            cover_cache: Mutex::new(HashMap::new()),
        }
    }

    fn ensure_worker(&self) -> Option<Sender<DiscordCommand>> {
        let mut guard = self.tx.lock().ok()?;
        if let Some(ref sender) = *guard {
            return Some(sender.clone());
        }

        let (tx, rx) = mpsc::channel::<DiscordCommand>();
        let spawn_res = thread::Builder::new()
            .name("dopamine-discord-rpc".to_string())
            .spawn(move || discord_worker_loop(rx));

        if spawn_res.is_err() {
            return None;
        }

        *guard = Some(tx.clone());
        Some(tx)
    }

    /// Resolve album cover URL via Deezer public API with in-memory LRU/TTL cache,
    /// falling back gracefully to `"icon"`.
    pub async fn resolve_cover_url(
        &self,
        http: &reqwest::Client,
        artist: &str,
        album: &str,
    ) -> String {
        let artist_trimmed = artist.trim();
        let album_trimmed = album.trim();
        if artist_trimmed.is_empty() && album_trimmed.is_empty() {
            return FALLBACK_ICON.to_string();
        }

        let cache_key = format!(
            "{}|{}",
            artist_trimmed.to_lowercase(),
            album_trimmed.to_lowercase()
        );
        let now = Instant::now();

        // Check in-memory cache first.
        if let Ok(mut cache) = self.cover_cache.lock() {
            if let Some(entry) = cache.get_mut(&cache_key) {
                let ttl = if entry.is_hit {
                    COVER_HIT_TTL
                } else {
                    COVER_MISS_TTL
                };
                if now.duration_since(entry.inserted_at) < ttl {
                    entry.last_used = now;
                    return entry.url.clone();
                }
                cache.remove(&cache_key);
            }
        }

        // Fetch from Deezer public API.
        let fetched = fetch_deezer_album_cover(http, artist_trimmed, album_trimmed).await;
        let (url, is_hit) = match fetched {
            Some(u) if !u.is_empty() => (u, true),
            _ => (FALLBACK_ICON.to_string(), false),
        };

        if let Ok(mut cache) = self.cover_cache.lock() {
            while cache.len() >= COVER_CACHE_MAX_ENTRIES && !cache.contains_key(&cache_key) {
                if let Some(lru_key) = cache
                    .iter()
                    .min_by_key(|(_, v)| v.last_used)
                    .map(|(k, _)| k.clone())
                {
                    cache.remove(&lru_key);
                } else {
                    break;
                }
            }
            cache.insert(
                cache_key,
                CoverCacheEntry {
                    url: url.clone(),
                    is_hit,
                    inserted_at: now,
                    last_used: now,
                },
            );
        }

        url
    }

    pub async fn update(
        &self,
        http: &reqwest::Client,
        track: &Track,
        is_playing: bool,
        position_ms: u64,
    ) {
        let title = if track.title.trim().is_empty() {
            track.file_name.trim().to_string()
        } else {
            track.title.trim().to_string()
        };
        let artist = if !track.artists.is_empty() {
            track.artists.join(", ")
        } else if !track.album_artists.is_empty() {
            track.album_artists.join(", ")
        } else {
            String::new()
        };
        let album = track.album_title.trim().to_string();

        let cover_url = self.resolve_cover_url(http, &artist, &album).await;

        if let Some(tx) = self.ensure_worker() {
            let _ = tx.send(DiscordCommand::Update {
                title,
                artist,
                album,
                cover_url,
                is_playing,
                position_ms,
                duration_ms: track.duration_ms,
            });
        }
    }

    pub fn clear(&self) {
        if let Ok(guard) = self.tx.lock() {
            if let Some(ref tx) = *guard {
                let _ = tx.send(DiscordCommand::Clear);
            }
        }
    }
}

impl Default for DiscordPresence {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Deserialize)]
struct DeezerAlbumSearchResponse {
    #[serde(default)]
    data: Vec<DeezerAlbumItem>,
}

#[derive(Debug, Deserialize)]
struct DeezerAlbumItem {
    #[serde(default)]
    title: String,
    #[serde(default)]
    cover_big: String,
    #[serde(default)]
    cover_medium: String,
    #[serde(default)]
    cover_xl: String,
    #[serde(default)]
    cover: String,
}

impl DeezerAlbumItem {
    fn best_cover(&self) -> Option<String> {
        for candidate in [
            &self.cover_big,
            &self.cover_medium,
            &self.cover_xl,
            &self.cover,
        ] {
            if !candidate.trim().is_empty() {
                return Some(candidate.clone());
            }
        }
        None
    }
}

async fn fetch_deezer_album_cover(
    http: &reqwest::Client,
    artist: &str,
    album: &str,
) -> Option<String> {
    let query = match (artist.is_empty(), album.is_empty()) {
        (false, false) => format!("{} {}", artist, album),
        (false, true) => artist.to_string(),
        (true, false) => album.to_string(),
        (true, true) => return None,
    };

    let resp = http
        .get("https://api.deezer.com/search/album")
        .timeout(DEEZER_TIMEOUT)
        .query(&[("q", query.as_str()), ("limit", "5")])
        .send()
        .await
        .ok()?;

    if !resp.status().is_success() {
        return None;
    }

    let parsed: DeezerAlbumSearchResponse = resp.json().await.ok()?;
    let album_lower = album.to_lowercase();
    let chosen = if !album_lower.is_empty() {
        parsed
            .data
            .iter()
            .find(|item| item.title.to_lowercase() == album_lower)
            .or_else(|| parsed.data.first())
    } else {
        parsed.data.first()
    }?;

    chosen.best_cover()
}

fn discord_worker_loop(rx: mpsc::Receiver<DiscordCommand>) {
    let mut client: Option<DiscordIpcClient> = None;
    let mut connected = false;
    let mut last_connect_attempt: Option<Instant> = None;

    while let Ok(mut cmd) = rx.recv() {
        // Coalesce rapid updates so only the latest command is sent to Discord.
        while let Ok(newer) = rx.try_recv() {
            cmd = newer;
        }

        match cmd {
            DiscordCommand::Clear => {
                if connected {
                    if let Some(ref mut c) = client {
                        if c.clear_activity().is_err() {
                            connected = false;
                        }
                    }
                }
            }
            DiscordCommand::Update {
                title,
                artist,
                album,
                cover_url,
                is_playing,
                position_ms,
                duration_ms,
            } => {
                if !connected {
                    let should_try = last_connect_attempt
                        .map(|t| t.elapsed() >= RECONNECT_BACKOFF)
                        .unwrap_or(true);
                    if !should_try {
                        continue;
                    }
                    last_connect_attempt = Some(Instant::now());

                    match DiscordIpcClient::new(DISCORD_CLIENT_ID) {
                        Ok(mut c) => {
                            if c.connect().is_ok() {
                                client = Some(c);
                                connected = true;
                            } else {
                                log::debug!("Discord IPC not available; will retry later.");
                                continue;
                            }
                        }
                        Err(_) => continue,
                    }
                }

                let Some(ref mut c) = client else {
                    connected = false;
                    continue;
                };

                let details = clamp_discord_field(&title, "Unknown Title");
                let state_text = if is_playing {
                    clamp_discord_field(&artist, "Dopamine")
                } else if artist.trim().is_empty() {
                    "Paused".to_string()
                } else {
                    clamp_discord_field(&format!("{} (Paused)", artist.trim()), "Paused")
                };
                let large_text = clamp_discord_field(&album, "Dopamine");
                let large_image = if cover_url.trim().is_empty() {
                    FALLBACK_ICON
                } else {
                    cover_url.as_str()
                };

                let mut activity = Activity::new()
                    .activity_type(ActivityType::Listening)
                    .details(&details)
                    .state(&state_text)
                    .assets(
                        Assets::new()
                            .large_image(large_image)
                            .large_text(&large_text),
                    );

                if is_playing && duration_ms >= 1000 {
                    if let Ok(now) = SystemTime::now().duration_since(UNIX_EPOCH) {
                        let now_secs = now.as_secs() as i64;
                        let pos_secs = (position_ms / 1000) as i64;
                        let dur_secs = (duration_ms / 1000) as i64;
                        let start = now_secs - pos_secs;
                        let end = start + dur_secs;
                        activity = activity.timestamps(Timestamps::new().start(start).end(end));
                    }
                }

                if c.set_activity(activity.clone()).is_err() {
                    // Attempt one safe reconnect in case Discord restarted.
                    last_connect_attempt = Some(Instant::now());
                    if c.reconnect().is_ok() && c.set_activity(activity).is_ok() {
                        connected = true;
                    } else {
                        connected = false;
                    }
                }
            }
        }
    }

    if connected {
        if let Some(ref mut c) = client {
            let _ = c.close();
        }
    }
}

/// Discord requires presence strings to be 2..=128 characters.
fn clamp_discord_field(value: &str, fallback: &str) -> String {
    let trimmed = value.trim();
    let s = if trimmed.is_empty() { fallback } else { trimmed };
    if s.chars().count() < 2 {
        format!("{} ", s)
    } else if s.chars().count() > 128 {
        s.chars().take(128).collect()
    } else {
        s.to_string()
    }
}
