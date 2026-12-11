//! Native audio playback engine module (owned by `audio-engine` worker).
//!
//! Uses `symphonia` for decoding (FLAC, MP3, OGG/Vorbis, WAV, M4A/AAC/ALAC),
//! `cpal` for cross-platform audio output,
//! and `souvlaki` for Windows SMTC / Linux MPRIS media controls.

pub mod decoder;
pub mod eq;
pub mod media_controls;
pub mod resampler;
pub mod ring_buffer;

use std::f32::consts::FRAC_PI_2;
use std::path::Path;
use std::sync::atomic::{fence, AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample, Stream, StreamConfig};
use thiserror::Error;

use crate::models::{
    EqSettings, FilterKind, ParametricFilter, PlaybackProgress, PlaybackState, ReplayGainMode,
    Track,
};

use decoder::SymphoniaDecoder;
use eq::{normalize_eq_settings, soft_clip, TenBandEq, EQ_BAND_COUNT, MAX_AUTOEQ_FILTERS};
use media_controls::{MediaEvent, OsMediaControls};
use resampler::Resampler;
use ring_buffer::PcmRingBuffer;

// ~2.7 s of stereo 48 kHz: rides out UI/GC stalls on phones without skewing position (counted at playback).
const PCM_RING_CAPACITY: usize = 262_144;
const DEFAULT_SAMPLE_RATE: u32 = 48_000;
const DEFAULT_CHANNELS: usize = 2;
const DEFAULT_VOLUME: f32 = 0.75;

/// Sanitizes and clamps master volume to `[0.0, 1.0]`, replacing `NaN` with the safe default (`0.75`).
#[inline]
pub fn sanitize_volume(volume: f32) -> f32 {
    if volume.is_nan() {
        DEFAULT_VOLUME
    } else {
        volume.clamp(0.0, 1.0)
    }
}

#[derive(Debug, Error)]
pub enum AudioError {
    #[error("Audio engine error: {0}")]
    Message(String),
}

pub type AudioResult<T> = Result<T, AudioError>;

/// ReplayGain tags of the track being pumped. Gains are applied per source track, so an
/// equal-power crossfade fades each side with its own normalization.
#[derive(Clone, Copy, Default)]
struct ReplayGainValues {
    track_gain: Option<f64>,
    track_peak: Option<f64>,
    album_gain: Option<f64>,
    album_peak: Option<f64>,
}

impl ReplayGainValues {
    fn from_track(track: &Track) -> Self {
        Self {
            track_gain: track.replay_gain_track_gain,
            track_peak: track.replay_gain_track_peak,
            album_gain: track.replay_gain_album_gain,
            album_peak: track.replay_gain_album_peak,
        }
    }

    fn linear_gain(self, mode: ReplayGainMode) -> f32 {
        let (gain, peak) = match mode {
            ReplayGainMode::Off => return 1.0,
            ReplayGainMode::Track => (
                self.track_gain.or(self.album_gain),
                self.track_peak.or(self.album_peak),
            ),
            ReplayGainMode::Album => (
                self.album_gain.or(self.track_gain),
                self.album_peak.or(self.track_peak),
            ),
        };
        let Some(db) = gain.filter(|db| db.is_finite()) else {
            return 1.0;
        };
        let mut linear = 10f64.powf(db.clamp(-24.0, 24.0) / 20.0) as f32;
        // Peak limiting keeps the callback's hard clamp from distorting; without a peak
        // tag, positive boosts are capped so untagged loud tracks cannot clip.
        let peak_limit = peak
            .filter(|peak| peak.is_finite() && *peak > 0.0)
            .map(|peak| 1.0 / peak as f32)
            .unwrap_or(1.0);
        linear = linear.min(peak_limit);
        if linear.is_finite() {
            linear.max(0.0)
        } else {
            1.0
        }
    }
}

#[inline]
fn apply_gain(samples: &mut [f32], gain: f32) {
    if (gain - 1.0).abs() > f32::EPSILON {
        for sample in samples {
            *sample *= gain;
        }
    }
}

/// Ratio that converts samples gained for `from` into samples gained for `to`.
fn gain_ratio(values: ReplayGainValues, from: ReplayGainMode, to: ReplayGainMode) -> f32 {
    let old = values.linear_gain(from);
    let new = values.linear_gain(to);
    if old.is_finite() && old > 0.0 && new.is_finite() {
        (new / old).max(0.0)
    } else {
        1.0
    }
}

struct SharedEqConfig {
    enabled: bool,
    bands: [f32; EQ_BAND_COUNT],
    auto_enabled: bool,
    filter_count: usize,
    filters: [ParametricFilter; MAX_AUTOEQ_FILTERS],
    preamp_db: f32,
    bass_gain_db: f32,
    bass_frequency_hz: f32,
    balance: f32,
    loudness: bool,
}

/// Lock-free shared state accessed by the real-time `cpal` callback and the engine.
struct SharedAudio {
    pcm_ring: PcmRingBuffer,
    is_playing: AtomicBool,
    is_muted: AtomicBool,
    volume_bits: AtomicU32,
    output_sample_rate: AtomicU32,
    output_channels: AtomicUsize,
    stream_active: AtomicBool,
    played_frames: AtomicU64,
    gapless_boundary_frames: AtomicU64,
    gapless_next_start_frames: AtomicU64,
    track_transition_count: AtomicU64,
    eq_enabled: AtomicBool,
    eq_bands_bits: [AtomicU32; EQ_BAND_COUNT],
    eq_auto_enabled: AtomicBool,
    eq_auto_count: AtomicU32,
    /// `[kind, frequency, gain_db, q]` per AutoEQ filter slot.
    eq_auto_filters: [[AtomicU32; 4]; MAX_AUTOEQ_FILTERS],
    eq_preamp_bits: AtomicU32,
    eq_bass_gain_bits: AtomicU32,
    eq_bass_frequency_bits: AtomicU32,
    eq_balance_bits: AtomicU32,
    eq_loudness: AtomicBool,
    eq_generation: AtomicU64,
    eq_reset_generation: AtomicU64,
    crossfade_seconds: AtomicU32,
    replay_gain_mode: AtomicU32,
    /// Smoothed post-gain RMS (f32 bits): written by the audio callback, read by the UI poll.
    level_bits: AtomicU32,
    level_low_bits: AtomicU32,
    level_mid_bits: AtomicU32,
    level_high_bits: AtomicU32,
    stereo_pan_bits: AtomicU32,
    /// Single-pole filter state for the 3-band splitter, kept across audio callbacks.
    band_lp_low_bits: AtomicU32,
    band_lp_mid_bits: AtomicU32,
}

impl SharedAudio {
    fn new() -> Self {
        Self {
            pcm_ring: PcmRingBuffer::new(PCM_RING_CAPACITY),
            is_playing: AtomicBool::new(false),
            is_muted: AtomicBool::new(false),
            volume_bits: AtomicU32::new(DEFAULT_VOLUME.to_bits()),
            output_sample_rate: AtomicU32::new(DEFAULT_SAMPLE_RATE),
            output_channels: AtomicUsize::new(DEFAULT_CHANNELS),
            stream_active: AtomicBool::new(false),
            played_frames: AtomicU64::new(0),
            gapless_boundary_frames: AtomicU64::new(u64::MAX),
            gapless_next_start_frames: AtomicU64::new(0),
            track_transition_count: AtomicU64::new(0),
            eq_enabled: AtomicBool::new(false),
            eq_bands_bits: std::array::from_fn(|_| AtomicU32::new(0.0_f32.to_bits())),
            eq_auto_enabled: AtomicBool::new(false),
            eq_auto_count: AtomicU32::new(0),
            eq_auto_filters: std::array::from_fn(|_| std::array::from_fn(|_| AtomicU32::new(0))),
            eq_preamp_bits: AtomicU32::new(0.0_f32.to_bits()),
            eq_bass_gain_bits: AtomicU32::new(0.0_f32.to_bits()),
            eq_bass_frequency_bits: AtomicU32::new(105.0_f32.to_bits()),
            eq_balance_bits: AtomicU32::new(0.0_f32.to_bits()),
            eq_loudness: AtomicBool::new(true),
            eq_generation: AtomicU64::new(0),
            eq_reset_generation: AtomicU64::new(0),
            crossfade_seconds: AtomicU32::new(0),
            replay_gain_mode: AtomicU32::new(ReplayGainMode::Off as u32),
            level_bits: AtomicU32::new(0.0_f32.to_bits()),
            level_low_bits: AtomicU32::new(0.0_f32.to_bits()),
            level_mid_bits: AtomicU32::new(0.0_f32.to_bits()),
            level_high_bits: AtomicU32::new(0.0_f32.to_bits()),
            stereo_pan_bits: AtomicU32::new(0.0_f32.to_bits()),
            band_lp_low_bits: AtomicU32::new(0.0_f32.to_bits()),
            band_lp_mid_bits: AtomicU32::new(0.0_f32.to_bits()),
        }
    }

