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
    use serde::de::DeserializeOwned;
    use serde::Deserialize;

    use crate::integrations::{json_body, DISCORD_CLIENT_ID};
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

    /// Return the cached cover URL for `key` when it is still within its TTL,
    /// refreshing its last-used time; drop and report an expired entry as a miss.
    fn cover_cache_lookup(
        cache: &mut HashMap<String, CoverCacheEntry>,
        key: &str,
        now: Instant,
    ) -> Option<String> {
        let entry = cache.get_mut(key)?;
        let ttl = if entry.is_hit {
            COVER_HIT_TTL
        } else {
            COVER_MISS_TTL
        };
        if now.duration_since(entry.inserted_at) < ttl {
            entry.last_used = now;
            return Some(entry.url.clone());
        }
        cache.remove(key);
        None
    }

    /// Insert a cover cache entry, evicting the least-recently-used entry first
    /// when the cache is at capacity.
    fn cover_cache_store(
        cache: &mut HashMap<String, CoverCacheEntry>,
        key: String,
        entry: CoverCacheEntry,
    ) {
        while cache.len() >= COVER_CACHE_MAX_ENTRIES && !cache.contains_key(&key) {
            let Some(lru_key) = cache
                .iter()
                .min_by_key(|(_, v)| v.last_used)
                .map(|(k, _)| k.clone())
            else {
                break;
            };
            cache.remove(&lru_key);
        }
        cache.insert(key, entry);
    }

    /// Non-blocking Discord Rich Presence controller with a background IPC thread
    /// and an in-memory LRU/TTL cache for Deezer album cover URLs.
    pub struct DiscordPresence {
        tx: Mutex<Option<Sender<DiscordCommand>>>,
        cover_cache: Mutex<HashMap<String, CoverCacheEntry>>,
    }

    impl Default for DiscordPresence {
        fn default() -> Self {
            Self::new()
        }
    }

    impl DiscordPresence {
        pub fn new() -> Self {
            Self {
                tx: Mutex::new(None),
                cover_cache: Mutex::new(HashMap::new()),
            }
        }

        fn queue_command(&self, command: DiscordCommand, start_worker: bool) -> Result<(), String> {
            let mut guard = self.tx.lock().map_err(|_| {
                log::error!("[Discord] Worker state lock is poisoned");
                "Discord worker state is unavailable".to_string()
            })?;

            let command = match guard.as_ref() {
                Some(sender) => match sender.send(command) {
                    Ok(()) => return Ok(()),
                    Err(error) => {
                        log::warn!("[Discord] IPC worker exited; discarded stale sender");
                        *guard = None;
                        if !start_worker {
                            return Err(
                                "Discord IPC worker exited before the command was queued".into()
                            );
                        }
                        error.0
                    }
                },
                None if start_worker => command,
                None => return Ok(()),
            };

            let (tx, rx) = mpsc::channel::<DiscordCommand>();
            thread::Builder::new()
                .name("ciacco-discord-rpc".to_string())
                .spawn(move || discord_worker_loop(rx))
                .map_err(|error| {
                    log::error!("[Discord] Failed to start IPC worker: {error}");
                    format!("Failed to start Discord IPC worker: {error}")
                })?;

            if tx.send(command).is_err() {
                log::error!("[Discord] IPC worker exited during startup");
                return Err("Discord IPC worker exited during startup".into());
            }

            *guard = Some(tx);
            Ok(())
        }

        /// Resolve album cover URL via Deezer public API with in-memory LRU/TTL cache,
        /// falling back gracefully to `"icon"`.
        pub async fn resolve_cover_url(
            &self,
            http: &reqwest::Client,
            artist: &str,
            album: &str,
            title: &str,
        ) -> String {
            let artist_trimmed = artist.trim();
            let album_trimmed = album.trim();
            let title_trimmed = title.trim();
            if artist_trimmed.is_empty() && album_trimmed.is_empty() && title_trimmed.is_empty() {
                return FALLBACK_ICON.to_string();
            }

            let cache_subject = if album_trimmed.is_empty() {
                title_trimmed
            } else {
                album_trimmed
            };
            let cache_key = format!(
                "{}|{}",
                artist_trimmed.to_lowercase(),
                cache_subject.to_lowercase()
            );
            let now = Instant::now();

            if let Ok(mut cache) = self.cover_cache.lock() {
                if let Some(url) = cover_cache_lookup(&mut cache, &cache_key, now) {
                    return url;
                }
            } else {
                log::warn!("[Discord] Cover cache lock is poisoned; bypassing cache");
            }

            let fetched =
                fetch_deezer_album_cover(http, artist_trimmed, album_trimmed, title_trimmed).await;
            let (url, is_hit) = match fetched {
                Some(u) if !u.is_empty() => (u, true),
                _ => (FALLBACK_ICON.to_string(), false),
            };

            if let Ok(mut cache) = self.cover_cache.lock() {
                cover_cache_store(
                    &mut cache,
                    cache_key,
                    CoverCacheEntry {
                        url: url.clone(),
                        is_hit,
                        inserted_at: now,
                        last_used: now,
                    },
                );
            } else {
                log::warn!("[Discord] Cover cache lock is poisoned; skipping cache update");
            }

            url
        }

        pub async fn update(
            &self,
            http: &reqwest::Client,
            track: &Track,
            is_playing: bool,
            position_ms: u64,
        ) -> Result<(), String> {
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
            let cover_artist = track
                .artists
                .first()
                .or_else(|| track.album_artists.first())
                .map(String::as_str)
                .unwrap_or_default();
            let album = track.album_title.trim().to_string();

            let cover_url = self
                .resolve_cover_url(http, cover_artist, &album, &title)
                .await;

            self.queue_command(
                DiscordCommand::Update {
                    title,
                    artist,
                    album,
                    cover_url,
                    is_playing,
                    position_ms,
                    duration_ms: track.duration_ms,
                    captured_at,
                },
                true,
            )
        }

        pub fn clear(&self) -> Result<(), String> {
            self.queue_command(DiscordCommand::Clear, false)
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

    #[derive(Debug, Deserialize)]
    struct DeezerTrackSearchResponse {
        #[serde(default)]
        data: Vec<DeezerTrackItem>,
    }

    #[derive(Debug, Deserialize)]
    struct DeezerTrackItem {
        #[serde(default)]
        title: String,
        #[serde(default)]
        artist: Option<DeezerArtistItem>,
        #[serde(default)]
        album: Option<DeezerTrackAlbum>,
    }

    #[derive(Debug, Deserialize)]
    struct DeezerArtistItem {
        #[serde(default)]
        name: String,
    }

    #[derive(Debug, Deserialize)]
    struct DeezerTrackAlbum {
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

    fn first_cover(candidates: [&String; 4]) -> Option<String> {
        candidates
            .into_iter()
            .find(|url| !url.trim().is_empty())
            .cloned()
    }

    impl DeezerAlbumItem {
        fn best_cover(&self) -> Option<String> {
            first_cover([
                &self.cover_big,
                &self.cover_medium,
                &self.cover_xl,
                &self.cover,
            ])
        }
    }

    impl DeezerTrackAlbum {
        fn best_cover(&self) -> Option<String> {
            first_cover([
                &self.cover_big,
                &self.cover_medium,
                &self.cover_xl,
                &self.cover,
            ])
        }
    }

    async fn fetch_deezer_search<T: DeserializeOwned>(
        http: &reqwest::Client,
        endpoint: &str,
        query: &str,
    ) -> Option<T> {
        let response = match http
            .get(endpoint)
            .timeout(DEEZER_TIMEOUT)
            .query(&[("q", query), ("limit", "5")])
            .send()
            .await
        {
            Ok(response) => response,
            Err(error) => {
                log::warn!(
                    "[Discord] Deezer artwork request failed: {}",
                    error.without_url()
                );
                return None;
            }
        };

        if !response.status().is_success() {
            log::warn!(
                "[Discord] Deezer artwork request returned HTTP {}",
                response.status()
            );
            return None;
        }

        match json_body(response).await {
            Some(parsed) => Some(parsed),
            None => {
                log::warn!("[Discord] Deezer artwork response was invalid or too large");
                None
            }
        }
    }

    async fn fetch_deezer_album_cover(
        http: &reqwest::Client,
        artist: &str,
        album: &str,
        title: &str,
    ) -> Option<String> {
        if !title.is_empty() {
            let query = if artist.is_empty() {
                title.to_string()
            } else {
                format!("{artist} {title}")
            };
            if let Some(parsed) = fetch_deezer_search::<DeezerTrackSearchResponse>(
                http,
                "https://api.deezer.com/search/track",
                &query,
            )
            .await
            {
                let title_lower = title.to_lowercase();
                let artist_lower = artist.to_lowercase();
                let album_lower = album.to_lowercase();
                let matching_artist = |item: &DeezerTrackItem| {
                    artist_lower.is_empty()
                        || item
                            .artist
                            .as_ref()
                            .is_some_and(|value| value.name.trim().to_lowercase() == artist_lower)
                };
                let chosen = parsed
                    .data
                    .iter()
                    .find(|item| {
                        item.title.trim().to_lowercase() == title_lower
                            && matching_artist(item)
                            && (album_lower.is_empty()
                                || item.album.as_ref().is_some_and(|value| {
                                    value.title.trim().to_lowercase() == album_lower
                                }))
                    })
                    .or_else(|| {
                        parsed.data.iter().find(|item| {
                            item.title.trim().to_lowercase() == title_lower && matching_artist(item)
                        })
                    });

                if let Some(cover) = chosen.and_then(|item| item.album.as_ref()?.best_cover()) {
                    return Some(cover);
                }
            }
            log::debug!("[Discord] Track artwork was unavailable; trying album lookup");
        }

        if album.is_empty() {
            return None;
        }

        let query = if artist.is_empty() {
            album.to_string()
        } else {
            format!("{artist} {album}")
        };
        let parsed: DeezerAlbumSearchResponse =
            fetch_deezer_search(http, "https://api.deezer.com/search/album", &query).await?;
        let album_lower = album.to_lowercase();
        let chosen = parsed
            .data
            .iter()
            .find(|item| item.title.trim().to_lowercase() == album_lower)?;
        chosen.best_cover()
    }

    fn discord_worker_loop(rx: mpsc::Receiver<DiscordCommand>) {
        let mut client: Option<DiscordIpcClient> = None;
        let mut connected = false;
        let mut last_connect_attempt: Option<Instant> = None;
        let mut last_applied_captured_at: Option<SystemTime> = None;

        while let Ok(mut cmd) = rx.recv() {
            // Coalesce rapid updates so only the latest command is sent to Discord.
            while let Ok(newer) = rx.try_recv() {
                cmd = newer;
            }

            match cmd {
                DiscordCommand::Clear => {
                    if connected {
                        if let Some(ref mut c) = client {
                            if let Err(error) = c.clear_activity() {
                                log::warn!("[Discord] Failed to clear activity: {error:?}");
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
                    // A newer update was already accepted; never let a slower, older
                    // cover lookup overwrite it with a stale track.
                    if last_applied_captured_at.is_some_and(|last| captured_at < last) {
                        continue;
                    }
                    last_applied_captured_at = Some(captured_at);

                    if !connected {
                        let should_try = last_connect_attempt
                            .map(|t| t.elapsed() >= RECONNECT_BACKOFF)
                            .unwrap_or(true);
                        if !should_try {
                            continue;
                        }
                        last_connect_attempt = Some(Instant::now());

                        let mut new_client = DiscordIpcClient::new(DISCORD_CLIENT_ID);
                        match new_client.connect() {
                            Ok(()) => {
                                client = Some(new_client);
                                connected = true;
                            }
                            Err(error) => {
                                log::debug!("[Discord] IPC connection unavailable: {error:?}");
                                continue;
                            }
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

                    if let Err(error) = c.set_activity(activity.clone()) {
                        log::warn!("[Discord] Failed to update activity; reconnecting: {error:?}");
                        last_connect_attempt = Some(Instant::now());
                        let recovered = match c.reconnect() {
                            Ok(()) => match c.set_activity(activity.clone()) {
                                Ok(()) => true,
                                Err(error) => {
                                    log::warn!("[Discord] Activity update after reconnect failed: {error:?}");
                                    false
                                }
                            },
                            Err(error) => {
                                log::warn!("[Discord] IPC reconnect failed: {error:?}");
                                false
                            }
                        };
                        if recovered {
                            connected = true;
                            continue;
                        }

                        let mut fresh = DiscordIpcClient::new(DISCORD_CLIENT_ID);
                        match fresh.connect() {
                            Ok(()) => match fresh.set_activity(activity) {
                                Ok(()) => {
                                    client = Some(fresh);
                                    connected = true;
                                    continue;
                                }
                                Err(error) => log::warn!(
                                "[Discord] Activity update on a fresh connection failed: {error:?}"
                            ),
                            },
                            Err(error) => {
                                log::warn!("[Discord] Fresh IPC connection failed: {error:?}");
                            }
                        }
                        client = None;
                        connected = false;
                    }
                }
            }
        }

        if let Some(mut c) = client {
            if let Err(error) = c.close() {
                log::debug!("[Discord] Failed to close IPC connection: {error:?}");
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
                clamp_discord_field(artist, "Ciacco")
            } else if artist.trim().is_empty() {
                "Paused".to_string()
            } else {
                clamp_discord_field(&format!("{} (Paused)", artist.trim()), "Paused")
            };
            let large_text = clamp_discord_field(album, "Ciacco");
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
        let s = if trimmed.is_empty() {
            fallback
        } else {
            trimmed
        };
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
            let end = value["timestamps"]["end"].as_i64().expect("timestamps.end");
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
            assert_eq!(value["assets"]["large_text"], "Ciacco");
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
            assert_eq!(clamp_discord_field("", "Ciacco"), "Ciacco");
            assert_eq!(clamp_discord_field("X", "Ciacco"), "X ");
            let long = "a".repeat(150);
            assert_eq!(clamp_discord_field(&long, "Ciacco").chars().count(), 128);
        }

        fn cache_entry(url: &str, is_hit: bool, inserted_at: Instant) -> CoverCacheEntry {
            CoverCacheEntry {
                url: url.to_string(),
                is_hit,
                inserted_at,
                last_used: inserted_at,
            }
        }

        #[test]
        fn cover_cache_lookup_serves_entries_within_ttl_and_drops_expired_ones() {
            let now = Instant::now();
            let mut cache = HashMap::new();
            cache.insert("hit".to_string(), cache_entry("url-hit", true, now));

            let later = now + COVER_HIT_TTL - Duration::from_secs(1);
            assert_eq!(
                cover_cache_lookup(&mut cache, "hit", later).as_deref(),
                Some("url-hit")
            );
            assert_eq!(cache["hit"].last_used, later);

            // Exactly at COVER_HIT_TTL the entry is stale: miss and evict.
            assert_eq!(
                cover_cache_lookup(&mut cache, "hit", now + COVER_HIT_TTL),
                None
            );
            assert!(!cache.contains_key("hit"));

            // Fallback (miss) entries use the shorter COVER_MISS_TTL.
            cache.insert("miss".to_string(), cache_entry("icon", false, now));
            assert_eq!(
                cover_cache_lookup(
                    &mut cache,
                    "miss",
                    now + COVER_MISS_TTL - Duration::from_secs(1)
                )
                .as_deref(),
                Some("icon")
            );
            assert_eq!(
                cover_cache_lookup(&mut cache, "miss", now + COVER_MISS_TTL),
                None
            );
            assert!(!cache.contains_key("miss"));
        }

        #[test]
        fn cover_cache_store_evicts_least_recently_used_at_capacity() {
            let now = Instant::now();
            let mut cache = HashMap::new();
            for i in 0..COVER_CACHE_MAX_ENTRIES {
                let mut entry = cache_entry(&format!("url-{i}"), true, now);
                entry.last_used = now + Duration::from_secs(i as u64);
                cache.insert(format!("key-{i}"), entry);
            }

            cover_cache_store(
                &mut cache,
                "new".to_string(),
                cache_entry("url-new", true, now + COVER_HIT_TTL),
            );

            assert_eq!(cache.len(), COVER_CACHE_MAX_ENTRIES);
            assert!(
                !cache.contains_key("key-0"),
                "least-recently-used entry should be evicted"
            );
            assert!(cache.contains_key("new"));
            assert!(cache.contains_key(&format!("key-{}", COVER_CACHE_MAX_ENTRIES - 1)));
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

    impl Default for DiscordPresence {
        fn default() -> Self {
            Self::new()
        }
    }

    impl DiscordPresence {
        pub fn new() -> Self {
            Self
        }

        pub async fn resolve_cover_url(
            &self,
            _http: &reqwest::Client,
            _artist: &str,
            _album: &str,
            _title: &str,
        ) -> String {
            "icon".to_string()
        }

        pub async fn update(
            &self,
            _http: &reqwest::Client,
            _track: &Track,
            _is_playing: bool,
            _position_ms: u64,
        ) -> Result<(), String> {
            Ok(())
        }

        pub fn clear(&self) -> Result<(), String> {
            Ok(())
        }
    }
}

#[cfg(target_os = "android")]
pub use android::DiscordPresence;
