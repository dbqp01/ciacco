//! Discord Rich Presence (`discord-rich-presence`) with Deezer/iTunes album cover
//! lookup, in-memory LRU/TTL cache, technical badges, buttons, idle presence,
//! and a self-healing background IPC worker (zero Tauri dependencies).

use ciacco_core::models::{AppSettings, DiscordStatusDisplay};

/// Ciacco's Discord Application Client ID.
pub const DISCORD_CLIENT_ID: &str = "1578858998046785639";

/// Presentation options resolved from `AppSettings` for each presence update.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiscordOptions {
    pub show_cover: bool,
    pub show_technical: bool,
    pub show_buttons: bool,
    pub status_display: DiscordStatusDisplay,
}

impl Default for DiscordOptions {
    fn default() -> Self {
        Self {
            show_cover: true,
            show_technical: true,
            show_buttons: true,
            status_display: DiscordStatusDisplay::Details,
        }
    }
}

impl From<&AppSettings> for DiscordOptions {
    fn from(settings: &AppSettings) -> Self {
        Self {
            show_cover: settings.discord_show_cover,
            show_technical: settings.discord_show_technical,
            show_buttons: settings.discord_show_buttons,
            status_display: settings.discord_status_display,
        }
    }
}

#[cfg(not(target_os = "android"))]
mod desktop {
    use std::collections::HashMap;
    use std::sync::mpsc::{self, RecvTimeoutError, Sender};
    #[cfg(test)]
    use std::sync::Arc;
    use std::sync::Mutex;
    use std::thread;
    use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

    use ciacco_core::models::{AppSettings, DiscordStatusDisplay, Track};
    use discord_rich_presence::activity::{
        Activity, ActivityType, Assets, Button, StatusDisplayType, Timestamps,
    };
    use discord_rich_presence::{DiscordIpc, DiscordIpcClient};
    use serde::de::DeserializeOwned;
    use serde::Deserialize;

    use super::{DiscordOptions, DISCORD_CLIENT_ID};

    const COVER_CACHE_MAX_ENTRIES: usize = 200;
    const COVER_HIT_TTL: Duration = Duration::from_secs(24 * 60 * 60);
    const COVER_MISS_TTL: Duration = Duration::from_secs(10 * 60);
    const DEEZER_TIMEOUT: Duration = Duration::from_secs(3);
    const RECONNECT_BACKOFF: Duration = Duration::from_secs(15);
    const HEARTBEAT: Duration = Duration::from_secs(20);
    const MAX_JSON_RESPONSE_BYTES: usize = 2 * 1024 * 1024;
    const FALLBACK_ICON: &str = "icon";
    const SMALL_IMAGE_PLAY: &str = "play";
    const SMALL_IMAGE_PAUSE: &str = "pause";
    const GITHUB_URL: &str = "https://github.com/dbqp01/ciacco";
    const YOUTUBE_SEARCH_URL: &str = "https://www.youtube.com/results?search_query=";
    const IDLE_DETAILS: &str = "Explorando la biblioteca";
    const IDLE_STATE: &str = "Ciacco · Reproductor local";

    enum DiscordCommand {
        Update {
            activity: Box<PreparedActivity>,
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

    fn encode_url_segment(input: &str) -> String {
        let mut out = String::with_capacity(input.len());
        for byte in input.bytes() {
            match byte {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                    out.push(byte as char);
                }
                _ => out.push_str(&format!("%{byte:02X}")),
            }
        }
        out
    }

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

    #[cfg(test)]
    #[derive(Default)]
    struct ObservedPresence {
        applied: Option<(SystemTime, String)>,
        rejected: usize,
    }

    #[cfg(test)]
    type PresenceObserver = Arc<Mutex<ObservedPresence>>;
    #[cfg(not(test))]
    #[derive(Clone, Copy)]
    struct PresenceObserver;

    #[cfg(test)]
    fn new_observer() -> PresenceObserver {
        Arc::new(Mutex::new(ObservedPresence::default()))
    }
    #[cfg(not(test))]
    fn new_observer() -> PresenceObserver {
        PresenceObserver
    }

    #[cfg(test)]
    fn note_applied(observer: &PresenceObserver, captured_at: SystemTime, details: &str) {
        observer.lock().unwrap_or_else(|p| p.into_inner()).applied =
            Some((captured_at, details.to_string()));
    }
    #[cfg(not(test))]
    fn note_applied(_observer: &PresenceObserver, _captured_at: SystemTime, _details: &str) {}

