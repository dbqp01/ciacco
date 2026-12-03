//! Discord Rich Presence (`discord-rich-presence`) with Deezer album cover lookup,
//! in-memory LRU/TTL cache, and non-blocking background IPC handling.
//! On Android, provides a clean no-op `DiscordPresence` stub.

#[cfg(not(target_os = "android"))]
mod desktop {
use std::collections::HashMap;
use std::sync::mpsc::{self, Sender};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use discord_rich_presence::activity::{
    Activity, ActivityType, Assets, StatusDisplayType, Timestamps,
};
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
const SMALL_IMAGE_PLAY: &str = "play";
const SMALL_IMAGE_PAUSE: &str = "pause";

enum DiscordCommand {
    Update {
        title: String,
        artist: String,
        album: String,
        cover_url: String,
        is_playing: bool,
        position_ms: u64,
        duration_ms: u64,
        captured_at: SystemTime,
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
        // Capture wall-clock time before Deezer cover lookup so HTTP latency does not skew timestamps.
        let captured_at = SystemTime::now();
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
                captured_at,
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
                captured_at,
            } => {
                if !connected {
                    let should_try = last_connect_attempt
                        .map(|t| t.elapsed() >= RECONNECT_BACKOFF)
                        .unwrap_or(true);
                    if !should_try {
                        continue;
                    }
                    last_connect_attempt = Some(Instant::now());

                    let mut c = DiscordIpcClient::new(DISCORD_CLIENT_ID);
                    if c.connect().is_ok() {
                        client = Some(c);
                        connected = true;
                    } else {
                        log::debug!("Discord IPC not available; will retry later.");
                        continue;
                    }
                }

                let Some(ref mut c) = client else {
                    connected = false;
                    continue;
                };

                let prepared = PreparedActivity::from_update(
                    &title,
                    &artist,
                    &album,
                    &cover_url,
                    is_playing,
                    position_ms,
                    duration_ms,
                    captured_at,
                );
                let activity = prepared.to_activity();

                if c.set_activity(activity.clone()).is_err() {
                    // Attempt reconnect in case Discord restarted on a new IPC pipe.
                    last_connect_attempt = Some(Instant::now());
                    if c.reconnect().is_ok() && c.set_activity(activity.clone()).is_ok() {
                        connected = true;
                    } else {
                        let mut fresh = DiscordIpcClient::new(DISCORD_CLIENT_ID);
                        if fresh.connect().is_ok() && fresh.set_activity(activity).is_ok() {
                            client = Some(fresh);
                            connected = true;
                        } else {
                            client = None;
                            connected = false;
                        }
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

struct PreparedActivity {
    details: String,
    state: String,
    large_image: String,
    large_text: String,
    small_image: &'static str,
    small_text: &'static str,
    timestamps: Option<(i64, i64)>,
}

impl PreparedActivity {
    #[allow(clippy::too_many_arguments)]
    fn from_update(
        title: &str,
        artist: &str,
        album: &str,
        cover_url: &str,
        is_playing: bool,
        position_ms: u64,
        duration_ms: u64,
        captured_at: SystemTime,
    ) -> Self {
        let details = clamp_discord_field(title, "Unknown Title");
        let state = if is_playing {
            clamp_discord_field(artist, "Dopamine")
        } else if artist.trim().is_empty() {
            "Paused".to_string()
        } else {
            clamp_discord_field(&format!("{} (Paused)", artist.trim()), "Paused")
        };
        let large_text = clamp_discord_field(album, "Dopamine");
        let large_image = if cover_url.trim().is_empty() {
            FALLBACK_ICON.to_string()
        } else {
            cover_url.trim().to_string()
        };
        let (small_image, small_text) = if is_playing {
            (SMALL_IMAGE_PLAY, "Playing")
        } else {
            (SMALL_IMAGE_PAUSE, "Paused")
        };
        let timestamps = compute_timestamps(is_playing, position_ms, duration_ms, captured_at);

        Self {
            details,
            state,
            large_image,
            large_text,
            small_image,
            small_text,
            timestamps,
        }
    }

    fn to_activity(&self) -> Activity<'_> {
        let mut activity = Activity::new()
            .activity_type(ActivityType::Listening)
            .status_display_type(StatusDisplayType::Details)
            .details(&self.details)
            .state(&self.state)
            .assets(
                Assets::new()
                    .large_image(&self.large_image)
                    .large_text(&self.large_text)
                    .small_image(self.small_image)
                    .small_text(self.small_text),
            );

        if let Some((start, end)) = self.timestamps {
            activity = activity.timestamps(Timestamps::new().start(start).end(end));
        }

        activity
    }
}

/// Computes Unix `(start, end)` timestamps in seconds for Discord `SET_ACTIVITY`.
fn compute_timestamps(
    is_playing: bool,
    position_ms: u64,
    duration_ms: u64,
    captured_at: SystemTime,
) -> Option<(i64, i64)> {
    if !is_playing || duration_ms < 1000 {
        return None;
    }

    let now_ms = captured_at
        .duration_since(UNIX_EPOCH)
        .ok()?
        .as_millis()
        .min(i64::MAX as u128) as i64;
    let clamped_pos_ms = position_ms.min(duration_ms).min(i64::MAX as u64) as i64;
    let dur_ms = duration_ms.min(i64::MAX as u64) as i64;

    let start_ms = now_ms.saturating_sub(clamped_pos_ms);
    let end_ms = start_ms.saturating_add(dur_ms);

    let start_secs = start_ms / 1000;
    let end_secs = end_ms / 1000;

    if end_secs > start_secs {
        Some((start_secs, end_secs))
    } else {
        None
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn playing_activity_serializes_listening_status_display_type_assets_and_timestamps() {
        let now_secs = 1_796_266_500u64;
        let captured_at = UNIX_EPOCH + Duration::from_secs(now_secs);
        let cover_url = "https://cdn-images.dzcdn.net/images/cover/abc/500x500.jpg";

        let prepared = PreparedActivity::from_update(
            "Never Gonna Give You Up",
            "Rick Astley",
            "Whenever You Need Somebody",
            cover_url,
            true,
            30_000,
            213_000,
            captured_at,
        );
        let value = serde_json::to_value(prepared.to_activity()).expect("serialize Activity");

        assert_eq!(value["type"], 2);
        assert_eq!(value["status_display_type"], 2);
        assert_eq!(value["details"], "Never Gonna Give You Up");
        assert_eq!(value["state"], "Rick Astley");
        assert_eq!(value["assets"]["large_image"], cover_url);
        assert_eq!(value["assets"]["large_text"], "Whenever You Need Somebody");
        assert_eq!(value["assets"]["small_image"], "play");
        assert_eq!(value["assets"]["small_text"], "Playing");

        let start = value["timestamps"]["start"]
            .as_i64()
            .expect("timestamps.start");
        let end = value["timestamps"]["end"]
            .as_i64()
            .expect("timestamps.end");
        assert_eq!(start, (now_secs - 30) as i64);
        assert_eq!(end, (now_secs - 30 + 213) as i64);
        assert!(end > start);
    }

    #[test]
    fn paused_activity_omits_timestamps_and_falls_back_to_icon() {
        let captured_at = UNIX_EPOCH + Duration::from_secs(1_796_266_500);
        let prepared = PreparedActivity::from_update(
            "Midnight City",
            "M83",
            "",
            "",
            false,
            45_000,
            243_000,
            captured_at,
        );
        let value = serde_json::to_value(prepared.to_activity()).expect("serialize Activity");

        assert_eq!(value["type"], 2);
        assert_eq!(value["status_display_type"], 2);
        assert_eq!(value["details"], "Midnight City");
        assert_eq!(value["state"], "M83 (Paused)");
        assert!(value.get("timestamps").is_none());
        assert_eq!(value["assets"]["large_image"], "icon");
        assert_eq!(value["assets"]["large_text"], "Dopamine");
        assert_eq!(value["assets"]["small_image"], "pause");
        assert_eq!(value["assets"]["small_text"], "Paused");
    }

    #[test]
    fn timestamps_clamp_excess_position_and_skip_subsecond_tracks() {
        let now_secs = 1_796_266_500u64;
        let captured_at = UNIX_EPOCH + Duration::from_secs(now_secs);

        // position_ms exceeding duration_ms must clamp to duration_ms rather than producing end < now.
        let clamped = compute_timestamps(true, 200_000, 153_000, captured_at).unwrap();
        assert_eq!(clamped.0, (now_secs - 153) as i64);
        assert_eq!(clamped.1, now_secs as i64);
        assert!(clamped.1 > clamped.0);

        // Tracks shorter than 1 second omit timestamps.
        assert!(compute_timestamps(true, 0, 500, captured_at).is_none());
        assert!(compute_timestamps(false, 10_000, 153_000, captured_at).is_none());
    }

    #[test]
    fn clamp_discord_field_enforces_2_to_128_chars() {
        assert_eq!(clamp_discord_field("", "Dopamine"), "Dopamine");
        assert_eq!(clamp_discord_field("X", "Dopamine"), "X ");
        let long = "a".repeat(150);
        assert_eq!(clamp_discord_field(&long, "Dopamine").chars().count(), 128);
    }
}
}

#[cfg(not(target_os = "android"))]
pub use desktop::DiscordPresence;

#[cfg(target_os = "android")]
mod android {
    use crate::models::Track;

    /// No-op Discord Rich Presence stub on Android.
    pub struct DiscordPresence;

    impl DiscordPresence {
        pub fn new() -> Self {
            Self
        }

        pub async fn resolve_cover_url(
            &self,
            _http: &reqwest::Client,
            _artist: &str,
            _album: &str,
        ) -> String {
            "icon".to_string()
        }

        pub async fn update(
            &self,
            _http: &reqwest::Client,
            _track: &Track,
            _is_playing: bool,
            _position_ms: u64,
        ) {
        }

        pub fn clear(&self) {}
    }

    impl Default for DiscordPresence {
        fn default() -> Self {
            Self::new()
        }
    }
}

#[cfg(target_os = "android")]
pub use android::DiscordPresence;