    fn load_unit(slot: &AtomicU32) -> f32 {
        let raw = f32::from_bits(slot.load(Ordering::Relaxed));
        if raw.is_finite() {
            raw.clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    fn load_signed(slot: &AtomicU32) -> f32 {
        let raw = f32::from_bits(slot.load(Ordering::Relaxed));
        if raw.is_finite() {
            raw.clamp(-1.0, 1.0)
        } else {
            0.0
        }
    }

    fn level(&self) -> f32 {
        Self::load_unit(&self.level_bits)
    }

    fn stereo_pan(&self) -> f32 {
        Self::load_signed(&self.stereo_pan_bits)
    }

    fn band_levels(&self) -> (f32, f32, f32) {
        (
            Self::load_unit(&self.level_low_bits),
            Self::load_unit(&self.level_mid_bits),
            Self::load_unit(&self.level_high_bits),
        )
    }

    fn set_volume(&self, volume: f32) {
        let clamped = sanitize_volume(volume);
        self.volume_bits.store(clamped.to_bits(), Ordering::Release);
    }

    fn replay_gain_mode(&self) -> ReplayGainMode {
        match self.replay_gain_mode.load(Ordering::Acquire) {
            1 => ReplayGainMode::Track,
            2 => ReplayGainMode::Album,
            _ => ReplayGainMode::Off,
        }
    }

    /// Publishes a complete DSP snapshot. `eq_generation` is a seqlock: odd while the
    /// engine is writing, even when the callback may copy the whole snapshot. A torn
    /// read is discarded and retried on the next callback.
    fn apply_equalizer(&self, eq: &EqSettings) {
        self.eq_generation.fetch_add(1, Ordering::AcqRel);
        for (slot, &gain) in self.eq_bands_bits.iter().zip(eq.bands.iter()) {
            slot.store(gain.to_bits(), Ordering::Relaxed);
        }
        self.eq_enabled.store(eq.enabled, Ordering::Relaxed);

        let profile = eq.auto_eq.as_ref().filter(|_| eq.auto_eq_enabled);
        let filters = profile.map(|p| p.filters.as_slice()).unwrap_or(&[]);
        let count = filters.len().min(MAX_AUTOEQ_FILTERS);
        for (i, filter) in filters.iter().take(count).enumerate() {
            let kind = match filter.kind {
                FilterKind::Peak => 0,
                FilterKind::LowShelf => 1,
                FilterKind::HighShelf => 2,
            };
            let slots = &self.eq_auto_filters[i];
            slots[0].store(kind, Ordering::Relaxed);
            slots[1].store(filter.frequency.to_bits(), Ordering::Relaxed);
            slots[2].store(filter.gain_db.to_bits(), Ordering::Relaxed);
            slots[3].store(filter.q.to_bits(), Ordering::Relaxed);
        }
        self.eq_auto_count.store(count as u32, Ordering::Relaxed);
        self.eq_auto_enabled
            .store(profile.is_some() && count > 0, Ordering::Relaxed);
        self.eq_preamp_bits.store(
            profile.map(|p| p.preamp_db).unwrap_or(0.0).to_bits(),
            Ordering::Relaxed,
        );
        self.eq_bass_gain_bits
            .store(eq.bass_gain_db.to_bits(), Ordering::Relaxed);
        self.eq_bass_frequency_bits
            .store(eq.bass_frequency_hz.to_bits(), Ordering::Relaxed);
        self.eq_balance_bits
            .store(eq.balance.to_bits(), Ordering::Relaxed);
        self.eq_loudness.store(eq.loudness, Ordering::Relaxed);
        self.eq_generation.fetch_add(1, Ordering::Release);
    }

    fn load_eq_config(&self) -> SharedEqConfig {
        let filter_count =
            (self.eq_auto_count.load(Ordering::Relaxed) as usize).min(MAX_AUTOEQ_FILTERS);
        let mut filters: [ParametricFilter; MAX_AUTOEQ_FILTERS] =
            std::array::from_fn(|_| ParametricFilter::default());
        for (i, filter) in filters.iter_mut().take(filter_count).enumerate() {
            let slots = &self.eq_auto_filters[i];
            filter.kind = match slots[0].load(Ordering::Relaxed) {
                1 => FilterKind::LowShelf,
                2 => FilterKind::HighShelf,
                _ => FilterKind::Peak,
            };
            filter.frequency = f32::from_bits(slots[1].load(Ordering::Relaxed));
            filter.gain_db = f32::from_bits(slots[2].load(Ordering::Relaxed));
            filter.q = f32::from_bits(slots[3].load(Ordering::Relaxed));
        }
        SharedEqConfig {
            enabled: self.eq_enabled.load(Ordering::Relaxed),
            bands: std::array::from_fn(|i| {
                f32::from_bits(self.eq_bands_bits[i].load(Ordering::Relaxed))
            }),
            auto_enabled: self.eq_auto_enabled.load(Ordering::Relaxed),
            filter_count,
            filters,
            preamp_db: f32::from_bits(self.eq_preamp_bits.load(Ordering::Relaxed)),
            bass_gain_db: f32::from_bits(self.eq_bass_gain_bits.load(Ordering::Relaxed)),
            bass_frequency_hz: f32::from_bits(self.eq_bass_frequency_bits.load(Ordering::Relaxed)),
            balance: f32::from_bits(self.eq_balance_bits.load(Ordering::Relaxed)),
            loudness: self.eq_loudness.load(Ordering::Relaxed),
        }
    }

    fn position_ms(&self) -> u64 {
        let frames = self.played_frames.load(Ordering::Acquire);
        let rate = self.output_sample_rate.load(Ordering::Acquire).max(1) as u64;
        frames.saturating_mul(1000) / rate
    }
}

/// Clones the stored playback state, overriding the position with the live engine
/// position while audio is actually playing.
fn live_state(state: &Mutex<PlaybackState>, shared: &SharedAudio) -> AudioResult<PlaybackState> {
    let mut snapshot = state
        .lock()
        .map_err(|_| AudioError::Message("Playback state lock poisoned".into()))?
        .clone();

    if snapshot.is_playing && shared.stream_active.load(Ordering::Acquire) {
        let live_pos = shared.position_ms();
        snapshot.position_ms = if snapshot.duration_ms > 0 {
            live_pos.min(snapshot.duration_ms)
        } else {
            live_pos
        };
    }

    if snapshot.is_playing {
        snapshot.level = shared.level();
        let (low, mid, high) = shared.band_levels();
        snapshot.level_low = low;
        snapshot.level_mid = mid;
        snapshot.level_high = high;
        snapshot.stereo_pan = shared.stereo_pan();
    } else {
        snapshot.level = 0.0;
        snapshot.level_low = 0.0;
        snapshot.level_mid = 0.0;
        snapshot.level_high = 0.0;
        snapshot.stereo_pan = 0.0;
    }

    Ok(snapshot)
}

enum EngineCommand {
    Play {
        track: Track,
        reply: Sender<AudioResult<PlaybackState>>,
    },
    Pause {
        reply: Sender<AudioResult<PlaybackState>>,
    },
    Resume {
        reply: Sender<AudioResult<PlaybackState>>,
    },
    Stop {
        reply: Sender<AudioResult<PlaybackState>>,
    },
    Seek {
        position_ms: u64,
        reply: Sender<AudioResult<PlaybackState>>,
    },
    SetVolume {
        volume: f32,
        reply: Sender<AudioResult<PlaybackState>>,
    },
    PreloadNext {
        track: Option<Track>,
        reply: Sender<AudioResult<()>>,
    },
    SetOutputDevice {
        /// Device name to open; `None` follows the system default.
        device: Option<String>,
        reply: Sender<AudioResult<()>>,
    },
    /// Sent by the watchdog thread only when the system default endpoint changed.
    DeviceWatch {
        default_name: Option<String>,
    },
    InitMediaControls {
        /// Native window handle (`HWND` on Windows) as an integer so the command stays `Send`.
        hwnd: Option<usize>,
        reply: Sender<AudioResult<()>>,
    },
    Shutdown,
}

/// Native Rust audio playback engine with dedicated decoder/output thread,
/// lock-free ring buffers and OS media controls.
pub struct AudioEngine {
    state: Arc<Mutex<PlaybackState>>,
    shared: Arc<SharedAudio>,
    eq_settings: Mutex<EqSettings>,
    cmd_tx: Sender<EngineCommand>,
    worker: Mutex<Option<JoinHandle<()>>>,
    watchdog_stop: Sender<()>,
    watchdog: Mutex<Option<JoinHandle<()>>>,
}

impl AudioEngine {
    pub fn new() -> Self {
        let state = Arc::new(Mutex::new(PlaybackState::default()));
        let shared = Arc::new(SharedAudio::new());
        let (cmd_tx, cmd_rx) = mpsc::channel::<EngineCommand>();

        let worker_state = Arc::clone(&state);
        let worker_shared = Arc::clone(&shared);

        let handle = thread::Builder::new()
            .name("ciacco-audio-engine".to_string())
            .spawn(move || {
                run_audio_worker(cmd_rx, worker_state, worker_shared);
            })
            .expect("failed to spawn Ciacco audio engine thread");

        // Endpoint enumeration can take seconds (WASAPI queries every device), so it runs
        // here and never on the audio worker thread, which must keep pumping samples.
        let (watchdog_stop, watchdog_stop_rx) = mpsc::channel::<()>();
        let watchdog_cmd_tx = cmd_tx.clone();
        let watchdog = thread::Builder::new()
            .name("ciacco-audio-watchdog".to_string())
            .spawn(move || run_output_device_watchdog(watchdog_cmd_tx, watchdog_stop_rx))
            .expect("failed to spawn Ciacco audio watchdog thread");

        Self {
            state,
            shared,
            eq_settings: Mutex::new(EqSettings::default()),
            cmd_tx,
            worker: Mutex::new(Some(handle)),
            watchdog_stop,
            watchdog: Mutex::new(Some(watchdog)),
        }
    }

    /// Sanitizes the whole DSP chain (manual bands, AutoEQ, Bass Tuner, balance)
    /// and publishes it lock-free to the real-time audio callback.
    pub fn set_equalizer(&self, mut eq: EqSettings) {
        normalize_eq_settings(&mut eq);
        if let Ok(mut guard) = self.eq_settings.lock() {
            self.shared.apply_equalizer(&eq);
            *guard = eq;
        }
    }

    /// Returns the currently active equalizer settings.
    pub fn get_equalizer(&self) -> EqSettings {
        self.eq_settings
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    /// Configures smooth crossfade duration in seconds (`0..=10`).
    /// Setting `0` preserves exact gapless playback.
    pub fn set_crossfade(&self, seconds: u32) {
        self.shared
            .crossfade_seconds
            .store(seconds.min(10), Ordering::Release);
    }

    /// Applies ReplayGain to the current track. The worker rescales queued ring audio on
    /// its next tick, so the change is audible immediately instead of after the ring drains.
    pub fn set_replay_gain_mode(&self, mode: ReplayGainMode) {
        self.shared
            .replay_gain_mode
            .store(mode as u32, Ordering::Release);
    }

    fn send_command(&self, cmd: EngineCommand) -> AudioResult<()> {
        self.cmd_tx
            .send(cmd)
            .map_err(|_| AudioError::Message("Audio worker thread is no longer running".into()))
    }

    /// Sends one command with a reply channel and waits for the worker's response.
    fn request<T>(
        &self,
        make: impl FnOnce(Sender<AudioResult<T>>) -> EngineCommand,
    ) -> AudioResult<T> {
        let (reply_tx, reply_rx) = mpsc::channel();
        self.send_command(make(reply_tx))?;
        reply_rx
            .recv()
            .map_err(|_| AudioError::Message("Audio worker failed to reply".into()))?
    }

    /// Initializes OS media controls (Windows SMTC / Linux MPRIS via `souvlaki`).
    /// Never panics; degrades gracefully if headless or unavailable.
    pub fn init_media_controls(&self, hwnd: Option<usize>) -> AudioResult<()> {
        self.request(|reply| EngineCommand::InitMediaControls { hwnd, reply })
    }

    pub fn play(&self, track: Track) -> AudioResult<PlaybackState> {
        self.request(|reply| EngineCommand::Play { track, reply })
    }

    pub fn pause(&self) -> AudioResult<PlaybackState> {
        self.request(|reply| EngineCommand::Pause { reply })
    }

    pub fn resume(&self) -> AudioResult<PlaybackState> {
        self.request(|reply| EngineCommand::Resume { reply })
    }

    pub fn stop(&self) -> AudioResult<PlaybackState> {
        self.request(|reply| EngineCommand::Stop { reply })
    }

    pub fn seek(&self, position_ms: u64) -> AudioResult<PlaybackState> {
        self.request(|reply| EngineCommand::Seek { position_ms, reply })
    }

    pub fn set_volume(&self, volume: f32) -> AudioResult<PlaybackState> {
        let volume = sanitize_volume(volume);
        self.request(|reply| EngineCommand::SetVolume { volume, reply })
    }

    pub fn preload_next(&self, track: Option<Track>) -> AudioResult<()> {
        self.request(|reply| EngineCommand::PreloadNext { track, reply })
    }

    /// Opens the given output device (by name) or the system default when `None`.
    pub fn set_output_device(&self, device: Option<String>) -> AudioResult<()> {
        self.request(|reply| EngineCommand::SetOutputDevice { device, reply })
    }

    pub fn get_state(&self) -> AudioResult<PlaybackState> {
        live_state(&self.state, &self.shared)
    }

    /// Lightweight progress snapshot for the 250 ms UI poll (no `Track` clone).
    pub fn get_progress(&self) -> AudioResult<PlaybackProgress> {
        let snapshot = self
            .state
            .lock()
            .map_err(|_| AudioError::Message("Playback state lock poisoned".into()))?;
        let is_playing = snapshot.is_playing;
        let position_ms = if is_playing && self.shared.stream_active.load(Ordering::Acquire) {
            let live = self.shared.position_ms();
            if snapshot.duration_ms > 0 {
                live.min(snapshot.duration_ms)
            } else {
                live
            }
        } else {
            snapshot.position_ms
        };
        let (level_low, level_mid, level_high) = if is_playing {
            self.shared.band_levels()
        } else {
            (0.0, 0.0, 0.0)
        };
        Ok(PlaybackProgress {
            is_playing,
            is_paused: snapshot.is_paused,
            track_id: snapshot.current_track.as_ref().map(|t| t.id),
            position_ms,
            duration_ms: snapshot.duration_ms,
            level: if is_playing { self.shared.level() } else { 0.0 },
            level_low,
            level_mid,
            level_high,
            stereo_pan: if is_playing {
                self.shared.stereo_pan()
            } else {
                0.0
            },
        })
    }
}

impl Default for AudioEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for AudioEngine {
    fn drop(&mut self) {
        let _ = self.watchdog_stop.send(());
        if let Ok(mut guard) = self.watchdog.lock() {
            if let Some(handle) = guard.take() {
                let _ = handle.join();
            }
        }
        let _ = self.cmd_tx.send(EngineCommand::Shutdown);
        if let Ok(mut guard) = self.worker.lock() {
            if let Some(handle) = guard.take() {
                let _ = handle.join();
            }
        }
    }
}

// --- Audio Output Stream (cpal) ---

/// Names of the available output devices, as `cpal` reports them.
pub fn list_output_devices() -> Vec<String> {
    let host = cpal::default_host();
    match host.output_devices() {
        Ok(devices) => {
            let mut names = Vec::new();
            for name in devices.filter_map(|d| d.name().ok()) {
                // WASAPI can expose duplicates (e.g. per-session endpoints); the name is
                // our only selector, so keep each one once.
                if !names.contains(&name) {
                    names.push(name);
                }
            }
            names
        }
        Err(err) => {
            log::warn!("[AudioEngine] Failed to enumerate output devices: {}", err);
            Vec::new()
        }
    }
}

/// Resolves `preferred` by name (falling back to the system default) and opens a
/// stream on it. Returns the stream, its format and the resolved device name.
fn open_output_stream(
    shared: Arc<SharedAudio>,
    preferred: Option<&str>,
) -> Option<(Stream, u32, usize, String)> {
    let host = cpal::default_host();
    let device = preferred
        .and_then(|name| {
            host.output_devices()
                .ok()?
                .find(|d| d.name().is_ok_and(|n| n == name))
        })
        .or_else(|| host.default_output_device());
    let device = match device {
        Some(d) => d,
        None => {
            log::warn!("[AudioEngine] No audio output device found");
            return None;
        }
    };
    let device_name = device.name().unwrap_or_default();

    let supported = match device.default_output_config() {
        Ok(cfg) => cfg,
        Err(err) => {
            log::warn!(
                "[AudioEngine] Failed to query default output config: {}",
                err
            );
            return None;
        }
    };

    let sample_format = supported.sample_format();
    let config: StreamConfig = supported.into();
    let sample_rate = config.sample_rate.0.max(1);
    let channels = (config.channels as usize).max(1);

    shared
        .output_sample_rate
        .store(sample_rate, Ordering::Release);
    shared.output_channels.store(channels, Ordering::Release);

    let stream_res = match sample_format {
        SampleFormat::F32 => build_stream::<f32>(&device, &config, Arc::clone(&shared), channels),
        SampleFormat::I16 => build_stream::<i16>(&device, &config, Arc::clone(&shared), channels),
        SampleFormat::U16 => build_stream::<u16>(&device, &config, Arc::clone(&shared), channels),
        other => {
            log::warn!(
                "[AudioEngine] Unsupported sample format {:?}, falling back to f32",
                other
            );
            build_stream::<f32>(&device, &config, Arc::clone(&shared), channels)
        }
    };

    match stream_res {
        Ok(stream) => {
            if let Err(err) = stream.play() {
                log::warn!("[AudioEngine] Failed to start cpal output stream: {}", err);
                return None;
            }
            shared.stream_active.store(true, Ordering::Release);
            log::info!(
                "[AudioEngine] Output stream started on '{}' ({} Hz, {} ch, {:?})",
                device_name,
                sample_rate,
                channels,
                sample_format
            );
            Some((stream, sample_rate, channels, device_name))
        }
        Err(err) => {
            log::warn!("[AudioEngine] Failed to build cpal output stream: {}", err);
            None
        }
    }
}

fn build_stream<T>(
    device: &cpal::Device,
    config: &StreamConfig,
    shared: Arc<SharedAudio>,
    channels: usize,
) -> Result<Stream, cpal::BuildStreamError>
where
    T: SizedSample + FromSample<f32>,
{
    let err_shared = Arc::clone(&shared);
    let err_fn = move |err: cpal::StreamError| {
        log::error!("[AudioEngine] cpal stream error: {}", err);
        // Every cpal 0.15 StreamError ends the stream's render loop, so always let the
        // worker reopen the device instead of leaving a dead stream marked active.
        err_shared.stream_active.store(false, Ordering::Release);
    };

    let sample_rate = config.sample_rate.0.max(1);
    let mut eq = TenBandEq::new(sample_rate);
    let mut eq_gen: u64 = 0;
    let mut eq_reset_gen: u64 = 0;

    device.build_output_stream(
        config,
        move |data: &mut [T], _: &cpal::OutputCallbackInfo| {
            fill_audio_callback(
                data,
                &shared,
                channels,
                &mut eq,
                &mut eq_gen,
                &mut eq_reset_gen,
            );
        },
        err_fn,
        None,
    )
}

/// Real-time audio callback hot path: ZERO heap allocations, ZERO mutex locks.
fn fill_audio_callback<T>(
    data: &mut [T],
    shared: &SharedAudio,
    channels: usize,
    eq: &mut TenBandEq,
    eq_gen: &mut u64,
    eq_reset_gen: &mut u64,
) where
    T: SizedSample + FromSample<f32>,
{
    let latest_reset_gen = shared.eq_reset_generation.load(Ordering::Acquire);
    if latest_reset_gen != *eq_reset_gen {
        eq.reset();
        *eq_reset_gen = latest_reset_gen;
    }

    if !shared.is_playing.load(Ordering::Acquire) {
        for sample in data.iter_mut() {
            *sample = T::EQUILIBRIUM;
        }
        return;
    }

    let latest_gen = shared.eq_generation.load(Ordering::Acquire);
    if latest_gen != *eq_gen && latest_gen.is_multiple_of(2) {
        let config = shared.load_eq_config();
        // Seqlock read side: without this load-load barrier, a weakly ordered
        // CPU (arm64) can let the payload loads above land after the
        // validating generation load and accept a torn snapshot.
        fence(Ordering::Acquire);
        if shared.eq_generation.load(Ordering::Acquire) == latest_gen {
            eq.set_enabled(config.enabled);
            eq.set_bands(&config.bands);
            eq.set_auto_enabled(config.auto_enabled);
            eq.set_auto_filters(&config.filters[..config.filter_count]);
            eq.set_preamp_db(config.preamp_db);
            eq.set_bass(config.bass_gain_db, config.bass_frequency_hz);
            eq.set_balance(config.balance);
            eq.set_loudness_enabled(config.loudness);
            *eq_gen = latest_gen;
        }
    }

    let volume = {
        let raw = f32::from_bits(shared.volume_bits.load(Ordering::Acquire));
        if raw.is_finite() {
            raw.clamp(0.0, 1.0)
        } else {
            0.0
        }
    };
    let muted = shared.is_muted.load(Ordering::Acquire);
    let gain = if muted { 0.0_f32 } else { volume };
    // Muting drives the slider to 0, whose loudness target is the maximum boost.
    // Freeze the shelves while muted so unmuting resumes the previous tint
    // instead of ramping 12 dB down over audible buffers.
    if !muted {
        eq.set_loudness_volume(volume);
    }

    let ch = channels.max(1);
    let max_chunk = (512 / ch).max(1) * ch;
    let mut scratch = [0.0_f32; 512];
    let mut total_frames_popped = 0u64;
    let mut sum_sq = 0.0_f32;
    let mut sum_low_sq = 0.0_f32;
    let mut sum_mid_sq = 0.0_f32;
    let mut sum_high_sq = 0.0_f32;
    let mut sum_left_sq = 0.0_f32;
    let mut sum_right_sq = 0.0_f32;
    let rate = shared.output_sample_rate.load(Ordering::Relaxed).max(8000) as f32;
    let a_low = 1.0 - (-2.0 * std::f32::consts::PI * 165.0 / rate).exp();
    let a_mid = 1.0 - (-2.0 * std::f32::consts::PI * 2500.0 / rate).exp();
    let mut lp_low = {
        let v = f32::from_bits(shared.band_lp_low_bits.load(Ordering::Relaxed));
        if v.is_finite() {
            v
        } else {
            0.0
        }
    };
    let mut lp_mid = {
        let v = f32::from_bits(shared.band_lp_mid_bits.load(Ordering::Relaxed));
        if v.is_finite() {
            v
        } else {
            0.0
        }
    };

    for out_chunk in data.chunks_mut(max_chunk) {
        let len = out_chunk.len();
        let popped = shared.pcm_ring.pop_slice(&mut scratch[..len], ch);
        let frames_popped = popped / ch;
        total_frames_popped += frames_popped as u64;

        if frames_popped > 0 {
            // Linear output: EQ boosts keep their headroom, and the limiter runs
            // after the master volume so attenuation can absorb them.
            eq.process_interleaved_linear(&mut scratch[..frames_popped * ch], ch);
        }

        for f in 0..frames_popped {
            let base = f * ch;
            let mut frame_sum = 0.0_f32;
            let mut left_s = 0.0_f32;
            let mut right_s = 0.0_f32;
            for c in 0..ch {
                let raw = scratch[base + c];
                let s = if raw.is_finite() {
                    soft_clip(raw as f64 * gain as f64)
                } else {
                    0.0
                };
                if c == 0 {
                    left_s = s;
                } else if c == 1 {
                    right_s = s;
                }
                sum_sq += s * s;
                frame_sum += s;
                out_chunk[base + c] = T::from_sample(s);
            }
            let mono = frame_sum / (ch as f32);
            lp_low += a_low * (mono - lp_low);
            lp_mid += a_mid * (mono - lp_mid);
            let low = lp_low;
            let mid = lp_mid - lp_low;
            let high = mono - lp_mid;
            sum_low_sq += low * low;
            sum_mid_sq += mid * mid;
            sum_high_sq += high * high;
            if ch >= 2 {
                // Subtract mono bass so pan reflects stereo mid/high placement.
                let ml = left_s - lp_low;
                let mr = right_s - lp_low;
                sum_left_sq += ml * ml;
                sum_right_sq += mr * mr;
            }
        }

        // Fill any underrun tail with silence.
        for sample in &mut out_chunk[frames_popped * ch..] {
            *sample = T::EQUILIBRIUM;
        }
    }

    // Smooth the output energy for the UI: quick swell, slow fade. One atomic store per
    // band keeps this off the UI thread and out of the allocator.
    if total_frames_popped > 0 {
        shared
            .band_lp_low_bits
            .store(lp_low.to_bits(), Ordering::Relaxed);
        shared
            .band_lp_mid_bits
            .store(lp_mid.to_bits(), Ordering::Relaxed);

        let frames_f = total_frames_popped as f32;
        let smooth_band = |raw_rms: f32, slot: &AtomicU32, attack: f32, release: f32| {
            let prev = SharedAudio::load_unit(slot);
            let tau = if raw_rms > prev { attack } else { release };
            let alpha = 1.0 - (-frames_f / (rate * tau)).exp();
            let next = (prev + (raw_rms - prev) * alpha).clamp(0.0, 1.0);
            slot.store(next.to_bits(), Ordering::Relaxed);
        };

        let rms = (sum_sq / (frames_f * ch as f32)).sqrt();
        smooth_band(rms, &shared.level_bits, 0.12, 0.7);
        smooth_band(
            (sum_low_sq / frames_f).sqrt(),
            &shared.level_low_bits,
            0.018,
            0.15,
        );
        smooth_band(
            (sum_mid_sq / frames_f).sqrt(),
            &shared.level_mid_bits,
            0.025,
            0.17,
        );
        smooth_band(
            (sum_high_sq / frames_f).sqrt(),
            &shared.level_high_bits,
            0.015,
            0.11,
        );
        if ch >= 2 {
            let rms_l = (sum_left_sq / frames_f).sqrt();
            let rms_r = (sum_right_sq / frames_f).sqrt();
            let denom = rms_l + rms_r;
            let raw_pan = if denom > 1e-4 {
                ((rms_r - rms_l) / denom).clamp(-1.0, 1.0)
            } else {
                0.0
            };
            let prev_pan = SharedAudio::load_signed(&shared.stereo_pan_bits);
            let alpha = 1.0 - (-frames_f / (rate * 0.045)).exp();
            let next_pan = (prev_pan + (raw_pan - prev_pan) * alpha).clamp(-1.0, 1.0);
            shared
                .stereo_pan_bits
                .store(next_pan.to_bits(), Ordering::Relaxed);
        }
    }

    if total_frames_popped > 0 {
        let prev = shared.played_frames.load(Ordering::Relaxed);
        let next = prev.saturating_add(total_frames_popped);
        let boundary = shared.gapless_boundary_frames.load(Ordering::Acquire);

        if next >= boundary {
            let start_offset = shared.gapless_next_start_frames.swap(0, Ordering::AcqRel);
            shared.played_frames.store(
                start_offset.saturating_add(next.saturating_sub(boundary)),
                Ordering::Release,
            );
            shared
                .gapless_boundary_frames
                .store(u64::MAX, Ordering::Release);
            shared.track_transition_count.fetch_add(1, Ordering::AcqRel);
        } else {
            // compare_exchange so a concurrent rebase by seek/play/stop wins: a plain
            // store here can overwrite the worker's new frame base with a stale one.
            let _ = shared.played_frames.compare_exchange(
                prev,
                next,
                Ordering::Release,
                Ordering::Relaxed,
            );
        }
    }
}

// --- Dedicated Audio Worker Thread ---

struct ActiveCrossfade {
    next_decoder: SymphoniaDecoder,
    next_resampler: Resampler,
    next_track: Track,
    next_replay_gain: ReplayGainValues,
    next_raw_buf: Vec<f32>,
    next_resampled_buf: Vec<f32>,
    next_offset: usize,
    next_eof: bool,
    fade_frames_total: u64,
    fade_frames_done: u64,
    next_frames_consumed: u64,
}

impl ActiveCrossfade {
    fn new(
        next_decoder: SymphoniaDecoder,
        next_track: Track,
        output_rate: u32,
        output_channels: usize,
        fade_frames_total: u64,
    ) -> Self {
        let next_resampler = Resampler::new(
            next_decoder.sample_rate(),
            next_decoder.channels(),
            output_rate,
            output_channels,
        );
        let next_replay_gain = ReplayGainValues::from_track(&next_track);
        Self {
            next_decoder,
            next_resampler,
            next_track,
            next_replay_gain,
            next_raw_buf: Vec::with_capacity(4096),
            next_resampled_buf: Vec::with_capacity(4096),
            next_offset: 0,
            next_eof: false,
            fade_frames_total: fade_frames_total.max(1),
            fade_frames_done: 0,
            next_frames_consumed: 0,
        }
    }

    fn is_complete(&self) -> bool {
        self.fade_frames_done >= self.fade_frames_total
    }

    fn ensure_next_samples(&mut self, needed: usize, mode: ReplayGainMode) {
        if self.next_offset > 0 && self.next_offset >= self.next_resampled_buf.len() {
            self.next_resampled_buf.clear();
            self.next_offset = 0;
        }
        while !self.next_eof && (self.next_resampled_buf.len() - self.next_offset) < needed {
            if self.next_offset > 4096 {
                self.next_resampled_buf.drain(..self.next_offset);
                self.next_offset = 0;
            }
            self.next_raw_buf.clear();
            match self.next_decoder.decode_next(&mut self.next_raw_buf) {
                Ok(true) => {
                    let (rate, channels) = (
                        self.next_decoder.sample_rate(),
                        self.next_decoder.channels(),
                    );
                    if rate != self.next_resampler.src_rate()
                        || channels != self.next_resampler.src_channels()
                    {
                        self.next_resampler.reconfigure(rate, channels);
                    }
                    let before = self.next_resampled_buf.len();
                    self.next_resampler
                        .process(&self.next_raw_buf, &mut self.next_resampled_buf);
                    apply_gain(
                        &mut self.next_resampled_buf[before..],
                        self.next_replay_gain.linear_gain(mode),
                    );
                }
                Ok(false) | Err(_) => {
                    self.next_eof = true;
                }
            }
        }
    }

    /// Equal-power crossfade mixing of `buf` (outgoing track) with `next_decoder` (incoming track).
    fn mix_in_place(&mut self, buf: &mut [f32], ch: usize, mode: ReplayGainMode) {
        let ch = ch.max(1);
        let frames = buf.len() / ch;
        if frames == 0 {
            return;
        }
        self.ensure_next_samples(frames * ch, mode);

        for f in 0..frames {
            let base = f * ch;
            let t = (self.fade_frames_done as f32 / self.fade_frames_total as f32).clamp(0.0, 1.0);
            let out_gain = if t >= 1.0 { 0.0 } else { (t * FRAC_PI_2).cos() };
            let in_gain = if t >= 1.0 { 1.0 } else { (t * FRAC_PI_2).sin() };

            let has_next = self.next_offset + ch <= self.next_resampled_buf.len();
            for c in 0..ch {
                let out_s = if buf[base + c].is_finite() {
                    buf[base + c].clamp(-1.0, 1.0)
                } else {
                    0.0
                };
                let next_s = if has_next {
                    let s = self.next_resampled_buf[self.next_offset + c];
                    if s.is_finite() {
                        s.clamp(-1.0, 1.0)
                    } else {
                        0.0
                    }
                } else {
                    0.0
                };
                buf[base + c] = soft_clip((out_s * out_gain + next_s * in_gain) as f64);
            }
            if has_next {
                self.next_offset += ch;
                self.next_frames_consumed += 1;
            }
            if self.fade_frames_done < self.fade_frames_total {
                self.fade_frames_done += 1;
            }
        }
    }
}

struct WorkerContext {
    state: Arc<Mutex<PlaybackState>>,
    shared: Arc<SharedAudio>,
    _stream: Option<Stream>,
    output_rate: u32,
    output_channels: usize,
    /// Name of the device the current stream was opened on (empty when unknown).
    output_device_name: String,
    /// User-selected device; `None` follows the system default.
    preferred_device: Option<String>,
    decoder: Option<SymphoniaDecoder>,
    preloaded: Option<(SymphoniaDecoder, Track)>,
    active_crossfade: Option<ActiveCrossfade>,
    pending_gapless_track: Option<Track>,
    observed_transitions: u64,
    resampler: Resampler,
    raw_buf: Vec<f32>,
    resampled_buf: Vec<f32>,
    pending_samples: Vec<f32>,
    pending_offset: usize,
    written_frames_in_track: u64,
    decoded_frames_in_track: u64,
    current_track_duration_ms: u64,
    decoder_eof: bool,
    replay_gain: ReplayGainValues,
    /// Mode already baked into ring/pending samples; synced once per worker tick.
    replay_gain_mode: ReplayGainMode,
    /// A track boundary left older audio in the ring, so it is not safe to rescale yet.
    ring_may_hold_previous_track: bool,
    /// Frames pushed since that boundary; once a full ring has cycled, the tail is gone.
    frames_since_track_boundary: u64,
    media_controls: Option<OsMediaControls>,
    media_tx: Sender<MediaEvent>,
}

impl WorkerContext {
    fn snapshot_state(&self) -> AudioResult<PlaybackState> {
        live_state(&self.state, &self.shared)
    }

    fn flush_buffers(&mut self) {
        let active = self.shared.stream_active.load(Ordering::Acquire);
        self.shared.pcm_ring.request_flush(active);
        self.ring_may_hold_previous_track = false;
        self.frames_since_track_boundary = 0;
        self.shared
            .eq_reset_generation
            .fetch_add(1, Ordering::AcqRel);
        self.pending_samples.clear();
        self.pending_offset = 0;
        self.raw_buf.clear();
        self.resampled_buf.clear();
        self.resampler.reset();
        self.active_crossfade = None;
        self.shared
            .gapless_boundary_frames
            .store(u64::MAX, Ordering::Release);
        self.shared
            .gapless_next_start_frames
            .store(0, Ordering::Release);
        self.shared
            .level_bits
            .store(0.0_f32.to_bits(), Ordering::Relaxed);
        self.pending_gapless_track = None;
    }

    fn handle_play(&mut self, mut track: Track) -> AudioResult<PlaybackState> {
        let dec = match SymphoniaDecoder::open(&track.path) {
            Ok(dec) => dec,
            Err(err) => {
                // Silence the previous track so audio matches the failed request.
                let _ = self.handle_stop();
                return Err(err);
            }
        };
        if track.duration_ms == 0 {
            track.duration_ms = dec.duration_ms();
        }
        if track.sample_rate == 0 {
            track.sample_rate = dec.sample_rate();
        }

        // Pause playback briefly while flushing ring buffer and resetting cursors.
        self.shared.is_playing.store(false, Ordering::Release);
        self.flush_buffers();
        self.shared.played_frames.store(0, Ordering::Release);
        self.written_frames_in_track = 0;
        self.decoded_frames_in_track = 0;
        self.current_track_duration_ms = track.duration_ms;
        self.decoder_eof = false;

        self.resampler
            .reconfigure(dec.sample_rate(), dec.channels());
        self.decoder = Some(dec);
        self.replay_gain = ReplayGainValues::from_track(&track);

        // Pre-fill ring buffer slightly so playback starts immediately without underrun.
        self.pump_decoder_once();

        let state = {
            let mut guard = self
                .state
                .lock()
                .map_err(|_| AudioError::Message("Playback state lock poisoned".into()))?;
            guard.duration_ms = track.duration_ms;
            guard.position_ms = 0;
            guard.current_track = Some(track.clone());
            guard.is_playing = true;
            guard.is_paused = false;
            guard.clone()
        };

        self.shared.is_playing.store(true, Ordering::Release);

        if let Some(mc) = self.media_controls.as_mut() {
            mc.update_now_playing(&track, true, false, 0);
        }

        Ok(state)
    }

    fn handle_pause(&mut self) -> AudioResult<PlaybackState> {
        self.shared.is_playing.store(false, Ordering::Release);
        let pos = self.shared.position_ms();

        let state = {
            let mut guard = self
                .state
                .lock()
                .map_err(|_| AudioError::Message("Playback state lock poisoned".into()))?;
            guard.is_playing = false;
            guard.is_paused = true;
            if self.shared.stream_active.load(Ordering::Acquire) {
                guard.position_ms = if guard.duration_ms > 0 {
                    pos.min(guard.duration_ms)
                } else {
                    pos
                };
            }
            guard.clone()
        };

        if let Some(mc) = self.media_controls.as_mut() {
            mc.update_playback(false, true, state.position_ms);
        }

        Ok(state)
    }

    fn handle_resume(&mut self) -> AudioResult<PlaybackState> {
        let state = {
            let mut guard = self
                .state
                .lock()
                .map_err(|_| AudioError::Message("Playback state lock poisoned".into()))?;
            if guard.current_track.is_some() && self.decoder.is_some() {
                guard.is_playing = true;
                guard.is_paused = false;
                self.shared.is_playing.store(true, Ordering::Release);
            } else if guard.current_track.is_some() {
                // Stopped or reached EOF: nothing is loaded. Report no track so the UI
                // replays it instead of showing a playing-but-silent state forever.
                guard.current_track = None;
                guard.is_playing = false;
                guard.is_paused = false;
            }
            guard.clone()
        };

        if let Some(mc) = self.media_controls.as_mut() {
            mc.update_playback(state.is_playing, state.is_paused, state.position_ms);
        }

        Ok(state)
    }

    fn handle_stop(&mut self) -> AudioResult<PlaybackState> {
        self.shared.is_playing.store(false, Ordering::Release);
        self.flush_buffers();
        self.preloaded = None;
        self.shared.played_frames.store(0, Ordering::Release);
        self.written_frames_in_track = 0;
        self.decoded_frames_in_track = 0;
        self.current_track_duration_ms = 0;
        self.decoder = None;
        self.decoder_eof = false;
        self.replay_gain = ReplayGainValues::default();

        let state = {
            let mut guard = self
                .state
                .lock()
                .map_err(|_| AudioError::Message("Playback state lock poisoned".into()))?;
            guard.is_playing = false;
            guard.is_paused = false;
            guard.position_ms = 0;
            guard.clone()
        };

        if let Some(mc) = self.media_controls.as_mut() {
            mc.update_playback(false, false, 0);
        }

        Ok(state)
    }

    fn handle_seek(&mut self, position_ms: u64) -> AudioResult<PlaybackState> {
        let target_ms = {
            let guard = self
                .state
                .lock()
                .map_err(|_| AudioError::Message("Playback state lock poisoned".into()))?;
            if guard.duration_ms > 0 {
                position_ms.min(guard.duration_ms)
            } else {
                position_ms
            }
        };

        let was_playing = self.shared.is_playing.load(Ordering::Acquire);
        self.shared.is_playing.store(false, Ordering::Release);

        // After a gapless EOF the decoder already holds the *next* track while
        // PlaybackState still shows the outgoing one. Seeking the swapped decoder would
        // play the next track from the sought position under the old UI state, so reopen
        // the displayed track before seeking.
        if self.pending_gapless_track.is_some() {
            let displayed = self
                .state
                .lock()
                .ok()
                .and_then(|guard| guard.current_track.clone());
            if let Some(track) = displayed {
                match SymphoniaDecoder::open(&track.path) {
                    Ok(dec) => {
                        self.resampler
                            .reconfigure(dec.sample_rate(), dec.channels());
                        self.decoder = Some(dec);
                        self.replay_gain = ReplayGainValues::from_track(&track);
                        self.current_track_duration_ms = track.duration_ms;
                    }
                    Err(err) => {
                        self.shared.is_playing.store(was_playing, Ordering::Release);
                        return Err(err);
                    }
                }
            }
        }

        self.flush_buffers();

        let actual_ms = if let Some(dec) = self.decoder.as_mut() {
            let seeked = match dec.seek(target_ms) {
                Ok(ms) => ms,
                Err(err) => {
                    self.shared.is_playing.store(was_playing, Ordering::Release);
                    return Err(err);
                }
            };
            self.decoder_eof = false;
            seeked
        } else {
            target_ms
        };

        let frames = actual_ms.saturating_mul(self.output_rate as u64) / 1000;
        self.shared.played_frames.store(frames, Ordering::Release);
        self.written_frames_in_track = frames;
        self.decoded_frames_in_track = frames;

        if was_playing {
            self.pump_decoder_once();
        }

        let state = {
            let mut guard = self
                .state
                .lock()
                .map_err(|_| AudioError::Message("Playback state lock poisoned".into()))?;
            guard.position_ms = if guard.duration_ms > 0 {
                actual_ms.min(guard.duration_ms)
            } else {
                actual_ms
            };
            guard.clone()
        };

        if was_playing {
            self.shared.is_playing.store(true, Ordering::Release);
        }

        if let Some(mc) = self.media_controls.as_mut() {
            mc.update_playback(state.is_playing, state.is_paused, state.position_ms);
        }

        Ok(state)
    }

    fn handle_set_volume(&mut self, volume: f32) -> AudioResult<PlaybackState> {
        let clamped = sanitize_volume(volume);
        let muted = clamped == 0.0;
        self.shared.set_volume(clamped);
        self.shared.is_muted.store(muted, Ordering::Release);
        let mut guard = self
            .state
            .lock()
            .map_err(|_| AudioError::Message("Playback state lock poisoned".into()))?;
        guard.volume = clamped;
        guard.is_muted = muted;
        Ok(guard.clone())
    }

    fn handle_preload_next(&mut self, track: Option<Track>) -> AudioResult<()> {
        // Drop the old preload first so a failed open never plays the stale one.
        self.preloaded = None;
        match track {
            None => {
                self.preloaded = None;
                Ok(())
            }
            Some(t) if t.path.is_empty() => {
                self.preloaded = None;
                Ok(())
            }
            Some(mut track) => {
                let dec = SymphoniaDecoder::open(&track.path)?;
                // Keep the caller's metadata (artists, album, artwork); fill what a
                // bare path cannot know so gapless auto-advance never loses it.
                if track.duration_ms == 0 {
                    track.duration_ms = dec.duration_ms();
                }
                if track.sample_rate == 0 {
                    track.sample_rate = dec.sample_rate();
                }
                if track.file_name.is_empty() {
                    track.file_name = Path::new(&track.path)
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("")
                        .to_string();
                }
                if track.title.is_empty() {
                    track.title = Path::new(&track.path)
                        .file_stem()
                        .and_then(|n| n.to_str())
                        .unwrap_or(&track.file_name)
                        .to_string();
                }
                self.preloaded = Some((dec, track));
                Ok(())
            }
        }
    }

    /// Replaces the output stream (new device or fresh default) and re-anchors playback
    /// at the new device format.
    fn reopen_output_stream(&mut self) -> bool {
        self._stream = None;
        self.shared.stream_active.store(false, Ordering::Release);
        let Some((stream, rate, channels, name)) =
            open_output_stream(Arc::clone(&self.shared), self.preferred_device.as_deref())
        else {
            return false;
        };
        self._stream = Some(stream);
        self.output_rate = rate;
        self.output_channels = channels;
        if self.preferred_device.as_deref().is_some_and(|p| p != name) {
            // Selected device is gone and we fell back to the default.
            // shortcut: reselecting it on hotplug would need re-enumeration; retried next launch.
            self.preferred_device = None;
        }
        self.output_device_name = name;
        let (src_rate, src_channels) = self
            .decoder
            .as_ref()
            .map_or((rate, channels), |d| (d.sample_rate(), d.channels()));
        self.resampler = Resampler::new(src_rate, src_channels, rate, channels);
        if self.decoder.is_some() {
            // Buffered audio and frame counters were built for the old rate; seek re-syncs both.
            let pos = self.state.lock().map(|g| g.position_ms).unwrap_or(0);
            let _ = self.handle_seek(pos);
        }
        true
    }

    fn handle_set_output_device(&mut self, device: Option<String>) -> AudioResult<()> {
        self.preferred_device = device;
        if self.reopen_output_stream() {
            return Ok(());
        }
        // The selected device vanished (unplugged/disabled): fall back to the default
        // endpoint instead of leaving playback silent.
        self.preferred_device = None;
        if self.reopen_output_stream() {
            Ok(())
        } else {
            Err(AudioError::Message(
                "Failed to open the selected output device".into(),
            ))
        }
    }

    /// Default endpoint changed on the system (headphones in/out, Bluetooth, HDMI).
    /// Only follows it while no device is explicitly selected.
    fn handle_device_watch(&mut self, default_name: Option<String>) {
        if self.preferred_device.is_some() || self.output_device_name.is_empty() {
            return;
        }
        let Some(name) = default_name else { return };
        if name != self.output_device_name {
            log::info!("[AudioEngine] System default output changed to '{name}', reopening stream");
            self.reopen_output_stream();
        }
    }

    fn handle_media_event(&mut self, event: MediaEvent) {
        match event {
            MediaEvent::Play => {
                let _ = self.handle_resume();
            }
            MediaEvent::Pause => {
                let _ = self.handle_pause();
            }
            MediaEvent::Toggle => {
                if self.shared.is_playing.load(Ordering::Acquire) {
                    let _ = self.handle_pause();
                } else {
                    let _ = self.handle_resume();
                }
            }
            MediaEvent::Stop => {
                let _ = self.handle_stop();
            }
            MediaEvent::Next => {
                if let Some((_dec, next_track)) = self.preloaded.take() {
                    let _ = self.handle_play(next_track);
                }
            }
            MediaEvent::Previous => {
                // The frontend's prevTrack decides restart-vs-previous (as on desktop);
                // seeking to 0 here first would race that decision with the polled position.
            }
            MediaEvent::Seek(pos_ms) => {
                let _ = self.handle_seek(pos_ms);
            }
            MediaEvent::SetVolume(vol) => {
                let _ = self.handle_set_volume(vol);
            }
        }
    }

    /// Checks whether the audio callback has crossed a gapless track boundary
    /// and promotes `pending_gapless_track` to `PlaybackState.current_track`.
    fn check_gapless_transition(&mut self) {
        let count = self.shared.track_transition_count.load(Ordering::Acquire);
        if count != self.observed_transitions {
            self.observed_transitions = count;
            if let Some(next_track) = self.pending_gapless_track.take() {
                if let Ok(mut guard) = self.state.lock() {
                    guard.duration_ms = next_track.duration_ms;
                    guard.position_ms = self.shared.position_ms();
                    guard.current_track = Some(next_track.clone());
                    guard.is_playing = true;
                    guard.is_paused = false;
                }
                if let Some(mc) = self.media_controls.as_mut() {
                    mc.update_now_playing(&next_track, true, false, 0);
                }
                log::info!("[AudioEngine] Gapless transition to '{}'", next_track.path);
                crate::emit_playback_state_changed();
            }
        }
    }

    fn push_resampled_to_ring(&mut self) {
        let ch = self.output_channels.max(1);
        let pushed = self.shared.pcm_ring.push_slice(&self.resampled_buf, ch);
        self.written_frames_in_track += (pushed / ch) as u64;
        self.frames_since_track_boundary += (pushed / ch) as u64;

        if pushed < self.resampled_buf.len() {
            self.pending_samples.clear();
            self.pending_samples
                .extend_from_slice(&self.resampled_buf[pushed..]);
            self.pending_offset = 0;
        }
    }

    fn promote_crossfade_track(&mut self, cf: ActiveCrossfade) {
        let ch = self.output_channels.max(1);
        let old_pending_frames = (self
            .pending_samples
            .len()
            .saturating_sub(self.pending_offset)
            / ch) as u64;
        let boundary = self
            .written_frames_in_track
            .saturating_add(old_pending_frames);

        // Preserve any already-decoded samples of the incoming track so nothing is dropped.
        let leftover_samples = cf.next_resampled_buf.len().saturating_sub(cf.next_offset);
        let next_leftover_frames = (leftover_samples / ch) as u64;
        if leftover_samples > 0 {
            if self.pending_offset > 0 && self.pending_offset >= self.pending_samples.len() {
                self.pending_samples.clear();
                self.pending_offset = 0;
            }
            self.pending_samples
                .extend_from_slice(&cf.next_resampled_buf[cf.next_offset..]);
        }

        let start_frames = cf.next_frames_consumed;
        self.decoder = Some(cf.next_decoder);
        self.resampler = cf.next_resampler;
        self.decoder_eof = cf.next_eof;
        self.replay_gain = cf.next_replay_gain;
        self.current_track_duration_ms = cf.next_track.duration_ms;
        self.written_frames_in_track = start_frames.saturating_sub(old_pending_frames);
        self.decoded_frames_in_track = start_frames.saturating_add(next_leftover_frames);
        self.note_track_boundary();

        let next_track = cf.next_track;
        if self.shared.stream_active.load(Ordering::Acquire)
            && boundary > self.shared.played_frames.load(Ordering::Acquire)
        {
            self.pending_gapless_track = Some(next_track);
            self.shared
                .gapless_next_start_frames
                .store(start_frames, Ordering::Release);
            self.shared
                .gapless_boundary_frames
                .store(boundary, Ordering::Release);
        } else {
            self.shared
                .played_frames
                .store(start_frames, Ordering::Release);
            let pos_ms = self.shared.position_ms();
            if let Ok(mut guard) = self.state.lock() {
                guard.duration_ms = next_track.duration_ms;
                guard.position_ms = if next_track.duration_ms > 0 {
                    pos_ms.min(next_track.duration_ms)
                } else {
                    pos_ms
                };
                guard.current_track = Some(next_track.clone());
            }
            if let Some(mc) = self.media_controls.as_mut() {
                mc.update_now_playing(&next_track, true, false, pos_ms);
            }
            crate::emit_playback_state_changed();
        }
    }

    fn note_track_boundary(&mut self) {
        self.frames_since_track_boundary = 0;
        self.ring_may_hold_previous_track = self.shared.pcm_ring.available_read() > 0;
    }

    /// True when every unread ring sample belongs to the current track, so one ratio is
    /// valid for all of them. A crossfade mixes two gains into the same frames.
    fn ring_gain_is_homogeneous(&self) -> bool {
        let ch = self.output_channels.max(1) as u64;
        // +1 covers a non-multiple channel count; the check only needs to be sufficient.
        let ring_frames = PCM_RING_CAPACITY as u64 / ch + 1;
        self.active_crossfade.is_none()
            && (!self.ring_may_hold_previous_track
                || self.frames_since_track_boundary >= ring_frames)
    }

    /// Rescales audio already queued in the ring when the ReplayGain mode changes, so the
    /// new gain is audible now instead of after the ~2.7 s prefill drains.
    /// shortcut: mixed crossfade audio and the previous track's tail keep their old gain
    /// until they drain; rescaling them with the current track's ratio would be wrong.
    fn sync_replay_gain_mode(&mut self) {
        let mode = self.shared.replay_gain_mode();
        if mode == self.replay_gain_mode {
            return;
        }
        let ratio = gain_ratio(self.replay_gain, self.replay_gain_mode, mode);
        if (ratio - 1.0).abs() > f32::EPSILON {
            if self.ring_gain_is_homogeneous() {
                self.ring_may_hold_previous_track = false;
                self.shared.pcm_ring.scale_unread(ratio);
            }
            // Pending samples are always newer than the ring and already track-local,
            // except while a crossfade is still mixing them.
            if self.active_crossfade.is_none() && self.pending_offset <= self.pending_samples.len()
            {
                apply_gain(&mut self.pending_samples[self.pending_offset..], ratio);
            }
        }
        // The incoming track can need a different correction than the outgoing one, and
        // it is addressable even when the current track's gain is unchanged.
        if let Some(cf) = self.active_crossfade.as_mut() {
            let cf_ratio = gain_ratio(cf.next_replay_gain, self.replay_gain_mode, mode);
            apply_gain(&mut cf.next_resampled_buf[cf.next_offset..], cf_ratio);
        }
        self.replay_gain_mode = mode;
    }

    /// Pushes pending samples or decodes the next chunk into the lock-free PCM ring buffer.
    /// Returns `true` if work was done and the ring buffer can accept more immediately.
    fn pump_decoder_once(&mut self) -> bool {
        // First drain any leftover resampled samples from previous packet.
        if self.pending_offset < self.pending_samples.len() {
            let ch = self.output_channels.max(1);
            let pushed = self
                .shared
                .pcm_ring
                .push_slice(&self.pending_samples[self.pending_offset..], ch);
            self.pending_offset += pushed;
            self.written_frames_in_track += (pushed / ch) as u64;
            self.frames_since_track_boundary += (pushed / ch) as u64;
            if self.pending_offset >= self.pending_samples.len() {
                self.pending_samples.clear();
                self.pending_offset = 0;
            }
            return pushed > 0;
        }

        if self.shared.pcm_ring.available_write() < 2048 {
            return false;
        }

        // If outgoing track already hit EOF mid-crossfade, smoothly finish fading in the next track.
        if self.decoder_eof {
            if let Some(mut cf) = self.active_crossfade.take() {
                let ch = self.output_channels.max(1);
                let remaining = cf
                    .fade_frames_total
                    .saturating_sub(cf.fade_frames_done)
                    .min(1024) as usize;
                if remaining > 0 {
                    self.resampled_buf.clear();
                    self.resampled_buf.resize(remaining * ch, 0.0);
                    cf.mix_in_place(&mut self.resampled_buf, ch, self.replay_gain_mode);
                    self.push_resampled_to_ring();
                }
                if cf.is_complete() || cf.next_eof {
                    self.promote_crossfade_track(cf);
                } else {
                    self.active_crossfade = Some(cf);
                }
                return true;
            }

            // Wait until the ring buffer has completely drained before finishing the track.
            if self.shared.pcm_ring.available_read() == 0
                || !self.shared.stream_active.load(Ordering::Acquire)
            {
                self.shared.is_playing.store(false, Ordering::Release);
                if let Ok(mut guard) = self.state.lock() {
                    guard.is_playing = false;
                    guard.is_paused = false;
                    guard.position_ms = guard.duration_ms;
                }
                if let Some(mc) = self.media_controls.as_mut() {
                    mc.update_playback(false, false, 0);
                }
                self.decoder = None;
                self.decoder_eof = false;
                crate::emit_playback_state_changed();
            }
            return false;
        }

        let Some(dec) = self.decoder.as_mut() else {
            return false;
        };

        self.raw_buf.clear();
        match dec.decode_next(&mut self.raw_buf) {
            Ok(true) => {
                // Container metadata can lie (mono AAC reports no channel count); the decoded
                // spec is authoritative, so reconfigure before processing.
                let (dec_rate, dec_channels) = (dec.sample_rate(), dec.channels());
                if dec_rate != self.resampler.src_rate()
                    || dec_channels != self.resampler.src_channels()
                {
                    self.resampler.reconfigure(dec_rate, dec_channels);
                }
                self.resampled_buf.clear();
                self.resampler
                    .process(&self.raw_buf, &mut self.resampled_buf);
                apply_gain(
                    &mut self.resampled_buf,
                    self.replay_gain.linear_gain(self.replay_gain_mode),
                );

                let ch = self.output_channels.max(1);
                let chunk_frames = (self.resampled_buf.len() / ch) as u64;

                // Trigger smooth crossfade when enabled (> 0s) and within the final N seconds.
                if self.active_crossfade.is_none() {
                    let cf_secs = self
                        .shared
                        .crossfade_seconds
                        .load(Ordering::Acquire)
                        .min(10);
                    if cf_secs > 0 && self.preloaded.is_some() && self.current_track_duration_ms > 0
                    {
                        let total_frames = self
                            .current_track_duration_ms
                            .saturating_mul(self.output_rate as u64)
                            / 1000;
                        let requested_fade =
                            (cf_secs as u64).saturating_mul(self.output_rate as u64);
                        let effective_fade = requested_fade.min(total_frames / 2);
                        let fade_start = total_frames.saturating_sub(effective_fade);

                        if effective_fade > 0
                            && self.decoded_frames_in_track.saturating_add(chunk_frames)
                                > fade_start
                        {
                            if let Some((next_dec, next_track)) = self.preloaded.take() {
                                let mut cf = ActiveCrossfade::new(
                                    next_dec,
                                    next_track,
                                    self.output_rate,
                                    ch,
                                    effective_fade,
                                );
                                let start_in_chunk = fade_start
                                    .saturating_sub(self.decoded_frames_in_track)
                                    as usize;
                                let start_sample =
                                    (start_in_chunk * ch).min(self.resampled_buf.len());
                                cf.mix_in_place(
                                    &mut self.resampled_buf[start_sample..],
                                    ch,
                                    self.replay_gain_mode,
                                );
                                self.active_crossfade = Some(cf);
                            }
                        }
                    }
                } else if let Some(cf) = self.active_crossfade.as_mut() {
                    cf.mix_in_place(&mut self.resampled_buf, ch, self.replay_gain_mode);
                }

                self.decoded_frames_in_track =
                    self.decoded_frames_in_track.saturating_add(chunk_frames);
                self.push_resampled_to_ring();

                if self
                    .active_crossfade
                    .as_ref()
                    .is_some_and(|cf| cf.is_complete())
                {
                    if let Some(cf) = self.active_crossfade.take() {
                        self.promote_crossfade_track(cf);
                    }
                }
                true
            }
            Ok(false) => {
                // If already mid-crossfade, let the next pump smoothly finish fading in the next track.
                if self.active_crossfade.is_some() {
                    self.decoder_eof = true;
                    return true;
                }

                // A previous gapless boundary has not been observed yet, so this EOF is on a
                // different frame base. Installing another transition would mix the counters;
                // let this track's ring drain and finalize normally instead.
                if self.pending_gapless_track.is_some() {
                    self.decoder_eof = true;
                    return false;
                }

                // Current track hit EOF: seamlessly switch to preloaded track for exact gapless playback!
                if let Some((next_dec, next_track)) = self.preloaded.take() {
                    let boundary = self.written_frames_in_track;
                    self.resampler
                        .reconfigure(next_dec.sample_rate(), next_dec.channels());
                    self.decoder = Some(next_dec);
                    self.decoder_eof = false;
                    self.replay_gain = ReplayGainValues::from_track(&next_track);
                    self.written_frames_in_track = 0;
                    self.decoded_frames_in_track = 0;
                    self.note_track_boundary();
                    self.current_track_duration_ms = next_track.duration_ms;

                    if self.shared.stream_active.load(Ordering::Acquire)
                        && boundary > self.shared.played_frames.load(Ordering::Acquire)
                    {
                        self.pending_gapless_track = Some(next_track);
                        self.shared
                            .gapless_next_start_frames
                            .store(0, Ordering::Release);
                        self.shared
                            .gapless_boundary_frames
                            .store(boundary, Ordering::Release);
                    } else {
                        // Stream inactive or already at boundary: promote immediately.
                        self.shared.played_frames.store(0, Ordering::Release);
                        if let Ok(mut guard) = self.state.lock() {
                            guard.duration_ms = next_track.duration_ms;
                            guard.position_ms = 0;
                            guard.current_track = Some(next_track.clone());
                        }
                        if let Some(mc) = self.media_controls.as_mut() {
                            mc.update_now_playing(&next_track, true, false, 0);
                        }
                        crate::emit_playback_state_changed();
                    }
                    true
                } else {
                    self.decoder_eof = true;
                    false
                }
            }
            Err(err) => {
                log::error!("[AudioEngine] Decode failure: {}", err);
                self.decoder_eof = true;
                false
            }
        }
    }
}

/// Polls the system default output endpoint and tells the worker when it changes
/// (headphones in/out, Bluetooth, HDMI). Never touches the audio worker thread:
/// a hotplug can stall even the single-endpoint query.
fn run_output_device_watchdog(cmd_tx: Sender<EngineCommand>, stop: Receiver<()>) {
    let host = cpal::default_host();
    let mut last: Option<Option<String>> = None;
    loop {
        let current = host.default_output_device().and_then(|d| d.name().ok());
        if last.as_ref() != Some(&current) {
            last = Some(current.clone());
            if cmd_tx
                .send(EngineCommand::DeviceWatch {
                    default_name: current,
                })
                .is_err()
            {
                break;
            }
        }
        match stop.recv_timeout(Duration::from_secs(2)) {
            Ok(()) | Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
    }
}

fn run_audio_worker(
    cmd_rx: Receiver<EngineCommand>,
    state: Arc<Mutex<PlaybackState>>,
    shared: Arc<SharedAudio>,
) {
    let (stream, output_rate, output_channels, output_device_name) =
        match open_output_stream(Arc::clone(&shared), None) {
            Some((s, r, c, name)) => (Some(s), r, c, name),
            None => (None, DEFAULT_SAMPLE_RATE, DEFAULT_CHANNELS, String::new()),
        };

    let (media_tx, media_rx) = mpsc::channel::<MediaEvent>();

    let mut ctx = WorkerContext {
        state,
        shared,
        _stream: stream,
        output_rate,
        output_channels,
        output_device_name,
        preferred_device: None,
        decoder: None,
        preloaded: None,
        active_crossfade: None,
        pending_gapless_track: None,
        observed_transitions: 0,
        resampler: Resampler::new(output_rate, output_channels, output_rate, output_channels),
        raw_buf: Vec::with_capacity(8192),
        resampled_buf: Vec::with_capacity(8192),
        pending_samples: Vec::new(),
        pending_offset: 0,
        written_frames_in_track: 0,
        decoded_frames_in_track: 0,
        current_track_duration_ms: 0,
        decoder_eof: false,
        replay_gain: ReplayGainValues::default(),
        replay_gain_mode: ReplayGainMode::Off,
        ring_may_hold_previous_track: false,
        frames_since_track_boundary: 0,
        media_controls: None,
        media_tx,
    };
    // None while the stream is healthy: the first reopen after a loss (e.g. Android
    // rerouting audio for a notification) is immediate, later retries wait a second.
    let mut last_reopen: Option<Instant> = None;

    loop {
        if ctx.shared.stream_active.load(Ordering::Acquire) {
            last_reopen = None;
        } else if ctx.shared.is_playing.load(Ordering::Acquire) || ctx.decoder.is_some() {
            if last_reopen.is_none_or(|t| t.elapsed() >= Duration::from_secs(1)) {
                last_reopen = Some(Instant::now());
                ctx.reopen_output_stream();
            }
        } else {
            last_reopen = None;
        }

        // Apply a pending ReplayGain mode change to audio that is already queued.
        ctx.sync_replay_gain_mode();

        // Drain any OS media control events.
        while let Ok(event) = media_rx.try_recv() {
            let action = event.frontend_action();
            ctx.handle_media_event(event);
            if let Some(name) = action {
                crate::emit_media_control_action(name);
            }
        }

        // Check for gapless track boundary crossings.
        ctx.check_gapless_transition();

        // Pump decoder while playing and ring buffer has space.
        let is_playing = ctx.shared.is_playing.load(Ordering::Acquire);
        if is_playing {
            let mut iterations = 0;
            while iterations < 8 && ctx.pump_decoder_once() {
                iterations += 1;
            }
            // Keep shared PlaybackState position synced periodically.
            if ctx.shared.stream_active.load(Ordering::Acquire) {
                let pos = ctx.shared.position_ms();
                if let Ok(mut guard) = ctx.state.lock() {
                    guard.position_ms = if guard.duration_ms > 0 {
                        pos.min(guard.duration_ms)
                    } else {
                        pos
                    };
                }
            }
        }

        let timeout = if is_playing {
            Duration::from_millis(5)
        } else {
            Duration::from_millis(25)
        };

        match cmd_rx.recv_timeout(timeout) {
            Ok(cmd) => {
                if !dispatch_command(&mut ctx, cmd) {
                    break;
                }
                // Drain any additional queued commands immediately.
                while let Ok(next_cmd) = cmd_rx.try_recv() {
                    if !dispatch_command(&mut ctx, next_cmd) {
                        return;
                    }
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
}

fn dispatch_command(ctx: &mut WorkerContext, cmd: EngineCommand) -> bool {
    match cmd {
        EngineCommand::Play { track, reply } => {
            let _ = reply.send(ctx.handle_play(track));
        }
        EngineCommand::Pause { reply } => {
            let _ = reply.send(ctx.handle_pause());
        }
        EngineCommand::Resume { reply } => {
            let _ = reply.send(ctx.handle_resume());
        }
        EngineCommand::Stop { reply } => {
            let _ = reply.send(ctx.handle_stop());
        }
        EngineCommand::Seek { position_ms, reply } => {
            let _ = reply.send(ctx.handle_seek(position_ms));
        }
        EngineCommand::SetVolume { volume, reply } => {
            let _ = reply.send(ctx.handle_set_volume(volume));
        }
        EngineCommand::PreloadNext { track, reply } => {
            let _ = reply.send(ctx.handle_preload_next(track));
        }
        EngineCommand::SetOutputDevice { device, reply } => {
            let _ = reply.send(ctx.handle_set_output_device(device));
        }
        EngineCommand::DeviceWatch { default_name } => {
            ctx.handle_device_watch(default_name);
        }
        EngineCommand::InitMediaControls { hwnd, reply } => {
            if ctx.media_controls.is_none() {
                ctx.media_controls = Some(OsMediaControls::try_new_with_hwnd(
                    ctx.media_tx.clone(),
                    hwnd.map(|h| h as *mut std::ffi::c_void),
                ));
            }
            let _ = reply.send(Ok(()));
        }
        EngineCommand::Shutdown => {
            ctx.shared.is_playing.store(false, Ordering::Release);
            let _ = ctx.snapshot_state();
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::PI;
    use std::fs;
    use std::io::Write;
    use std::path::PathBuf;

    fn test_worker_context() -> WorkerContext {
        let (media_tx, _media_rx) = mpsc::channel();
        WorkerContext {
            state: Arc::new(Mutex::new(PlaybackState::default())),
            shared: Arc::new(SharedAudio::new()),
            _stream: None,
            output_rate: 48_000,
            output_channels: 2,
            output_device_name: String::new(),
            preferred_device: None,
            decoder: None,
            preloaded: None,
            active_crossfade: None,
            pending_gapless_track: None,
            observed_transitions: 0,
            resampler: Resampler::new(48_000, 2, 48_000, 2),
            raw_buf: Vec::new(),
            resampled_buf: Vec::new(),
            pending_samples: Vec::new(),
            pending_offset: 0,
            written_frames_in_track: 0,
            decoded_frames_in_track: 0,
            current_track_duration_ms: 0,
            decoder_eof: false,
            replay_gain: ReplayGainValues::default(),
            replay_gain_mode: ReplayGainMode::Off,
            ring_may_hold_previous_track: false,
            frames_since_track_boundary: 0,
            media_controls: None,
            media_tx,
        }
    }

    #[test]
    fn replay_gain_mode_change_rescales_queued_audio_immediately() {
        let mut ctx = test_worker_context();
        ctx.replay_gain = ReplayGainValues {
            track_gain: Some(-6.020_6), // 0.5 linear
            track_peak: Some(1.0),
            album_gain: Some(0.0), // 1.0 linear
            album_peak: Some(1.0),
        };
        ctx.replay_gain_mode = ReplayGainMode::Track;
        ctx.shared
            .replay_gain_mode
            .store(ReplayGainMode::Track as u32, Ordering::Release);
        // Ring and pending already hold audio gained for Track mode.
        ctx.shared.pcm_ring.push_slice(&[0.25, -0.25], 2);
        ctx.pending_samples = vec![0.25];

        ctx.shared
            .replay_gain_mode
            .store(ReplayGainMode::Album as u32, Ordering::Release);
        ctx.sync_replay_gain_mode();

        let mut out = [0.0_f32; 2];
        assert_eq!(ctx.shared.pcm_ring.pop_slice(&mut out, 2), 2);
        assert!((out[0] - 0.5).abs() < 1e-4, "left = {}", out[0]);
        assert!((out[1] + 0.5).abs() < 1e-4, "right = {}", out[1]);
        assert!(
            (ctx.pending_samples[0] - 0.5).abs() < 1e-4,
            "pending = {}",
            ctx.pending_samples[0]
        );
        assert_eq!(ctx.replay_gain_mode, ReplayGainMode::Album);

        // The next tick is a no-op; buffered audio must not be rescaled twice.
        ctx.sync_replay_gain_mode();
        assert!((ctx.pending_samples[0] - 0.5).abs() < 1e-4);
    }

    #[test]
    fn replay_gain_change_leaves_previous_track_ring_audio_alone() {
        let mut ctx = test_worker_context();
        ctx.replay_gain = ReplayGainValues {
            track_gain: Some(-6.020_6), // 0.5 linear
            track_peak: Some(1.0),
            album_gain: Some(0.0), // 1.0 linear
            album_peak: Some(1.0),
        };
        ctx.replay_gain_mode = ReplayGainMode::Track;
        ctx.shared
            .replay_gain_mode
            .store(ReplayGainMode::Track as u32, Ordering::Release);
        ctx.shared.pcm_ring.push_slice(&[0.25, -0.25], 2);
        // A track boundary left this audio behind; one ratio cannot correct it.
        ctx.ring_may_hold_previous_track = true;
        ctx.frames_since_track_boundary = 0;

        ctx.shared
            .replay_gain_mode
            .store(ReplayGainMode::Album as u32, Ordering::Release);
        ctx.sync_replay_gain_mode();

        let mut out = [0.0_f32; 2];
        assert_eq!(ctx.shared.pcm_ring.pop_slice(&mut out, 2), 2);
        assert!(
            (out[0] - 0.25).abs() < 1e-6,
            "ring audio from the previous track was rescaled: {}",
            out[0]
        );
        assert!((out[1] + 0.25).abs() < 1e-6);
    }

    /// Generates a valid 16-bit PCM WAV file containing a sine wave for real symphonia tests.
    fn write_test_wav(
        name: &str,
        sample_rate: u32,
        channels: u16,
        duration_secs: f32,
        freq: f32,
    ) -> PathBuf {
        let path =
            std::env::temp_dir().join(format!("dafhi_test_{}_{}.wav", std::process::id(), name));
        let num_frames = (sample_rate as f32 * duration_secs) as u32;
        let bits_per_sample: u16 = 16;
        let byte_rate = sample_rate * channels as u32 * (bits_per_sample as u32 / 8);
        let block_align = channels * (bits_per_sample / 8);
        let data_size = num_frames * block_align as u32;
        let riff_size = 36 + data_size;

        let mut f = fs::File::create(&path).expect("create test wav");
        f.write_all(b"RIFF").unwrap();
        f.write_all(&riff_size.to_le_bytes()).unwrap();
        f.write_all(b"WAVE").unwrap();
        f.write_all(b"fmt ").unwrap();
        f.write_all(&16u32.to_le_bytes()).unwrap();
        f.write_all(&1u16.to_le_bytes()).unwrap(); // PCM
        f.write_all(&channels.to_le_bytes()).unwrap();
        f.write_all(&sample_rate.to_le_bytes()).unwrap();
        f.write_all(&byte_rate.to_le_bytes()).unwrap();
        f.write_all(&block_align.to_le_bytes()).unwrap();
        f.write_all(&bits_per_sample.to_le_bytes()).unwrap();
        f.write_all(b"data").unwrap();
        f.write_all(&data_size.to_le_bytes()).unwrap();

        for i in 0..num_frames {
            let s = (2.0 * PI * freq * i as f32 / sample_rate as f32).sin();
            let sample_i16 = (s * 24_000.0) as i16;
            for _ in 0..channels {
                f.write_all(&sample_i16.to_le_bytes()).unwrap();
            }
        }
        path
    }

    fn preload_track(path: &Path) -> Track {
        Track {
            path: path.to_string_lossy().into_owned(),
            ..Default::default()
        }
    }

    #[test]
    fn volume_clamping_bounds() {
        let engine = AudioEngine::new();

        let s = engine.set_volume(-0.5).unwrap();
        assert_eq!(s.volume, 0.0);

        let s = engine.set_volume(1.75).unwrap();
        assert_eq!(s.volume, 1.0);

        let s = engine.set_volume(0.42).unwrap();
        assert!((s.volume - 0.42).abs() < 1e-6);
    }

    #[test]
    fn state_transitions_with_real_wav_decoding() {
        let wav_path = write_test_wav("transitions", 44_100, 1, 1.0, 440.0);
        let engine = AudioEngine::new();

        let track = Track {
            id: 1,
            path: wav_path.to_string_lossy().into_owned(),
            file_name: "transitions.wav".into(),
            title: "Test Tone".into(),
            duration_ms: 0, // Let decoder populate duration
            ..Default::default()
        };

        let playing = engine.play(track).expect("play real wav");
        assert!(playing.is_playing);
        assert!(!playing.is_paused);
        assert!(playing.duration_ms >= 950 && playing.duration_ms <= 1050);
        assert!(playing.current_track.is_some());

        let paused = engine.pause().expect("pause");
        assert!(!paused.is_playing);
        assert!(paused.is_paused);

        let seeked = engine.seek(500).expect("seek");
        assert!(seeked.position_ms <= seeked.duration_ms);
        assert!(seeked.position_ms >= 400 && seeked.position_ms <= 600);

        let resumed = engine.resume().expect("resume");
        assert!(resumed.is_playing);
        assert!(!resumed.is_paused);

        let stopped = engine.stop().expect("stop");
        assert!(!stopped.is_playing);
        assert!(!stopped.is_paused);
        assert_eq!(stopped.position_ms, 0);

        let _ = fs::remove_file(wav_path);
    }

    #[test]
    fn preload_next_and_media_controls_never_panic() {
        let wav_path = write_test_wav("preload", 48_000, 2, 0.5, 880.0);
        let engine = AudioEngine::new();

        assert!(engine.init_media_controls(None).is_ok());
        assert!(engine.preload_next(Some(preload_track(&wav_path))).is_ok());
        assert!(engine.preload_next(None).is_ok());

        let _ = fs::remove_file(wav_path);
    }

    #[test]
    fn gapless_preload_advances_to_next_track_on_eof() {
        let wav_a = write_test_wav("gapless_a", 48_000, 2, 0.08, 440.0);
        let wav_b = write_test_wav("gapless_b", 48_000, 2, 0.5, 660.0);

        let engine = AudioEngine::new();
        let track_a = Track {
            id: 10,
            path: wav_a.to_string_lossy().into_owned(),
            file_name: "gapless_a.wav".into(),
            title: "Track A".into(),
            ..Default::default()
        };

        engine
            .preload_next(Some(preload_track(&wav_b)))
            .expect("preload B");
        engine.play(track_a).expect("play A");

        // Wait up to 1.5s for Track A (~80ms) to finish and seamlessly transition to Track B.
        let mut transitioned = false;
        for _ in 0..75 {
            let st = engine.get_state().expect("get state");
            if let Some(ref current) = st.current_track {
                if current.path == wav_b.to_string_lossy() && st.is_playing {
                    transitioned = true;
                    break;
                }
            }
            thread::sleep(Duration::from_millis(20));
        }

        let _ = engine.stop();
        let _ = fs::remove_file(wav_a);
        let _ = fs::remove_file(wav_b);

        assert!(
            transitioned,
            "Expected gapless playback to transition from Track A to preloaded Track B"
        );
    }

    #[test]
    fn equalizer_and_crossfade_controls_clamp_and_roundtrip() {
        let engine = AudioEngine::new();
        assert_eq!(engine.get_equalizer(), EqSettings::default());

        engine.set_equalizer(EqSettings {
            enabled: true,
            preset: "bass-boost".to_string(),
            bands: [20.0, 6.0, 3.0, 0.0, -2.0, -20.0, 1.5, 0.0, f32::NAN, 4.0],
            ..EqSettings::default()
        });
        let eq = engine.get_equalizer();
        assert!(eq.enabled);
        assert_eq!(eq.preset, "bass-boost");
        assert_eq!(
            eq.bands,
            [12.0, 6.0, 3.0, 0.0, -2.0, -12.0, 1.5, 0.0, 0.0, 4.0]
        );

        engine.set_crossfade(25);
        engine.set_crossfade(4);
        engine.set_crossfade(0);
    }

    #[test]
    fn crossfade_transitions_smoothly_to_preloaded_track() {
        let wav_a = write_test_wav("crossfade_a", 48_000, 2, 0.16, 440.0);
        let wav_b = write_test_wav("crossfade_b", 48_000, 2, 0.5, 660.0);

        let engine = AudioEngine::new();
        engine.set_crossfade(1); // Capped to half of Track A's duration (~80ms)
        let track_a = Track {
            id: 20,
            path: wav_a.to_string_lossy().into_owned(),
            file_name: "crossfade_a.wav".into(),
            title: "Crossfade A".into(),
            ..Default::default()
        };

        engine
            .preload_next(Some(preload_track(&wav_b)))
            .expect("preload B");
        engine.play(track_a).expect("play A");

        let mut transitioned = false;
        for _ in 0..75 {
            let st = engine.get_state().expect("get state");
            if let Some(ref current) = st.current_track {
                if current.path == wav_b.to_string_lossy() && st.is_playing {
                    transitioned = true;
                    break;
                }
            }
            thread::sleep(Duration::from_millis(20));
        }

        let _ = engine.stop();
        let _ = fs::remove_file(wav_a);
        let _ = fs::remove_file(wav_b);

        assert!(
            transitioned,
            "Expected crossfade playback to transition from Track A to preloaded Track B"
        );
    }

    #[test]
    fn volume_preserved_across_gapless_crossfade_and_transport_transitions() {
        let wav_a = write_test_wav("vol_gapless_a", 48_000, 2, 0.08, 440.0);
        let wav_b = write_test_wav("vol_gapless_b", 48_000, 2, 0.4, 660.0);
        let wav_c = write_test_wav("vol_cf_a", 48_000, 2, 0.16, 520.0);
        let wav_d = write_test_wav("vol_cf_b", 48_000, 2, 0.4, 780.0);

        let engine = AudioEngine::new();
        let target_vol = 0.32_f32;
        let st = engine.set_volume(target_vol).expect("set volume");
        assert!((st.volume - target_vol).abs() < 1e-6);

        // 1. Gapless transition preserves volume
        engine.set_crossfade(0);
        engine
            .preload_next(Some(preload_track(&wav_b)))
            .expect("preload B");
        let play_st = engine
            .play(Track {
                id: 30,
                path: wav_a.to_string_lossy().into_owned(),
                file_name: "vol_gapless_a.wav".into(),
                title: "Vol A".into(),
                ..Default::default()
            })
            .expect("play A");
        assert!((play_st.volume - target_vol).abs() < 1e-6);

        let mut gapless_ok = false;
        for _ in 0..75 {
            let cur = engine.get_state().expect("get state");
            assert!(
                (cur.volume - target_vol).abs() < 1e-6,
                "Volume drifted during gapless playback: {}",
                cur.volume
            );
            if cur
                .current_track
                .as_ref()
                .is_some_and(|t| t.path == wav_b.to_string_lossy())
                && cur.is_playing
            {
                gapless_ok = true;
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }
        assert!(gapless_ok, "Expected gapless transition to Track B");

        // Transport controls (pause / seek / resume / stop) must preserve volume
        let paused = engine.pause().expect("pause");
        assert!((paused.volume - target_vol).abs() < 1e-6);
        let seeked = engine.seek(100).expect("seek");
        assert!((seeked.volume - target_vol).abs() < 1e-6);
        let resumed = engine.resume().expect("resume");
        assert!((resumed.volume - target_vol).abs() < 1e-6);
        let stopped = engine.stop().expect("stop");
        assert!((stopped.volume - target_vol).abs() < 1e-6);

        // 2. Crossfade transition preserves volume
        engine.set_crossfade(1);
        engine
            .preload_next(Some(preload_track(&wav_d)))
            .expect("preload D");
        let cf_play = engine
            .play(Track {
                id: 31,
                path: wav_c.to_string_lossy().into_owned(),
                file_name: "vol_cf_a.wav".into(),
                title: "Vol C".into(),
                ..Default::default()
            })
            .expect("play C");
        assert!((cf_play.volume - target_vol).abs() < 1e-6);

        let mut cf_ok = false;
        for _ in 0..75 {
            let cur = engine.get_state().expect("get state");
            assert!(
                (cur.volume - target_vol).abs() < 1e-6,
                "Volume drifted during crossfade: {}",
                cur.volume
            );
            if cur
                .current_track
                .as_ref()
                .is_some_and(|t| t.path == wav_d.to_string_lossy())
                && cur.is_playing
            {
                cf_ok = true;
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }
        assert!(cf_ok, "Expected crossfade transition to Track D");

        let _ = engine.stop();
        let _ = fs::remove_file(wav_a);
        let _ = fs::remove_file(wav_b);
        let _ = fs::remove_file(wav_c);
        let _ = fs::remove_file(wav_d);
    }

    #[test]
    fn callback_amplitude_respects_volume_during_normal_crossfade_and_max_eq() {
        let shared = SharedAudio::new();
        let mut eq = TenBandEq::new(48_000);
        let mut eq_gen = 0u64;
        let mut eq_reset_gen = 0u64;

        let volume = 0.25_f32;
        shared.set_volume(volume);
        shared.is_playing.store(true, Ordering::Release);

        // 1. Full-scale normal PCM with master volume = 0.25
        let full_scale: Vec<f32> = (0..1024)
            .map(|i| if i % 2 == 0 { 1.0 } else { -1.0 })
            .collect();
        shared.pcm_ring.push_slice(&full_scale, 2);
        let mut out = vec![0.0_f32; 1024];
        fill_audio_callback(
            &mut out,
            &shared,
            2,
            &mut eq,
            &mut eq_gen,
            &mut eq_reset_gen,
        );
        for &s in &out {
            assert!(
                s.abs() <= volume + 1e-6,
                "Normal playback sample {s} exceeded master volume {volume}"
            );
        }

        // 2. Crossfade of two full-scale streams at master volume = 0.25
        let wav_next = write_test_wav("cf_amp_next", 48_000, 2, 0.1, 1000.0);
        let next_dec = SymphoniaDecoder::open(&wav_next.to_string_lossy()).expect("open next");
        let mut cf = ActiveCrossfade::new(next_dec, Track::default(), 48_000, 2, 512);
        let mut mixed = vec![1.0_f32; 1024]; // 512 stereo frames at full scale
        cf.mix_in_place(&mut mixed, 2, ReplayGainMode::Off);
        for &m in &mixed {
            assert!(
                m.is_finite() && (-1.0..=1.0).contains(&m),
                "Crossfade mix sample out of [-1.0, 1.0]: {m}"
            );
        }
        shared.pcm_ring.push_slice(&mixed, 2);
        out.fill(0.0);
        fill_audio_callback(
            &mut out,
            &shared,
            2,
            &mut eq,
            &mut eq_gen,
            &mut eq_reset_gen,
        );
        for &s in &out {
            assert!(
                s.abs() <= volume + 1e-6,
                "Crossfade output sample {s} exceeded master volume {volume}"
            );
        }
        let _ = fs::remove_file(wav_next);

        // 3. Max +12 dB EQ across all 10 bands + master volume = 0.25 and 1.0
        shared.apply_equalizer(&EqSettings {
            enabled: true,
            bands: [12.0; EQ_BAND_COUNT],
            ..EqSettings::default()
        });
        let sine: Vec<f32> = (0..1024)
            .map(|i| (2.0 * PI * 1000.0 * (i / 2) as f32 / 48_000.0).sin())
            .collect();
        shared.pcm_ring.push_slice(&sine, 2);
        out.fill(0.0);
        fill_audio_callback(
            &mut out,
            &shared,
            2,
            &mut eq,
            &mut eq_gen,
            &mut eq_reset_gen,
        );
        // EQ boosts now keep their headroom and are limited after the volume
        // stage, so they may exceed the nominal volume but never full scale.
        assert!(
            out.iter().all(|s| s.is_finite() && s.abs() <= 1.0),
            "EQ + volume=0.25 output must stay finite and limited"
        );
        assert!(
            out.iter().any(|s| s.abs() > volume),
            "EQ boost should use headroom above the nominal volume"
        );

        shared.set_volume(1.0);
        shared.pcm_ring.push_slice(&sine, 2);
        out.fill(0.0);
        fill_audio_callback(
            &mut out,
            &shared,
            2,
            &mut eq,
            &mut eq_gen,
            &mut eq_reset_gen,
        );
        for &s in &out {
            assert!(
                s.is_finite() && (-1.0..=1.0).contains(&s),
                "EQ + volume=1.0 sample {s} exceeded [-1.0, 1.0]"
            );
        }

        // 4. Paused state produces exact silence
        shared.is_playing.store(false, Ordering::Release);
        shared.pcm_ring.push_slice(&full_scale, 2);
        out.fill(0.5);
        fill_audio_callback(
            &mut out,
            &shared,
            2,
            &mut eq,
            &mut eq_gen,
            &mut eq_reset_gen,
        );
        assert!(
            out.iter().all(|&s| s == 0.0),
            "Paused callback must output exact silence"
        );
    }

    #[test]
    fn replay_gain_linear_gain_covers_modes_peak_and_invalid_tags() {
        let values = ReplayGainValues {
            track_gain: Some(-6.0),
            track_peak: Some(1.0),
            album_gain: Some(12.0),
            album_peak: Some(0.8),
        };
        assert_eq!(values.linear_gain(ReplayGainMode::Off), 1.0);
        assert!((values.linear_gain(ReplayGainMode::Track) - 0.501_187).abs() < 1e-4);
        // +12 dB is peak-limited by 1 / 0.8 = 1.25.
        assert!((values.linear_gain(ReplayGainMode::Album) - 1.25).abs() < 1e-4);

        // Track mode falls back to the album pair; without a peak, boosts are capped at 1.
        let album_only = ReplayGainValues {
            album_gain: Some(6.0),
            ..Default::default()
        };
        assert!((album_only.linear_gain(ReplayGainMode::Track) - 1.0).abs() < 1e-6);

        // Invalid tags must leave the track untouched.
        let invalid = ReplayGainValues {
            track_gain: Some(f64::NAN),
            track_peak: Some(0.5),
            ..Default::default()
        };
        assert_eq!(invalid.linear_gain(ReplayGainMode::Track), 1.0);
        let negative_peak = ReplayGainValues {
            track_gain: Some(6.0),
            track_peak: Some(-1.0),
            ..Default::default()
        };
        assert!((negative_peak.linear_gain(ReplayGainMode::Track) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn crossfade_fades_in_the_next_track_with_its_own_replay_gain() {
        let wav = write_test_wav("rg_crossfade", 48_000, 2, 0.2, 1000.0);
        let track = Track {
            replay_gain_track_gain: Some(-6.0),
            replay_gain_track_peak: Some(1.0),
            ..Default::default()
        };

        let mix = |mode: ReplayGainMode| {
            let dec = SymphoniaDecoder::open(&wav.to_string_lossy()).expect("open wav");
            let mut cf = ActiveCrossfade::new(dec, track.clone(), 48_000, 2, 512);
            let mut buf = vec![0.0_f32; 1024]; // silence: only the incoming track is audible
            cf.mix_in_place(&mut buf, 2, mode);
            buf
        };
        let peak = |samples: &[f32]| samples.iter().fold(0.0_f32, |m, s| m.max(s.abs()));
        let off_peak = peak(&mix(ReplayGainMode::Off));
        let track_peak = peak(&mix(ReplayGainMode::Track));
        assert!(off_peak > 0.7, "test wav peak too low: {off_peak}");
        assert!(
            (track_peak / off_peak - 0.501_187).abs() < 0.01,
            "incoming track gain: {track_peak} / {off_peak}"
        );

        let _ = fs::remove_file(&wav);
    }

    #[test]
    fn resume_after_stop_reports_no_track_instead_of_silent_playback() {
        let engine = AudioEngine::new();
        let wav = write_test_wav("resume_after_stop", 44_100, 2, 1.0, 440.0);

        engine.play(preload_track(&wav)).expect("play");
        engine.stop().expect("stop");

        let state = engine.resume().expect("resume");
        assert!(
            !state.is_playing,
            "resume with no decoder must not report playing"
        );
        assert!(
            state.current_track.is_none(),
            "resume with no decoder must clear the track so the UI replays it"
        );

        let _ = fs::remove_file(&wav);
    }

    #[test]
    fn eof_without_preload_finalizes_track_at_duration() {
        // Contract the frontend sleep-at-track-end path relies on: a natural finish
        // leaves the track loaded, not playing, and positioned at its duration.
        let wav = write_test_wav("eof_finalize", 48_000, 2, 0.08, 440.0);
        let engine = AudioEngine::new();
        let track = Track {
            id: 40,
            path: wav.to_string_lossy().into_owned(),
            file_name: "eof_finalize.wav".into(),
            title: "EOF".into(),
            ..Default::default()
        };

        engine.play(track).expect("play");

        let mut finished = None;
        for _ in 0..75 {
            let st = engine.get_state().expect("get state");
            if !st.is_playing && !st.is_paused {
                finished = Some(st);
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }

        let st = finished.expect("track should finish on its own within 1.5s");
        assert_eq!(st.position_ms, st.duration_ms);
        assert!(st.duration_ms > 0);
        assert_eq!(
            st.current_track.as_ref().map(|t| t.id),
            Some(40),
            "finished track must stay loaded so the UI can show it"
        );

        let _ = engine.stop();
        let _ = fs::remove_file(&wav);
    }

    #[test]
    fn failed_play_stops_the_previous_track() {
        let wav = write_test_wav("failed_play", 48_000, 2, 1.0, 440.0);
        let missing = std::env::temp_dir().join(format!(
            "dafhi_test_{}_missing_play.wav",
            std::process::id()
        ));
        let engine = AudioEngine::new();

        engine.play(preload_track(&wav)).expect("play valid wav");
        let err = engine.play(preload_track(&missing));
        assert!(err.is_err(), "play of a missing path must fail");

        // Silence must match the failed request instead of the previous track.
        let st = engine.get_state().expect("get state");
        assert!(!st.is_playing);
        assert!(!st.is_paused);
        assert_eq!(st.position_ms, 0);

        let _ = engine.stop();
        let _ = fs::remove_file(&wav);
    }

    #[test]
    fn failed_preload_drops_the_previous_preload() {
        let wav_a = write_test_wav("preload_fail_a", 48_000, 2, 0.08, 440.0);
        let wav_b = write_test_wav("preload_fail_b", 48_000, 2, 0.5, 660.0);
        let missing = std::env::temp_dir().join(format!(
            "dafhi_test_{}_missing_preload.wav",
            std::process::id()
        ));
        let track_b_path = wav_b.to_string_lossy().into_owned();

        let engine = AudioEngine::new();
        engine
            .preload_next(Some(preload_track(&wav_b)))
            .expect("preload B");
        let err = engine.preload_next(Some(preload_track(&missing)));
        assert!(err.is_err(), "preload of a missing path must fail");

        let track_a = Track {
            id: 50,
            path: wav_a.to_string_lossy().into_owned(),
            file_name: "preload_fail_a.wav".into(),
            title: "A".into(),
            ..Default::default()
        };
        engine.play(track_a).expect("play A");

        let mut finished = None;
        for _ in 0..100 {
            let st = engine.get_state().expect("get state");
            if let Some(ref current) = st.current_track {
                assert_ne!(
                    current.path, track_b_path,
                    "a failed preload must not leave the stale next track playable"
                );
            }
            if !st.is_playing && !st.is_paused {
                finished = Some(st);
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }

        assert!(
            finished.is_some(),
            "track A should finish without advancing to the dropped preload"
        );

        let _ = engine.stop();
        let _ = fs::remove_file(&wav_a);
        let _ = fs::remove_file(&wav_b);
    }

    #[test]
    fn zero_sample_rate_wav_returns_audio_error() {
        // A corrupt or zeroed WAV header used to panic inside symphonia and kill the worker.
        let wav = write_test_wav("zero_sample_rate", 0, 2, 1.0, 440.0);
        let path = wav.to_string_lossy().into_owned();

        let result = SymphoniaDecoder::open(&path).and_then(|mut dec| {
            let mut out = Vec::new();
            dec.decode_next(&mut out).map(|_| ())
        });
        assert!(
            result.is_err(),
            "zero sample-rate WAV must surface an AudioError, got {result:?}"
        );

        let _ = fs::remove_file(&wav);
    }

    #[test]
    fn callback_applies_loudness_compensation_at_low_volume() {
        fn render(loudness: bool) -> Vec<f32> {
            let shared = SharedAudio::new();
            let mut eq = TenBandEq::new(48_000);
            let mut eq_gen = 0u64;
            let mut eq_reset_gen = 0u64;
            shared.set_volume(0.05);
            shared.apply_equalizer(&EqSettings {
                loudness,
                ..EqSettings::default()
            });
            shared.is_playing.store(true, Ordering::Release);

            // The shelves move 0.5 dB per callback; prime them to the target.
            let silence = vec![0.0_f32; 512];
            let mut prime = vec![0.0_f32; 512];
            for _ in 0..40 {
                shared.pcm_ring.push_slice(&silence, 2);
                fill_audio_callback(
                    &mut prime,
                    &shared,
                    2,
                    &mut eq,
                    &mut eq_gen,
                    &mut eq_reset_gen,
                );
            }

            let tone: Vec<f32> = (0..8192)
                .map(|i| 0.1 * (2.0 * PI * 90.0 * (i / 2) as f32 / 48_000.0).sin())
                .collect();
            shared.pcm_ring.push_slice(&tone, 2);
            let mut out = vec![0.0_f32; 8192];
            fill_audio_callback(
                &mut out,
                &shared,
                2,
                &mut eq,
                &mut eq_gen,
                &mut eq_reset_gen,
            );
            out
        }

        let with_loudness = render(true);
        let flat = render(false);
        let tail = |v: &[f32]| -> f32 {
            let sum_sq: f64 = v[v.len() / 2..].iter().map(|&s| (s as f64).powi(2)).sum();
            (sum_sq / (v.len() / 2) as f64).sqrt() as f32
        };
        let ratio = tail(&with_loudness) / tail(&flat);
        assert!(
            ratio > 1.6,
            "callback loudness at 5% volume should lift 90 Hz, got {ratio:.2}x"
        );
    }

    #[test]
    fn callback_freezes_loudness_while_muted() {
        let shared = SharedAudio::new();
        let mut eq = TenBandEq::new(48_000);
        let mut eq_gen = 0u64;
        let mut eq_reset_gen = 0u64;
        shared.set_volume(0.75);
        shared.apply_equalizer(&EqSettings::default());
        shared.is_playing.store(true, Ordering::Release);

        let silence = vec![0.0_f32; 512];
        let mut scratch = vec![0.0_f32; 512];
        for _ in 0..40 {
            shared.pcm_ring.push_slice(&silence, 2);
            fill_audio_callback(
                &mut scratch,
                &shared,
                2,
                &mut eq,
                &mut eq_gen,
                &mut eq_reset_gen,
            );
        }

        // Muting drives the slider to 0, whose loudness target is the maximum
        // boost; the shelves must hold the pre-mute setting instead.
        shared.set_volume(0.0);
        shared.is_muted.store(true, Ordering::Release);
        for _ in 0..40 {
            shared.pcm_ring.push_slice(&silence, 2);
            fill_audio_callback(
                &mut scratch,
                &shared,
                2,
                &mut eq,
                &mut eq_gen,
                &mut eq_reset_gen,
            );
        }

        shared.set_volume(0.75);
        shared.is_muted.store(false, Ordering::Release);
        let tone: Vec<f32> = (0..8192)
            .map(|i| 0.1 * (2.0 * PI * 90.0 * (i / 2) as f32 / 48_000.0).sin())
            .collect();
        shared.pcm_ring.push_slice(&tone, 2);
        let mut out = vec![0.0_f32; 8192];
        fill_audio_callback(
            &mut out,
            &shared,
            2,
            &mut eq,
            &mut eq_gen,
            &mut eq_reset_gen,
        );

        let sum_sq: f64 = out.iter().map(|&s| (s as f64).powi(2)).sum();
        let rms = (sum_sq / out.len() as f64).sqrt() as f32;
        let expected = 0.1 * 0.75 / 2.0_f32.sqrt();
        let ratio = rms / expected;
        assert!(
            ratio < 1.2,
            "unmuting must not swing the timbre, got {ratio:.2}x"
        );
    }

    #[test]
    fn callback_level_tracks_output_and_decays_on_silence() {
        let shared = SharedAudio::new();
        let mut eq = TenBandEq::new(48_000);
        let mut eq_gen = 0u64;
        let mut eq_reset_gen = 0u64;
        let mut out = vec![0.0_f32; 2048];

        shared.set_volume(1.0);
        shared.is_playing.store(true, Ordering::Release);

        let tone: Vec<f32> = (0..2048)
            .map(|i| if i % 2 == 0 { 0.8 } else { -0.8 })
            .collect();
        for _ in 0..6 {
            shared.pcm_ring.push_slice(&tone, 2);
            fill_audio_callback(
                &mut out,
                &shared,
                2,
                &mut eq,
                &mut eq_gen,
                &mut eq_reset_gen,
            );
        }
        let loud = shared.level();
        assert!(loud > 0.4, "loud output should raise the level, got {loud}");

        let silence = vec![0.0_f32; 2048];
        shared.pcm_ring.push_slice(&silence, 2);
        fill_audio_callback(
            &mut out,
            &shared,
            2,
            &mut eq,
            &mut eq_gen,
            &mut eq_reset_gen,
        );
        let after = shared.level();
        assert!(
            after < loud,
            "silence should decay the level ({loud} -> {after})"
        );
    }
}