    #[cfg(test)]
    fn note_rejected(observer: &PresenceObserver) {
        observer.lock().unwrap_or_else(|p| p.into_inner()).rejected += 1;
    }
    #[cfg(not(test))]
    fn note_rejected(_observer: &PresenceObserver) {}

    /// Latest dispatch wins: a lower captured timestamp is stale even if its
    /// artwork lookup or HTTP request finishes later.
    fn apply_update_order(last_applied: &mut Option<SystemTime>, captured_at: SystemTime) -> bool {
        if last_applied.is_some_and(|last| captured_at < last) {
            return false;
        }
        *last_applied = Some(captured_at);
        true
    }

    /// Non-blocking Discord Rich Presence controller with a background IPC thread
    /// and an in-memory LRU/TTL cache for Deezer/iTunes album cover URLs.
    pub struct DiscordPresence {
        tx: Mutex<Option<Sender<DiscordCommand>>>,
        cover_cache: Mutex<HashMap<String, CoverCacheEntry>>,
        observer: PresenceObserver,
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
                observer: new_observer(),
            }
        }

        #[cfg(test)]
        pub(crate) fn observed_applied_details(&self) -> Option<String> {
            self.observer
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .applied
                .as_ref()
                .map(|(_, details)| details.clone())
        }

        #[cfg(test)]
        pub(crate) fn observed_rejected_count(&self) -> usize {
            self.observer
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .rejected
        }

        #[cfg(test)]
        fn observer_handle(&self) -> PresenceObserver {
            Arc::clone(&self.observer)
        }

