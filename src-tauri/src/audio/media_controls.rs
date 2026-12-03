//! Native OS media controls integration via `souvlaki` (Windows SMTC / Linux MPRIS / macOS).
//!
//! Gracefully degrades with a warning log when running headless or when no platform
//! window handle is available — never panics.

use std::ffi::c_void;
use std::panic::{self, AssertUnwindSafe};
use std::sync::mpsc::Sender;
use std::time::Duration;

use souvlaki::{
    MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig,
};

use crate::models::Track;

/// Media control events forwarded to the audio engine.
#[derive(Debug, Clone)]
pub enum MediaEvent {
    Play,
    Pause,
    Toggle,
    Stop,
    Next,
    Previous,
    Seek(u64),
    SetVolume(f32),
}

/// Safe wrapper around `souvlaki::MediaControls`.
pub struct OsMediaControls {
    controls: Option<MediaControls>,
}

impl OsMediaControls {
    /// Attempts to initialize OS media controls without a platform window handle.
    /// Never panics; degrades gracefully with a warning log when unavailable.
    pub fn try_new(event_tx: Sender<MediaEvent>) -> Self {
        Self::try_new_with_hwnd(event_tx, None)
    }

    /// Attempts to initialize OS media controls with an optional native window handle (`HWND` on Windows).
    /// Never panics; degrades gracefully if headless or platform handle is unavailable.
    pub fn try_new_with_hwnd(event_tx: Sender<MediaEvent>, hwnd: Option<*mut c_void>) -> Self {
        #[cfg(target_os = "windows")]
        if hwnd.is_none() {
            log::warn!(
                "[MediaControls] Windows SMTC requires a valid HWND; degrading gracefully without OS media controls"
            );
            return Self { controls: None };
        }

        let config = PlatformConfig {
            dbus_name: "dopamine",
            display_name: "Dopamine",
            hwnd,
        };

        // Defense-in-depth: guard against any platform panic inside souvlaki initialization.
        let init_result = panic::catch_unwind(AssertUnwindSafe(|| MediaControls::new(config)));

        let mut controls = match init_result {
            Ok(Ok(c)) => c,
            Ok(Err(err)) => {
                log::warn!(
                    "[MediaControls] OS media controls unavailable (degrading gracefully): {:?}",
                    err
                );
                return Self { controls: None };
            }
            Err(_) => {
                log::warn!(
                    "[MediaControls] OS media controls initialization panicked; degrading gracefully"
                );
                return Self { controls: None };
            }
        };

        if let Err(err) = controls.attach(move |event: MediaControlEvent| match event {
            MediaControlEvent::Play => {
                let _ = event_tx.send(MediaEvent::Play);
            }
            MediaControlEvent::Pause => {
                let _ = event_tx.send(MediaEvent::Pause);
            }
            MediaControlEvent::Toggle => {
                let _ = event_tx.send(MediaEvent::Toggle);
            }
            MediaControlEvent::Stop => {
                let _ = event_tx.send(MediaEvent::Stop);
            }
            MediaControlEvent::Next => {
                let _ = event_tx.send(MediaEvent::Next);
            }
            MediaControlEvent::Previous => {
                let _ = event_tx.send(MediaEvent::Previous);
            }
            MediaControlEvent::SetPosition(pos) => {
                let _ = event_tx.send(MediaEvent::Seek(pos.0.as_millis() as u64));
            }
            MediaControlEvent::SetVolume(vol) => {
                let _ = event_tx.send(MediaEvent::SetVolume(vol as f32));
            }
            _ => {}
        }) {
            log::warn!("[MediaControls] Failed to attach event handler: {:?}", err);
            return Self { controls: None };
        }

        log::info!("[MediaControls] Native OS media controls initialized");
        Self {
            controls: Some(controls),
        }
    }

    pub fn is_active(&self) -> bool {
        self.controls.is_some()
    }

    pub fn update_metadata(&mut self, track: &Track) {
        let Some(controls) = self.controls.as_mut() else {
            return;
        };

        let artist = if track.artists.is_empty() {
            None
        } else {
            Some(track.artists.join(", "))
        };
        let album = if track.album_title.is_empty() {
            None
        } else {
            Some(track.album_title.as_str())
        };
        let duration = if track.duration_ms > 0 {
            Some(Duration::from_millis(track.duration_ms))
        } else {
            None
        };
        let title = if track.title.is_empty() {
            track.file_name.as_str()
        } else {
            track.title.as_str()
        };

        let metadata = MediaMetadata {
            title: Some(title),
            album,
            artist: artist.as_deref(),
            cover_url: track.artwork_id.as_deref(),
            duration,
        };

        if let Err(err) = controls.set_metadata(metadata) {
            log::warn!("[MediaControls] Failed to update metadata: {:?}", err);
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
            MediaPlayback::Stopped
        };

        if let Err(err) = controls.set_playback(status) {
            log::warn!("[MediaControls] Failed to update playback state: {:?}", err);
        }
    }
}
