//! Native desktop OS media controls (`souvlaki` SMTC / MPRIS / NowPlaying)
//! wired directly to `ciacco_core::player::Player` and `EventSink`.

#[cfg(not(target_os = "android"))]
mod desktop {
    use std::ffi::c_void;
    use std::panic::{self, AssertUnwindSafe};
    use std::sync::Arc;
    use std::time::Duration;

    use ciacco_core::player::Player;
    use ciacco_core::{CoreEvent, EventSink, PlayerCommand, PlayerSnapshot};
    use souvlaki::{
        MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition,
        PlatformConfig, SeekDirection,
    };

    pub(super) fn media_cover_url(raw: Option<&str>) -> Option<String> {
        let raw = raw?.trim();
        if raw.is_empty() {
            return None;
        }
        if raw.contains("://") || raw.starts_with("data:") {
            return Some(raw.to_string());
        }
        #[cfg(target_os = "windows")]
        {
            // souvlaki strips "file://" and hands the rest to GetFileFromPathAsync;
            // a leading "/" before the drive letter breaks Windows thumbnail loading.
            Some(format!("file://{raw}"))
        }
        #[cfg(not(target_os = "windows"))]
        {
            std::path::Path::new(raw)
                .is_absolute()
                .then(|| format!("file://{raw}"))
        }
    }

    pub(super) fn map_media_event(
        event: MediaControlEvent,
        player: &Player,
    ) -> Option<(PlayerCommand, &'static str)> {
        match event {
            MediaControlEvent::Play => Some((PlayerCommand::Resume, "play")),
            MediaControlEvent::Pause => Some((PlayerCommand::Pause, "pause")),
            MediaControlEvent::Toggle => Some((PlayerCommand::Toggle, "toggle")),
            MediaControlEvent::Stop => Some((PlayerCommand::Stop, "stop")),
            MediaControlEvent::Next => Some((PlayerCommand::Next, "next")),
            MediaControlEvent::Previous => Some((PlayerCommand::Previous, "previous")),
            MediaControlEvent::SetPosition(pos) => Some((
                PlayerCommand::Seek {
                    position_ms: pos.0.as_millis() as u64,
                },
                "seek",
            )),
            MediaControlEvent::SetVolume(vol) => Some((
                PlayerCommand::SetVolume { volume: vol as f32 },
                "set_volume",
            )),
            MediaControlEvent::SeekBy(dir, delta) => {
                let cur = player.snapshot().position_ms;
                let delta_ms = delta.as_millis() as u64;
                let position_ms = match dir {
                    SeekDirection::Forward => cur.saturating_add(delta_ms),
                    SeekDirection::Backward => cur.saturating_sub(delta_ms),
                };
                Some((PlayerCommand::Seek { position_ms }, "seek"))
            }
            _ => None,
        }
    }

    #[derive(Debug, PartialEq, Eq)]
    struct CachedMetadata {
        track_id: Option<i64>,
        title: String,
        artist: String,
        album: String,
        cover_url: Option<String>,
        duration_ms: u64,
    }

    /// Safe wrapper around `souvlaki::MediaControls`.
    pub struct OsMediaControls {
        controls: Option<MediaControls>,
        last_metadata: Option<CachedMetadata>,
    }

    impl OsMediaControls {
        /// Initializes OS media controls with an optional native `HWND`.
        /// Never panics; logs a warning and degrades gracefully when `hwnd` is `None`/`0` or headless.
        pub fn try_new_with_hwnd(
            player: Arc<Player>,
            sink: Arc<dyn EventSink>,
            hwnd: Option<usize>,
        ) -> Self {
            let raw_hwnd = hwnd.filter(|&h| h != 0).map(|h| h as *mut c_void);

            #[cfg(target_os = "windows")]
            if raw_hwnd.is_none() {
                log::warn!(
                    "[MediaControls] Windows SMTC requires a valid non-zero HWND; degrading gracefully"
                );
                return Self {
                    controls: None,
                    last_metadata: None,
                };
            }

            let config = PlatformConfig {
                dbus_name: "ciacco",
                display_name: "Ciacco",
                hwnd: raw_hwnd,
            };

            let init_result = panic::catch_unwind(AssertUnwindSafe(|| MediaControls::new(config)));
            let mut controls = match init_result {
                Ok(Ok(c)) => c,
                Ok(Err(err)) => {
                    log::warn!(
                        "[MediaControls] OS media controls unavailable (degrading gracefully): {err:?}"
                    );
                    return Self {
                        controls: None,
                        last_metadata: None,
                    };
                }
                Err(_) => {
                    log::warn!(
                        "[MediaControls] OS media controls initialization panicked; degrading gracefully"
                    );
                    return Self {
                        controls: None,
                        last_metadata: None,
                    };
                }
            };

            if let Err(err) = controls.attach(move |event: MediaControlEvent| {
                if let Some((cmd, action)) = map_media_event(event, &player) {
                    if let Err(err) = player.dispatch(cmd) {
                        log::warn!("[MediaControls] Failed to dispatch '{action}': {err}");
                    }
                    sink.emit(CoreEvent::MediaControlAction(action.to_string()));
                }
            }) {
                log::warn!("[MediaControls] Failed to attach event handler: {err:?}");
                return Self {
                    controls: None,
                    last_metadata: None,
                };
            }

            log::info!("[MediaControls] Native OS media controls initialized");
            Self {
                controls: Some(controls),
                last_metadata: None,
            }
        }