        #[cfg(not(test))]
        fn observer_handle(&self) -> PresenceObserver {
            self.observer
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

            let observer = self.observer_handle();
            let (tx, rx) = mpsc::channel::<DiscordCommand>();
            thread::Builder::new()
                .name("ciacco-discord-rpc".to_string())
                .spawn(move || discord_worker_loop(rx, observer))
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

        /// Resolve album cover URL via Deezer/iTunes with in-memory LRU/TTL cache,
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
                fetch_remote_cover(http, artist_trimmed, album_trimmed, title_trimmed).await;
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

        #[allow(clippy::too_many_arguments)]
        pub async fn sync_with_settings(
            &self,
            http: &reqwest::Client,
            settings: &AppSettings,
            track: Option<&Track>,
            is_playing: bool,
            position_ms: u64,
            source: Option<&str>,
            captured_at: SystemTime,
        ) -> Result<(), String> {
            if !settings.enable_discord_rich_presence {
                return self.clear();
            }
            let options = DiscordOptions::from(settings);
            match track {
                Some(t) => {
                    self.update(
                        http,
                        Some(t),
                        is_playing,
                        position_ms,
                        source,
                        options,
                        captured_at,
                    )
                    .await
                }
                None if settings.discord_idle_presence => {
                    self.update(http, None, false, 0, None, options, captured_at)
                        .await
                }
                None => self.clear(),
            }
        }

        #[allow(clippy::too_many_arguments)]
        pub async fn update(
            &self,
            http: &reqwest::Client,
            track: Option<&Track>,
            is_playing: bool,
            position_ms: u64,
            source: Option<&str>,
            options: DiscordOptions,
            captured_at: SystemTime,
        ) -> Result<(), String> {
            // `captured_at` is stamped synchronously at dispatch so a delayed
            // track lookup cannot make a stale update look newer.
            let Some(track) = track else {
                return self.queue_command(
                    DiscordCommand::Update {
                        activity: Box::new(PreparedActivity::idle(options)),
                        captured_at,
                    },
                    true,
                );
            };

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

            let cover_url = if options.show_cover {
                self.resolve_cover_url(http, cover_artist, &album, &title)
                    .await
            } else {
                FALLBACK_ICON.to_string()
            };

            let activity = PreparedActivity::from_update(
                track,
                &title,
                &artist,
                &album,
                &cover_url,
                is_playing,
                position_ms,
                captured_at,
                source,
                options,
            );

            self.queue_command(
                DiscordCommand::Update {
                    activity: Box::new(activity),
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
        artist: Option<DeezerArtistItem>,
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

        match crate::read_json_limited(response, MAX_JSON_RESPONSE_BYTES).await {
            Ok(parsed) => Some(parsed),
            Err(err) => {
                log::warn!("[Discord] Deezer artwork response error: {err}");
                None
            }
        }
    }

    /// Loose match key: drops bracketed suffixes, "feat." credits, and punctuation.
    fn normalize_for_match(value: &str) -> String {
        let mut unbracketed = String::with_capacity(value.len());
        let mut depth = 0u32;
        for c in value.chars() {
            match c {
                '(' | '[' => depth += 1,
                ')' | ']' => depth = depth.saturating_sub(1),
                _ if depth == 0 => unbracketed.push(c),
                _ => {}
            }
        }
        let lower = unbracketed.to_lowercase();
        let cut = lower
            .find(" feat")
            .or_else(|| lower.find(" ft"))
            .unwrap_or(lower.len());
        lower[..cut]
            .chars()
            .filter(|c| c.is_alphanumeric())
            .collect()
    }

    async fn fetch_remote_cover(
        http: &reqwest::Client,
        artist: &str,
        album: &str,
        title: &str,
    ) -> Option<String> {
        if let Some(cover) = fetch_deezer_album_cover(http, artist, album, title).await {
            return Some(cover);
        }
        log::debug!("[Discord] Deezer artwork unavailable; trying iTunes");
        fetch_itunes_cover(http, artist, album, title).await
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
                let title_key = normalize_for_match(title);
                let artist_key = normalize_for_match(artist);
                let album_key = normalize_for_match(album);
                let matching_artist = |item: &DeezerTrackItem| {
                    artist_key.is_empty()
                        || item
                            .artist
                            .as_ref()
                            .is_some_and(|value| normalize_for_match(&value.name) == artist_key)
                };
                let chosen = parsed
                    .data
                    .iter()
                    .find(|item| {
                        normalize_for_match(&item.title) == title_key
                            && matching_artist(item)
                            && (album_key.is_empty()
                                || item.album.as_ref().is_some_and(|value| {
                                    normalize_for_match(&value.title) == album_key
                                }))
                    })
                    .or_else(|| {
                        parsed.data.iter().find(|item| {
                            normalize_for_match(&item.title) == title_key && matching_artist(item)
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
        let album_key = normalize_for_match(album);
        let artist_key = normalize_for_match(artist);
        let chosen = parsed.data.iter().find(|item| {
            normalize_for_match(&item.title) == album_key
                && (artist_key.is_empty()
                    || normalize_for_match(
                        item.artist
                            .as_ref()
                            .map_or("", |artist| artist.name.as_str()),
                    ) == artist_key)
        })?;
        chosen.best_cover()
    }

    #[derive(Debug, Deserialize)]
    struct ItunesSearchResponse {
        #[serde(default)]
        results: Vec<ItunesItem>,
    }

    #[derive(Debug, Deserialize)]
    struct ItunesItem {
        #[serde(default, rename = "trackName")]
        track_name: String,
        #[serde(default, rename = "artistName")]
        artist_name: String,
        #[serde(default, rename = "artworkUrl100")]
        artwork_url_100: String,
    }

    async fn fetch_itunes_cover(
        http: &reqwest::Client,
        artist: &str,
        album: &str,
        title: &str,
    ) -> Option<String> {
        let title_key = normalize_for_match(title);
        if title_key.is_empty() {
            return None;
        }
        let query = [artist, album, title]
            .iter()
            .filter(|part| !part.trim().is_empty())
            .copied()
            .collect::<Vec<_>>()
            .join(" ");
        let response = match http
            .get("https://itunes.apple.com/search")
            .timeout(DEEZER_TIMEOUT)
            .query(&[("term", query.as_str()), ("entity", "song"), ("limit", "5")])
            .send()
            .await
        {
            Ok(response) => response,
            Err(error) => {
                log::warn!(
                    "[Discord] iTunes artwork request failed: {}",
                    error.without_url()
                );
                return None;
            }
        };
        if !response.status().is_success() {
            log::warn!(
                "[Discord] iTunes artwork request returned HTTP {}",
                response.status()
            );
            return None;
        }
        let parsed: ItunesSearchResponse =
            crate::read_json_limited(response, MAX_JSON_RESPONSE_BYTES)
                .await
                .ok()?;
        let artist_key = normalize_for_match(artist);
        let chosen = parsed.results.iter().find(|item| {
            normalize_for_match(&item.track_name) == title_key
                && (artist_key.is_empty() || normalize_for_match(&item.artist_name) == artist_key)
        })?;
        let url = chosen.artwork_url_100.trim();
        if url.is_empty() {
            return None;
        }
        Some(
            url.replace("100x100bb", "600x600bb")
                .replace("100x100", "600x600"),
        )
    }

    fn connect_and_send(
        client: &mut Option<DiscordIpcClient>,
        prepared: &PreparedActivity,
    ) -> bool {
        // Unit tests observe the worker state without touching a real Discord client.
        #[cfg(test)]
        {
            let _ = (client, prepared, DISCORD_CLIENT_ID);
            return false;
        }
        #[cfg(not(test))]
        {
            let mut fresh = DiscordIpcClient::new(DISCORD_CLIENT_ID);
            match fresh.connect() {
                Ok(()) => match fresh.set_activity(prepared.to_activity()) {
                    Ok(()) => {
                        *client = Some(fresh);
                        true
                    }
                    Err(error) => {
                        log::warn!(
                            "[Discord] Activity update on a fresh connection failed: {error:?}"
                        );
                        false
                    }
                },
                Err(error) => {
                    log::debug!("[Discord] IPC connection unavailable: {error:?}");
                    false
                }
            }
        }
    }

    /// A pending `Clear` is never overwritten by an `Update` that may have been
    /// in flight when the user disabled presence; between Updates, the greatest
    /// dispatch timestamp wins even if an older lookup finishes last.
    fn coalesce_commands(
        rx: &mpsc::Receiver<DiscordCommand>,
        mut cmd: DiscordCommand,
    ) -> DiscordCommand {
        while let Ok(newer) = rx.try_recv() {
            if matches!(newer, DiscordCommand::Clear) {
                return newer;
            }
            if matches!(cmd, DiscordCommand::Clear) {
                continue;
            }
            let replace = match (&cmd, &newer) {
                (
                    DiscordCommand::Update {
                        captured_at: current,
                        ..
                    },
                    DiscordCommand::Update {
                        captured_at: next, ..
                    },
                ) => next >= current,
                _ => true,
            };
            if replace {
                cmd = newer;
            }
        }
        cmd
    }

    fn discord_worker_loop(rx: mpsc::Receiver<DiscordCommand>, observer: PresenceObserver) {
        let mut client: Option<DiscordIpcClient> = None;
        let mut connected = false;
        let mut last_connect_attempt: Option<Instant> = None;
        let mut last_applied_captured_at: Option<SystemTime> = None;
        let mut last_activity: Option<Box<PreparedActivity>> = None;

        loop {
            let mut cmd = match rx.recv_timeout(HEARTBEAT) {
                Ok(cmd) => cmd,
                Err(RecvTimeoutError::Timeout) => {
                    let retry_due =
                        last_connect_attempt.is_none_or(|t| t.elapsed() >= RECONNECT_BACKOFF);
                    if !connected && retry_due {
                        if let Some(prepared) = last_activity.as_ref() {
                            last_connect_attempt = Some(Instant::now());
                            connected = connect_and_send(&mut client, prepared);
                        }
                    }
                    continue;
                }
                Err(RecvTimeoutError::Disconnected) => break,
            };

            cmd = coalesce_commands(&rx, cmd);

            match cmd {
                DiscordCommand::Clear => {
                    last_activity = None;
                    // Reject Updates captured before the clear (in-flight artwork
                    // lookups) so disabling the toggle cannot be undone.
                    last_applied_captured_at = Some(SystemTime::now());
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
                    activity,
                    captured_at,
                } => {
                    if !apply_update_order(&mut last_applied_captured_at, captured_at) {
                        note_rejected(&observer);
                        continue;
                    }
                    note_applied(&observer, captured_at, &activity.details);
                    last_activity = Some(activity);

                    let Some(prepared) = last_activity.as_ref() else {
                        continue;
                    };

                    if !connected {
                        let should_try =
                            last_connect_attempt.is_none_or(|t| t.elapsed() >= RECONNECT_BACKOFF);
                        if !should_try {
                            continue;
                        }
                        last_connect_attempt = Some(Instant::now());
                        connected = connect_and_send(&mut client, prepared);
                        continue;
                    }

                    let Some(c) = client.as_mut() else {
                        connected = false;
                        continue;
                    };

                    if let Err(error) = c.set_activity(prepared.to_activity()) {
                        log::warn!("[Discord] Failed to update activity; reconnecting: {error:?}");
                        last_connect_attempt = Some(Instant::now());
                        let recovered = match c.reconnect() {
                            Ok(()) => match c.set_activity(prepared.to_activity()) {
                                Ok(()) => true,
                                Err(error) => {
                                    log::warn!(
                                        "[Discord] Activity update after reconnect failed: {error:?}"
                                    );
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

                        client = None;
                        connected = connect_and_send(&mut client, prepared);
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
        small_image: Option<&'static str>,
        small_text: Option<String>,
        timestamps: Option<(i64, i64)>,
        status_display: DiscordStatusDisplay,
        buttons: Vec<(String, String)>,
    }

    impl PreparedActivity {
        fn idle(options: DiscordOptions) -> Self {
            let buttons = if options.show_buttons {
                vec![("Ciacco en GitHub".to_string(), GITHUB_URL.to_string())]
            } else {
                Vec::new()
            };
            Self {
                details: IDLE_DETAILS.to_string(),
                state: IDLE_STATE.to_string(),
                large_image: FALLBACK_ICON.to_string(),
                large_text: "Ciacco".to_string(),
                small_image: None,
                small_text: None,
                timestamps: None,
                status_display: options.status_display,
                buttons,
            }
        }

        #[allow(clippy::too_many_arguments)]
        fn from_update(
            track: &Track,
            title: &str,
            artist: &str,
            album: &str,
            cover_url: &str,
            is_playing: bool,
            position_ms: u64,
            captured_at: SystemTime,
            source: Option<&str>,
            options: DiscordOptions,
        ) -> Self {
            let details = clamp_discord_field(title, "Unknown Title");

            let mut state_parts: Vec<String> = Vec::new();
            let artist_trimmed = artist.trim();
            state_parts.push(if artist_trimmed.is_empty() {
                "Ciacco".to_string()
            } else {
                artist_trimmed.to_string()
            });
            if let Some(source) = source.map(str::trim).filter(|s| !s.is_empty()) {
                state_parts.push(source.to_string());
            }
            if !is_playing {
                state_parts.push("En pausa".to_string());
            }
            let state = clamp_discord_field(&state_parts.join(" · "), "Ciacco");

            let mut album_parts: Vec<String> = Vec::new();
            let album_trimmed = album.trim();
            if !album_trimmed.is_empty() {
                album_parts.push(album_trimmed.to_string());
            }
            if track.year > 0 {
                album_parts.push(track.year.to_string());
            }
            if let Some(genre) = track
                .genres
                .iter()
                .map(|genre| genre.trim())
                .find(|genre| !genre.is_empty())
            {
                album_parts.push(genre.to_string());
            }
            let large_text = clamp_discord_field(&album_parts.join(" · "), "Ciacco");

            let (small_image, fallback_text) = if is_playing {
                (Some(SMALL_IMAGE_PLAY), "Reproduciendo")
            } else {
                (Some(SMALL_IMAGE_PAUSE), "En pausa")
            };
            let small_text = match (options.show_technical, technical_badge(track)) {
                (true, Some(badge)) => Some(badge),
                _ => Some(fallback_text.to_string()),
            };

            let timestamps =
                compute_timestamps(is_playing, position_ms, track.duration_ms, captured_at);
            let buttons = if options.show_buttons {
                build_buttons(title, artist)
            } else {
                Vec::new()
            };

            Self {
                details,
                state,
                large_image: if cover_url.trim().is_empty() {
                    FALLBACK_ICON.to_string()
                } else {
                    cover_url.trim().to_string()
                },
                large_text,
                small_image,
                small_text,
                timestamps,
                status_display: options.status_display,
                buttons,
            }
        }

        fn to_activity(&self) -> Activity<'_> {
            let mut assets = Assets::new()
                .large_image(self.large_image.as_str())
                .large_text(self.large_text.as_str());
            if let Some(image) = self.small_image {
                assets = assets.small_image(image);
            }
            if let Some(text) = self.small_text.as_deref() {
                assets = assets.small_text(text);
            }

            let mut activity = Activity::new()
                .activity_type(ActivityType::Listening)
                .status_display_type(status_display_type(self.status_display))
                .details(self.details.as_str())
                .state(self.state.as_str())
                .assets(assets);

            if let Some((start, end)) = self.timestamps {
                activity = activity.timestamps(Timestamps::new().start(start).end(end));
            }
            if !self.buttons.is_empty() {
                activity = activity.buttons(
                    self.buttons
                        .iter()
                        .map(|(label, url)| Button::new(label.as_str(), url.as_str()))
                        .collect(),
                );
            }

            activity
        }
    }

    fn status_display_type(display: DiscordStatusDisplay) -> StatusDisplayType {
        match display {
            DiscordStatusDisplay::Details => StatusDisplayType::Details,
            DiscordStatusDisplay::State => StatusDisplayType::State,
            DiscordStatusDisplay::Name => StatusDisplayType::Name,
        }
    }

    fn build_buttons(title: &str, artist: &str) -> Vec<(String, String)> {
        let mut buttons = Vec::with_capacity(2);
        let query = format!("{} {}", artist.trim(), title.trim())
            .trim()
            .to_string();
        if !query.is_empty() {
            let url = format!("{YOUTUBE_SEARCH_URL}{}", encode_url_segment(&query));
            if url.len() <= 512 {
                buttons.push(("Buscar en YouTube".to_string(), url));
            }
        }
        buttons.push(("Ciacco en GitHub".to_string(), GITHUB_URL.to_string()));
        buttons
    }

    fn technical_badge(track: &Track) -> Option<String> {
        let mime = track.mime_type.to_lowercase();
        let ext = track
            .file_name
            .rsplit('.')
            .next()
            .unwrap_or_default()
            .to_lowercase();
        let format = if mime.contains("flac") || ext == "flac" {
            "FLAC"
        } else if mime.contains("mpeg") || ext == "mp3" {
            "MP3"
        } else if mime.contains("mp4") || mime.contains("aac") || ext == "m4a" || ext == "aac" {
            "AAC"
        } else if mime.contains("opus") || ext == "opus" {
            "Opus"
        } else if mime.contains("ogg") || ext == "ogg" {
            "OGG"
        } else if mime.contains("wav") || ext == "wav" {
            "WAV"
        } else if mime.contains("aiff") || ext == "aiff" || ext == "aif" {
            "AIFF"
        } else {
            return None;
        };
        let lossless = matches!(format, "FLAC" | "WAV" | "AIFF");
        if lossless && track.sample_rate > 0 {
            Some(format!("{format} · {} kHz", track.sample_rate / 1000))
        } else if !lossless && track.bit_rate > 0 {
            Some(format!("{format} · {} kbps", track.bit_rate))
        } else {
            Some(format.to_string())
        }
    }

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

        (end_secs > start_secs).then_some((start_secs, end_secs))
    }

    fn clamp_discord_field(value: &str, fallback: &str) -> String {
        let trimmed = value.trim();
        let s = if trimmed.is_empty() {
            fallback
        } else {
            trimmed
        };
        if s.chars().count() < 2 {
            format!("{s} ")
        } else if s.chars().count() > 128 {
            s.chars().take(128).collect()
        } else {
            s.to_string()
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        fn track_fixture() -> Track {
            Track {
                id: 1,
                path: "C:\\music\\track.flac".to_string(),
                file_name: "track.flac".to_string(),
                title: "Never Gonna Give You Up".to_string(),
                artists: vec!["Rick Astley".to_string()],
                album_title: "Whenever You Need Somebody".to_string(),
                album_artists: vec!["Rick Astley".to_string()],
                album_key: "whenever you need somebody".to_string(),
                genres: vec!["Pop".to_string()],
                track_number: 1,
                track_count: 10,
                disc_number: 1,
                disc_count: 1,
                duration_ms: 213_000,
                year: 1987,
                bit_rate: 320,
                sample_rate: 44_100,
                mime_type: "audio/flac".to_string(),
                ..Track::default()
            }
        }

        #[test]
        fn stale_dispatch_capture_is_rejected_even_when_it_completes_last() {
            let newer = UNIX_EPOCH + Duration::from_secs(1_796_266_500);
            let older = newer - Duration::from_millis(5);
            let mut last = None;
            assert!(apply_update_order(&mut last, newer));
            assert!(!apply_update_order(&mut last, older));
            assert_eq!(last, Some(newer));
        }

        #[test]
        fn clear_is_never_coalesced_away_by_a_queued_update() {
            let update = |secs| DiscordCommand::Update {
                activity: Box::new(PreparedActivity::idle(DiscordOptions::default())),
                captured_at: UNIX_EPOCH + Duration::from_secs(secs),
            };

            // A stale Update already queued must not replace a Clear.
            let (tx, rx) = mpsc::channel();
            tx.send(update(1)).unwrap();
            assert!(matches!(
                coalesce_commands(&rx, DiscordCommand::Clear),
                DiscordCommand::Clear
            ));

            // A Clear queued after the current Update must win.
            let (tx, rx) = mpsc::channel();
            tx.send(DiscordCommand::Clear).unwrap();
            assert!(matches!(
                coalesce_commands(&rx, update(1)),
                DiscordCommand::Clear
            ));

            // Otherwise the greatest dispatch timestamp wins, whichever order
            // the lookups finished and entered the queue.
            let captured = |command: DiscordCommand| match command {
                DiscordCommand::Update { captured_at, .. } => Some(captured_at),
                DiscordCommand::Clear => None,
            };
            let (tx, rx) = mpsc::channel();
            tx.send(update(2)).unwrap();
            let coalesced = coalesce_commands(&rx, update(1));
            assert_eq!(
                captured(coalesced),
                Some(UNIX_EPOCH + Duration::from_secs(2))
            );

            let (tx, rx) = mpsc::channel();
            tx.send(update(1)).unwrap();
            let coalesced = coalesce_commands(&rx, update(2));
            assert_eq!(
                captured(coalesced),
                Some(UNIX_EPOCH + Duration::from_secs(2))
            );
        }

        #[test]
        fn playing_activity_serializes_listening_status_display_type_assets_and_timestamps() {
            let now_secs = 1_796_266_500u64;
            let captured_at = UNIX_EPOCH + Duration::from_secs(now_secs);
            let cover_url = "https://cdn-images.dzcdn.net/images/cover/abc/500x500.jpg";
            let track = track_fixture();

            let prepared = PreparedActivity::from_update(
                &track,
                "Never Gonna Give You Up",
                "Rick Astley",
                "Whenever You Need Somebody",
                cover_url,
                true,
                30_000,
                captured_at,
                Some("Álbum · Whenever You Need Somebody"),
                DiscordOptions::default(),
            );
            let value = serde_json::to_value(prepared.to_activity()).expect("serialize Activity");

            assert_eq!(value["type"], 2);
            assert_eq!(value["status_display_type"], 2);
            assert_eq!(value["details"], "Never Gonna Give You Up");
            assert_eq!(
                value["state"],
                "Rick Astley · Álbum · Whenever You Need Somebody"
            );
            assert_eq!(value["assets"]["large_image"], cover_url);
            assert_eq!(
                value["assets"]["large_text"],
                "Whenever You Need Somebody · 1987 · Pop"
            );
            assert_eq!(value["assets"]["small_image"], "play");
            assert_eq!(value["assets"]["small_text"], "FLAC · 44 kHz");

            let start = value["timestamps"]["start"]
                .as_i64()
                .expect("timestamps.start");
            let end = value["timestamps"]["end"].as_i64().expect("timestamps.end");
            assert_eq!(start, (now_secs - 30) as i64);
            assert_eq!(end, (now_secs - 30 + 213) as i64);
            assert!(end > start);

            let buttons = value["buttons"].as_array().expect("buttons");
            assert_eq!(buttons.len(), 2);
            assert_eq!(buttons[0]["label"], "Buscar en YouTube");
            assert_eq!(buttons[1]["label"], "Ciacco en GitHub");
        }

        #[test]
        fn paused_activity_omits_timestamps_and_falls_back_to_icon() {
            let captured_at = UNIX_EPOCH + Duration::from_secs(1_796_266_500);
            let track = track_fixture();
            let prepared = PreparedActivity::from_update(
                &track,
                "Midnight City",
                "M83",
                "Hurry Up, We're Dreaming",
                "",
                false,
                45_000,
                captured_at,
                None,
                DiscordOptions::default(),
            );
            let value = serde_json::to_value(prepared.to_activity()).expect("serialize Activity");

            assert_eq!(value["type"], 2);
            assert_eq!(value["details"], "Midnight City");
            assert_eq!(value["state"], "M83 · En pausa");
            assert!(value.get("timestamps").is_none());
            assert_eq!(value["assets"]["large_image"], "icon");
            assert_eq!(value["assets"]["small_image"], "pause");
        }

        #[test]
        fn options_control_technical_badge_buttons_and_status_display() {
            let captured_at = UNIX_EPOCH + Duration::from_secs(1_796_266_500);
            let track = track_fixture();
            let settings = AppSettings {
                discord_show_cover: false,
                discord_show_technical: false,
                discord_show_buttons: false,
                discord_status_display: DiscordStatusDisplay::Name,
                ..AppSettings::default()
            };
            let options = DiscordOptions::from(&settings);
            let prepared = PreparedActivity::from_update(
                &track,
                "Never Gonna Give You Up",
                "Rick Astley",
                "Whenever You Need Somebody",
                "icon",
                false,
                0,
                captured_at,
                None,
                options,
            );
            let value = serde_json::to_value(prepared.to_activity()).expect("serialize Activity");

            assert_eq!(value["status_display_type"], 0);
            assert_eq!(value["assets"]["small_text"], "En pausa");
            assert!(value.get("buttons").is_none());
        }

        #[test]
        fn idle_activity_is_a_quiet_presence_with_a_single_github_button() {
            let prepared = PreparedActivity::idle(DiscordOptions::default());
            let value = serde_json::to_value(prepared.to_activity()).expect("serialize Activity");

            assert_eq!(value["type"], 2);
            assert_eq!(value["details"], "Explorando la biblioteca");
            assert_eq!(value["state"], "Ciacco · Reproductor local");
            assert_eq!(value["assets"]["large_image"], "icon");
            assert!(value.get("timestamps").is_none());
            let buttons = value["buttons"].as_array().expect("buttons");
            assert_eq!(buttons.len(), 1);
            assert_eq!(buttons[0]["label"], "Ciacco en GitHub");
        }

        #[test]
        fn technical_badge_reports_lossless_and_lossy_formats() {
            let mut track = track_fixture();
            assert_eq!(technical_badge(&track).as_deref(), Some("FLAC · 44 kHz"));

            track.mime_type = "audio/mpeg".to_string();
            track.file_name = "track.mp3".to_string();
            assert_eq!(technical_badge(&track).as_deref(), Some("MP3 · 320 kbps"));

            track.mime_type = String::new();
            track.file_name = "no-extension".to_string();
            assert_eq!(technical_badge(&track), None);
        }

        #[test]
        fn normalize_for_match_drops_brackets_credits_and_punctuation() {
            assert_eq!(
                normalize_for_match("Song (Remastered 2011) feat. Someone"),
                "song"
            );
            assert_eq!(normalize_for_match("Don't Stop Me Now!"), "dontstopmenow");
            assert_eq!(normalize_for_match("Song - Live [Bonus Track]"), "songlive");
        }

        #[test]
        fn timestamps_clamp_excess_position_and_skip_subsecond_tracks() {
            let now_secs = 1_796_266_500u64;
            let captured_at = UNIX_EPOCH + Duration::from_secs(now_secs);

            let clamped = compute_timestamps(true, 200_000, 153_000, captured_at).unwrap();
            assert_eq!(clamped.0, (now_secs - 153) as i64);
            assert_eq!(clamped.1, now_secs as i64);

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

            assert_eq!(
                cover_cache_lookup(&mut cache, "hit", now + COVER_HIT_TTL),
                None
            );
            assert!(!cache.contains_key("hit"));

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
            assert!(!cache.contains_key("key-0"));
            assert!(cache.contains_key("new"));
        }
    }
}

#[cfg(not(target_os = "android"))]
pub use desktop::DiscordPresence;

#[cfg(target_os = "android")]
mod android {
    use std::time::SystemTime;

    use ciacco_core::models::{AppSettings, Track};

    use super::DiscordOptions;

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

        #[allow(clippy::too_many_arguments)]
        pub async fn sync_with_settings(
            &self,
            _http: &reqwest::Client,
            _settings: &AppSettings,
            _track: Option<&Track>,
            _is_playing: bool,
            _position_ms: u64,
            _source: Option<&str>,
            _captured_at: SystemTime,
        ) -> Result<(), String> {
            Ok(())
        }

        #[allow(clippy::too_many_arguments)]
        pub async fn update(
            &self,
            _http: &reqwest::Client,
            _track: Option<&Track>,
            _is_playing: bool,
            _position_ms: u64,
            _source: Option<&str>,
            _options: DiscordOptions,
            _captured_at: SystemTime,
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
