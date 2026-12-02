//! Native audio playback engine module (owned by `audio-engine` worker).
//!
//! Uses `symphonia` for decoding, `cpal` for audio output, `rustfft` for live
//! spectrum analysis, and `souvlaki` for Windows SMTC / Linux MPRIS media controls.

use std::sync::{Arc, Mutex};

use thiserror::Error;

use crate::models::{PlaybackState, Track, VisualizerData};

#[derive(Debug, Error)]
pub enum AudioError {
    #[error("Audio engine error: {0}")]
    Message(String),
}

pub type AudioResult<T> = Result<T, AudioError>;

/// Stubbed native audio engine holding playback state and FFT visualizer bins.
pub struct AudioEngine {
    state: Arc<Mutex<PlaybackState>>,
}

impl AudioEngine {
    pub fn new() -> Self {
        Self {
            state: Arc::new(Mutex::new(PlaybackState::default())),
        }
    }

    /// Initializes OS media controls (Windows SMTC / Linux MPRIS via `souvlaki`).
    pub fn init_media_controls(&self) -> AudioResult<()> {
        log::info!("[AudioEngine] SMTC/MPRIS hook stub initialized");
        Ok(())
    }

    pub fn play(&self, track: Track) -> AudioResult<PlaybackState> {
        let mut guard = self
            .state
            .lock()
            .map_err(|_| AudioError::Message("Playback state lock poisoned".into()))?;
        guard.duration_ms = track.duration_ms;
        guard.position_ms = 0;
        guard.current_track = Some(track);
        guard.is_playing = true;
        guard.is_paused = false;
        Ok(guard.clone())
    }

    pub fn pause(&self) -> AudioResult<PlaybackState> {
        let mut guard = self
            .state
            .lock()
            .map_err(|_| AudioError::Message("Playback state lock poisoned".into()))?;
        guard.is_playing = false;
        guard.is_paused = true;
        Ok(guard.clone())
    }

    pub fn resume(&self) -> AudioResult<PlaybackState> {
        let mut guard = self
            .state
            .lock()
            .map_err(|_| AudioError::Message("Playback state lock poisoned".into()))?;
        if guard.current_track.is_some() {
            guard.is_playing = true;
            guard.is_paused = false;
        }
        Ok(guard.clone())
    }

    pub fn stop(&self) -> AudioResult<PlaybackState> {
        let mut guard = self
            .state
            .lock()
            .map_err(|_| AudioError::Message("Playback state lock poisoned".into()))?;
        guard.is_playing = false;
        guard.is_paused = false;
        guard.position_ms = 0;
        Ok(guard.clone())
    }

    pub fn seek(&self, position_ms: u64) -> AudioResult<PlaybackState> {
        let mut guard = self
            .state
            .lock()
            .map_err(|_| AudioError::Message("Playback state lock poisoned".into()))?;
        guard.position_ms = position_ms.min(guard.duration_ms);
        Ok(guard.clone())
    }

    pub fn set_volume(&self, volume: f32) -> AudioResult<PlaybackState> {
        let mut guard = self
            .state
            .lock()
            .map_err(|_| AudioError::Message("Playback state lock poisoned".into()))?;
        guard.volume = volume.clamp(0.0, 1.0);
        Ok(guard.clone())
    }

    pub fn preload_next(&self, _path: Option<String>) -> AudioResult<()> {
        Ok(())
    }

    pub fn get_state(&self) -> AudioResult<PlaybackState> {
        let guard = self
            .state
            .lock()
            .map_err(|_| AudioError::Message("Playback state lock poisoned".into()))?;
        Ok(guard.clone())
    }

    pub fn get_fft_bins(&self, bin_count: usize) -> VisualizerData {
        VisualizerData {
            bins: vec![0.0; bin_count.max(1)],
            rms: 0.0,
        }
    }
}

impl Default for AudioEngine {
    fn default() -> Self {
        Self::new()
    }
}