        pub fn is_active(&self) -> bool {
            self.controls.is_some()
        }

        pub fn update_from_snapshot(
            &mut self,
            snapshot: &PlayerSnapshot,
            cover_path: Option<&str>,
        ) {
            if snapshot.track_id.is_some() {
                self.set_metadata(
                    snapshot.track_id,
                    &snapshot.title,
                    &snapshot.artist,
                    &snapshot.album,
                    cover_path,
                    snapshot.duration_ms,
                );
            }
            self.update_playback(snapshot.playing, snapshot.paused, snapshot.position_ms);
        }

        fn set_metadata(
            &mut self,
            track_id: Option<i64>,
            title: &str,
            artist: &str,
            album: &str,
            cover_path: Option<&str>,
            duration_ms: u64,
        ) {
            let Some(controls) = self.controls.as_mut() else {
                return;
            };
            let cover = media_cover_url(cover_path);
            let title_trimmed = title.trim();
            let album_trimmed = album.trim();
            let artist_trimmed = artist.trim();
            let key = CachedMetadata {
                track_id,
                title: title_trimmed.to_string(),
                artist: artist_trimmed.to_string(),
                album: album_trimmed.to_string(),
                cover_url: cover.clone(),
                duration_ms,
            };
            if self.last_metadata.as_ref() == Some(&key) {
                return;
            }
            let metadata = MediaMetadata {
                title: (!title_trimmed.is_empty()).then_some(title_trimmed),
                album: (!album_trimmed.is_empty()).then_some(album_trimmed),
                artist: (!artist_trimmed.is_empty()).then_some(artist_trimmed),
                cover_url: cover.as_deref(),
                duration: (duration_ms > 0).then(|| Duration::from_millis(duration_ms)),
            };
            match controls.set_metadata(metadata) {
                Ok(()) => self.last_metadata = Some(key),
                Err(err) => log::warn!("[MediaControls] Failed to update metadata: {err:?}"),
            }
        }

        pub fn update_playback(&mut self, is_playing: bool, is_paused: bool, position_ms: u64) {
            let Some(controls) = self.controls.as_mut() else {
                return;
            };
            let progress = Some(MediaPosition(Duration::from_millis(position_ms)));
            let status = if is_playing {
                MediaPlayback::Playing { progress }
            } else if is_paused {
                MediaPlayback::Paused { progress }
            } else {
                self.last_metadata = None;
                MediaPlayback::Stopped
            };
            if let Err(err) = controls.set_playback(status) {
                log::warn!("[MediaControls] Failed to update playback state: {err:?}");
            }
        }
    }
}

#[cfg(not(target_os = "android"))]
pub use desktop::OsMediaControls;

#[cfg(target_os = "android")]
use ciacco_core::player::Player;
#[cfg(target_os = "android")]
use ciacco_core::{EventSink, PlayerSnapshot};
#[cfg(target_os = "android")]
use std::sync::Arc;

#[cfg(target_os = "android")]
pub struct OsMediaControls;

#[cfg(target_os = "android")]
impl OsMediaControls {
    pub fn try_new_with_hwnd(
        _player: Arc<Player>,
        _sink: Arc<dyn EventSink>,
        _hwnd: Option<usize>,
    ) -> Self {
        Self
    }

    pub fn is_active(&self) -> bool {
        false
    }

    pub fn update_from_snapshot(&mut self, _snapshot: &PlayerSnapshot, _cover_path: Option<&str>) {}
}

#[cfg(all(test, not(target_os = "android")))]
mod tests {
    use super::desktop::{map_media_event, media_cover_url};
    use super::*;
    use std::sync::Arc;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    use ciacco_core::audio::AudioEngine;
    use ciacco_core::db::Database;
    use ciacco_core::player::Player;
    use ciacco_core::settings::SettingsStore;
    use ciacco_core::{AppPaths, EventSink, NullEventSink, PlayerCommand, PlayerSnapshot};
    use souvlaki::{MediaControlEvent, MediaPosition, SeekDirection};

    fn headless_player() -> Arc<Player> {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("ciacco-mc-test-{nanos}"));
        let paths = AppPaths::from_root(&root, root.join("Playlists"));
        let sink: Arc<dyn EventSink> = Arc::new(NullEventSink);
        let db = Arc::new(
            Database::open_in_memory(paths.app_data.clone(), paths.playlists.clone())
                .expect("in-memory db"),
        );
        let settings = Arc::new(SettingsStore::load_or_default(&paths, Arc::clone(&sink)));
        let audio = Arc::new(AudioEngine::new_with_options(Arc::clone(&sink), false));
        let player = Arc::new(Player::new(audio, db, settings, sink, paths));
        let _ = std::fs::remove_dir_all(root);
        player
    }

    #[test]
    fn hwnd_zero_degrades_gracefully() {
        let player = headless_player();
        let sink: Arc<dyn EventSink> = Arc::new(NullEventSink);
        let mut mc_zero =
            OsMediaControls::try_new_with_hwnd(Arc::clone(&player), Arc::clone(&sink), Some(0));
        let mc_none = OsMediaControls::try_new_with_hwnd(player, sink, None);
        #[cfg(target_os = "windows")]
        {
            assert!(!mc_zero.is_active());
            assert!(!mc_none.is_active());
        }
        mc_zero.update_from_snapshot(&PlayerSnapshot::default(), None);
        let _ = mc_none.is_active();
    }

    #[test]
    fn media_events_map_to_player_commands_and_actions() {
        let player = headless_player();
        assert!(matches!(
            map_media_event(MediaControlEvent::Play, &player),
            Some((PlayerCommand::Resume, "play"))
        ));
        assert!(matches!(
            map_media_event(MediaControlEvent::Pause, &player),
            Some((PlayerCommand::Pause, "pause"))
        ));
        assert!(matches!(
            map_media_event(MediaControlEvent::Toggle, &player),
            Some((PlayerCommand::Toggle, "toggle"))
        ));
        assert!(matches!(
            map_media_event(MediaControlEvent::Stop, &player),
            Some((PlayerCommand::Stop, "stop"))
        ));
        assert!(matches!(
            map_media_event(MediaControlEvent::Next, &player),
            Some((PlayerCommand::Next, "next"))
        ));
        assert!(matches!(
            map_media_event(MediaControlEvent::Previous, &player),
            Some((PlayerCommand::Previous, "previous"))
        ));
        assert!(matches!(
            map_media_event(
                MediaControlEvent::SetPosition(MediaPosition(Duration::from_millis(12_345))),
                &player
            ),
            Some((
                PlayerCommand::Seek {
                    position_ms: 12_345
                },
                "seek"
            ))
        ));
        assert!(matches!(
            map_media_event(MediaControlEvent::SetVolume(0.5), &player),
            Some((PlayerCommand::SetVolume { volume }, "set_volume")) if (volume - 0.5).abs() < 1e-6
        ));
        assert!(matches!(
            map_media_event(
                MediaControlEvent::SeekBy(SeekDirection::Forward, Duration::from_secs(5)),
                &player
            ),
            Some((PlayerCommand::Seek { position_ms: 5_000 }, "seek"))
        ));
    }

    #[test]
    fn media_cover_url_formats_local_paths() {
        assert_eq!(media_cover_url(None), None);
        assert_eq!(media_cover_url(Some("   ")), None);
        assert_eq!(
            media_cover_url(Some("https://example.com/cover.jpg")).as_deref(),
            Some("https://example.com/cover.jpg")
        );
        #[cfg(target_os = "windows")]
        assert_eq!(
            media_cover_url(Some(r"C:\Music\cover.jpg")).as_deref(),
            Some(r"file://C:\Music\cover.jpg")
        );
    }
}
