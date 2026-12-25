//! Native audio playback engine module.
//!
//! Uses `symphonia` for decoding (FLAC, MP3, OGG/Vorbis, WAV, M4A/AAC/ALAC)
//! and `cpal` for cross-platform audio output (opened lazily on playback).

pub mod analysis;
pub mod decoder;
pub mod eq;
pub mod http_source;
mod radio_evidence;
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

use crate::contracts::{CoreEvent, EventSink, NullEventSink, PlayerSnapshot, QueueItem};
use crate::models::{
    AudioMeters, EqSettings, FilterKind, MultibandBandConfig, MultibandConfig, ParametricFilter,
    PlaybackProgress, PlaybackState, ReplayGainMode, Track,
};

use decoder::SymphoniaDecoder;
pub use eq::{
    normalize_eq_settings, soft_clip, TenBandEq, EQ_BAND_COUNT, MAX_AUTOEQ_FILTERS,
    MAX_PARAMETRIC_BANDS,
};
pub use http_source::{HttpRangeSource, HttpStreamOptions};
use radio_evidence::{Attempts, Cursor, RenderCounter};
pub(crate) use radio_evidence::{RadioPlayback, RadioSignal, RadioSkip};
use resampler::Resampler;
use ring_buffer::PcmRingBuffer;

/// Ring capacity in interleaved samples (~2 MiB): ≈5.5 s stereo at 48 kHz and
/// ≥1.36 s for up to 8 output channels, so multichannel output keeps headroom too.
const PCM_RING_CAPACITY: usize = 524_288;
const DEFAULT_SAMPLE_RATE: u32 = 48_000;
const DEFAULT_CHANNELS: usize = 2;
const DEFAULT_VOLUME: f32 = 0.75;
/// An uncommitted remote Play may warm the Android output, but never keep
/// callbacks running indefinitely if the provider fails or the user cancels.
const REMOTE_OUTPUT_PRIME_TTL: Duration = Duration::from_secs(3);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TransportEnd {
    Eof,
    DecodeError,
}

type EofCallback = Arc<dyn Fn(u64, TransportEnd) + Send + Sync>;
type EofNotice = (EofCallback, u64, bool, TransportEnd);
type OutputDeviceCallback = Arc<dyn Fn(Option<String>) + Send + Sync>;
type RadioObserver = Arc<dyn Fn(QueueItem, RadioSignal) + Send + Sync>;

fn dispatch_eof_notice(shared: &SharedAudio, (callback, epoch, promotion, end): EofNotice) {
    callback(epoch, end);
    if promotion {
        shared.promotion_notices.fetch_sub(1, Ordering::AcqRel);
    }
}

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

fn encode_filter_kind(kind: FilterKind) -> u32 {
    match kind {
        FilterKind::Peak => 0,
        FilterKind::LowShelf => 1,
        FilterKind::HighShelf => 2,
        FilterKind::LowPass => 3,
        FilterKind::HighPass => 4,
    }
}

fn decode_filter_kind(raw: u32) -> FilterKind {
    match raw {
        1 => FilterKind::LowShelf,
        2 => FilterKind::HighShelf,
        3 => FilterKind::LowPass,
        4 => FilterKind::HighPass,
        _ => FilterKind::Peak,
    }
}

fn store_filters(slots: &[[AtomicU32; 4]], filters: &[ParametricFilter]) {
    for (slot, filter) in slots.iter().zip(filters.iter()) {
        slot[0].store(encode_filter_kind(filter.kind), Ordering::Relaxed);
        slot[1].store(filter.frequency.to_bits(), Ordering::Relaxed);
        slot[2].store(filter.gain_db.to_bits(), Ordering::Relaxed);
        slot[3].store(filter.q.to_bits(), Ordering::Relaxed);
    }
}

fn load_filters<const N: usize>(
    slots: &[[AtomicU32; 4]; N],
    count: usize,
) -> [ParametricFilter; N] {
    let mut out: [ParametricFilter; N] = std::array::from_fn(|_| ParametricFilter::default());
    for (dst, src) in out.iter_mut().zip(slots.iter()).take(count) {
        dst.kind = decode_filter_kind(src[0].load(Ordering::Relaxed));
        dst.frequency = f32::from_bits(src[1].load(Ordering::Relaxed));
        dst.gain_db = f32::from_bits(src[2].load(Ordering::Relaxed));
        dst.q = f32::from_bits(src[3].load(Ordering::Relaxed));
    }
    out
}

fn store_multiband_band(slots: &[AtomicU32; 5], band: MultibandBandConfig) {
    slots[0].store(band.threshold_db.to_bits(), Ordering::Relaxed);
    slots[1].store(band.ratio.to_bits(), Ordering::Relaxed);
    slots[2].store(band.attack_ms.to_bits(), Ordering::Relaxed);
    slots[3].store(band.release_ms.to_bits(), Ordering::Relaxed);
    slots[4].store(band.makeup_db.to_bits(), Ordering::Relaxed);
}

fn load_multiband_band(slots: &[AtomicU32; 5]) -> MultibandBandConfig {
    MultibandBandConfig {
        threshold_db: f32::from_bits(slots[0].load(Ordering::Relaxed)),
        ratio: f32::from_bits(slots[1].load(Ordering::Relaxed)),
        attack_ms: f32::from_bits(slots[2].load(Ordering::Relaxed)),
        release_ms: f32::from_bits(slots[3].load(Ordering::Relaxed)),
        makeup_db: f32::from_bits(slots[4].load(Ordering::Relaxed)),
    }
}

struct SharedEqConfig {
    enabled: bool,
    bands: [f32; EQ_BAND_COUNT],
    parametric_count: usize,
    parametric_filters: [ParametricFilter; MAX_PARAMETRIC_BANDS],
    multiband: MultibandConfig,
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
    radio_render: RenderCounter,
    radio_observer: Mutex<Option<RadioObserver>>,
    is_playing: AtomicBool,
    is_muted: AtomicBool,
    volume_bits: AtomicU32,
    output_sample_rate: AtomicU32,
    output_channels: AtomicUsize,
    stream_active: AtomicBool,
    /// A command is executing right now.
    worker_busy: AtomicBool,
    /// The engine reached natural EOF and waits for the queue to advance or stop.
    awaiting_frontend: AtomicBool,
    /// Invalidates queued EOF notices when a command supersedes their playback.
    transport_epoch: AtomicU64,
    /// Callbacks currently between entering a chunk pop and finishing `pop_slice`.
    ring_reader_active: AtomicUsize,
    /// Set while the worker rewrites unread ring samples for ReplayGain.
    ring_rewrite_pending: AtomicBool,
    /// Audio already promoted; the Player has yet to include the new row.
    promotion_notices: AtomicUsize,
    played_frames: AtomicU64,
    gapless_boundary_frames: AtomicU64,
    gapless_next_start_frames: AtomicU64,
    track_transition_count: AtomicU64,
    eq_enabled: AtomicBool,
    eq_bands_bits: [AtomicU32; EQ_BAND_COUNT],
    eq_parametric_count: AtomicU32,
    eq_parametric_filters: [[AtomicU32; 4]; MAX_PARAMETRIC_BANDS],
    eq_multiband_enabled: AtomicBool,
    eq_multiband_low_hz: AtomicU32,
    eq_multiband_high_hz: AtomicU32,
    eq_multiband_bands: [[AtomicU32; 5]; 3],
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
    /// The UI polls the level meters only while visible; the callback skips
    /// per-sample band/pan/separation analysis while false.
    meter_enabled: AtomicBool,
    /// Test-only: frames that ran the band/pan analysis, so the gate can be asserted.
    #[cfg(test)]
    meter_analyzed_frames: AtomicU64,
    /// Test-only: runs before each callback chunk pops from the ring.
    #[cfg(test)]
    chunk_hook: Mutex<Option<Box<dyn FnMut(&SharedAudio) + Send>>>,
    /// Smoothed post-gain meter atomics (f32 bits): written by the callback, read lock-free.
    level_bits: AtomicU32,
    level_low_bits: AtomicU32,
    level_mid_bits: AtomicU32,
    level_high_bits: AtomicU32,
    stereo_pan_bits: AtomicU32,
    kick_impulse_bits: AtomicU32,
    mid_level_bits: AtomicU32,
    side_level_bits: AtomicU32,
    transient_strength_bits: AtomicU32,
    spectral_centroid_bits: AtomicU32,
    /// Output envelope target (f32 bits, 0.0 or 1.0): the callback ramps toward it.
    output_fade_target_bits: AtomicU32,
    /// Bumped by the callback each time the output is silent (`gain == 0`).
    output_fade_ack: AtomicU64,
}

impl SharedAudio {
    fn new() -> Self {
        let default_mb = MultibandConfig::default();
        let mb_bands = [
            std::array::from_fn(|_| AtomicU32::new(0)),
            std::array::from_fn(|_| AtomicU32::new(0)),
            std::array::from_fn(|_| AtomicU32::new(0)),
        ];
        store_multiband_band(&mb_bands[0], default_mb.low);
        store_multiband_band(&mb_bands[1], default_mb.mid);
        store_multiband_band(&mb_bands[2], default_mb.high);

        Self {
            pcm_ring: PcmRingBuffer::new(PCM_RING_CAPACITY),
            radio_render: RenderCounter::default(),
            radio_observer: Mutex::new(None),
            is_playing: AtomicBool::new(false),
            is_muted: AtomicBool::new(false),
            volume_bits: AtomicU32::new(DEFAULT_VOLUME.to_bits()),
            output_sample_rate: AtomicU32::new(DEFAULT_SAMPLE_RATE),
            output_channels: AtomicUsize::new(DEFAULT_CHANNELS),
            stream_active: AtomicBool::new(false),
            worker_busy: AtomicBool::new(false),
            awaiting_frontend: AtomicBool::new(false),
            transport_epoch: AtomicU64::new(0),
            ring_reader_active: AtomicUsize::new(0),
            ring_rewrite_pending: AtomicBool::new(false),
            promotion_notices: AtomicUsize::new(0),
            played_frames: AtomicU64::new(0),
            gapless_boundary_frames: AtomicU64::new(u64::MAX),
            gapless_next_start_frames: AtomicU64::new(0),
            track_transition_count: AtomicU64::new(0),
            eq_enabled: AtomicBool::new(false),
            eq_bands_bits: std::array::from_fn(|_| AtomicU32::new(0.0_f32.to_bits())),
            eq_parametric_count: AtomicU32::new(0),
            eq_parametric_filters: std::array::from_fn(|_| {
                std::array::from_fn(|_| AtomicU32::new(0))
            }),
            eq_multiband_enabled: AtomicBool::new(default_mb.enabled),
            eq_multiband_low_hz: AtomicU32::new(default_mb.low_crossover_hz.to_bits()),
            eq_multiband_high_hz: AtomicU32::new(default_mb.high_crossover_hz.to_bits()),
            eq_multiband_bands: mb_bands,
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
            meter_enabled: AtomicBool::new(true),
            #[cfg(test)]
            meter_analyzed_frames: AtomicU64::new(0),
            #[cfg(test)]
            chunk_hook: Mutex::new(None),
            level_bits: AtomicU32::new(0.0_f32.to_bits()),
            level_low_bits: AtomicU32::new(0.0_f32.to_bits()),
            level_mid_bits: AtomicU32::new(0.0_f32.to_bits()),
            level_high_bits: AtomicU32::new(0.0_f32.to_bits()),
            stereo_pan_bits: AtomicU32::new(0.0_f32.to_bits()),
            kick_impulse_bits: AtomicU32::new(0.0_f32.to_bits()),
            mid_level_bits: AtomicU32::new(0.0_f32.to_bits()),
            side_level_bits: AtomicU32::new(0.0_f32.to_bits()),
            transient_strength_bits: AtomicU32::new(0.0_f32.to_bits()),
            spectral_centroid_bits: AtomicU32::new(0.0_f32.to_bits()),
            output_fade_target_bits: AtomicU32::new(1.0_f32.to_bits()),
            output_fade_ack: AtomicU64::new(0),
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

    /// Acquire variant for values published with `Release` alongside audio slots
    /// (the output fade target orders plain slot rewrites before the callback).
    fn load_unit_acquire(slot: &AtomicU32) -> f32 {
        let raw = f32::from_bits(slot.load(Ordering::Acquire));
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

    /// Zeroes all published meter values so hidden/stopped views never replay stale measurements.
    fn clear_meter_values(&self) {
        for slot in [
            &self.level_bits,
            &self.level_low_bits,
            &self.level_mid_bits,
            &self.level_high_bits,
            &self.stereo_pan_bits,
            &self.kick_impulse_bits,
            &self.mid_level_bits,
            &self.side_level_bits,
            &self.transient_strength_bits,
            &self.spectral_centroid_bits,
        ] {
            slot.store(0.0_f32.to_bits(), Ordering::Relaxed);
        }
    }

    fn meters(&self) -> AudioMeters {
        AudioMeters {
            level: Self::load_unit(&self.level_bits),
            level_low: Self::load_unit(&self.level_low_bits),
            level_mid: Self::load_unit(&self.level_mid_bits),
            level_high: Self::load_unit(&self.level_high_bits),
            stereo_pan: Self::load_signed(&self.stereo_pan_bits),
            kick_impulse: Self::load_unit(&self.kick_impulse_bits),
            mid_level: Self::load_unit(&self.mid_level_bits),
            side_level: Self::load_unit(&self.side_level_bits),
            transient_strength: Self::load_unit(&self.transient_strength_bits),
            spectral_centroid: Self::load_unit(&self.spectral_centroid_bits),
        }
    }

    #[cfg(test)]
    fn level(&self) -> f32 {
        Self::load_unit(&self.level_bits)
    }

    #[cfg(test)]
    fn kick_impulse(&self) -> f32 {
        Self::load_unit(&self.kick_impulse_bits)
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

        let param_count = eq.parametric_bands.len().min(MAX_PARAMETRIC_BANDS);
        store_filters(
            &self.eq_parametric_filters,
            &eq.parametric_bands[..param_count],
        );
        self.eq_parametric_count
            .store(param_count as u32, Ordering::Relaxed);

        self.eq_multiband_enabled
            .store(eq.multiband.enabled, Ordering::Relaxed);
        self.eq_multiband_low_hz
            .store(eq.multiband.low_crossover_hz.to_bits(), Ordering::Relaxed);
        self.eq_multiband_high_hz
            .store(eq.multiband.high_crossover_hz.to_bits(), Ordering::Relaxed);
        store_multiband_band(&self.eq_multiband_bands[0], eq.multiband.low);
        store_multiband_band(&self.eq_multiband_bands[1], eq.multiband.mid);
        store_multiband_band(&self.eq_multiband_bands[2], eq.multiband.high);

        let profile = eq.auto_eq.as_ref().filter(|_| eq.auto_eq_enabled);
        let filters = profile.map(|p| p.filters.as_slice()).unwrap_or(&[]);
        let count = filters.len().min(MAX_AUTOEQ_FILTERS);
        store_filters(&self.eq_auto_filters, &filters[..count]);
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
        let parametric_count =
            (self.eq_parametric_count.load(Ordering::Relaxed) as usize).min(MAX_PARAMETRIC_BANDS);
        let parametric_filters = load_filters(&self.eq_parametric_filters, parametric_count);

        let filter_count =
            (self.eq_auto_count.load(Ordering::Relaxed) as usize).min(MAX_AUTOEQ_FILTERS);
        let filters = load_filters(&self.eq_auto_filters, filter_count);

        let multiband = MultibandConfig {
            enabled: self.eq_multiband_enabled.load(Ordering::Relaxed),
            low_crossover_hz: f32::from_bits(self.eq_multiband_low_hz.load(Ordering::Relaxed)),
            high_crossover_hz: f32::from_bits(self.eq_multiband_high_hz.load(Ordering::Relaxed)),
            low: load_multiband_band(&self.eq_multiband_bands[0]),
            mid: load_multiband_band(&self.eq_multiband_bands[1]),
            high: load_multiband_band(&self.eq_multiband_bands[2]),
        };

        SharedEqConfig {
            enabled: self.eq_enabled.load(Ordering::Relaxed),
            bands: std::array::from_fn(|i| {
                f32::from_bits(self.eq_bands_bits[i].load(Ordering::Relaxed))
            }),
            parametric_count,
            parametric_filters,
            multiband,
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

fn to_player_snapshot(state: &PlaybackState) -> PlayerSnapshot {
    let track = state.current_track.as_ref();
    PlayerSnapshot {
        track_id: track.map(|t| t.id),
        title: track.map(|t| t.title.clone()).unwrap_or_default(),
        artist: track.map(|t| t.artists.join(", ")).unwrap_or_default(),
        album: track.map(|t| t.album_title.clone()).unwrap_or_default(),
        artwork_id: track.and_then(|t| t.artwork_id.clone()),
        artwork_url: track.and_then(|t| t.artwork_url.clone()),
        lossless: track.is_some_and(|t| t.lossless),
        playing: state.is_playing,
        paused: state.is_paused,
        position_ms: state.position_ms,
        duration_ms: state.duration_ms,
        volume: state.volume,
        ..PlayerSnapshot::default()
    }
}

/// Clones the stored playback state, overriding the position and live meters while playing.
fn live_state(state: &Mutex<PlaybackState>, shared: &SharedAudio) -> AudioResult<PlaybackState> {
    let mut snapshot = state
        .lock()
        .map_err(|_| AudioError::Message("Playback state lock poisoned".into()))?
        .clone();

    if snapshot.is_playing {
        let live_pos = shared.position_ms();
        snapshot.position_ms = if snapshot.duration_ms > 0 {
            live_pos.min(snapshot.duration_ms)
        } else {
            live_pos
        };
        let meters = shared.meters();
        snapshot.level = meters.level;
        snapshot.level_low = meters.level_low;
        snapshot.level_mid = meters.level_mid;
        snapshot.level_high = meters.level_high;
        snapshot.stereo_pan = meters.stereo_pan;
        snapshot.kick_impulse = meters.kick_impulse;
        snapshot.meters = meters;
    } else {
        snapshot.level = 0.0;
        snapshot.level_low = 0.0;
        snapshot.level_mid = 0.0;
        snapshot.level_high = 0.0;
        snapshot.stereo_pan = 0.0;
        snapshot.kick_impulse = 0.0;
        snapshot.meters = AudioMeters::default();
    }

    Ok(snapshot)
}

enum EngineCommand {
    Play {
        track: Track,
        http_options: Option<HttpStreamOptions>,
        radio: Option<RadioPlayback>,
        reply: Sender<AudioResult<PlaybackState>>,
    },
    AcknowledgeTerminal {
        epoch: u64,
        reply: Sender<AudioResult<bool>>,
    },
    PrepareRemoteOutput {
        epoch: u64,
        timing: Option<Instant>,
        current: Arc<dyn Fn() -> bool + Send + Sync>,
    },
    PlayPrepared {
        track: Track,
        media: PreparedPlayback,
        epoch: u64,
        radio: Option<RadioPlayback>,
        reply: Sender<AudioResult<Option<PlaybackState>>>,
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
        row: Option<QueueItem>,
        reply: Sender<AudioResult<()>>,
    },
    RadioSkipAtClick {
        entry_id: String,
        reply: Sender<AudioResult<Option<RadioSkip>>>,
    },
    FeedbackHandoff {
        reply: Sender<AudioResult<Option<String>>>,
    },
    DiscardUncommittedPreload {
        reply: Sender<AudioResult<bool>>,
    },
    SetOutputDevice {
        /// Device name to open; `None` follows the system default.
        device: Option<String>,
        reply: Sender<AudioResult<()>>,
    },
    /// Validates a restored session without opening audio hardware.
    SetRestoredTrack {
        track: Track,
        position_ms: u64,
        reply: Sender<AudioResult<()>>,
    },
    /// Sent by the watchdog thread only when the system default endpoint changed.
    DeviceWatch {
        default_name: Option<String>,
    },
    #[cfg(test)]
    SimulateEof,
    #[cfg(test)]
    SimulatePromotionNotice {
        reply: Sender<AudioResult<()>>,
    },
    Shutdown,
}

/// A decoder that has already produced a packet, without touching the live
/// transport. Its first samples are reused when it is installed.
pub(crate) struct PreparedPlayback {
    decoder: SymphoniaDecoder,
    pub(crate) position_ms: u64,
    /// Only an epoch-checked transition handling this terminal notice can consume it.
    pub(crate) terminal_handoff: bool,
}

impl PreparedPlayback {
    pub(crate) fn open(path: &str, http_options: Option<HttpStreamOptions>) -> AudioResult<Self> {
        Self::open_at(path, http_options, 0)
    }

    /// Seek before validating/queuing the first packet: never replay the intro
    /// or declare a failed seek a successful recovery.
    pub(crate) fn open_at(
        path: &str,
        http_options: Option<HttpStreamOptions>,
        position_ms: u64,
    ) -> AudioResult<Self> {
        let mut decoder = match http_options {
            Some(options) => SymphoniaDecoder::open_url(path, options)?,
            None => SymphoniaDecoder::open(path)?,
        };
        let position_ms = if position_ms > 0 {
            let actual = decoder.seek(position_ms)?;
            // A provider may accept a coarse seek but land back at the first
            // cluster. A small packet rounding is fine; replaying seconds isn't.
            if actual.abs_diff(position_ms) > 250 || actual == 0 {
                return Err(AudioError::Message(
                    "Remote stream cannot resume at that position".into(),
                ));
            }
            actual
        } else {
            0
        };
        decoder.prefetch_audio_packet()?;
        Ok(Self {
            decoder,
            position_ms,
            terminal_handoff: false,
        })
    }

    pub(crate) fn duration_ms(&self) -> u64 {
        self.decoder.duration_ms()
    }
}

/// Native Rust audio playback engine with dedicated decoder/output worker thread,
/// lock-free ring buffers, lazy `cpal` opening, and `EventSink` notifications.
pub struct AudioEngine {
    enable_audio: bool,
    state: Arc<Mutex<PlaybackState>>,
    shared: Arc<SharedAudio>,
    eq_settings: Mutex<EqSettings>,
    eof_callback: Arc<Mutex<Option<EofCallback>>>,
    output_device_callback: Arc<Mutex<Option<OutputDeviceCallback>>>,
    cmd_tx: Sender<EngineCommand>,
    worker: Mutex<Option<JoinHandle<()>>>,
    eof_worker: Mutex<Option<JoinHandle<()>>>,
}

impl AudioEngine {
    pub fn new() -> Self {
        Self::new_with_options(Arc::new(NullEventSink), true)
    }

    /// Creates an `AudioEngine` that never touches `cpal` hardware during construction.
    /// When `enable_audio == false`, no output device is ever opened and `play()` /
    /// `set_output_device()` return an error without touching hardware.
    pub fn new_with_options(sink: Arc<dyn EventSink>, enable_audio: bool) -> Self {
        let state = Arc::new(Mutex::new(PlaybackState::default()));
        let shared = Arc::new(SharedAudio::new());
        let eof_callback: Arc<Mutex<Option<EofCallback>>> = Arc::new(Mutex::new(None));
        let output_device_callback: Arc<Mutex<Option<OutputDeviceCallback>>> =
            Arc::new(Mutex::new(None));
        let (cmd_tx, cmd_rx) = mpsc::channel::<EngineCommand>();
        let (eof_tx, eof_rx) = mpsc::channel::<EofNotice>();

        let eof_shared = Arc::clone(&shared);
        let eof_handle = thread::Builder::new()
            .name("ciacco-audio-eof".to_string())
            .spawn(move || {
                while let Ok(notice) = eof_rx.recv() {
                    dispatch_eof_notice(&eof_shared, notice);
                }
            })
            .expect("failed to spawn Ciacco audio EOF callback thread");

        let worker_state = Arc::clone(&state);
        let worker_shared = Arc::clone(&shared);
        let worker_cmd_tx = cmd_tx.clone();
        let worker_args = WorkerArgs {
            sink,
            eof_callback: Arc::clone(&eof_callback),
            eof_tx,
            output_device_callback: Arc::clone(&output_device_callback),
            enable_audio,
        };

        let handle = thread::Builder::new()
            .name("ciacco-audio-engine".to_string())
            .spawn(move || {
                run_audio_worker(
                    worker_cmd_tx,
                    cmd_rx,
                    worker_state,
                    worker_shared,
                    worker_args,
                );
            })
            .expect("failed to spawn Ciacco audio engine thread");

        Self {
            enable_audio,
            state,
            shared,
            eq_settings: Mutex::new(EqSettings::default()),
            eof_callback,
            output_device_callback,
            cmd_tx,
            worker: Mutex::new(Some(handle)),
            eof_worker: Mutex::new(Some(eof_handle)),
        }
    }

    /// Registers a callback invoked with the resolved output-device name whenever
    /// the engine opens or switches the stream (fallback and hotplug included).
    /// It runs on the audio worker thread and must not block.
    pub fn set_output_device_callback(&self, cb: OutputDeviceCallback) {
        if let Ok(mut guard) = self.output_device_callback.lock() {
            *guard = Some(cb);
        }
    }

    /// Registers a callback for a natural EOF or a gapless promotion.
    pub fn set_eof_callback(&self, cb: Arc<dyn Fn() + Send + Sync>) {
        self.set_transport_eof_callback(Arc::new(move |_, end| {
            if end == TransportEnd::Eof {
                cb();
            }
        }));
    }

    pub(crate) fn acknowledge_terminal(&self, epoch: u64) -> bool {
        self.request(|reply| EngineCommand::AcknowledgeTerminal { epoch, reply })
            .unwrap_or(false)
    }

    pub(crate) fn is_terminal_epoch(&self, epoch: u64) -> bool {
        self.shared.awaiting_frontend.load(Ordering::Acquire) && self.transport_epoch() == epoch
    }

    pub(crate) fn transport_epoch(&self) -> u64 {
        self.shared.transport_epoch.load(Ordering::Acquire)
    }

    pub(crate) fn set_transport_eof_callback(&self, cb: EofCallback) {
        if let Ok(mut guard) = self.eof_callback.lock() {
            *guard = Some(cb);
        }
    }

    /// Sanitizes the whole DSP chain (10-band, 32-band parametric, multiband,
    /// AutoEQ, Bass Tuner, balance, loudness) and publishes it lock-free.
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

    /// Stops per-sample level/pan/separation analysis while no consumer can draw it.
    pub fn set_meter_enabled(&self, enabled: bool) {
        self.shared.meter_enabled.store(enabled, Ordering::Relaxed);
        if !enabled {
            self.shared.clear_meter_values();
        }
    }

    /// Cheap lock-free check for shell layers deciding whether playback needs UI attention.
    pub fn needs_frontend(&self) -> bool {
        self.shared.is_playing.load(Ordering::Acquire)
            || self.shared.worker_busy.load(Ordering::Acquire)
            || self.shared.awaiting_frontend.load(Ordering::Acquire)
    }

    /// Applies ReplayGain to the current track immediately by rescaling queued ring audio.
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

    /// Off the callback, and must not take Player's transport lock or do I/O.
    pub(crate) fn set_radio_observer(&self, observer: RadioObserver) {
        if let Ok(mut slot) = self.shared.radio_observer.lock() {
            *slot = Some(observer);
        }
    }

    pub(crate) fn capture_radio_skip(&self, entry_id: &str) -> Option<RadioSkip> {
        self.shared.radio_render.cursor()?;
        self.request(|reply| EngineCommand::RadioSkipAtClick {
            entry_id: entry_id.to_owned(),
            reply,
        })
        .ok()
        .flatten()
    }

    pub fn play(&self, track: Track) -> AudioResult<PlaybackState> {
        self.play_with_options(track, None)
    }

    pub fn play_with_options(
        &self,
        track: Track,
        http_options: Option<HttpStreamOptions>,
    ) -> AudioResult<PlaybackState> {
        self.play_with_radio(track, http_options, None)
    }

    pub(crate) fn play_with_radio(
        &self,
        track: Track,
        http_options: Option<HttpStreamOptions>,
        radio: Option<RadioPlayback>,
    ) -> AudioResult<PlaybackState> {
        self.request(|reply| EngineCommand::Play {
            track,
            http_options,
            radio,
            reply,
        })
    }

    /// Queue device preparation concurrently with provider/network I/O. CPAL
    /// streams are worker-owned (!Send); this must not open hardware on the
    /// caller, mutate transport, or wait for a worker reply. Android only.
    pub(crate) fn prepare_remote_output(
        &self,
        epoch: u64,
        timing: Option<Instant>,
        current: Arc<dyn Fn() -> bool + Send + Sync>,
    ) {
        if self.enable_audio && cfg!(target_os = "android") {
            let _ = self.send_command(EngineCommand::PrepareRemoteOutput {
                epoch,
                timing,
                current,
            });
        }
    }

    pub(crate) fn play_prepared(
        &self,
        track: Track,
        media: PreparedPlayback,
        epoch: u64,
        radio: Option<RadioPlayback>,
    ) -> AudioResult<Option<PlaybackState>> {
        self.request(|reply| EngineCommand::PlayPrepared {
            track,
            media,
            epoch,
            radio,
            reply,
        })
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
        self.request(|reply| EngineCommand::PreloadNext {
            track,
            row: None,
            reply,
        })
    }

    /// Queue an opportunistic preload without waiting for the decoder worker.
    pub(crate) fn preload_next_background(&self, track: Option<Track>, row: Option<QueueItem>) {
        let (reply, _ignored) = mpsc::channel();
        let _ = self.send_command(EngineCommand::PreloadNext { track, row, reply });
    }

    /// Queue edits may discard an uncommitted preload, not a track that is
    /// already mixed, committed, or waiting for the Player's EOF callback.
    pub(crate) fn discard_uncommitted_preload(&self) -> AudioResult<bool> {
        self.request(|reply| EngineCommand::DiscardUncommittedPreload { reply })
    }

    /// Atomically discard a speculative preload, or report the already
    /// committed destination (not necessarily a different recording).
    pub(crate) fn feedback_handoff(&self) -> AudioResult<Option<String>> {
        self.request(|reply| EngineCommand::FeedbackHandoff { reply })
    }

    #[cfg(test)]
    pub(crate) fn simulate_promotion_notice(&self) -> AudioResult<()> {
        self.request(|reply| EngineCommand::SimulatePromotionNotice { reply })
    }

    /// Opens the given output device (by name) or the system default when `None`.
    pub fn set_output_device(&self, device: Option<String>) -> AudioResult<()> {
        self.request(|reply| EngineCommand::SetOutputDevice { device, reply })
    }

    /// Acknowledges a restored paused session without opening audio hardware.
    pub fn set_restored_track(&self, track: Track, position_ms: u64) -> AudioResult<()> {
        self.request(|reply| EngineCommand::SetRestoredTrack {
            track,
            position_ms,
            reply,
        })
    }

    pub fn get_state(&self) -> AudioResult<PlaybackState> {
        live_state(&self.state, &self.shared)
    }

    /// Lightweight progress snapshot (no `Track` clone).
    pub fn get_progress(&self) -> AudioResult<PlaybackProgress> {
        let snapshot = self
            .state
            .lock()
            .map_err(|_| AudioError::Message("Playback state lock poisoned".into()))?;
        let is_playing = snapshot.is_playing;
        let position_ms = if is_playing {
            let live = self.shared.position_ms();
            if snapshot.duration_ms > 0 {
                live.min(snapshot.duration_ms)
            } else {
                live
            }
        } else {
            snapshot.position_ms
        };
        let meters = if is_playing {
            self.shared.meters()
        } else {
            AudioMeters::default()
        };
        Ok(PlaybackProgress {
            is_playing,
            is_paused: snapshot.is_paused,
            track_id: snapshot.current_track.as_ref().map(|t| t.id),
            position_ms,
            duration_ms: snapshot.duration_ms,
            level: meters.level,
            level_low: meters.level_low,
            level_mid: meters.level_mid,
            level_high: meters.level_high,
            stereo_pan: meters.stereo_pan,
            kick_impulse: meters.kick_impulse,
            meters,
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
        let _ = self.cmd_tx.send(EngineCommand::Shutdown);
        let workers = [&mut self.worker, &mut self.eof_worker]
            .map(|worker| worker.get_mut().unwrap_or_else(|p| p.into_inner()).take());
        // A callback can drop the last player/engine reference. Never join
        // ourselves or wait for the EOF channel that this worker still owns.
        let current = thread::current().id();
        if workers.iter().flatten().any(|h| h.thread().id() == current) {
            return;
        }
        for worker in workers.into_iter().flatten() {
            let _ = worker.join();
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
        SampleFormat::F64 => build_stream::<f64>(&device, &config, Arc::clone(&shared), channels),
        SampleFormat::I8 => build_stream::<i8>(&device, &config, Arc::clone(&shared), channels),
        SampleFormat::I16 => build_stream::<i16>(&device, &config, Arc::clone(&shared), channels),
        SampleFormat::I32 => build_stream::<i32>(&device, &config, Arc::clone(&shared), channels),
        SampleFormat::I64 => build_stream::<i64>(&device, &config, Arc::clone(&shared), channels),
        SampleFormat::U8 => build_stream::<u8>(&device, &config, Arc::clone(&shared), channels),
        SampleFormat::U16 => build_stream::<u16>(&device, &config, Arc::clone(&shared), channels),
        SampleFormat::U32 => build_stream::<u32>(&device, &config, Arc::clone(&shared), channels),
        SampleFormat::U64 => build_stream::<u64>(&device, &config, Arc::clone(&shared), channels),
        other => {
            // cpal's SampleFormat is non-exhaustive: format added in a future cpal release.
            log::warn!(
                "[AudioEngine] Unsupported sample format {:?}, falling back to f32",
                other
            );
            build_stream::<f32>(&device, &config, Arc::clone(&shared), channels)
        }
    };

    match stream_res {
        Ok(stream) => {
            // Only start the device when something is playing: an idle engine keeps the
            // stream built but paused, so AAudio/WASAPI pay no callback wake-ups while idle.
            if shared.is_playing.load(Ordering::Acquire) {
                if let Err(err) = stream.play() {
                    log::warn!("[AudioEngine] Failed to start cpal output stream: {}", err);
                    return None;
                }
                shared.stream_active.store(true, Ordering::Release);
            }
            log::info!(
                "[AudioEngine] Output stream opened on '{}' ({} Hz, {} ch, {:?}, {})",
                device_name,
                sample_rate,
                channels,
                sample_format,
                if shared.stream_active.load(Ordering::Acquire) {
                    "playing"
                } else {
                    "paused"
                }
            );
            Some((stream, sample_rate, channels, device_name))
        }
        Err(err) => {
            log::warn!("[AudioEngine] Failed to build cpal output stream: {}", err);
            None
        }
    }
}

/// 2nd-order trapezoidal State-Variable Filter (12 dB/oct, Butterworth Q).
struct Svf2 {
    a1: f32,
    a2: f32,
    a3: f32,
    ic1eq: f32,
    ic2eq: f32,
}

impl Svf2 {
    fn new(cutoff_hz: f32, sample_rate: f32) -> Self {
        let fc = cutoff_hz.clamp(10.0, sample_rate * 0.45);
        let g = (std::f32::consts::PI * fc / sample_rate).tan();
        let k = std::f32::consts::SQRT_2;
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
        Self {
            a1,
            a2,
            a3,
            ic1eq: 0.0,
            ic2eq: 0.0,
        }
    }

    #[inline]
    fn reset(&mut self) {
        self.ic1eq = 0.0;
        self.ic2eq = 0.0;
    }

    #[inline]
    fn process(&mut self, v0: f32) -> (f32, f32) {
        let v3 = v0 - self.ic2eq;
        let v1 = self.a1 * self.ic1eq + self.a2 * v3;
        let v2 = self.ic2eq + self.a2 * self.ic1eq + self.a3 * v3;
        self.ic1eq = 2.0 * v1 - self.ic1eq;
        self.ic2eq = 2.0 * v2 - self.ic2eq;
        let low = v2;
        let high = v0 - std::f32::consts::SQRT_2 * v1 - v2;
        (low, high)
    }
}

struct BandMeter {
    rate: f32,
    svf_low: Svf2,
    svf_mid_hp: Svf2,
    svf_mid_lp: Svf2,
    svf_high: Svf2,
    fast_low_env: f32,
    slow_low_env: f32,
    kick_env: f32,
    fast_transient_env: f32,
    slow_transient_env: f32,
    transient_env: f32,
}

impl BandMeter {
    fn new(sample_rate: u32) -> Self {
        let rate = sample_rate.max(8000) as f32;
        Self {
            rate,
            svf_low: Svf2::new(120.0, rate),
            svf_mid_hp: Svf2::new(240.0, rate),
            svf_mid_lp: Svf2::new(2600.0, rate),
            svf_high: Svf2::new(3200.0, rate),
            fast_low_env: 0.0,
            slow_low_env: 0.0,
            kick_env: 0.0,
            fast_transient_env: 0.0,
            slow_transient_env: 0.0,
            transient_env: 0.0,
        }
    }

    fn reset(&mut self) {
        self.svf_low.reset();
        self.svf_mid_hp.reset();
        self.svf_mid_lp.reset();
        self.svf_high.reset();
        self.fast_low_env = 0.0;
        self.slow_low_env = 0.0;
        self.kick_env = 0.0;
        self.fast_transient_env = 0.0;
        self.slow_transient_env = 0.0;
        self.transient_env = 0.0;
    }
}

/// Master output envelope. The callback ramps it toward a shared target over ~4 ms
/// so pause/seek/stop/track changes never cut the waveform mid-sample.
struct OutputFade {
    gain: f32,
    step: f32,
}

impl OutputFade {
    /// Starts silent: a freshly opened stream fades in instead of starting on a hard edge.
    fn new(sample_rate: u32) -> Self {
        Self {
            gain: 0.0,
            step: Self::step_for(sample_rate),
        }
    }

    #[cfg(test)]
    fn at_full_gain(sample_rate: u32) -> Self {
        Self {
            gain: 1.0,
            step: Self::step_for(sample_rate),
        }
    }

    fn step_for(sample_rate: u32) -> f32 {
        1.0 / (sample_rate.max(1) as f32 * 0.004)
    }

    #[inline]
    fn advance(&mut self, target: f32) {
        if self.gain < target {
            self.gain = (self.gain + self.step).min(target);
        } else if self.gain > target {
            self.gain = (self.gain - self.step).max(target);
        }
    }
}

/// Master gain ramp (~10 ms) so volume drags and mute never zipper or click.
/// Snaps to the first target it sees so a freshly opened stream starts at the real volume.
struct MasterGain {
    gain: f32,
    step: f32,
    initialized: bool,
}

impl MasterGain {
    fn new(sample_rate: u32) -> Self {
        Self {
            gain: 0.0,
            step: 1.0 / (sample_rate.max(1) as f32 * 0.010),
            initialized: false,
        }
    }

    #[inline]
    fn next(&mut self, target: f32) -> f32 {
        if !self.initialized {
            self.gain = target;
            self.initialized = true;
        } else if self.gain < target {
            self.gain = (self.gain + self.step).min(target);
        } else if self.gain > target {
            self.gain = (self.gain - self.step).max(target);
        }
        self.gain
    }
}

struct CallbackState {
    eq: TenBandEq,
    eq_gen: u64,
    eq_reset_gen: u64,
    meter: BandMeter,
    meter_was_enabled: bool,
    fade: OutputFade,
    master: MasterGain,
    observe_radio: bool,
    prior_pcm: Option<(Cursor, u64)>,
}

impl CallbackState {
    fn new(sample_rate: u32) -> Self {
        Self {
            eq: TenBandEq::new(sample_rate),
            eq_gen: 0,
            eq_reset_gen: 0,
            meter: BandMeter::new(sample_rate),
            meter_was_enabled: true,
            fade: OutputFade::new(sample_rate),
            master: MasterGain::new(sample_rate),
            observe_radio: cfg!(target_os = "windows"),
            prior_pcm: None,
        }
    }

    #[cfg(test)]
    fn at_full_gain(sample_rate: u32) -> Self {
        Self {
            eq: TenBandEq::new(sample_rate),
            eq_gen: 0,
            eq_reset_gen: 0,
            meter: BandMeter::new(sample_rate),
            meter_was_enabled: true,
            fade: OutputFade::at_full_gain(sample_rate),
            master: MasterGain::new(sample_rate),
            observe_radio: false,
            prior_pcm: None,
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
        err_shared.radio_render.invalidate();
        err_shared.stream_active.store(false, Ordering::Release);
    };

    let sample_rate = config.sample_rate.0.max(1);
    let mut dsp = CallbackState::new(sample_rate);

    device.build_output_stream(
        config,
        move |data: &mut [T], _: &cpal::OutputCallbackInfo| {
            fill_audio_callback_with_meter(data, &shared, channels, &mut dsp);
        },
        err_fn,
        None,
    )
}

#[cfg(test)]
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
    let rate = shared.output_sample_rate.load(Ordering::Relaxed);
    let mut dsp = CallbackState {
        eq: eq.clone(),
        eq_gen: *eq_gen,
        eq_reset_gen: *eq_reset_gen,
        meter: BandMeter::new(rate),
        meter_was_enabled: true,
        fade: OutputFade::at_full_gain(rate),
        master: MasterGain::new(rate),
        observe_radio: false,
        prior_pcm: None,
    };
    fill_audio_callback_with_meter(data, shared, channels, &mut dsp);
    *eq = dsp.eq;
    *eq_gen = dsp.eq_gen;
    *eq_reset_gen = dsp.eq_reset_gen;
}

/// Real-time audio callback hot path: ZERO heap allocations, ZERO mutex locks.
fn fill_audio_callback_with_meter<T>(
    data: &mut [T],
    shared: &SharedAudio,
    channels: usize,
    dsp: &mut CallbackState,
) where
    T: SizedSample + FromSample<f32>,
{
    let radio_start = if dsp.observe_radio {
        if let Some((start, popped)) = dsp.prior_pcm.take() {
            shared.radio_render.acknowledge(start, popped);
        }
        shared.radio_render.cursor()
    } else {
        None
    };
    let latest_reset_gen = shared.eq_reset_generation.load(Ordering::Acquire);
    if latest_reset_gen != dsp.eq_reset_gen {
        dsp.eq.reset();
        dsp.meter.reset();
        shared
            .kick_impulse_bits
            .store(0.0_f32.to_bits(), Ordering::Relaxed);
        shared
            .transient_strength_bits
            .store(0.0_f32.to_bits(), Ordering::Relaxed);
        dsp.eq_reset_gen = latest_reset_gen;
    }

    if !shared.is_playing.load(Ordering::Acquire) {
        // The worker fades out before clearing this flag; snapping to zero here also
        // recovers from a timed-out fade so resume always ramps in from silence.
        dsp.fade.gain = 0.0;
        // Snap the master gain on the next active callback: the output fade already
        // starts from silence, so a volume drag during pause applies without a ramp.
        dsp.master.initialized = false;
        for sample in data.iter_mut() {
            *sample = T::EQUILIBRIUM;
        }
        return;
    }

    let fade_target = SharedAudio::load_unit_acquire(&shared.output_fade_target_bits);

    let latest_gen = shared.eq_generation.load(Ordering::Acquire);
    if latest_gen != dsp.eq_gen && latest_gen.is_multiple_of(2) {
        let config = shared.load_eq_config();
        // Seqlock read side: ensure payload loads happen before validating generation.
        fence(Ordering::Acquire);
        if shared.eq_generation.load(Ordering::Acquire) == latest_gen {
            dsp.eq.set_enabled(config.enabled);
            dsp.eq.set_bands(&config.bands);
            dsp.eq
                .set_parametric_bands(&config.parametric_filters[..config.parametric_count]);
            dsp.eq.set_multiband(&config.multiband);
            dsp.eq.set_auto_enabled(config.auto_enabled);
            dsp.eq
                .set_auto_filters(&config.filters[..config.filter_count]);
            dsp.eq.set_preamp_db(config.preamp_db);
            dsp.eq
                .set_bass(config.bass_gain_db, config.bass_frequency_hz);
            dsp.eq.set_balance(config.balance);
            dsp.eq.set_loudness_enabled(config.loudness);
            dsp.eq_gen = latest_gen;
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
    let gain_target = if muted { 0.0_f32 } else { volume };
    if !muted {
        dsp.eq.set_loudness_volume(volume);
    }

    let ch = channels.max(1);
    let inv_ch = 1.0 / (ch as f32);
    let max_chunk = (512 / ch).max(1) * ch;
    let mut scratch = [0.0_f32; 512];
    let mut total_frames_popped = 0u64;
    let mut sum_sq = 0.0_f32;
    let mut sum_low_sq = 0.0_f32;
    let mut sum_mid_sq = 0.0_f32;
    let mut sum_high_sq = 0.0_f32;
    let mut sum_left_sq = 0.0_f32;
    let mut sum_right_sq = 0.0_f32;
    let mut sum_ms_mid_sq = 0.0_f32;
    let mut sum_ms_side_sq = 0.0_f32;
    let rate = dsp.meter.rate;
    let meter_enabled = shared.meter_enabled.load(Ordering::Relaxed);
    if !meter_enabled {
        shared.clear_meter_values();
        if dsp.meter_was_enabled {
            dsp.meter.reset();
        }
    }
    dsp.meter_was_enabled = meter_enabled;

    let mut offset = 0;
    while offset < data.len() {
        if !shared.is_playing.load(Ordering::Acquire) {
            // Paused or ReplayGain rewrite gate engaged mid-buffer: silence this
            // chunk and every remaining one instead of draining more ring slots.
            dsp.fade.gain = 0.0;
            dsp.master.initialized = false;
            for sample in &mut data[offset..] {
                *sample = T::EQUILIBRIUM;
            }
            break;
        }
        let end = (offset + max_chunk).min(data.len());
        let out_chunk = &mut data[offset..end];
        offset = end;
        #[cfg(test)]
        if let Ok(mut hook) = shared.chunk_hook.lock() {
            if let Some(hook) = hook.as_mut() {
                hook(shared);
            }
        }
        let len = out_chunk.len();
        shared.ring_reader_active.fetch_add(1, Ordering::SeqCst);
        let popped = if shared.ring_rewrite_pending.load(Ordering::SeqCst) {
            0
        } else {
            shared.pcm_ring.pop_slice(&mut scratch[..len], ch)
        };
        shared.ring_reader_active.fetch_sub(1, Ordering::Release);
        let frames_popped = popped / ch;
        total_frames_popped += frames_popped as u64;

        if frames_popped > 0 {
            // Linear output: EQ/multiband keep headroom until the single final soft_clip after volume.
            dsp.eq
                .process_interleaved_linear(&mut scratch[..frames_popped * ch], ch);
        }

        for f in 0..frames_popped {
            let base = f * ch;
            let mut frame_sum = 0.0_f32;
            let mut left_s = 0.0_f32;
            let mut right_s = 0.0_f32;
            let gain = dsp.master.next(gain_target) as f64;
            for (c, out_slot) in out_chunk[base..base + ch].iter_mut().enumerate() {
                let raw = scratch[base + c];
                let s = if raw.is_finite() {
                    soft_clip(raw as f64 * gain) * dsp.fade.gain
                } else {
                    0.0
                };
                if meter_enabled {
                    if c == 0 {
                        left_s = s;
                    } else if c == 1 {
                        right_s = s;
                    }
                    sum_sq += s * s;
                    frame_sum += s;
                }
                *out_slot = T::from_sample(s);
            }
            dsp.fade.advance(fade_target);
            if meter_enabled {
                #[cfg(test)]
                shared.meter_analyzed_frames.fetch_add(1, Ordering::Relaxed);
                let mono = frame_sum * inv_ch;
                let (low, _) = dsp.meter.svf_low.process(mono);
                let (_, mid_hp) = dsp.meter.svf_mid_hp.process(mono);
                let (mid, _) = dsp.meter.svf_mid_lp.process(mid_hp);
                let (_, high) = dsp.meter.svf_high.process(mono);
                sum_low_sq += low * low;
                sum_mid_sq += mid * mid;
                sum_high_sq += high * high;
                if ch >= 2 {
                    // Subtract mono bass so pan reflects stereo mid/high placement.
                    let ml = left_s - low;
                    let mr = right_s - low;
                    sum_left_sq += ml * ml;
                    sum_right_sq += mr * mr;
                    let ms_mid = 0.5 * (left_s + right_s);
                    let ms_side = 0.5 * (left_s - right_s);
                    sum_ms_mid_sq += ms_mid * ms_mid;
                    sum_ms_side_sq += ms_side * ms_side;
                } else {
                    sum_ms_mid_sq += left_s * left_s;
                }
            }
        }

        // Fill any underrun tail with silence.
        for sample in &mut out_chunk[frames_popped * ch..] {
            *sample = T::EQUILIBRIUM;
        }
    }

    if meter_enabled && total_frames_popped > 0 {
        let frames_f = total_frames_popped as f32;
        let smooth_band = |raw_rms: f32, slot: &AtomicU32, attack: f32, release: f32| {
            let prev = SharedAudio::load_unit(slot);
            let tau = if raw_rms > prev { attack } else { release };
            let alpha = 1.0 - (-frames_f / (rate * tau)).exp();
            let next = (prev + (raw_rms - prev) * alpha).clamp(0.0, 1.0);
            slot.store(next.to_bits(), Ordering::Relaxed);
        };

        let rms = (sum_sq / (frames_f * ch as f32)).sqrt();
        let low_rms = (sum_low_sq / frames_f).sqrt();
        let mid_rms = (sum_mid_sq / frames_f).sqrt();
        let high_rms = (sum_high_sq / frames_f).sqrt();
        smooth_band(rms, &shared.level_bits, 0.12, 0.7);
        smooth_band(low_rms, &shared.level_low_bits, 0.003, 0.110);
        smooth_band(mid_rms, &shared.level_mid_bits, 0.007, 0.190);
        smooth_band(high_rms, &shared.level_high_bits, 0.002, 0.085);

        smooth_band(
            (sum_ms_mid_sq / frames_f).sqrt(),
            &shared.mid_level_bits,
            0.008,
            0.160,
        );
        smooth_band(
            (sum_ms_side_sq / frames_f).sqrt(),
            &shared.side_level_bits,
            0.008,
            0.160,
        );

        // Zero-lag kick onset detector: fast bass envelope (~4 ms) over slower baseline (~180 ms).
        let fast_alpha = 1.0 - (-frames_f / (rate * 0.004)).exp();
        let slow_alpha = 1.0 - (-frames_f / (rate * 0.180)).exp();
        dsp.meter.fast_low_env += (low_rms - dsp.meter.fast_low_env) * fast_alpha;
        dsp.meter.slow_low_env += (low_rms - dsp.meter.slow_low_env) * slow_alpha;
        let onset = ((dsp.meter.fast_low_env - dsp.meter.slow_low_env * 1.18).max(0.0) * 6.5)
            .clamp(0.0, 1.0);
        let kick_decay = (-frames_f / (rate * 0.065)).exp();
        dsp.meter.kick_env = (dsp.meter.kick_env * kick_decay).max(onset);
        shared
            .kick_impulse_bits
            .store(dsp.meter.kick_env.to_bits(), Ordering::Relaxed);

        // Full-band transient strength detector for snare/percussion attacks.
        let fast_tr_alpha = 1.0 - (-frames_f / (rate * 0.003)).exp();
        let slow_tr_alpha = 1.0 - (-frames_f / (rate * 0.140)).exp();
        dsp.meter.fast_transient_env += (rms - dsp.meter.fast_transient_env) * fast_tr_alpha;
        dsp.meter.slow_transient_env += (rms - dsp.meter.slow_transient_env) * slow_tr_alpha;
        let tr_onset =
            ((dsp.meter.fast_transient_env - dsp.meter.slow_transient_env * 1.15).max(0.0) * 6.0)
                .clamp(0.0, 1.0);
        let tr_decay = (-frames_f / (rate * 0.065)).exp();
        dsp.meter.transient_env = (dsp.meter.transient_env * tr_decay).max(tr_onset);
        shared
            .transient_strength_bits
            .store(dsp.meter.transient_env.to_bits(), Ordering::Relaxed);

        // Normalized band-energy spectral centroid in [0.0, 1.0].
        let band_energy = low_rms + mid_rms + high_rms;
        let raw_centroid = if band_energy > 1e-6 {
            ((0.08 * low_rms + 0.50 * mid_rms + high_rms) / band_energy).clamp(0.0, 1.0)
        } else {
            0.0
        };
        smooth_band(raw_centroid, &shared.spectral_centroid_bits, 0.015, 0.180);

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

    // A worker may publish the boundary just after the callback that counted
    // A's last frame. A silent callback can acknowledge that already-reached
    // marker, but must not count silence as playback.
    if total_frames_popped > 0 || shared.gapless_boundary_frames.load(Ordering::Acquire) != u64::MAX
    {
        let prev = shared.played_frames.load(Ordering::Relaxed);
        let next = prev.saturating_add(total_frames_popped);
        let boundary = shared.gapless_boundary_frames.load(Ordering::Acquire);

        if boundary != u64::MAX && next >= boundary {
            let start_offset = shared.gapless_next_start_frames.swap(0, Ordering::AcqRel);
            let rebased = start_offset.saturating_add(next.saturating_sub(boundary));
            let _ = shared.played_frames.compare_exchange(
                prev,
                rebased,
                Ordering::Release,
                Ordering::Relaxed,
            );
            shared
                .gapless_boundary_frames
                .store(u64::MAX, Ordering::Release);
            shared.track_transition_count.fetch_add(1, Ordering::AcqRel);
        } else if total_frames_popped != 0 {
            let _ = shared.played_frames.compare_exchange(
                prev,
                next,
                Ordering::Release,
                Ordering::Relaxed,
            );
        }
    }

    if total_frames_popped > 0 {
        dsp.prior_pcm = radio_start.map(|cursor| (cursor, total_frames_popped));
    }
    if dsp.fade.gain == 0.0 || (fade_target == 0.0 && total_frames_popped == 0) {
        shared.output_fade_ack.fetch_add(1, Ordering::Release);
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
    next_failed: bool,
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
            next_failed: false,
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
                    let before = self.next_resampled_buf.len();
                    if rate != self.next_resampler.src_rate()
                        || channels != self.next_resampler.src_channels()
                    {
                        self.next_resampler.reconfigure_with_tail(
                            rate,
                            channels,
                            &mut self.next_resampled_buf,
                        );
                    }
                    self.next_resampler
                        .set_source_layout(self.next_decoder.channel_layout());
                    self.next_resampler
                        .process(&self.next_raw_buf, &mut self.next_resampled_buf);
                    apply_gain(
                        &mut self.next_resampled_buf[before..],
                        self.next_replay_gain.linear_gain(mode),
                    );
                }
                Ok(false) => {
                    let before = self.next_resampled_buf.len();
                    self.next_resampler.finish(&mut self.next_resampled_buf);
                    apply_gain(
                        &mut self.next_resampled_buf[before..],
                        self.next_replay_gain.linear_gain(mode),
                    );
                    self.next_eof = true;
                }
                Err(_) => {
                    self.next_eof = true;
                    self.next_failed = true;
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
    sink: Arc<dyn EventSink>,
    eof_callback: Arc<Mutex<Option<EofCallback>>>,
    eof_tx: Sender<EofNotice>,
    output_device_callback: Arc<Mutex<Option<OutputDeviceCallback>>>,
    cmd_tx: Sender<EngineCommand>,
    enable_audio: bool,
    audio_initialized: bool,
    last_reopen: Option<Instant>,
    watchdog_stop: Option<Sender<()>>,
    watchdog: Option<JoinHandle<()>>,
    _stream: Option<Stream>,
    /// Whether the stream is currently started (callbacks running).
    stream_started: bool,
    /// Silent callbacks reserved by an uncommitted remote Play. The worker
    /// pauses them at this deadline, even if no later command arrives.
    remote_output_prime_until: Option<Instant>,
    output_rate: u32,
    output_channels: usize,
    output_device_name: String,
    /// Device preference currently in effect (cleared when falling back to default).
    preferred_device: Option<String>,
    /// Last device selection requested, even if it fell back; used to avoid
    /// reopening the stream on every settings patch.
    requested_device: Option<String>,
    decoder: Option<SymphoniaDecoder>,
    pending_read: Option<Receiver<(SymphoniaDecoder, AudioResult<bool>)>>,
    preloaded: Option<(SymphoniaDecoder, Track)>,
    active_crossfade: Option<ActiveCrossfade>,
    pending_gapless_track: Option<Track>,
    radio: Attempts,
    radio_start: Option<RadioPlayback>,
    radio_preload: Option<QueueItem>,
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
    decoder_failed: bool,
    /// The last transport ended at a terminal EOF/DecodeError notice.
    terminal_transport: bool,
    replay_gain: ReplayGainValues,
    replay_gain_mode: ReplayGainMode,
    ring_may_hold_previous_track: bool,
    frames_since_track_boundary: u64,
}

impl WorkerContext {
    fn emit_radio(&self, row: QueueItem, signal: RadioSignal) {
        let observer = self
            .shared
            .radio_observer
            .lock()
            .ok()
            .and_then(|slot| slot.clone());
        if let Some(observer) = observer {
            observer(row, signal);
        }
    }

    fn settle_radio_gapless(&mut self) {
        if let Some(row) = self
            .radio
            .settle_gapless(&self.shared.radio_render, self.output_rate)
        {
            self.emit_radio(row, RadioSignal::Completed);
        }
    }

    fn clean_source_end(&self) -> Option<radio_evidence::SourceEnd> {
        self.decoder.as_ref()?.radio_source_end()
    }

    fn snapshot_state(&self) -> AudioResult<PlaybackState> {
        live_state(&self.state, &self.shared)
    }

    fn emit_playback_changed(&self, state: &PlaybackState) {
        self.sink
            .emit(CoreEvent::PlaybackChanged(Box::new(to_player_snapshot(
                state,
            ))));
    }

    #[cfg(test)]
    fn notify_eof(&self) {
        self.send_eof_notice(false, TransportEnd::Eof);
    }

    fn notify_promotion(&self) {
        self.send_eof_notice(true, TransportEnd::Eof);
    }

    fn send_eof_notice(&self, promotion: bool, end: TransportEnd) {
        let cb = self.eof_callback.lock().ok().and_then(|g| g.clone());
        if let Some(cb) = cb {
            let epoch = self.shared.transport_epoch.load(Ordering::Acquire);
            if promotion {
                self.shared.promotion_notices.fetch_add(1, Ordering::AcqRel);
            }
            if self.eof_tx.send((cb, epoch, promotion, end)).is_err() && promotion {
                self.shared.promotion_notices.fetch_sub(1, Ordering::AcqRel);
            }
        }
    }

    fn notify_output_device(&self, name: Option<String>) {
        let cb = self
            .output_device_callback
            .lock()
            .ok()
            .and_then(|g| g.clone());
        if let Some(cb) = cb {
            cb(name);
        }
    }

    fn ensure_watchdog_started(&mut self) {
        if !self.enable_audio || cfg!(target_os = "android") || self.watchdog.is_some() {
            return;
        }
        let (watchdog_stop, watchdog_stop_rx) = mpsc::channel::<()>();
        let watchdog_cmd_tx = self.cmd_tx.clone();
        if let Ok(watchdog) = thread::Builder::new()
            .name("ciacco-audio-watchdog".to_string())
            .spawn(move || run_output_device_watchdog(watchdog_cmd_tx, watchdog_stop_rx))
        {
            self.watchdog_stop = Some(watchdog_stop);
            self.watchdog = Some(watchdog);
        }
    }

    fn stop_watchdog(&mut self) {
        if let Some(tx) = self.watchdog_stop.take() {
            let _ = tx.send(());
        }
        if let Some(handle) = self.watchdog.take() {
            let _ = handle.join();
        }
    }

    /// Opens the `cpal` output stream lazily on first playback/device selection.
    fn ensure_audio_opened(&mut self) {
        if !self.enable_audio || self.audio_initialized {
            return;
        }
        self.audio_initialized = true;
        self.ensure_watchdog_started();
        if !self.reopen_output_stream() {
            self.last_reopen = Some(Instant::now());
        } else {
            self.last_reopen = None;
        }
    }

    /// A device's output rate/channels come from CPAL, not the input file.
    /// Opening it early is safe only when no decoder/PCM transport is live.
    /// Never re-open a live device or disturb an existing paused decoder.
    fn can_prepare_remote_output(&self, epoch: u64) -> bool {
        self.enable_audio
            && self.shared.transport_epoch.load(Ordering::Acquire) == epoch
            && !self.shared.is_playing.load(Ordering::Acquire)
            && self.decoder.is_none()
            && self.pending_read.is_none()
            && self.active_crossfade.is_none()
            && self.pending_gapless_track.is_none()
    }

    fn handle_prepare_remote_output(
        &mut self,
        epoch: u64,
        timing: Option<Instant>,
        current: &dyn Fn() -> bool,
    ) {
        if !current() || !self.can_prepare_remote_output(epoch) {
            return;
        }
        if self.remote_output_prime_until.is_some() {
            // A single bounded lease; duplicate commands must not renew it.
            return;
        }
        crate::playback_timing::mark(timing, "remote_output_parallel_begin");
        // No active, paused or staged decoder here. A failed speculative open
        // leaves the regular Play path able to attempt output again.
        if self._stream.is_none()
            || (self.stream_started && !self.shared.stream_active.load(Ordering::Acquire))
        {
            if !self.reopen_output_stream() {
                self.audio_initialized = false;
                crate::playback_timing::mark(timing, "remote_output_parallel_open_failed");
                return;
            }
            self.audio_initialized = true;
            self.ensure_watchdog_started();
        }
        crate::playback_timing::mark(timing, "remote_output_parallel_device_ready");
        // Device opening can take hundreds of milliseconds. Recheck the
        // cancellation token before starting the otherwise idle stream.
        if !current() || !self.can_prepare_remote_output(epoch) {
            return;
        }
        // Do not set is_playing, publish metadata, flush the ring or decode.
        // The callback's idle gate emits only equilibrium samples and cannot
        // consume PCM or advance the playback clock before actual commit.
        self.ensure_stream_running();
        if self.stream_started && self.shared.stream_active.load(Ordering::Acquire) {
            self.remote_output_prime_until = Some(Instant::now() + REMOTE_OUTPUT_PRIME_TTL);
            crate::playback_timing::mark(timing, "remote_output_parallel_start_returned");
        } else {
            crate::playback_timing::mark(timing, "remote_output_parallel_start_failed");
        }
    }

    fn expire_remote_output_prime(&mut self, now: Instant) {
        if self
            .remote_output_prime_until
            .is_some_and(|until| now >= until)
        {
            self.remote_output_prime_until = None;
            if !self.shared.is_playing.load(Ordering::Acquire) {
                self.pause_output_stream();
                // If pause itself failed/disconnected, release the idle
                // speculative stream rather than leave callbacks alive.
                if self.stream_started && self.decoder.is_none() && self.pending_read.is_none() {
                    self._stream = None;
                    self.stream_started = false;
                    self.audio_initialized = false;
                    self.shared.stream_active.store(false, Ordering::Release);
                }
            }
        }
    }

    fn flush_buffers(&mut self) {
        self.radio.invalidate(&self.shared.radio_render);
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
        self.shared.clear_meter_values();
        self.pending_gapless_track = None;
    }

    /// Ramps the live output to silence (~4 ms) and waits for the callback to confirm.
    fn fade_output_out(&mut self) {
        if !self.shared.is_playing.load(Ordering::Acquire)
            || !self.shared.stream_active.load(Ordering::Acquire)
        {
            return;
        }
        let start = self.shared.output_fade_ack.load(Ordering::Acquire);
        self.shared
            .output_fade_target_bits
            .store(0.0_f32.to_bits(), Ordering::Release);
        let started = Instant::now();
        // Large device buffers can need two callback periods to apply the 4 ms
        // ramp; a shorter deadline hard-snapped the unfinished tail to silence.
        let deadline = started + Duration::from_millis(100);
        while self.shared.output_fade_ack.load(Ordering::Acquire) == start {
            let now = Instant::now();
            if now >= deadline || !self.shared.stream_active.load(Ordering::Acquire) {
                break;
            }
            // Avoid Windows 15.6 ms sleep granularity turning a 4 ms ramp into 16–62 ms.
            if now.duration_since(started) < Duration::from_millis(15) {
                thread::yield_now();
            } else {
                thread::sleep(Duration::from_millis(1));
            }
        }
    }

    fn fade_output_in(&self) {
        self.shared
            .output_fade_target_bits
            .store(1.0_f32.to_bits(), Ordering::Release);
    }

    fn ensure_stream_running(&mut self) {
        if self.stream_started {
            return;
        }
        let Some(stream) = self._stream.as_ref() else {
            return;
        };
        match stream.play() {
            Ok(()) => {
                self.stream_started = true;
                self.shared.stream_active.store(true, Ordering::Release);
            }
            Err(err) => log::warn!(
                "[AudioEngine] Failed to restart cpal output stream: {}",
                err
            ),
        }
    }

    fn pause_output_stream(&mut self) {
        if !self.stream_started {
            return;
        }
        let Some(stream) = self._stream.as_ref() else {
            self.stream_started = false;
            return;
        };
        match stream.pause() {
            Ok(()) => {
                self.stream_started = false;
                self.shared.stream_active.store(false, Ordering::Release);
            }
            Err(err) => log::warn!("[AudioEngine] Failed to pause cpal output stream: {}", err),
        }
    }

    fn handle_play(
        &mut self,
        track: Track,
        http_options: Option<HttpStreamOptions>,
    ) -> AudioResult<PlaybackState> {
        if !self.enable_audio {
            return Err(AudioError::Message("Audio output is disabled".into()));
        }

        let preloaded = if http_options.is_none()
            && self
                .preloaded
                .as_ref()
                .is_some_and(|(_, pre)| pre.path == track.path)
        {
            self.preloaded.take().map(|(dec, _)| dec)
        } else {
            None
        };
        let dec = match match preloaded {
            Some(dec) => Ok(dec),
            None => match http_options {
                Some(opts) => SymphoniaDecoder::open_url(&track.path, opts),
                None => SymphoniaDecoder::open(&track.path),
            },
        } {
            Ok(dec) => dec,
            Err(err) => {
                let _ = self.handle_stop();
                return Err(err);
            }
        };
        self.install_decoder(track, dec, false, 0)
    }

    fn handle_play_prepared(
        &mut self,
        track: Track,
        media: PreparedPlayback,
        epoch: u64,
    ) -> AudioResult<Option<PlaybackState>> {
        // Check in the worker as well: a gapless promotion may have happened
        // while the Player was waiting for its turn on this worker.
        if self.shared.transport_epoch.load(Ordering::Acquire) != epoch
            || (self.shared.awaiting_frontend.load(Ordering::Acquire) && !media.terminal_handoff)
            || self.shared.promotion_notices.load(Ordering::Acquire) != 0
            || self.active_crossfade.is_some()
            || self.pending_gapless_track.is_some()
        {
            return Ok(None);
        }
        self.shared.transport_epoch.fetch_add(1, Ordering::AcqRel);
        if !self.enable_audio {
            return Err(AudioError::Message("Audio output is disabled".into()));
        }
        if media.terminal_handoff {
            self.shared
                .awaiting_frontend
                .store(false, Ordering::Release);
        }
        self.preloaded = None;
        self.install_decoder(track, media.decoder, true, media.position_ms)
            .map(Some)
    }

    fn install_decoder(
        &mut self,
        mut track: Track,
        dec: SymphoniaDecoder,
        prevalidated: bool,
        position_ms: u64,
    ) -> AudioResult<PlaybackState> {
        let timing = (track.path.starts_with("http://") || track.path.starts_with("https://"))
            .then(crate::playback_timing::start)
            .flatten();
        crate::playback_timing::mark(timing, "remote_output_install_begin");
        if track.duration_ms == 0 {
            track.duration_ms = dec.duration_ms();
        }
        if track.sample_rate == 0 {
            track.sample_rate = dec.sample_rate();
        }
        // A preload from a live or terminal previous transport can never
        // succeed this track. A blank or stopped engine may stage the successor
        // before Play starts, which existing callers rely on.
        let previous_transport_live = self.terminal_transport
            || self.decoder.is_some()
            || self.pending_read.is_some()
            || self.shared.is_playing.load(Ordering::Acquire)
            || self.shared.awaiting_frontend.load(Ordering::Acquire)
            || self.state.lock().map_or(true, |guard| {
                guard.is_playing
                    || guard.is_paused
                    || (guard.current_track.is_some()
                        && guard.duration_ms > 0
                        && guard.position_ms >= guard.duration_ms)
            });
        if previous_transport_live {
            self.preloaded = None;
        }
        self.terminal_transport = false;

        // A remote speculative stream is usable only while CPAL has not
        // declared it disconnected. Ordinary open/recovery remains the
        // fallback; never discard a live transport to fix a failed prime.
        if self.remote_output_prime_until.take().is_some()
            && self.stream_started
            && !self.shared.stream_active.load(Ordering::Acquire)
            && self.decoder.is_none()
            && self.pending_read.is_none()
        {
            self._stream = None;
            self.stream_started = false;
            self.audio_initialized = false;
        }
        self.ensure_audio_opened();
        crate::playback_timing::mark(timing, "remote_output_device_ready");
        let selection = self.radio_start.take();

        self.fade_output_out();
        // Revalidate the exact attempt after any errors during the fade.
        let skipped = if self.pending_gapless_track.is_none() && !self.decoder_failed {
            selection.as_ref().and_then(|selection| {
                self.radio
                    .replaced(&self.shared.radio_render, selection.manual_skip?)
            })
        } else {
            None
        };
        self.shared.is_playing.store(false, Ordering::Release);
        self.flush_buffers();
        let frames = position_ms.saturating_mul(self.output_rate as u64) / 1000;
        self.shared.played_frames.store(frames, Ordering::Release);
        self.written_frames_in_track = frames;
        self.decoded_frames_in_track = frames;
        self.current_track_duration_ms = track.duration_ms;
        self.decoder_eof = false;
        self.decoder_failed = false;

        self.resampler
            .reconfigure(dec.sample_rate(), dec.channels());
        self.pending_read = None;
        self.decoder = Some(dec);
        self.replay_gain = ReplayGainValues::from_track(&track);

        // Prepared decoders reuse the buffered packet here; pre-decode even if
        // the ring is still full waiting for the callback's flush so the first
        // packet sits ready in `pending_samples` for immediate copy.
        self.pump_decoder_step(true);
        crate::playback_timing::mark(timing, "remote_output_packet_pumped");

        if position_ms == 0
            && self._stream.is_some()
            && cfg!(target_os = "windows")
            && !self.decoder_failed
            && !self.terminal_transport
            && self
                .decoder
                .as_ref()
                .is_none_or(|decoder| !decoder.radio_tainted())
        {
            if let Some(selection) = selection {
                self.radio.start(&self.shared.radio_render, selection.row);
            }
        }

        let state = {
            let mut guard = self
                .state
                .lock()
                .map_err(|_| AudioError::Message("Playback state lock poisoned".into()))?;
            guard.duration_ms = track.duration_ms;
            guard.position_ms = position_ms;
            guard.current_track = Some(track);
            guard.is_playing = true;
            guard.is_paused = false;
            guard.clone()
        };

        self.fade_output_in();
        self.shared.is_playing.store(true, Ordering::Release);
        self.ensure_stream_running();
        // This is the return from requesting hardware output, not a claim
        // that a physical speaker has already delivered the first sample.
        crate::playback_timing::mark(timing, "remote_output_start_returned");
        if self.shared.stream_active.load(Ordering::Acquire) && !self.decoder_failed {
            if let Some(row) = skipped {
                self.emit_radio(row, RadioSignal::QuickSkip);
            }
        }
        // The Player will publish the prepared selection together with its
        // committed queue, not an intermediate snapshot with the old rows.
        if !prevalidated {
            self.emit_playback_changed(&state);
        }

        Ok(state)
    }

    fn handle_pause(&mut self) -> AudioResult<PlaybackState> {
        self.expire_remote_output_prime(Instant::now() + REMOTE_OUTPUT_PRIME_TTL);
        self.fade_output_out();
        self.shared.is_playing.store(false, Ordering::Release);
        self.shared
            .kick_impulse_bits
            .store(0.0_f32.to_bits(), Ordering::Relaxed);
        self.shared
            .transient_strength_bits
            .store(0.0_f32.to_bits(), Ordering::Relaxed);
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

        self.pause_output_stream();
        self.emit_playback_changed(&state);

        Ok(state)
    }

    fn handle_resume(&mut self) -> AudioResult<PlaybackState> {
        let (state, changed, should_start) = {
            let mut guard = self
                .state
                .lock()
                .map_err(|_| AudioError::Message("Playback state lock poisoned".into()))?;
            let changed = guard.current_track.is_some();
            let mut should_start = false;
            if changed {
                if self.decoder.is_some() || self.pending_read.is_some() {
                    self.fade_output_in();
                    guard.is_playing = true;
                    guard.is_paused = false;
                    self.shared.is_playing.store(true, Ordering::Release);
                    should_start = true;
                } else {
                    // Stopped or reached EOF: nothing is loaded.
                    guard.current_track = None;
                    guard.is_playing = false;
                    guard.is_paused = false;
                }
            }
            (guard.clone(), changed, should_start)
        };

        if should_start {
            self.ensure_stream_running();
        }
        if changed {
            self.emit_playback_changed(&state);
        }

        Ok(state)
    }

    fn handle_stop(&mut self) -> AudioResult<PlaybackState> {
        self.expire_remote_output_prime(Instant::now() + REMOTE_OUTPUT_PRIME_TTL);
        self.fade_output_out();
        self.shared.is_playing.store(false, Ordering::Release);
        self.flush_buffers();
        self.preloaded = None;
        self.shared.played_frames.store(0, Ordering::Release);
        self.written_frames_in_track = 0;
        self.decoded_frames_in_track = 0;
        self.current_track_duration_ms = 0;
        self.decoder = None;
        self.pending_read = None;
        self.decoder_eof = false;
        self.decoder_failed = false;
        self.terminal_transport = false;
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

        self.pause_output_stream();
        self.emit_playback_changed(&state);

        Ok(state)
    }

    fn handle_set_restored_track(&mut self, _track: Track, _position_ms: u64) -> AudioResult<()> {
        // Core audio stays unopened on restored paused sessions; media controls live in shells.
        Ok(())
    }

    fn handle_seek(&mut self, position_ms: u64) -> AudioResult<PlaybackState> {
        self.radio.invalidate(&self.shared.radio_render);
        // A seek that reaches the worker before the frontend handles a natural
        // EOF supersedes that EOF; remember it to reopen the decoder below.
        let was_awaiting_eof = self.shared.awaiting_frontend.load(Ordering::Acquire);
        if self.pending_read.is_some() && !self.receive_network_packet()? {
            return Err(AudioError::Message(
                "La fuente aún está cargando audio. Vuelve a intentar el salto.".into(),
            ));
        }
        let (target_ms, current_track, at_terminal_eof) = {
            let guard = self
                .state
                .lock()
                .map_err(|_| AudioError::Message("Playback state lock poisoned".into()))?;
            let target = if guard.duration_ms > 0 {
                position_ms.min(guard.duration_ms)
            } else {
                position_ms
            };
            let at_terminal_eof = guard.current_track.is_some()
                && !guard.is_paused
                && guard.duration_ms > 0
                && guard.position_ms >= guard.duration_ms;
            (target, guard.current_track.clone(), at_terminal_eof)
        };

        let was_playing = self.shared.is_playing.load(Ordering::Acquire);
        // The Player still considers a naturally finished track active until
        // the EOF notice reaches it. Returning Ok with no decoder and
        // is_playing=false would leave the engine silent while the Player
        // shows playback, so reopen the current track at the target.
        let resume_eof = !was_playing
            && self.decoder.is_none()
            && (was_awaiting_eof || at_terminal_eof)
            && current_track.is_some();
        let resume_playing = was_playing || resume_eof;
        if was_playing {
            self.fade_output_out();
        }
        self.shared.is_playing.store(false, Ordering::Release);

        // A is still audible, but B already owns the decoder. Stage the seek
        // on a fresh A decoder; a failed seek must leave B and its DSP intact.
        let displayed = self
            .pending_gapless_track
            .as_ref()
            .and_then(|_| current_track.clone());
        let fresh_track = displayed.or_else(|| {
            if resume_eof {
                current_track.clone()
            } else {
                None
            }
        });
        let actual_ms = if let Some(track) = fresh_track {
            match SymphoniaDecoder::open(&track.path).and_then(|mut dec| {
                let reached = dec.seek(target_ms)?;
                Ok((dec, reached))
            }) {
                Ok((dec, reached)) => {
                    self.resampler
                        .reconfigure(dec.sample_rate(), dec.channels());
                    self.decoder = Some(dec);
                    self.replay_gain = ReplayGainValues::from_track(&track);
                    self.current_track_duration_ms = track.duration_ms;
                    self.decoder_eof = false;
                    self.decoder_failed = false;
                    reached
                }
                Err(err) => {
                    self.fade_output_in();
                    self.shared.is_playing.store(was_playing, Ordering::Release);
                    return Err(err);
                }
            }
        } else if let Some(dec) = self.decoder.as_mut() {
            let seeked = match dec.seek(target_ms) {
                Ok(ms) => ms,
                Err(err) => {
                    if self.decoder.as_ref().is_some_and(|dec| dec.is_eof()) {
                        let _ = self.handle_stop();
                    } else {
                        self.fade_output_in();
                        self.shared.is_playing.store(was_playing, Ordering::Release);
                    }
                    return Err(err);
                }
            };
            self.decoder_eof = false;
            self.decoder_failed = false;
            seeked
        } else {
            target_ms
        };

        // A seek that supersedes a terminal EOF invalidates the queued EOF
        // notice; a live seek must keep promotion notices valid. Bumped before
        // the prefill pump so a fresh EOF it triggers captures the new epoch.
        let supersedes_terminal_eof = was_awaiting_eof || at_terminal_eof || resume_eof;
        if supersedes_terminal_eof || (self.decoder.is_none() && self.pending_read.is_none()) {
            self.shared
                .awaiting_frontend
                .store(false, Ordering::Release);
            self.shared.transport_epoch.fetch_add(1, Ordering::AcqRel);
            if supersedes_terminal_eof {
                self.terminal_transport = false;
            }
        }

        // Only discard buffered audio after the seek succeeded; a failed seek
        // (e.g. a non-seekable sequential HTTP stream) keeps the old position.
        self.flush_buffers();

        let frames = actual_ms.saturating_mul(self.output_rate as u64) / 1000;
        self.shared.played_frames.store(frames, Ordering::Release);
        self.written_frames_in_track = frames;
        self.decoded_frames_in_track = frames;

        if resume_playing {
            if resume_eof {
                // Restart the output before prefilling so a short tail is not
                // finalized immediately against an inactive stream.
                self.ensure_stream_running();
            }
            // Prefill ~100 ms so the first callback after the seek never starts
            // on the dead pre-seek samples; a stalled network read returns false.
            let want = self.output_rate as u64 / 10;
            let start = self.written_frames_in_track;
            for _ in 0..64 {
                if self.written_frames_in_track.saturating_sub(start) >= want {
                    break;
                }
                let before = self.written_frames_in_track;
                if !self.pump_decoder_step(true) || self.written_frames_in_track == before {
                    break;
                }
            }
        }
        let ended_during_prefill = resume_eof
            && self.decoder.is_none()
            && self.shared.awaiting_frontend.load(Ordering::Acquire);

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
            if resume_eof && !ended_during_prefill {
                guard.is_playing = true;
                guard.is_paused = false;
            }
            guard.clone()
        };

        if resume_playing && !ended_during_prefill {
            self.fade_output_in();
            self.shared.is_playing.store(true, Ordering::Release);
        }
        self.emit_playback_changed(&state);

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

    fn discard_uncommitted_preload(&mut self) -> bool {
        // The worker serializes this check with decoding/promotion. Once
        // samples have mixed or the decoder has changed, flushing would
        // interrupt playback. Let the transition finish without editing.
        if self.active_crossfade.is_some()
            || self.pending_gapless_track.is_some()
            || self.shared.promotion_notices.load(Ordering::Acquire) != 0
        {
            return false;
        }
        self.preloaded = None;
        true
    }

    fn handle_preload_next(&mut self, track: Option<Track>) -> AudioResult<()> {
        self.preloaded = None;
        if track.is_none() {
            // Abort a running crossfade, but keep `pending_gapless_track`: the
            // decoder may already have been swapped, and the Player needs that
            // marker to adopt the track and notify the UI.
            self.active_crossfade = None;
        }
        match track {
            None => Ok(()),
            Some(t) if t.path.is_empty() => Ok(()),
            Some(mut track) => {
                let dec = SymphoniaDecoder::open(&track.path)?;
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
        self.remote_output_prime_until = None;
        self.radio.invalidate(&self.shared.radio_render);
        if !self.enable_audio {
            return false;
        }
        let resume_ms = self
            .shared
            .played_frames
            .load(Ordering::Acquire)
            .saturating_mul(1000)
            / self.output_rate.max(1) as u64;
        self._stream = None;
        self.stream_started = false;
        self.shared.stream_active.store(false, Ordering::Release);
        let Some((stream, rate, channels, name)) =
            open_output_stream(Arc::clone(&self.shared), self.preferred_device.as_deref())
        else {
            return false;
        };
        self._stream = Some(stream);
        self.stream_started = self.shared.stream_active.load(Ordering::Acquire);
        self.output_rate = rate;
        self.output_channels = channels;
        if self.preferred_device.as_deref().is_some_and(|p| p != name) {
            // shortcut: reselecting a vanished device on hotplug needs re-enumeration; retried next launch.
            self.preferred_device = None;
        }
        let previous_name = std::mem::replace(&mut self.output_device_name, name);
        if previous_name != self.output_device_name {
            self.notify_output_device(Some(self.output_device_name.clone()));
        }
        let (src_rate, src_channels) = self
            .decoder
            .as_ref()
            .map_or((rate, channels), |d| (d.sample_rate(), d.channels()));
        self.resampler = Resampler::new(src_rate, src_channels, rate, channels);
        if self.decoder.is_some() {
            let pos = if self.shared.is_playing.load(Ordering::Acquire) {
                resume_ms
            } else {
                self.state.lock().map(|g| g.position_ms).unwrap_or(0)
            };
            let _ = self.handle_seek(pos);
        }
        true
    }

    fn handle_set_output_device(&mut self, device: Option<String>) -> AudioResult<()> {
        if !self.enable_audio {
            return Err(AudioError::Message("Audio output is disabled".into()));
        }
        let device = device
            .map(|name| name.trim().to_string())
            .filter(|name| !name.is_empty());
        // Settings patches re-send the whole selection; the same device must not
        // reopen the stream. A vanished device stays on the default fallback and
        // is retried on the next launch instead of on every patch.
        if self.audio_initialized && self.requested_device == device {
            return Ok(());
        }
        if self.audio_initialized
            && device.is_none()
            && self.preferred_device.is_none()
            && !self.output_device_name.is_empty()
        {
            // Already following the default because the selected device vanished.
            self.requested_device = None;
            return Ok(());
        }
        self.audio_initialized = true;
        self.ensure_watchdog_started();
        self.requested_device = device.clone();
        self.preferred_device = device;
        if self.reopen_output_stream() {
            self.last_reopen = None;
            return Ok(());
        }
        self.preferred_device = None;
        if self.reopen_output_stream() {
            self.last_reopen = None;
            Ok(())
        } else {
            self.last_reopen = Some(Instant::now());
            Err(AudioError::Message(
                "Failed to open the selected output device".into(),
            ))
        }
    }

    fn handle_device_watch(&mut self, default_name: Option<String>) {
        if !self.enable_audio
            || !self.audio_initialized
            || self.preferred_device.is_some()
            || self.output_device_name.is_empty()
        {
            return;
        }
        let Some(name) = default_name else { return };
        if name != self.output_device_name {
            log::info!("[AudioEngine] System default output changed to '{name}', reopening stream");
            self.reopen_output_stream();
        }
    }

    fn check_gapless_transition(&mut self) {
        let count = self.shared.track_transition_count.load(Ordering::Acquire);
        if count != self.observed_transitions {
            self.observed_transitions = count;
            if let Some(next_track) = self.pending_gapless_track.take() {
                let snapshot = self.state.lock().ok().map(|mut guard| {
                    guard.duration_ms = next_track.duration_ms;
                    guard.position_ms = self.shared.position_ms();
                    guard.current_track = Some(next_track.clone());
                    guard.is_playing = true;
                    guard.is_paused = false;
                    guard.clone()
                });
                log::info!("[AudioEngine] Gapless transition to '{}'", next_track.path);
                if let Some(st) = snapshot {
                    self.emit_playback_changed(&st);
                }
                // The queue and the next preload live in the player; without this
                // notification it stays one track behind after every gapless jump.
                self.notify_promotion();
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
        self.decoder_failed = cf.next_failed;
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
            let snapshot = self.state.lock().ok().map(|mut guard| {
                guard.duration_ms = next_track.duration_ms;
                guard.position_ms = if next_track.duration_ms > 0 {
                    pos_ms.min(next_track.duration_ms)
                } else {
                    pos_ms
                };
                guard.current_track = Some(next_track);
                guard.clone()
            });
            if let Some(st) = snapshot {
                self.emit_playback_changed(&st);
            }
            self.notify_promotion();
        }
    }

    fn note_track_boundary(&mut self) {
        self.frames_since_track_boundary = 0;
        self.ring_may_hold_previous_track = self.shared.pcm_ring.available_read() > 0;
    }

    fn ring_gain_is_homogeneous(&self) -> bool {
        let ch = self.output_channels.max(1) as u64;
        let ring_frames = PCM_RING_CAPACITY as u64 / ch + 1;
        self.active_crossfade.is_none()
            && (!self.ring_may_hold_previous_track
                || self.frames_since_track_boundary >= ring_frames)
    }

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
                // Rescaling slots the callback is about to pop would step the
                // gain mid-buffer; fade out and silence callbacks around the
                // rewrite like seek/play/stop do, so a slow callback cannot
                // keep emitting old-gain samples while the ring is rewritten.
                let was_playing = self.shared.is_playing.load(Ordering::Acquire);
                if was_playing {
                    self.fade_output_out();
                }
                self.shared.is_playing.store(false, Ordering::Release);
                // SeqCst pair with the callback's reader count: either it sees
                // the pending rewrite and skips its pop, or we see its reader.
                self.shared
                    .ring_rewrite_pending
                    .store(true, Ordering::SeqCst);
                while self.shared.ring_reader_active.load(Ordering::SeqCst) != 0 {
                    thread::yield_now();
                }
                self.shared.pcm_ring.scale_unread(ratio);
                self.shared
                    .ring_rewrite_pending
                    .store(false, Ordering::SeqCst);
                self.fade_output_in();
                self.shared.is_playing.store(was_playing, Ordering::Release);
            }
            if self.active_crossfade.is_none() && self.pending_offset <= self.pending_samples.len()
            {
                apply_gain(&mut self.pending_samples[self.pending_offset..], ratio);
            }
        }
        if let Some(cf) = self.active_crossfade.as_mut() {
            let cf_ratio = gain_ratio(cf.next_replay_gain, self.replay_gain_mode, mode);
            apply_gain(&mut cf.next_resampled_buf[cf.next_offset..], cf_ratio);
        }
        self.replay_gain_mode = mode;
    }

    // Only the current stream owns this receiver. Stop and replacement drop it,
    // so an old read can never put samples into the new stream.
    fn receive_network_packet(&mut self) -> AudioResult<bool> {
        let Some(rx) = &self.pending_read else {
            return Ok(true);
        };
        match rx.recv_timeout(Duration::from_millis(2)) {
            Ok((decoder, result)) => {
                self.pending_read = None;
                self.decoder = Some(decoder);
                result.map(|_| true)
            }
            Err(mpsc::RecvTimeoutError::Timeout) => Ok(false),
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                self.pending_read = None;
                Err(AudioError::Message("HTTP decoder stopped".into()))
            }
        }
    }

    fn read_packet(&mut self) -> AudioResult<Option<bool>> {
        if self
            .decoder
            .as_ref()
            .is_some_and(SymphoniaDecoder::needs_network_packet)
        {
            let runtime = http_source::media_runtime()?;
            let mut decoder = self.decoder.take().expect("checked above");
            let (tx, rx) = mpsc::sync_channel(1);
            self.pending_read = Some(rx);
            runtime.spawn_blocking(move || {
                let result = decoder.buffer_packet();
                let _ = tx.send((decoder, result));
            });
        }
        if !self.receive_network_packet()? {
            return Ok(None);
        }
        let Some(decoder) = self.decoder.as_mut() else {
            return Ok(None);
        };
        self.raw_buf.clear();
        decoder.decode_next(&mut self.raw_buf).map(Some)
    }

    // A decoder can reach EOF seconds before its last buffered frame plays. A
    // successor queued in that interval uses the same audible boundary as an
    // early preload; never overwrite an earlier, still-inaudible promotion.
    fn try_promote_gapless(&mut self) -> bool {
        if self.pending_gapless_track.is_some() {
            return false;
        }
        let Some((next_dec, next_track)) = self.preloaded.take() else {
            return false;
        };
        let boundary = self.written_frames_in_track;
        self.settle_radio_gapless();
        let end = self.clean_source_end();
        let row = self.radio_preload.take();
        self.radio
            .gapless(&self.shared.radio_render, row, end, boundary);
        self.resampler
            .reconfigure(next_dec.sample_rate(), next_dec.channels());
        self.decoder = Some(next_dec);
        self.decoder_eof = false;
        self.decoder_failed = false;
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
            self.shared.played_frames.store(0, Ordering::Release);
            let snapshot = self.state.lock().ok().map(|mut guard| {
                guard.duration_ms = next_track.duration_ms;
                guard.position_ms = 0;
                guard.current_track = Some(next_track);
                guard.clone()
            });
            if let Some(st) = snapshot {
                self.emit_playback_changed(&st);
            }
            // No audible boundary (idle/headless stream): the player
            // must still advance its queue and preload the next track.
            self.notify_promotion();
        }
        true
    }

    fn pump_decoder_once(&mut self) -> bool {
        self.pump_decoder_step(false)
    }

    fn pump_decoder_step(&mut self, allow_full_ring: bool) -> bool {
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

        if !allow_full_ring && self.shared.pcm_ring.available_write() < 2048 {
            return false;
        }

        if self.decoder_eof {
            if !self.decoder_failed {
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
                if self.try_promote_gapless() {
                    return true;
                }
            }

            if self.shared.pcm_ring.available_read() == 0
                || !self.shared.stream_active.load(Ordering::Acquire)
            {
                // A tiny B can be drained by the same callback that acknowledges
                // A. Let the worker observe the boundary and the player adopt B
                // before publishing terminal EOF. No wait or lock on the callback.
                if self.shared.stream_active.load(Ordering::Acquire)
                    && (self.pending_gapless_track.is_some()
                        || self.shared.promotion_notices.load(Ordering::Acquire) != 0)
                {
                    return false;
                }
                // Even an unknown-duration stream is now terminal: a seek
                // arriving before the queued notice must recover the track.
                self.settle_radio_gapless();
                if !self.decoder_failed && self.shared.stream_active.load(Ordering::Acquire) {
                    let end = self.clean_source_end();
                    if let Some(row) = self.radio.finish(
                        &self.shared.radio_render,
                        end,
                        self.written_frames_in_track,
                        self.output_rate,
                    ) {
                        self.emit_radio(row, RadioSignal::Completed);
                    }
                }
                self.radio.invalidate(&self.shared.radio_render);
                self.terminal_transport = true;
                self.shared.awaiting_frontend.store(true, Ordering::Release);
                self.shared.is_playing.store(false, Ordering::Release);
                let snapshot = self.state.lock().ok().map(|mut guard| {
                    guard.is_playing = false;
                    guard.is_paused = false;
                    guard.position_ms = if self.decoder_failed {
                        // The worker snapshot otherwise retains zero (or the previous
                        // seek); recover from PCM actually consumed by the output.
                        let played = self.shared.position_ms();
                        if guard.duration_ms > 0 {
                            played.min(guard.duration_ms)
                        } else {
                            played
                        }
                    } else {
                        guard.duration_ms
                    };
                    guard.clone()
                });
                self.pause_output_stream();
                self.decoder = None;
                let end = if self.decoder_failed {
                    TransportEnd::DecodeError
                } else {
                    TransportEnd::Eof
                };
                self.decoder_eof = false;
                self.decoder_failed = false;
                if let Some(st) = snapshot {
                    self.emit_playback_changed(&st);
                }
                self.send_eof_notice(false, end);
            }
            return false;
        }

        match self.read_packet() {
            Ok(None) => false,
            Ok(Some(true)) => {
                let dec = self.decoder.as_ref().expect("decoded packet");
                if dec.radio_tainted() {
                    self.radio.invalidate(&self.shared.radio_render);
                }
                let (dec_rate, dec_channels) = (dec.sample_rate(), dec.channels());
                self.resampled_buf.clear();
                if dec_rate != self.resampler.src_rate()
                    || dec_channels != self.resampler.src_channels()
                {
                    self.resampler.reconfigure_with_tail(
                        dec_rate,
                        dec_channels,
                        &mut self.resampled_buf,
                    );
                }
                self.resampler.set_source_layout(dec.channel_layout());
                self.resampler
                    .process(&self.raw_buf, &mut self.resampled_buf);
                apply_gain(
                    &mut self.resampled_buf,
                    self.replay_gain.linear_gain(self.replay_gain_mode),
                );

                let ch = self.output_channels.max(1);
                let chunk_frames = (self.resampled_buf.len() / ch) as u64;

                if self.active_crossfade.is_none() {
                    let cf_secs = self
                        .shared
                        .crossfade_seconds
                        .load(Ordering::Acquire)
                        .min(10);
                    if let Some((decoder, track)) = self
                        .preloaded
                        .as_ref()
                        .filter(|_| cf_secs > 0 && self.current_track_duration_ms > 0)
                    {
                        let total_frames = self
                            .current_track_duration_ms
                            .saturating_mul(self.output_rate as u64)
                            / 1000;
                        let requested_fade =
                            (cf_secs as u64).saturating_mul(self.output_rate as u64);
                        // A short incoming track needs a solo portion too. Prefer
                        // the duration of the opened media to stale library tags.
                        let incoming_ms = match decoder.duration_ms() {
                            0 => track.duration_ms,
                            ms => ms,
                        };
                        let mut effective_fade = requested_fade.min(total_frames / 2);
                        if incoming_ms > 0 {
                            let half_incoming =
                                incoming_ms.saturating_mul(u64::from(self.output_rate)) / 2000;
                            effective_fade = effective_fade.min(half_incoming);
                        }
                        let fade_start = total_frames.saturating_sub(effective_fade);

                        if effective_fade > 0
                            && self.decoded_frames_in_track.saturating_add(chunk_frames)
                                > fade_start
                        {
                            if let Some((next_dec, next_track)) = self.preloaded.take() {
                                // Mixed frames cannot be credited to either attempt.
                                self.radio.invalidate(&self.shared.radio_render);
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
                    .is_some_and(ActiveCrossfade::is_complete)
                {
                    if let Some(cf) = self.active_crossfade.take() {
                        self.promote_crossfade_track(cf);
                    }
                }
                true
            }
            Ok(Some(false)) => {
                self.resampled_buf.clear();
                self.resampler.finish(&mut self.resampled_buf);
                if !self.resampled_buf.is_empty() {
                    apply_gain(
                        &mut self.resampled_buf,
                        self.replay_gain.linear_gain(self.replay_gain_mode),
                    );
                    let ch = self.output_channels.max(1);
                    let frames = (self.resampled_buf.len() / ch) as u64;
                    if let Some(cf) = self.active_crossfade.as_mut() {
                        cf.mix_in_place(&mut self.resampled_buf, ch, self.replay_gain_mode);
                    }
                    self.decoded_frames_in_track =
                        self.decoded_frames_in_track.saturating_add(frames);
                    self.push_resampled_to_ring();
                    // The tail must be queued before publishing a gapless boundary.
                    return true;
                }
                self.decoder_eof = true;
                self.active_crossfade.is_some() || self.try_promote_gapless()
            }
            Err(err) => {
                log::error!("[AudioEngine] Decode failure: {}", err);
                self.radio.invalidate(&self.shared.radio_render);
                self.active_crossfade = None;
                self.decoder_eof = true;
                self.decoder_failed = true;
                false
            }
        }
    }
}

fn run_output_device_watchdog(cmd_tx: Sender<EngineCommand>, stop: Receiver<()>) {
    if cfg!(target_os = "android") {
        return;
    }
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

struct WorkerArgs {
    sink: Arc<dyn EventSink>,
    eof_callback: Arc<Mutex<Option<EofCallback>>>,
    eof_tx: Sender<EofNotice>,
    output_device_callback: Arc<Mutex<Option<OutputDeviceCallback>>>,
    enable_audio: bool,
}

fn run_audio_worker(
    cmd_tx: Sender<EngineCommand>,
    cmd_rx: Receiver<EngineCommand>,
    state: Arc<Mutex<PlaybackState>>,
    shared: Arc<SharedAudio>,
    args: WorkerArgs,
) {
    let mut ctx = WorkerContext {
        state,
        shared,
        sink: args.sink,
        eof_callback: args.eof_callback,
        eof_tx: args.eof_tx,
        output_device_callback: args.output_device_callback,
        cmd_tx,
        enable_audio: args.enable_audio,
        audio_initialized: false,
        last_reopen: None,
        watchdog_stop: None,
        watchdog: None,
        _stream: None,
        stream_started: false,
        remote_output_prime_until: None,
        output_rate: DEFAULT_SAMPLE_RATE,
        output_channels: DEFAULT_CHANNELS,
        output_device_name: String::new(),
        preferred_device: None,
        requested_device: None,
        decoder: None,
        pending_read: None,
        preloaded: None,
        active_crossfade: None,
        pending_gapless_track: None,
        radio: Attempts::default(),
        radio_start: None,
        radio_preload: None,
        observed_transitions: 0,
        resampler: Resampler::new(
            DEFAULT_SAMPLE_RATE,
            DEFAULT_CHANNELS,
            DEFAULT_SAMPLE_RATE,
            DEFAULT_CHANNELS,
        ),
        raw_buf: Vec::with_capacity(8192),
        resampled_buf: Vec::with_capacity(8192),
        pending_samples: Vec::new(),
        pending_offset: 0,
        written_frames_in_track: 0,
        decoded_frames_in_track: 0,
        current_track_duration_ms: 0,
        decoder_eof: false,
        decoder_failed: false,
        terminal_transport: false,
        replay_gain: ReplayGainValues::default(),
        replay_gain_mode: ReplayGainMode::Off,
        ring_may_hold_previous_track: false,
        frames_since_track_boundary: 0,
    };

    loop {
        ctx.expire_remote_output_prime(Instant::now());
        let is_playing = ctx.shared.is_playing.load(Ordering::Acquire);
        if ctx.enable_audio {
            if is_playing && !ctx.stream_started {
                ctx.ensure_stream_running();
            }
            if ctx.shared.stream_active.load(Ordering::Acquire) {
                ctx.last_reopen = None;
            } else if is_playing
                && ctx
                    .last_reopen
                    .is_none_or(|t| t.elapsed() >= Duration::from_secs(1))
            {
                ctx.last_reopen = Some(Instant::now());
                ctx.shared.worker_busy.store(true, Ordering::Release);
                ctx.reopen_output_stream();
                ctx.shared.worker_busy.store(false, Ordering::Release);
            } else if !is_playing {
                ctx.last_reopen = None;
            }
        }

        ctx.sync_replay_gain_mode();
        ctx.check_gapless_transition();
        ctx.settle_radio_gapless();

        if is_playing {
            let mut iterations = 0;
            while iterations < 8 && ctx.pump_decoder_once() {
                iterations += 1;
            }
        }

        let cmd = if is_playing {
            let timeout = if ctx.pending_offset < ctx.pending_samples.len()
                || ctx.written_frames_in_track == 0
            {
                Duration::from_millis(2)
            } else if ctx.shared.pcm_ring.available_write() < PCM_RING_CAPACITY / 2 {
                Duration::from_millis(30)
            } else {
                Duration::from_millis(5)
            };
            match cmd_rx.recv_timeout(timeout) {
                Ok(cmd) => Some(cmd),
                Err(mpsc::RecvTimeoutError::Timeout) => None,
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        } else if let Some(until) = ctx.remote_output_prime_until {
            match cmd_rx.recv_timeout(until.saturating_duration_since(Instant::now())) {
                Ok(cmd) => Some(cmd),
                Err(mpsc::RecvTimeoutError::Timeout) => None,
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        } else {
            match cmd_rx.recv() {
                Ok(cmd) => Some(cmd),
                Err(_) => break,
            }
        };

        if let Some(cmd) = cmd {
            let defer_drain = matches!(
                &cmd,
                EngineCommand::Play { .. }
                    | EngineCommand::PlayPrepared { .. }
                    | EngineCommand::Resume { .. }
                    | EngineCommand::Seek { .. }
            );
            ctx.shared.worker_busy.store(true, Ordering::Release);
            if !dispatch_command(&mut ctx, cmd) {
                break;
            }
            if !(defer_drain && ctx.shared.is_playing.load(Ordering::Acquire)) {
                while let Ok(next_cmd) = cmd_rx.try_recv() {
                    if !dispatch_command(&mut ctx, next_cmd) {
                        return;
                    }
                }
            }
            ctx.shared.worker_busy.store(false, Ordering::Release);
        }
    }
}

fn dispatch_command(ctx: &mut WorkerContext, cmd: EngineCommand) -> bool {
    if matches!(
        &cmd,
        EngineCommand::Play { .. } | EngineCommand::Stop { .. }
    ) {
        ctx.shared.transport_epoch.fetch_add(1, Ordering::AcqRel);
    }
    if matches!(
        &cmd,
        EngineCommand::Play { .. }
            | EngineCommand::Stop { .. }
            | EngineCommand::Pause { .. }
            | EngineCommand::Resume { .. }
    ) {
        ctx.shared.awaiting_frontend.store(false, Ordering::Release);
    }
    match cmd {
        EngineCommand::Play {
            track,
            http_options,
            radio,
            reply,
        } => {
            ctx.radio_start = radio;
            let _ = reply.send(ctx.handle_play(track, http_options));
            ctx.radio_start = None;
        }
        EngineCommand::AcknowledgeTerminal { epoch, reply } => {
            // Only consume the frontend notice, never stop or bump the epoch:
            // a newer prepared selection may still be arriving for this epoch.
            let owned = ctx.terminal_transport
                && ctx.shared.transport_epoch.load(Ordering::Acquire) == epoch
                && ctx.shared.awaiting_frontend.swap(false, Ordering::AcqRel);
            let _ = reply.send(Ok(owned));
        }
        EngineCommand::PrepareRemoteOutput {
            epoch,
            timing,
            current,
        } => {
            ctx.handle_prepare_remote_output(epoch, timing, current.as_ref());
        }
        EngineCommand::PlayPrepared {
            track,
            media,
            epoch,
            radio,
            reply,
        } => {
            ctx.radio_start = radio;
            let _ = reply.send(ctx.handle_play_prepared(track, media, epoch));
            ctx.radio_start = None;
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
            // handle_seek clears awaiting_frontend and bumps the epoch once a
            // seek supersedes a terminal EOF, so a failed seek keeps any queued
            // EOF notice valid.
            let _ = reply.send(ctx.handle_seek(position_ms));
        }
        EngineCommand::SetVolume { volume, reply } => {
            let _ = reply.send(ctx.handle_set_volume(volume));
        }
        EngineCommand::PreloadNext { track, row, reply } => {
            let result = ctx.handle_preload_next(track);
            ctx.radio_preload = ctx.preloaded.as_ref().and(row);
            let _ = reply.send(result);
        }
        EngineCommand::RadioSkipAtClick { entry_id, reply } => {
            let token = if !ctx.decoder_failed && ctx.pending_gapless_track.is_none() {
                ctx.radio.quick_skip_at_click(
                    &ctx.shared.radio_render,
                    &entry_id,
                    ctx.written_frames_in_track,
                    ctx.output_rate,
                )
            } else {
                None
            };
            let _ = reply.send(Ok(token));
        }
        EngineCommand::FeedbackHandoff { reply } => {
            let path = if ctx.discard_uncommitted_preload() {
                None
            } else {
                ctx.active_crossfade
                    .as_ref()
                    .map(|fade| fade.next_track.path.clone())
                    .or_else(|| ctx.pending_gapless_track.as_ref().map(|t| t.path.clone()))
                    .or_else(|| {
                        ctx.state
                            .lock()
                            .ok()
                            .and_then(|s| s.current_track.as_ref().map(|t| t.path.clone()))
                    })
            };
            let _ = reply.send(Ok(path));
        }
        EngineCommand::DiscardUncommittedPreload { reply } => {
            let _ = reply.send(Ok(ctx.discard_uncommitted_preload()));
        }
        EngineCommand::SetOutputDevice { device, reply } => {
            let _ = reply.send(ctx.handle_set_output_device(device));
        }
        EngineCommand::SetRestoredTrack {
            track,
            position_ms,
            reply,
        } => {
            let _ = reply.send(ctx.handle_set_restored_track(track, position_ms));
        }
        EngineCommand::DeviceWatch { default_name } => {
            ctx.handle_device_watch(default_name);
        }
        #[cfg(test)]
        EngineCommand::SimulateEof => ctx.notify_eof(),
        #[cfg(test)]
        EngineCommand::SimulatePromotionNotice { reply } => {
            ctx.notify_promotion();
            let _ = reply.send(Ok(()));
        }
        EngineCommand::Shutdown => {
            ctx.shared.is_playing.store(false, Ordering::Release);
            ctx.stop_watchdog();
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

    struct RecordingSink {
        events: Mutex<Vec<CoreEvent>>,
    }

    impl RecordingSink {
        fn new() -> Arc<Self> {
            Arc::new(Self {
                events: Mutex::new(Vec::new()),
            })
        }

        fn events(&self) -> Vec<CoreEvent> {
            self.events.lock().expect("sink lock").clone()
        }
    }

    impl EventSink for RecordingSink {
        fn emit(&self, event: CoreEvent) {
            if let Ok(mut guard) = self.events.lock() {
                guard.push(event);
            }
        }
    }

    fn test_worker_context() -> WorkerContext {
        let (cmd_tx, _cmd_rx) = mpsc::channel();
        let (eof_tx, _eof_rx) = mpsc::channel();
        WorkerContext {
            state: Arc::new(Mutex::new(PlaybackState::default())),
            shared: Arc::new(SharedAudio::new()),
            sink: Arc::new(NullEventSink),
            eof_callback: Arc::new(Mutex::new(None)),
            eof_tx,
            output_device_callback: Arc::new(Mutex::new(None)),
            cmd_tx,
            enable_audio: true,
            audio_initialized: false,
            last_reopen: None,
            watchdog_stop: None,
            watchdog: None,
            _stream: None,
            stream_started: false,
            remote_output_prime_until: None,
            output_rate: 48_000,
            output_channels: 2,
            output_device_name: String::new(),
            preferred_device: None,
            requested_device: None,
            decoder: None,
            pending_read: None,
            preloaded: None,
            active_crossfade: None,
            pending_gapless_track: None,
            radio: Attempts::default(),
            radio_start: None,
            radio_preload: None,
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
            decoder_failed: false,
            terminal_transport: false,
            replay_gain: ReplayGainValues::default(),
            replay_gain_mode: ReplayGainMode::Off,
            ring_may_hold_previous_track: false,
            frames_since_track_boundary: 0,
        }
    }

    fn drain_until_terminal_eof(
        ctx: &mut WorkerContext,
        eof_rx: &mpsc::Receiver<EofNotice>,
    ) -> EofNotice {
        let mut out = vec![0.0_f32; 4096];
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            // The natural EOF finalizer waits until every buffered frame played.
            while ctx.shared.pcm_ring.pop_slice(&mut out, ctx.output_channels) > 0 {}
            ctx.pump_decoder_once();
            if let Ok(notice) = eof_rx.try_recv() {
                return notice;
            }
            assert!(Instant::now() < deadline, "track never reached natural EOF");
            thread::yield_now();
        }
    }

    #[test]
    fn stalled_http_packet_does_not_block_pause_or_survive_stop() {
        use std::io::Read;
        use std::net::TcpListener;
        let wav = write_test_wav("stalled-http", 44_100, 2, 2.0, 440.0);
        let bytes = fs::read(&wav).unwrap();
        fs::remove_file(wav).unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/audio.wav", listener.local_addr().unwrap());
        let (release, wait) = mpsc::channel();
        let server = thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let mut request = [0; 4096];
            assert!(socket.read(&mut request).unwrap() > 0);
            write!(socket, "HTTP/1.1 200 OK\r\nContent-Type: audio/wav\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", bytes.len()).unwrap();
            socket.write_all(&bytes[..65536]).unwrap();
            // No more data until the worker has processed Stop.
            wait.recv_timeout(Duration::from_secs(5)).unwrap();
        });
        let mut ctx = test_worker_context();
        ctx.decoder = Some(SymphoniaDecoder::open(&url).unwrap());
        ctx.state.lock().unwrap().current_track = Some(Track {
            path: url,
            ..Default::default()
        });
        ctx.shared.is_playing.store(true, Ordering::Release);
        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            assert!(Instant::now() < deadline);
            ctx.pump_decoder_once();
            if ctx.pending_read.is_some() && ctx.written_frames_in_track > 0 {
                break;
            }
        }
        assert!(ctx.handle_pause().unwrap().is_paused);
        assert!(ctx.handle_resume().unwrap().is_playing);
        ctx.handle_stop().unwrap();
        assert!(ctx.pending_read.is_none());
        release.send(()).unwrap();
        server.join().unwrap();
        assert!(!ctx.pump_decoder_once());
        assert!(ctx.decoder.is_none());
    }

    #[test]
    fn decoder_failure_is_dispatched_once_with_epoch() {
        let mut ctx = test_worker_context();
        let (eof_tx, eof_rx) = mpsc::channel();
        ctx.eof_tx = eof_tx;
        let (tx, rx) = mpsc::channel();
        *ctx.eof_callback.lock().unwrap() = Some(Arc::new(move |epoch, end| {
            tx.send((epoch, end)).unwrap();
        }));
        ctx.shared.is_playing.store(true, Ordering::Release);
        ctx.decoder_eof = true;
        ctx.decoder_failed = true;
        ctx.pump_decoder_once();
        let notice = eof_rx.recv_timeout(Duration::from_secs(1)).unwrap();
        dispatch_eof_notice(&ctx.shared, notice);
        assert_eq!(rx.recv().unwrap().1, TransportEnd::DecodeError);
        ctx.pump_decoder_once();
        assert!(eof_rx.try_recv().is_err());
    }

    #[test]
    fn headless_eof_callback_can_release_the_last_engine_reference() {
        let engine = Arc::new(AudioEngine::new_with_options(RecordingSink::new(), false));
        let last = Mutex::new(Some(Arc::clone(&engine)));
        let (tx, rx) = mpsc::channel();
        engine.set_eof_callback(Arc::new(move || {
            drop(last.lock().unwrap().take());
            tx.send(()).unwrap();
        }));
        let commands = engine.cmd_tx.clone();
        drop(engine);
        commands.send(EngineCommand::SimulateEof).unwrap();
        rx.recv_timeout(Duration::from_secs(2))
            .expect("dropping the engine must not wait for its own EOF thread");
    }

    #[test]
    fn remote_output_prime_rejects_headless_stale_cancelled_and_audible_transports() {
        let mut ctx = test_worker_context();
        let epoch = ctx.shared.transport_epoch.load(Ordering::Acquire);
        assert!(ctx.can_prepare_remote_output(epoch));
        ctx.handle_prepare_remote_output(epoch, None, &|| false);
        assert!(ctx._stream.is_none());
        assert!(!ctx.audio_initialized);
        ctx.handle_prepare_remote_output(epoch.wrapping_add(1), None, &|| true);
        assert!(ctx._stream.is_none());
        ctx.enable_audio = false;
        ctx.handle_prepare_remote_output(epoch, None, &|| true);
        assert!(ctx._stream.is_none());
        ctx.enable_audio = true;
        ctx.shared.is_playing.store(true, Ordering::Release);
        ctx.handle_prepare_remote_output(epoch, None, &|| true);
        assert!(ctx._stream.is_none());
        assert!(ctx.shared.is_playing.load(Ordering::Acquire));
        assert_eq!(ctx.shared.transport_epoch.load(Ordering::Acquire), epoch);
    }

    #[test]
    fn remote_output_prime_deadline_is_bounded_and_never_renews_or_mutates_transport() {
        let mut ctx = test_worker_context();
        let epoch = ctx.shared.transport_epoch.load(Ordering::Acquire);
        let now = Instant::now();
        let deadline = now + REMOTE_OUTPUT_PRIME_TTL;
        ctx.remote_output_prime_until = Some(deadline);
        ctx.handle_prepare_remote_output(epoch, None, &|| true);
        assert_eq!(ctx.remote_output_prime_until, Some(deadline));
        ctx.shared.played_frames.store(19, Ordering::Release);
        ctx.shared.pcm_ring.push_slice(&[0.1, -0.1], 2);
        ctx.expire_remote_output_prime(deadline - Duration::from_millis(1));
        assert_eq!(ctx.remote_output_prime_until, Some(deadline));
        ctx.expire_remote_output_prime(deadline);
        assert_eq!(ctx.remote_output_prime_until, None);
        assert_eq!(ctx.shared.transport_epoch.load(Ordering::Acquire), epoch);
        assert_eq!(ctx.shared.played_frames.load(Ordering::Acquire), 19);
        assert_eq!(ctx.shared.pcm_ring.available_read(), 2);
        assert!(!ctx.shared.is_playing.load(Ordering::Acquire));
        assert!(ctx.state.lock().unwrap().current_track.is_none());
    }

    #[test]
    fn idle_output_callback_never_consumes_pcm_or_advances_clock_during_prime() {
        let shared = SharedAudio::new();
        let mut dsp = CallbackState::new(48_000);
        shared.pcm_ring.push_slice(&[0.9, -0.9, 0.5, -0.5], 2);
        shared.played_frames.store(73, Ordering::Release);
        let mut out = [1.0_f32; 4];
        fill_audio_callback_with_meter(&mut out, &shared, 2, &mut dsp);
        assert_eq!(out, [0.0; 4]);
        assert_eq!(shared.pcm_ring.available_read(), 4);
        assert_eq!(shared.played_frames.load(Ordering::Acquire), 73);
        assert!(!shared.is_playing.load(Ordering::Acquire));
    }

    #[test]
    fn headless_engine_never_opens_hardware_and_rejects_play() {
        let sink = RecordingSink::new();
        let engine = AudioEngine::new_with_options(sink.clone(), false);

        let wav = write_test_wav("headless_disabled", 48_000, 2, 0.2, 440.0);
        let play_err = engine.play(preload_track(&wav));
        assert!(
            play_err.is_err(),
            "headless engine (enable_audio=false) must refuse play without touching hardware"
        );
        let dev_err = engine.set_output_device(None);
        assert!(
            dev_err.is_err(),
            "headless engine (enable_audio=false) must refuse set_output_device"
        );

        let vol_state = engine.set_volume(0.5).expect("volume works headless");
        assert!((vol_state.volume - 0.5).abs() < 1e-6);
        let state = engine.get_state().expect("get_state");
        assert!(!state.is_playing);
        let progress = engine.get_progress().expect("get_progress");
        assert!(!progress.is_playing);
        assert_eq!(progress.meters.level, 0.0);
        assert_eq!(progress.meters.mid_level, 0.0);
        assert_eq!(progress.meters.side_level, 0.0);
        assert!(sink.events().is_empty());

        let _ = fs::remove_file(wav);
    }

    #[test]
    fn replay_gain_mode_change_rescales_queued_audio_immediately() {
        let mut ctx = test_worker_context();
        ctx.replay_gain = ReplayGainValues {
            track_gain: Some(-6.020_6),
            track_peak: Some(1.0),
            album_gain: Some(0.0),
            album_peak: Some(1.0),
        };
        ctx.replay_gain_mode = ReplayGainMode::Track;
        ctx.shared
            .replay_gain_mode
            .store(ReplayGainMode::Track as u32, Ordering::Release);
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

        ctx.sync_replay_gain_mode();
        assert!((ctx.pending_samples[0] - 0.5).abs() < 1e-4);
    }

    #[test]
    fn replay_gain_change_leaves_previous_track_ring_audio_alone() {
        let mut ctx = test_worker_context();
        ctx.replay_gain = ReplayGainValues {
            track_gain: Some(-6.020_6),
            track_peak: Some(1.0),
            album_gain: Some(0.0),
            album_peak: Some(1.0),
        };
        ctx.replay_gain_mode = ReplayGainMode::Track;
        ctx.shared
            .replay_gain_mode
            .store(ReplayGainMode::Track as u32, Ordering::Release);
        ctx.shared.pcm_ring.push_slice(&[0.25, -0.25], 2);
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

    #[test]
    fn replay_gain_rescale_silences_callbacks_before_rewriting_the_ring() {
        let shared = Arc::new(SharedAudio::new());
        shared.set_volume(1.0);
        shared.is_playing.store(true, Ordering::Release);
        let mut ctx = test_worker_context();
        ctx.shared = Arc::clone(&shared);
        ctx.replay_gain = ReplayGainValues {
            track_gain: Some(-6.020_6),
            track_peak: Some(1.0),
            album_gain: Some(0.0),
            album_peak: Some(1.0),
        };
        ctx.replay_gain_mode = ReplayGainMode::Track;
        shared
            .replay_gain_mode
            .store(ReplayGainMode::Track as u32, Ordering::Release);
        shared.pcm_ring.push_slice(&[0.25, -0.25, 0.25, -0.25], 2);

        // Simulate a callback mid-pop: the worker must wait at the gate before
        // rewriting the ring, and callbacks during the gate must output silence.
        shared.ring_reader_active.fetch_add(1, Ordering::SeqCst);
        let reader = {
            let shared = Arc::clone(&shared);
            thread::spawn(move || {
                let deadline = Instant::now() + Duration::from_secs(5);
                while !shared.ring_rewrite_pending.load(Ordering::SeqCst) {
                    assert!(
                        Instant::now() < deadline,
                        "worker never entered rewrite gate"
                    );
                    thread::yield_now();
                }
                assert!(!shared.is_playing.load(Ordering::Acquire));
                let mut dsp = CallbackState::at_full_gain(48_000);
                let mut out = [0.5_f32; 8];
                fill_audio_callback_with_meter(&mut out, &shared, 2, &mut dsp);
                assert!(
                    out.iter().all(|&sample| sample == 0.0),
                    "a callback during the replay-gain gate must output silence"
                );
                let mut popped = [0.0_f32; 2];
                assert_eq!(shared.pcm_ring.pop_slice(&mut popped, 2), 2);
                assert!(
                    (popped[0] - 0.25).abs() < 1e-6,
                    "ring was rewritten while a reader was still active"
                );
                shared.ring_reader_active.fetch_sub(1, Ordering::Release);
            })
        };

        shared
            .replay_gain_mode
            .store(ReplayGainMode::Album as u32, Ordering::Release);
        ctx.sync_replay_gain_mode();
        reader.join().expect("reader thread");

        assert!(shared.is_playing.load(Ordering::Acquire));
        assert!(!shared.ring_rewrite_pending.load(Ordering::SeqCst));
        assert_eq!(shared.ring_reader_active.load(Ordering::SeqCst), 0);
        assert_eq!(
            shared.output_fade_target_bits.load(Ordering::Acquire),
            1.0_f32.to_bits()
        );
        let mut out = [0.0_f32; 2];
        assert_eq!(shared.pcm_ring.pop_slice(&mut out, 2), 2);
        assert!((out[0] - 0.5).abs() < 1e-4, "scaled left = {}", out[0]);
        assert!((out[1] + 0.5).abs() < 1e-4, "scaled right = {}", out[1]);
    }

    #[test]
    fn callback_skips_pop_while_ring_rewrite_is_pending() {
        let shared = SharedAudio::new();
        shared.set_volume(1.0);
        shared.is_playing.store(true, Ordering::Release);
        shared.pcm_ring.push_slice(&[0.25, -0.25], 2);
        shared.ring_rewrite_pending.store(true, Ordering::SeqCst);
        let mut dsp = CallbackState::at_full_gain(48_000);
        let mut out = [0.5_f32; 4];
        fill_audio_callback_with_meter(&mut out, &shared, 2, &mut dsp);
        assert!(out.iter().all(|&sample| sample == 0.0));
        assert_eq!(shared.ring_reader_active.load(Ordering::SeqCst), 0);
        assert_eq!(
            shared.pcm_ring.available_read(),
            2,
            "callback popped ring slots while a rewrite was pending"
        );
    }

    #[test]
    fn callback_stops_and_silences_remaining_chunks_when_paused_mid_buffer() {
        let shared = Arc::new(SharedAudio::new());
        shared.set_volume(1.0);
        shared.is_playing.store(true, Ordering::Release);
        shared.pcm_ring.push_slice(&vec![0.5_f32; 4096], 2);
        let calls = Arc::new(AtomicUsize::new(0));
        {
            let calls = Arc::clone(&calls);
            *shared.chunk_hook.lock().unwrap() = Some(Box::new(move |shared: &SharedAudio| {
                if calls.fetch_add(1, Ordering::SeqCst) == 0 {
                    shared.is_playing.store(false, Ordering::Release);
                }
            }));
        }
        let mut dsp = CallbackState::at_full_gain(48_000);
        // 1024 samples at 2 channels is two 512-sample chunks.
        let mut out = [0.5_f32; 1024];
        fill_audio_callback_with_meter(&mut out, &shared, 2, &mut dsp);
        assert!(out[..512].iter().any(|&sample| sample != 0.0));
        assert!(
            out[512..].iter().all(|&sample| sample == 0.0),
            "remaining chunks must be silenced after pause"
        );
        assert_eq!(
            shared.pcm_ring.available_read(),
            4096 - 512,
            "only the first chunk may pop after the pause guard engages"
        );
        assert_eq!(dsp.fade.gain, 0.0);
        assert!(!dsp.master.initialized);
    }

    #[test]
    fn weak_memory_publication_guards_keep_their_acquire_and_fence_order() {
        // x86 TSO hides ARM reorderings; assert the source-level ordering
        // constructs that establish happens-before for the callback.
        let audio = include_str!("mod.rs").replace("\r\n", "\n");
        let audio_prod = audio
            .split("\n#[cfg(test)]\nmod tests")
            .next()
            .expect("production audio source");
        assert!(audio_prod.contains(
            "let fade_target = SharedAudio::load_unit_acquire(&shared.output_fade_target_bits);"
        ));
        let helper_start = audio_prod
            .find("fn load_unit_acquire")
            .expect("fade target acquire loader");
        assert!(
            audio_prod[helper_start..helper_start + 260].contains("slot.load(Ordering::Acquire)")
        );

        let ring = include_str!("ring_buffer.rs").replace("\r\n", "\n");
        let ring_prod = ring
            .split("\n#[cfg(test)]\nmod tests")
            .next()
            .expect("production ring source");
        fn method<'a>(source: &'a str, signature: &str) -> &'a str {
            let start = source
                .find(signature)
                .unwrap_or_else(|| panic!("missing {signature}"));
            let end = source[start..]
                .find("\n    }")
                .unwrap_or_else(|| panic!("unterminated {signature}"));
            &source[start..start + end]
        }
        let pop = method(ring_prod, "pub fn pop_slice");
        let copy = pop
            .find("self.buf[idx].load(Ordering::Relaxed)")
            .expect("slot copy");
        let fence = pop.find("fence(Ordering::SeqCst)").expect("pop fence");
        let recheck = pop
            .find("self.flush_pending.load(Ordering::Acquire)")
            .expect("post-copy flush recheck");
        assert!(copy < fence && fence < recheck);

        let flush = method(ring_prod, "pub fn request_flush");
        let flag = flush
            .find("self.flush_pending.store(true, Ordering::Release)")
            .expect("flush flag store");
        let fence = flush.find("fence(Ordering::SeqCst)").expect("flush fence");
        assert!(flag < fence);
    }

    #[test]
    fn play_with_another_path_drops_a_stale_preloaded_track() {
        for (label, crossfade_seconds, pause_previous) in [
            ("gapless", 0_u32, false),
            ("crossfade", 2, false),
            ("paused", 0, true),
        ] {
            let label = format!("stale_preload_{label}");
            let previous_wav = write_test_wav(&format!("{label}_previous"), 48_000, 2, 0.5, 550.0);
            let stale_wav = write_test_wav(&format!("{label}_stale"), 48_000, 2, 0.5, 660.0);
            let played_wav = write_test_wav(&format!("{label}_played"), 48_000, 2, 0.2, 440.0);
            let mut ctx = test_worker_context();
            let (eof_tx, eof_rx) = mpsc::channel();
            ctx.eof_tx = eof_tx;
            *ctx.eof_callback.lock().unwrap() = Some(Arc::new(|_, _| {}));
            ctx.audio_initialized = true;
            ctx.shared.set_volume(1.0);
            ctx.shared.meter_enabled.store(false, Ordering::Relaxed);
            ctx.shared
                .crossfade_seconds
                .store(crossfade_seconds, Ordering::Release);
            let previous = Track {
                id: 1,
                ..preload_track(&previous_wav)
            };
            let stale = Track {
                id: 2,
                ..preload_track(&stale_wav)
            };
            let played = Track {
                id: 3,
                ..preload_track(&played_wav)
            };
            assert!(
                ctx.handle_play(previous, None)
                    .expect("play previous")
                    .is_playing
            );
            if pause_previous {
                ctx.handle_pause().expect("pause previous");
            }
            ctx.handle_preload_next(Some(stale.clone()))
                .expect("preload stale track");
            assert!(ctx.preloaded.is_some());
            let state = ctx.handle_play(played, None).expect("play another path");
            assert_eq!(state.current_track.as_ref().map(|t| t.id), Some(3));
            assert!(
                ctx.preloaded.is_none(),
                "handle_play must drop a preloaded track from another transport"
            );

            let mut out = vec![0.0_f32; 4096];
            let mut notices = Vec::new();
            let deadline = Instant::now() + Duration::from_secs(5);
            loop {
                assert!(
                    ctx.active_crossfade
                        .as_ref()
                        .is_none_or(|cf| cf.next_track.id != stale.id),
                    "stale preload mixed into active crossfade"
                );
                assert!(
                    ctx.pending_gapless_track
                        .as_ref()
                        .is_none_or(|track| track.id != stale.id),
                    "stale preload promoted as gapless successor"
                );
                while ctx.shared.pcm_ring.pop_slice(&mut out, 2) > 0 {}
                ctx.pump_decoder_once();
                while let Ok(notice) = eof_rx.try_recv() {
                    notices.push(notice);
                }
                if ctx.decoder.is_none()
                    && notices
                        .iter()
                        .any(|notice| notice.3 == TransportEnd::Eof && !notice.2)
                {
                    break;
                }
                assert!(Instant::now() < deadline, "played track never reached EOF");
                thread::yield_now();
            }
            assert!(
                notices.iter().all(|notice| !notice.2),
                "stale preload produced a promotion notice"
            );
            assert_eq!(
                notices.last().map(|notice| notice.3),
                Some(TransportEnd::Eof)
            );
            assert_eq!(
                ctx.snapshot_state()
                    .expect("state")
                    .current_track
                    .map(|track| track.id),
                Some(3)
            );
            drop(ctx);
            let _ = fs::remove_file(previous_wav);
            let _ = fs::remove_file(stale_wav);
            let _ = fs::remove_file(played_wav);
        }
    }

    #[test]
    fn play_after_terminal_eof_drops_a_stale_preloaded_track() {
        let previous_wav = write_test_wav("stale_after_eof_previous", 48_000, 2, 0.3, 550.0);
        let stale_wav = write_test_wav("stale_after_eof_stale", 48_000, 2, 0.5, 660.0);
        let played_wav = write_test_wav("stale_after_eof_played", 48_000, 2, 0.2, 440.0);
        let mut ctx = test_worker_context();
        let (eof_tx, eof_rx) = mpsc::channel();
        ctx.eof_tx = eof_tx;
        *ctx.eof_callback.lock().unwrap() = Some(Arc::new(|_, _| {}));
        ctx.audio_initialized = true;
        ctx.shared.set_volume(1.0);
        ctx.shared.meter_enabled.store(false, Ordering::Relaxed);
        ctx.shared.stream_active.store(true, Ordering::Release);
        let previous = Track {
            id: 1,
            ..preload_track(&previous_wav)
        };
        assert!(
            ctx.handle_play(previous, None)
                .expect("play previous")
                .is_playing
        );
        let notice = drain_until_terminal_eof(&mut ctx, &eof_rx);
        assert_eq!(notice.3, TransportEnd::Eof);
        assert!(ctx.decoder.is_none());
        assert!(ctx.shared.awaiting_frontend.load(Ordering::Acquire));
        assert!(ctx.terminal_transport);
        ctx.handle_preload_next(Some(Track {
            id: 2,
            ..preload_track(&stale_wav)
        }))
        .expect("preload stale track");
        assert!(ctx.preloaded.is_some());
        // Play clears awaiting_frontend before the handler runs; the terminal
        // state itself must still reject the stale preload.
        ctx.shared.awaiting_frontend.store(false, Ordering::Release);
        let state = ctx
            .handle_play(
                Track {
                    id: 3,
                    ..preload_track(&played_wav)
                },
                None,
            )
            .expect("play after terminal EOF");
        assert_eq!(state.current_track.as_ref().map(|t| t.id), Some(3));
        assert!(ctx.preloaded.is_none());
        assert!(!ctx.terminal_transport);
        drop(ctx);
        let _ = fs::remove_file(previous_wav);
        let _ = fs::remove_file(stale_wav);
        let _ = fs::remove_file(played_wav);
    }

    #[test]
    fn acknowledged_terminal_can_handoff_to_prepared_decoder_at_its_resume_offset() {
        let wav = write_test_wav("resumed_prepared", 48_000, 2, 0.7, 440.0);
        let mut ctx = test_worker_context();
        ctx.audio_initialized = true;
        ctx.terminal_transport = true;
        ctx.shared.awaiting_frontend.store(true, Ordering::Release);
        ctx.shared.transport_epoch.store(12, Ordering::Release);
        let ack = |ctx: &mut WorkerContext, epoch| {
            let (tx, rx) = mpsc::channel();
            assert!(dispatch_command(
                ctx,
                EngineCommand::AcknowledgeTerminal { epoch, reply: tx }
            ));
            rx.recv().unwrap().unwrap()
        };
        assert!(!ack(&mut ctx, 11));
        assert!(ctx.shared.awaiting_frontend.load(Ordering::Acquire));
        assert!(ack(&mut ctx, 12));
        assert!(!ctx.shared.awaiting_frontend.load(Ordering::Acquire));
        let mut media = PreparedPlayback::open_at(wav.to_str().unwrap(), None, 350).unwrap();
        let expected = media.position_ms;
        assert!(expected.abs_diff(350) < 30);
        media.terminal_handoff = true;
        let st = ctx
            .handle_play_prepared(preload_track(&wav), media, 12)
            .unwrap()
            .unwrap();
        assert!(st.is_playing);
        assert_eq!(st.position_ms, expected);
        assert_eq!(ctx.shared.position_ms(), expected);
        assert!(!ack(&mut ctx, 12));
        assert!(ctx.shared.is_playing.load(Ordering::Acquire));
        drop(ctx);
        fs::remove_file(wav).unwrap();
    }

    #[test]
    fn play_after_terminal_decode_error_or_unknown_duration_drops_a_stale_preloaded_track() {
        for (label, decoder_failed) in [("decode_error", true), ("unknown_duration", false)] {
            let stale_wav = write_test_wav(
                &format!("stale_terminal_{label}_stale"),
                48_000,
                2,
                0.5,
                660.0,
            );
            let played_wav = write_test_wav(
                &format!("stale_terminal_{label}_played"),
                48_000,
                2,
                0.2,
                440.0,
            );
            let mut ctx = test_worker_context();
            let (eof_tx, eof_rx) = mpsc::channel();
            ctx.eof_tx = eof_tx;
            *ctx.eof_callback.lock().unwrap() = Some(Arc::new(|_, _| {}));
            ctx.audio_initialized = true;
            ctx.shared.set_volume(1.0);
            ctx.shared.meter_enabled.store(false, Ordering::Relaxed);
            ctx.shared.is_playing.store(true, Ordering::Release);
            {
                let mut guard = ctx.state.lock().unwrap();
                guard.current_track = Some(Track {
                    id: 1,
                    ..preload_track(&stale_wav)
                });
                guard.duration_ms = if decoder_failed { 500 } else { 0 };
                guard.is_playing = true;
            }
            ctx.shared
                .output_sample_rate
                .store(48_000, Ordering::Release);
            ctx.shared.played_frames.store(9_600, Ordering::Release);
            ctx.decoder_eof = true;
            ctx.decoder_failed = decoder_failed;
            ctx.pump_decoder_once();
            let notice = eof_rx.try_recv().expect("terminal notice");
            let expected_end = if decoder_failed {
                TransportEnd::DecodeError
            } else {
                TransportEnd::Eof
            };
            if decoder_failed {
                assert_eq!(
                    ctx.state.lock().unwrap().position_ms,
                    200,
                    "capture consumed PCM, not last seek"
                );
            }
            assert_eq!(notice.3, expected_end);
            assert!(ctx.terminal_transport);
            assert!(ctx.shared.awaiting_frontend.load(Ordering::Acquire));
            assert!(ctx.decoder.is_none());
            ctx.handle_preload_next(Some(Track {
                id: 2,
                ..preload_track(&stale_wav)
            }))
            .expect("preload stale track");
            assert!(ctx.preloaded.is_some());
            ctx.shared.awaiting_frontend.store(false, Ordering::Release);
            let state = ctx
                .handle_play(
                    Track {
                        id: 3,
                        ..preload_track(&played_wav)
                    },
                    None,
                )
                .expect("play after terminal state");
            assert_eq!(state.current_track.as_ref().map(|t| t.id), Some(3));
            assert!(
                ctx.preloaded.is_none(),
                "stale preload survived terminal {label}"
            );
            assert!(!ctx.terminal_transport);
            drop(ctx);
            let _ = fs::remove_file(stale_wav);
            let _ = fs::remove_file(played_wav);
        }
    }

    #[test]
    fn seek_after_natural_eof_reopens_the_track_and_supersedes_the_queued_notice() {
        for (label, clear_awaiting) in [("awaiting", false), ("terminal", true)] {
            let wav = write_test_wav(&format!("seek_after_eof_{label}"), 48_000, 2, 0.5, 440.0);
            let mut ctx = test_worker_context();
            let (eof_tx, eof_rx) = mpsc::channel();
            ctx.eof_tx = eof_tx;
            *ctx.eof_callback.lock().unwrap() = Some(Arc::new(|_, _| {}));
            ctx.audio_initialized = true;
            ctx.shared.set_volume(1.0);
            ctx.shared.meter_enabled.store(false, Ordering::Relaxed);
            ctx.shared.stream_active.store(true, Ordering::Release);
            let track = Track {
                id: 42,
                ..preload_track(&wav)
            };
            assert!(ctx.handle_play(track, None).expect("play").is_playing);
            let notice = drain_until_terminal_eof(&mut ctx, &eof_rx);
            assert_eq!(notice.3, TransportEnd::Eof);
            assert!(!notice.2);
            let eof_epoch = notice.1;
            assert_eq!(
                ctx.shared.transport_epoch.load(Ordering::Acquire),
                eof_epoch
            );
            assert!(ctx.shared.awaiting_frontend.load(Ordering::Acquire));
            assert!(ctx.decoder.is_none());
            assert!(!ctx.shared.is_playing.load(Ordering::Acquire));
            if clear_awaiting {
                // The player/worker ordering must recover even if another path
                // cleared the flag while the state is still at terminal EOF.
                ctx.shared.awaiting_frontend.store(false, Ordering::Release);
            }

            let target_ms = 200;
            let state = ctx
                .handle_seek(target_ms)
                .expect("seek supersedes terminal EOF");
            assert!(
                state.is_playing,
                "engine must decode again at the seek target"
            );
            assert!(!state.is_paused);
            assert_eq!(state.current_track.as_ref().map(|t| t.id), Some(42));
            assert!(
                (state.position_ms as i64 - target_ms as i64).abs() <= 30,
                "position {}",
                state.position_ms
            );
            assert!(ctx.decoder.is_some());
            assert!(ctx.shared.is_playing.load(Ordering::Acquire));
            assert!(!ctx.shared.awaiting_frontend.load(Ordering::Acquire));
            assert!(!ctx.terminal_transport);
            assert_ne!(
                ctx.shared.transport_epoch.load(Ordering::Acquire),
                eof_epoch
            );
            assert!(
                ctx.shared.pcm_ring.available_read() >= 48_000 / 10 * 2,
                "seek must prefill audio after a terminal EOF"
            );

            let fresh = drain_until_terminal_eof(&mut ctx, &eof_rx);
            assert_eq!(fresh.3, TransportEnd::Eof);
            assert!(!fresh.2);
            assert_ne!(fresh.1, eof_epoch, "fresh EOF must carry the new epoch");
            assert_eq!(
                fresh.1,
                ctx.shared.transport_epoch.load(Ordering::Acquire),
                "fresh EOF must keep the seek's epoch"
            );
            drop(ctx);
            let _ = fs::remove_file(wav);
        }

        // Seeking after Stop must not resurrect the stopped track.
        let wav = write_test_wav("seek_after_stop", 48_000, 2, 0.5, 440.0);
        let mut ctx = test_worker_context();
        ctx.audio_initialized = true;
        ctx.shared.set_volume(1.0);
        ctx.shared.meter_enabled.store(false, Ordering::Relaxed);
        assert!(
            ctx.handle_play(preload_track(&wav), None)
                .unwrap()
                .is_playing
        );
        ctx.handle_stop().expect("stop");
        let state = ctx.handle_seek(200).expect("seek after stop");
        assert!(!state.is_playing);
        assert!(!state.is_paused);
        assert!(ctx.decoder.is_none());
        assert!(!ctx.shared.is_playing.load(Ordering::Acquire));
        drop(ctx);
        let _ = fs::remove_file(wav);
    }

    #[test]
    fn seek_while_playing_keeps_a_queued_promotion_notice_valid() {
        let wav = write_test_wav("seek_keeps_promotion", 48_000, 2, 0.5, 440.0);
        let mut ctx = test_worker_context();
        let (eof_tx, eof_rx) = mpsc::channel();
        ctx.eof_tx = eof_tx;
        let (callback_tx, callback_rx) = mpsc::channel();
        *ctx.eof_callback.lock().unwrap() = Some(Arc::new(move |epoch, end| {
            callback_tx.send((epoch, end)).unwrap();
        }));
        ctx.audio_initialized = true;
        ctx.shared.set_volume(1.0);
        ctx.shared.meter_enabled.store(false, Ordering::Relaxed);
        let track = Track {
            id: 7,
            ..preload_track(&wav)
        };
        assert!(ctx.handle_play(track, None).expect("play").is_playing);
        let epoch = ctx.shared.transport_epoch.load(Ordering::Acquire);
        // The worker promoted the successor and queued its notice; the user
        // seeks before the Player handles that notice.
        ctx.notify_promotion();
        let notice = eof_rx.try_recv().expect("promotion notice queued");
        assert!(notice.2);
        assert_eq!(notice.1, epoch);
        let state = ctx.handle_seek(200).expect("seek while playing");
        assert!(state.is_playing);
        assert_eq!(
            ctx.shared.transport_epoch.load(Ordering::Acquire),
            epoch,
            "a live seek must not invalidate a queued promotion notice"
        );
        dispatch_eof_notice(&ctx.shared, notice);
        let (received_epoch, end) = callback_rx.try_recv().expect("promotion callback");
        assert_eq!(received_epoch, epoch);
        assert_eq!(end, TransportEnd::Eof);
        assert_eq!(ctx.shared.promotion_notices.load(Ordering::Acquire), 0);
        drop(ctx);
        let _ = fs::remove_file(wav);
    }

    fn write_test_wav(
        name: &str,
        sample_rate: u32,
        channels: u16,
        duration_secs: f32,
        freq: f32,
    ) -> PathBuf {
        write_two_tone_wav(name, sample_rate, channels, duration_secs, 0.0, freq, freq)
    }

    fn write_two_tone_wav(
        name: &str,
        sample_rate: u32,
        channels: u16,
        first_secs: f32,
        second_secs: f32,
        first_hz: f32,
        second_hz: f32,
    ) -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "ciacco_core_test_{}_{}.wav",
            std::process::id(),
            name
        ));
        let first_frames = (sample_rate as f32 * first_secs) as u32;
        let num_frames = first_frames + (sample_rate as f32 * second_secs) as u32;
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
        f.write_all(&1u16.to_le_bytes()).unwrap();
        f.write_all(&channels.to_le_bytes()).unwrap();
        f.write_all(&sample_rate.to_le_bytes()).unwrap();
        f.write_all(&byte_rate.to_le_bytes()).unwrap();
        f.write_all(&block_align.to_le_bytes()).unwrap();
        f.write_all(&bits_per_sample.to_le_bytes()).unwrap();
        f.write_all(b"data").unwrap();
        f.write_all(&data_size.to_le_bytes()).unwrap();

        let rate = sample_rate.max(1);
        for i in 0..num_frames {
            let freq = if i < first_frames {
                first_hz
            } else {
                second_hz
            };
            // Integer Hz tones restart in phase every second; keep the argument
            // small so f32 precision holds over long files.
            let phase = 2.0 * PI * freq * (i % rate) as f32 / rate as f32;
            let sample_i16 = (phase.sin() * 24_000.0) as i16;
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
    fn failed_seek_before_audible_gapless_swap_preserves_next_decoder() {
        let mut ctx = test_worker_context();
        let a = write_test_wav("failed_seek_gapless_old", 32_000, 1, 0.05, 300.0);
        let b = write_test_wav("failed_seek_gapless_next", 48_000, 2, 0.2, 500.0);
        let mut old = preload_track(&a);
        old.duration_ms = 10_000; // cached duration exceeds the real file's end
        let mut next = preload_track(&b);
        next.duration_ms = 200;
        {
            let mut s = ctx.state.lock().unwrap();
            s.duration_ms = old.duration_ms;
            s.current_track = Some(old);
        }
        ctx.pending_gapless_track = Some(next.clone());
        ctx.decoder = Some(SymphoniaDecoder::open(&next.path).unwrap());
        ctx.current_track_duration_ms = next.duration_ms;
        let err = ctx.handle_seek(9_000).unwrap_err();
        assert!(err.to_string().contains("Seek failed"), "{err}");
        let live_rate = ctx.decoder.as_ref().map(|d| d.sample_rate());
        let live_duration = ctx.current_track_duration_ms;
        drop(ctx);
        fs::remove_file(a).unwrap();
        fs::remove_file(b).unwrap();
        assert_eq!(
            live_rate,
            Some(48_000),
            "failed seek must preserve the staged incoming track"
        );
        assert_eq!(live_duration, 200);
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
            duration_ms: 0,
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
    fn preload_next_and_restored_track_never_panic() {
        let wav_path = write_test_wav("preload", 48_000, 2, 0.5, 880.0);
        let engine = AudioEngine::new();

        assert!(engine.preload_next(Some(preload_track(&wav_path))).is_ok());
        assert!(engine.preload_next(None).is_ok());

        let _ = fs::remove_file(wav_path);
    }

    #[test]
    fn restored_track_leaves_playback_unopened() {
        let engine = AudioEngine::new();
        let track = Track {
            path: "C:/no/such/file.flac".into(),
            title: "Restored".into(),
            duration_ms: 200_000,
            ..Default::default()
        };

        engine
            .set_restored_track(track, 42_000)
            .expect("restore metadata must never fail");

        let state = engine.get_state().expect("state");
        assert!(state.current_track.is_none(), "audio must stay unopened");
        assert!(!state.is_playing && !state.is_paused);
    }

    #[test]
    fn drained_gapless_successor_publishes_promotion_before_terminal_eof() {
        for already_drained in [false, true] {
            let mut ctx = test_worker_context();
            let (tx, rx) = mpsc::channel();
            ctx.eof_tx = tx;
            *ctx.eof_callback.lock().unwrap() = Some(Arc::new(|_, _| {}));
            ctx.shared.is_playing.store(true, Ordering::Release);
            ctx.shared.stream_active.store(true, Ordering::Release);
            ctx.decoder_eof = true;
            ctx.pending_gapless_track = Some(Track {
                id: 2,
                ..Track::default()
            });
            ctx.shared
                .gapless_boundary_frames
                .store(1, Ordering::Release);
            if already_drained {
                // The last A frame was counted just before the worker published the
                // boundary. B has no samples left to wake up frame accounting.
                ctx.shared.played_frames.store(1, Ordering::Release);
                ctx.pump_decoder_once();
                assert!(
                    rx.try_recv().is_err(),
                    "terminal notice overtook the boundary"
                );
            } else {
                // A tiny B and the tail of A fit inside a single real callback.
                assert_eq!(ctx.shared.pcm_ring.push_slice(&[0.25; 4], 2), 4);
            }
            let mut dsp = CallbackState::at_full_gain(48_000);
            fill_audio_callback_with_meter(&mut [0.0_f32; 4], &ctx.shared, 2, &mut dsp);
            // A callback may finish after the tick's transition check but before
            // the worker observes the empty ring; preserve the two notice types.
            ctx.pump_decoder_once();
            ctx.check_gapless_transition();
            ctx.pump_decoder_once();
            let promotion = rx.try_recv().expect("promotion must be the first notice");
            assert!(promotion.2, "terminal notice overtook adoption of B");
            assert!(rx.try_recv().is_err());
            assert!(ctx.snapshot_state().unwrap().is_playing);
            dispatch_eof_notice(&ctx.shared, promotion);
            ctx.pump_decoder_once();
            assert!(!rx.try_recv().expect("terminal EOF after adoption").2);
            assert!(rx.try_recv().is_err());
            assert!(!ctx.snapshot_state().unwrap().is_playing);
        }
    }

    // Drive real decoding and the real render callback against an in-memory
    // output. Polling AudioEngine on CI can miss a short track that the worker
    // decodes to EOF immediately when there is no audio device to pace it.
    fn verify_preloaded_transition(
        name: &str,
        crossfade_seconds: u32,
        outgoing_ms: u64,
        incoming_ms: u64,
        expected_start_ms: u64,
        preload_after_decode: bool,
    ) {
        const RATE: u32 = 48_000;
        const CH: usize = 2;
        const TONE_WINDOW: usize = 2_400; // 50 ms: whole cycles at 440 Hz and 660 Hz.
        let frames = |ms: u64| (ms * u64::from(RATE) / 1000) as usize;
        let strength = |samples: &[f32], hz: f64| {
            let (sin, cos) = samples.iter().step_by(CH).enumerate().fold(
                (0.0, 0.0),
                |(sin, cos), (i, &sample)| {
                    let phase = std::f64::consts::TAU * hz * i as f64 / f64::from(RATE);
                    let sample = f64::from(sample);
                    (sin + sample * phase.sin(), cos + sample * phase.cos())
                },
            );
            2.0 * sin.hypot(cos) / (samples.len() / CH) as f64
        };

        let wav_a = write_test_wav(
            &format!("{name}_a"),
            RATE,
            CH as u16,
            outgoing_ms as f32 / 1000.0,
            440.0,
        );
        let wav_b = write_test_wav(
            &format!("{name}_b"),
            RATE,
            CH as u16,
            incoming_ms as f32 / 1000.0,
            660.0,
        );
        let mut ctx = test_worker_context();
        // install_decoder still opens and primes the real file decoder.
        ctx.audio_initialized = true;
        let (eof_tx, eof_rx) = mpsc::channel();
        ctx.eof_tx = eof_tx;
        *ctx.eof_callback.lock().unwrap() = Some(Arc::new(|_, _| {}));
        ctx.shared
            .crossfade_seconds
            .store(crossfade_seconds, Ordering::Release);
        ctx.shared.set_volume(1.0);
        ctx.shared.meter_enabled.store(false, Ordering::Relaxed);

        let track_a = Track {
            id: 10,
            ..preload_track(&wav_a)
        };
        let track_b = Track {
            id: 11,
            ..preload_track(&wav_b)
        };
        if !preload_after_decode {
            ctx.handle_preload_next(Some(track_b.clone()))
                .expect("preload B");
        }
        let started = ctx.handle_play(track_a, None).expect("play A");
        assert!(started.is_playing);
        assert_eq!(started.duration_ms, outgoing_ms);
        ctx.shared.stream_active.store(true, Ordering::Release);
        if preload_after_decode {
            for _ in 0..64 {
                ctx.pump_decoder_once();
                if ctx.decoder_eof {
                    break;
                }
            }
            assert!(ctx.decoder_eof && ctx.shared.pcm_ring.available_read() > 0);
            ctx.handle_preload_next(Some(track_b.clone()))
                .expect("preload B while A is still audible");
        }

        for _ in 0..64 {
            if ctx.pending_gapless_track.is_some() {
                break;
            }
            assert!(
                ctx.pump_decoder_once(),
                "decoder stalled before the transition"
            );
        }
        assert_eq!(
            ctx.pending_gapless_track.as_ref().map(|track| track.id),
            Some(11),
            "the decoder must stage the preloaded track",
        );
        let boundary = frames(outgoing_ms);
        assert_eq!(
            ctx.shared.gapless_boundary_frames.load(Ordering::Acquire),
            boundary as u64
        );

        let mut dsp = CallbackState::at_full_gain(RATE);
        let mut outgoing = vec![0.0_f32; boundary * CH];
        let (before_boundary, last_frame) = outgoing.split_at_mut((boundary - 1) * CH);
        for block in before_boundary.chunks_mut(480 * CH) {
            fill_audio_callback_with_meter(block, &ctx.shared, CH, &mut dsp);
        }
        ctx.check_gapless_transition();
        assert_eq!(ctx.snapshot_state().unwrap().current_track.unwrap().id, 10);
        assert!(
            eof_rx.try_recv().is_err(),
            "must not advance before A is audible"
        );

        fill_audio_callback_with_meter(last_frame, &ctx.shared, CH, &mut dsp);
        ctx.check_gapless_transition();
        let promoted = ctx.snapshot_state().expect("transition state");
        assert!(promoted.is_playing);
        let current = promoted.current_track.expect("preloaded track is current");
        assert_eq!(current.id, 11);
        assert_eq!(current.path, track_b.path);
        assert_eq!(promoted.position_ms, expected_start_ms);
        let notice = eof_rx.try_recv().expect("promotion notifies the queue");
        assert!(notice.2);
        assert_eq!(notice.3, TransportEnd::Eof);
        dispatch_eof_notice(&ctx.shared, notice);
        ctx.check_gapless_transition();
        assert!(
            eof_rx.try_recv().is_err(),
            "only one promotion per boundary"
        );

        // Both tones must be audible mid-fade, while a gapless transition
        // must not mix B into A. In both cases B must start without silence.
        let first_window = &outgoing[..TONE_WINDOW * CH];
        assert!(strength(first_window, 440.0) > 0.5);
        assert!(strength(first_window, 660.0) < 0.03);
        let test_window = if crossfade_seconds > 0 {
            let middle = frames(outgoing_ms - expected_start_ms / 2);
            let overlap =
                &outgoing[(middle - TONE_WINDOW / 2) * CH..(middle + TONE_WINDOW / 2) * CH];
            assert!(strength(overlap, 440.0) > 0.25);
            assert!(strength(overlap, 660.0) > 0.25);
            None
        } else {
            Some(&outgoing[(boundary - TONE_WINDOW) * CH..])
        };
        if let Some(window) = test_window {
            assert!(strength(window, 440.0) > 0.5);
            assert!(strength(window, 660.0) < 0.03);
        }

        for _ in 0..64 {
            if ctx.shared.pcm_ring.available_read() >= TONE_WINDOW * CH {
                break;
            }
            assert!(
                ctx.pump_decoder_once(),
                "decoder stalled after the transition"
            );
        }
        assert!(ctx.shared.pcm_ring.available_read() >= TONE_WINDOW * CH);
        let mut incoming = vec![0.0_f32; TONE_WINDOW * CH];
        for block in incoming.chunks_mut(480 * CH) {
            fill_audio_callback_with_meter(block, &ctx.shared, CH, &mut dsp);
        }
        assert!(strength(&incoming, 660.0) > 0.5);
        assert!(strength(&incoming, 440.0) < 0.03);
        assert_eq!(
            ctx.snapshot_state().unwrap().position_ms,
            expected_start_ms + 50
        );

        drop(ctx);
        let _ = fs::remove_file(wav_a);
        let _ = fs::remove_file(wav_b);
    }

    #[test]
    fn gapless_preload_advances_to_next_track_on_eof() {
        verify_preloaded_transition("gapless", 0, 80, 500, 0, false);
    }

    #[test]
    fn gapless_accepts_preload_after_decoder_eof_before_audible_eof() {
        verify_preloaded_transition("gapless_late", 0, 80, 500, 0, true);
    }

    #[test]
    fn seek_on_full_ring_resumes_with_audio() {
        const RATE: u32 = 48_000;
        const CH: usize = 2;
        // 2 s of 440 Hz then 8 s of 880 Hz; the ring holds ~5.5 s, so the seek
        // past the tone boundary still has almost 5 s left to decode.
        let wav = write_two_tone_wav("seek_full_ring", RATE, CH as u16, 2.0, 8.0, 440.0, 880.0);
        let mut ctx = test_worker_context();
        ctx.audio_initialized = true;
        ctx.shared.set_volume(1.0);
        ctx.shared.meter_enabled.store(false, Ordering::Relaxed);
        let track = Track {
            id: 7,
            ..preload_track(&wav)
        };
        assert!(ctx.handle_play(track, None).expect("play").is_playing);
        // A live callback defers the flush to its next pop, the full-ring case.
        ctx.shared.stream_active.store(true, Ordering::Release);
        for _ in 0..512 {
            if ctx.shared.pcm_ring.available_write() < 2048 {
                break;
            }
            assert!(
                ctx.pump_decoder_once(),
                "decoder stalled while filling the ring"
            );
        }
        assert!(
            ctx.shared.pcm_ring.available_write() < 2048,
            "the ring must be near full before the seek"
        );

        let seek_ms = 5_000;
        let state = ctx.handle_seek(seek_ms).expect("seek while playing");
        assert!((4_900..=5_100).contains(&state.position_ms));
        let want_frames = u64::from(RATE) / 10;
        assert!(
            ctx.shared.played_frames.load(Ordering::Acquire)
                >= (seek_ms - 100) * u64::from(RATE) / 1000,
            "seek must reposition the playhead near the target"
        );
        assert!(
            ctx.shared.pcm_ring.available_read() >= want_frames as usize * CH,
            "seek must prefill ~100 ms instead of leaving dead samples for the callback"
        );
        let played_before = ctx.shared.played_frames.load(Ordering::Acquire);

        // A fresh callback fades in from silence over ~4 ms at the start.
        let mut dsp = CallbackState::new(RATE);
        let mut out = vec![0.0_f32; want_frames as usize * CH];
        fill_audio_callback_with_meter(&mut out, &ctx.shared, CH, &mut dsp);
        assert_eq!(
            ctx.shared.played_frames.load(Ordering::Acquire),
            played_before + want_frames
        );

        let strength = |samples: &[f32], hz: f64| {
            let (sin, cos) = samples.iter().step_by(CH).enumerate().fold(
                (0.0, 0.0),
                |(sin, cos), (i, &sample)| {
                    let phase = std::f64::consts::TAU * hz * i as f64 / f64::from(RATE);
                    let sample = f64::from(sample);
                    (sin + sample * phase.sin(), cos + sample * phase.cos())
                },
            );
            2.0 * sin.hypot(cos) / (samples.len() / CH) as f64
        };
        let audible = &out[200 * CH..];
        let second_tone = strength(audible, 880.0);
        let first_tone = strength(audible, 440.0);
        assert!(
            second_tone > 0.5,
            "post-seek buffer is silent: {second_tone}"
        );
        assert!(
            second_tone > first_tone * 4.0,
            "post-seek audio is not the second tone: 880 Hz {second_tone}, 440 Hz {first_tone}"
        );

        drop(ctx);
        let _ = fs::remove_file(wav);
    }

    #[test]
    fn callback_underrun_outputs_silence_without_skipping_frames_on_refill() {
        let shared = SharedAudio::new();
        shared.is_playing.store(true, Ordering::Release);
        shared.set_volume(1.0);
        let mut dsp = CallbackState::at_full_gain(48_000);
        let mut out = [f32::NAN; 8];
        for (index, sample) in [0.25_f32, -0.125].into_iter().enumerate() {
            shared.pcm_ring.push_slice(&[sample; 2], 2);
            fill_audio_callback_with_meter(&mut out, &shared, 2, &mut dsp);
            assert_eq!(out, [sample, sample, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
            assert_eq!(
                shared.played_frames.load(Ordering::Acquire),
                index as u64 + 1
            );
        }
        assert!(shared.is_playing.load(Ordering::Acquire));
    }

    #[test]
    fn equalizer_and_crossfade_controls_clamp_and_roundtrip() {
        let engine = AudioEngine::new();
        assert_eq!(engine.get_equalizer(), EqSettings::default());

        engine.set_equalizer(EqSettings {
            enabled: true,
            preset: "bass-boost".to_string(),
            bands: [20.0, 6.0, 3.0, 0.0, -2.0, -20.0, 1.5, 0.0, f32::NAN, 4.0],
            parametric_bands: vec![ParametricFilter {
                kind: FilterKind::HighPass,
                frequency: 80.0,
                gain_db: 0.0,
                q: 0.707,
            }],
            multiband: MultibandConfig {
                enabled: true,
                low_crossover_hz: 180.0,
                high_crossover_hz: 3200.0,
                ..MultibandConfig::default()
            },
            ..EqSettings::default()
        });
        let eq = engine.get_equalizer();
        assert!(eq.enabled);
        assert_eq!(eq.preset, "bass-boost");
        assert_eq!(
            eq.bands,
            [12.0, 6.0, 3.0, 0.0, -2.0, -12.0, 1.5, 0.0, 0.0, 4.0]
        );
        assert_eq!(eq.parametric_bands.len(), 1);
        assert_eq!(eq.parametric_bands[0].kind, FilterKind::HighPass);
        assert!(eq.multiband.enabled);
        assert_eq!(eq.multiband.low_crossover_hz, 180.0);

        engine.set_crossfade(25);
        engine.set_crossfade(4);
        engine.set_crossfade(0);
    }

    #[test]
    fn crossfade_transitions_smoothly_to_preloaded_track() {
        verify_preloaded_transition("crossfade", 1, 160, 500, 80, false);
    }

    #[test]
    fn crossfade_does_not_consume_the_entire_short_incoming_track() {
        verify_preloaded_transition("crossfade_short_in", 1, 800, 200, 100, false);
    }

    #[test]
    fn volume_preserved_across_gapless_crossfade_and_transport_transitions() {
        let wav_a = write_test_wav("vol_gapless_a", 48_000, 2, 0.08, 440.0);
        let wav_b = write_test_wav("vol_gapless_b", 48_000, 2, 0.4, 660.0);
        let wav_c = write_test_wav("vol_cf_a", 48_000, 2, 0.16, 520.0);
        let wav_d = write_test_wav("vol_cf_b", 48_000, 2, 0.4, 780.0);

        let sink = RecordingSink::new();
        let engine = AudioEngine::new_with_options(sink.clone(), true);
        let target_vol = 0.32_f32;
        let st = engine.set_volume(target_vol).expect("set volume");
        assert!((st.volume - target_vol).abs() < 1e-6);

        // Without an output device, the worker can decode a short track all the
        // way to EOF between polls. Observe the exact playing transition and
        // its volume in the event stream, not just the latest state.
        let wait_for_transition = |track_id, transition| {
            for _ in 0..75 {
                let cur = engine.get_state().expect("get state");
                assert!(
                    (cur.volume - target_vol).abs() < 1e-6,
                    "Volume drifted during {transition}: {}",
                    cur.volume
                );
                if let Some(snapshot) = sink.events().into_iter().find_map(|event| match event {
                    CoreEvent::PlaybackChanged(snapshot)
                        if snapshot.track_id == Some(track_id) && snapshot.playing =>
                    {
                        Some(snapshot)
                    }
                    _ => None,
                }) {
                    assert!(
                        (snapshot.volume - target_vol).abs() < 1e-6,
                        "Wrong volume at {transition} transition: {}",
                        snapshot.volume
                    );
                    return;
                }
                thread::sleep(Duration::from_millis(20));
            }
            panic!("Expected {transition} transition to track {track_id}");
        };

        engine.set_crossfade(0);
        let mut track_b = preload_track(&wav_b);
        track_b.id = 32;
        engine.preload_next(Some(track_b)).expect("preload B");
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

        wait_for_transition(32, "gapless");

        let paused = engine.pause().expect("pause");
        assert!((paused.volume - target_vol).abs() < 1e-6);
        let seeked = engine.seek(100).expect("seek");
        assert!((seeked.volume - target_vol).abs() < 1e-6);
        let resumed = engine.resume().expect("resume");
        assert!((resumed.volume - target_vol).abs() < 1e-6);
        let stopped = engine.stop().expect("stop");
        assert!((stopped.volume - target_vol).abs() < 1e-6);

        engine.set_crossfade(1);
        let mut track_d = preload_track(&wav_d);
        track_d.id = 33;
        engine.preload_next(Some(track_d)).expect("preload D");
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

        wait_for_transition(33, "crossfade");

        let _ = engine.stop();
        let _ = fs::remove_file(wav_a);
        let _ = fs::remove_file(wav_b);
        let _ = fs::remove_file(wav_c);
        let _ = fs::remove_file(wav_d);
    }

    #[test]
    fn eof_without_preload_finalizes_fires_callback_and_emits_event() {
        let wav = write_test_wav("eof_finalize", 48_000, 2, 0.08, 440.0);
        let sink = RecordingSink::new();
        let engine = Arc::new(AudioEngine::new_with_options(sink.clone(), true));

        let eof_fired = Arc::new(AtomicBool::new(false));
        let eof_flag = Arc::clone(&eof_fired);
        let weak_engine = Arc::downgrade(&engine);
        engine.set_eof_callback(Arc::new(move || {
            // Calling back into AudioEngine from the EOF callback must never deadlock.
            if let Some(eng) = weak_engine.upgrade() {
                let _ = eng.get_state();
            }
            eof_flag.store(true, Ordering::Release);
        }));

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
            if !st.is_playing && !st.is_paused && eof_fired.load(Ordering::Acquire) {
                finished = Some(st);
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }

        let st = finished.expect("track should finish and trigger EOF callback within 1.5s");
        assert_eq!(st.position_ms, st.duration_ms);
        assert!(st.duration_ms > 0);
        assert_eq!(st.current_track.as_ref().map(|t| t.id), Some(40));

        let events = sink.events();
        assert!(
            events.iter().any(|e| matches!(
                e,
                CoreEvent::PlaybackChanged(snap) if snap.track_id == Some(40) && snap.playing
            )),
            "expected PlaybackChanged(playing=true) on play"
        );
        assert!(
            events.iter().any(|e| matches!(
                e,
                CoreEvent::PlaybackChanged(snap) if snap.track_id == Some(40) && !snap.playing
            )),
            "expected PlaybackChanged(playing=false) on natural EOF"
        );

        let _ = engine.stop();
        let _ = fs::remove_file(wav);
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

        let wav_next = write_test_wav("cf_amp_next", 48_000, 2, 0.1, 1000.0);
        let next_dec = SymphoniaDecoder::open(&wav_next.to_string_lossy()).expect("open next");
        let mut cf = ActiveCrossfade::new(next_dec, Track::default(), 48_000, 2, 512);
        let mut mixed = vec![1.0_f32; 1024];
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
        assert!((values.linear_gain(ReplayGainMode::Album) - 1.25).abs() < 1e-4);

        let album_only = ReplayGainValues {
            album_gain: Some(6.0),
            ..Default::default()
        };
        assert!((album_only.linear_gain(ReplayGainMode::Track) - 1.0).abs() < 1e-6);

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
            let mut buf = vec![0.0_f32; 1024];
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
            "resume with no decoder must clear the track"
        );

        let _ = fs::remove_file(wav);
    }

    #[test]
    fn failed_play_stops_the_previous_track() {
        let wav = write_test_wav("failed_play", 48_000, 2, 1.0, 440.0);
        let missing = std::env::temp_dir().join(format!(
            "ciacco_core_test_{}_missing_play.wav",
            std::process::id()
        ));
        let engine = AudioEngine::new();

        engine.play(preload_track(&wav)).expect("play valid wav");
        let err = engine.play(preload_track(&missing));
        assert!(err.is_err(), "play of a missing path must fail");

        let st = engine.get_state().expect("get state");
        assert!(!st.is_playing);
        assert!(!st.is_paused);
        assert_eq!(st.position_ms, 0);

        let _ = engine.stop();
        let _ = fs::remove_file(wav);
    }

    #[test]
    fn failed_preload_drops_the_previous_preload() {
        let wav_a = write_test_wav("preload_fail_a", 48_000, 2, 0.08, 440.0);
        let wav_b = write_test_wav("preload_fail_b", 48_000, 2, 0.5, 660.0);
        let missing = std::env::temp_dir().join(format!(
            "ciacco_core_test_{}_missing_preload.wav",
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
        let _ = fs::remove_file(wav_a);
        let _ = fs::remove_file(wav_b);
    }

    #[test]
    fn zero_sample_rate_wav_returns_audio_error() {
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

        let _ = fs::remove_file(wav);
    }

    #[test]
    fn seek_panic_is_contained_and_ends_the_stream() {
        let wav = write_test_wav("seek_panic", 44_100, 2, 1.0, 440.0);
        let path = wav.to_string_lossy().into_owned();
        let mut dec = SymphoniaDecoder::open(&path).expect("open seek panic wav");

        dec.force_seek_panic_once();
        let seeked = dec.seek(500);
        assert!(
            seeked.is_err(),
            "a seek panic must surface as an AudioError, got {seeked:?}"
        );
        assert!(dec.is_eof());
        let mut out = Vec::new();
        assert!(matches!(dec.decode_next(&mut out), Ok(false)));

        let _ = fs::remove_file(wav);
    }

    #[test]
    fn failed_seek_on_dead_decoder_stops_instead_of_ending_silently() {
        let wav = write_test_wav("seek_dead_stop", 44_100, 2, 0.5, 440.0);
        let path = wav.to_string_lossy().into_owned();
        let mut ctx = test_worker_context();
        let mut dec = SymphoniaDecoder::open(&path).expect("open seek dead wav");
        dec.force_seek_panic_once();
        ctx.decoder = Some(dec);
        ctx.shared.is_playing.store(true, Ordering::Release);
        if let Ok(mut guard) = ctx.state.lock() {
            guard.is_playing = true;
            guard.duration_ms = 500;
        }

        let result = ctx.handle_seek(100);
        assert!(result.is_err(), "the seek panic must surface as an error");
        assert!(!ctx.shared.is_playing.load(Ordering::Acquire));
        assert!(ctx.decoder.is_none());
        let state = ctx.state.lock().expect("state");
        assert!(!state.is_playing && !state.is_paused);

        let _ = fs::remove_file(wav);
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

    #[test]
    fn callback_skips_meter_work_when_disabled() {
        let shared = SharedAudio::new();
        let mut dsp = CallbackState::at_full_gain(48_000);
        let mut out = vec![0.0_f32; 2048];

        shared.set_volume(0.5);
        shared.apply_equalizer(&EqSettings {
            auto_eq: Some(crate::models::AutoEqProfile {
                name: "test".into(),
                preamp_db: -6.0,
                filters: Vec::new(),
            }),
            auto_eq_enabled: true,
            ..Default::default()
        });
        shared.is_playing.store(true, Ordering::Release);

        let tone: Vec<f32> = (0..2048)
            .map(|i| 0.8 * (2.0 * PI * 60.0 * (i / 2) as f32 / 48_000.0).sin())
            .collect();
        let silence = vec![0.0_f32; 2048];
        let mut render = |shared: &SharedAudio, frames: &[f32], out: &mut [f32]| {
            shared.pcm_ring.push_slice(frames, 2);
            fill_audio_callback_with_meter(out, shared, 2, &mut dsp);
        };
        let peak_of = |out: &[f32]| out.iter().fold(0.0_f32, |peak, s| peak.max(s.abs()));

        for _ in 0..4 {
            render(&shared, &tone, &mut out);
        }
        let level = shared.level();
        assert!(level > 0.04, "tone should raise the level, got {level}");
        let analyzed = shared.meter_analyzed_frames.load(Ordering::Relaxed);
        assert!(analyzed > 0, "enabled meters should analyze frames");
        let kick_before = shared.kick_impulse();
        assert!(
            kick_before > 0.3,
            "bass hit should charge the kick envelope, got {kick_before}"
        );

        shared.meter_enabled.store(false, Ordering::Relaxed);
        out.fill(0.0);
        let frames_before = shared.played_frames.load(Ordering::Relaxed);
        for _ in 0..3 {
            render(&shared, &tone, &mut out);
        }
        let m = shared.meters();
        assert_eq!(m.level, 0.0);
        assert_eq!((m.level_low, m.level_mid, m.level_high), (0.0, 0.0, 0.0));
        assert_eq!(m.stereo_pan, 0.0);
        assert_eq!(m.kick_impulse, 0.0);
        assert_eq!(m.mid_level, 0.0);
        assert_eq!(m.side_level, 0.0);
        assert_eq!(m.transient_strength, 0.0);
        assert_eq!(m.spectral_centroid, 0.0);
        assert_eq!(
            shared.meter_analyzed_frames.load(Ordering::Relaxed),
            analyzed
        );
        assert!(shared.played_frames.load(Ordering::Relaxed) > frames_before);
        let peak = peak_of(&out);
        assert!((0.1..0.3).contains(&peak), "got {peak}");

        shared
            .output_fade_target_bits
            .store(0.0_f32.to_bits(), Ordering::Relaxed);
        render(&shared, &tone, &mut out);
        render(&shared, &tone, &mut out);
        assert!(peak_of(&out) < 0.01);
        shared
            .output_fade_target_bits
            .store(1.0_f32.to_bits(), Ordering::Relaxed);
        render(&shared, &tone, &mut out);
        render(&shared, &tone, &mut out);
        assert!(peak_of(&out) > 0.15);

        for slot in [
            &shared.level_bits,
            &shared.level_low_bits,
            &shared.level_mid_bits,
            &shared.level_high_bits,
            &shared.stereo_pan_bits,
            &shared.kick_impulse_bits,
            &shared.mid_level_bits,
            &shared.side_level_bits,
            &shared.transient_strength_bits,
            &shared.spectral_centroid_bits,
        ] {
            slot.store(0.5_f32.to_bits(), Ordering::Relaxed);
        }
        render(&shared, &silence, &mut out);
        let cleared = shared.meters();
        assert_eq!(cleared.level, 0.0);
        assert_eq!(cleared.mid_level, 0.0);
        assert_eq!(cleared.side_level, 0.0);
        assert_eq!(cleared.transient_strength, 0.0);
        assert_eq!(cleared.spectral_centroid, 0.0);

        shared.meter_enabled.store(true, Ordering::Relaxed);
        render(&shared, &silence, &mut out);
        assert!(shared.kick_impulse() < 0.1);

        for _ in 0..2 {
            render(&shared, &tone, &mut out);
        }
        assert!(shared.level() > 0.0);
    }

    #[test]
    fn svf_band_separation_and_kick_impulse_detects_bass_onset() {
        fn run_tone(freq_hz: f32) -> AudioMeters {
            let shared = SharedAudio::new();
            let mut dsp = CallbackState::at_full_gain(48_000);
            shared.set_volume(1.0);
            shared.is_playing.store(true, Ordering::Release);

            let mut out = vec![0.0_f32; 960];
            for block in 0..12 {
                let tone: Vec<f32> = (0..960)
                    .map(|i| {
                        let frame = block * 480 + (i / 2);
                        0.6 * (2.0 * PI * freq_hz * frame as f32 / 48_000.0).sin()
                    })
                    .collect();
                shared.pcm_ring.push_slice(&tone, 2);
                fill_audio_callback_with_meter(&mut out, &shared, 2, &mut dsp);
            }
            shared.meters()
        }

        let m_60 = run_tone(60.0);
        assert!(m_60.level_low > m_60.level_mid * 3.0 && m_60.level_low > m_60.level_high * 5.0);
        let m_1k = run_tone(1000.0);
        assert!(m_1k.level_mid > m_1k.level_low * 3.0 && m_1k.level_mid > m_1k.level_high * 3.0);
        let m_6k = run_tone(6000.0);
        assert!(m_6k.level_high > m_6k.level_mid * 2.5 && m_6k.level_high > m_6k.level_low * 5.0);

        assert!(
            m_60.spectral_centroid < m_1k.spectral_centroid
                && m_1k.spectral_centroid < m_6k.spectral_centroid,
            "spectral_centroid should increase with frequency: 60Hz={:.3}, 1kHz={:.3}, 6kHz={:.3}",
            m_60.spectral_centroid,
            m_1k.spectral_centroid,
            m_6k.spectral_centroid
        );

        let shared = SharedAudio::new();
        let mut dsp = CallbackState::at_full_gain(48_000);
        shared.set_volume(1.0);
        shared.is_playing.store(true, Ordering::Release);

        let mut out = vec![0.0_f32; 960];
        let kick: Vec<f32> = (0..960)
            .map(|i| 0.7 * (2.0 * PI * 60.0 * (i / 2) as f32 / 48_000.0).sin())
            .collect();
        shared.pcm_ring.push_slice(&kick, 2);
        fill_audio_callback_with_meter(&mut out, &shared, 2, &mut dsp);
        let peak = shared.kick_impulse();
        assert!(peak > 0.5, "got {peak:.3}");

        let silence = vec![0.0_f32; 960];
        for _ in 0..15 {
            shared.pcm_ring.push_slice(&silence, 2);
            fill_audio_callback_with_meter(&mut out, &shared, 2, &mut dsp);
        }
        assert!(shared.kick_impulse() < peak * 0.25);
    }

    #[test]
    fn bokeh_meters_compute_mid_side_and_transient_strength() {
        let shared = SharedAudio::new();
        let mut dsp = CallbackState::at_full_gain(48_000);
        shared.set_volume(1.0);
        shared.is_playing.store(true, Ordering::Release);

        let mut out = vec![0.0_f32; 960];

        // 1. Pure centered mono-in-stereo (L == R) -> mid_level dominates, side_level == 0.
        for block in 0..16 {
            let centered: Vec<f32> = (0..480)
                .flat_map(|i| {
                    let s = 0.6 * (2.0 * PI * 1000.0 * (block * 480 + i) as f32 / 48_000.0).sin();
                    [s, s]
                })
                .collect();
            shared.pcm_ring.push_slice(&centered, 2);
            fill_audio_callback_with_meter(&mut out, &shared, 2, &mut dsp);
        }
        let centered_meters = shared.meters();
        assert!(
            centered_meters.mid_level > 0.3,
            "centered signal should yield high mid_level, got {}",
            centered_meters.mid_level
        );
        assert!(
            centered_meters.side_level < 1e-4,
            "centered signal should yield ~0 side_level, got {}",
            centered_meters.side_level
        );

        // 2. Pure out-of-phase side signal (L == -R) -> side_level dominates, mid_level decays.
        let mut dsp_side = CallbackState::at_full_gain(48_000);
        let shared_side = SharedAudio::new();
        shared_side.set_volume(1.0);
        shared_side.is_playing.store(true, Ordering::Release);
        for block in 0..16 {
            let side_only: Vec<f32> = (0..480)
                .flat_map(|i| {
                    let s = 0.6 * (2.0 * PI * 1000.0 * (block * 480 + i) as f32 / 48_000.0).sin();
                    [s, -s]
                })
                .collect();
            shared_side.pcm_ring.push_slice(&side_only, 2);
            fill_audio_callback_with_meter(&mut out, &shared_side, 2, &mut dsp_side);
        }
        let side_meters = shared_side.meters();
        assert!(
            side_meters.side_level > 0.3,
            "anti-phase stereo should yield high side_level, got {}",
            side_meters.side_level
        );
        assert!(
            side_meters.mid_level < 1e-4,
            "anti-phase stereo should yield ~0 mid_level, got {}",
            side_meters.mid_level
        );

        // 3. Broadband transient burst spikes transient_strength and decays on silence.
        let shared_tr = SharedAudio::new();
        let mut dsp_tr = CallbackState::at_full_gain(48_000);
        shared_tr.set_volume(1.0);
        shared_tr.is_playing.store(true, Ordering::Release);
        let burst: Vec<f32> = (0..480)
            .flat_map(|i| {
                let s = 0.75 * (2.0 * PI * 2500.0 * i as f32 / 48_000.0).sin();
                [s, s]
            })
            .collect();
        shared_tr.pcm_ring.push_slice(&burst, 2);
        fill_audio_callback_with_meter(&mut out, &shared_tr, 2, &mut dsp_tr);
        let tr_peak = shared_tr.meters().transient_strength;
        assert!(
            tr_peak > 0.4,
            "sudden mid/high burst should spike transient_strength, got {tr_peak}"
        );

        let silence = vec![0.0_f32; 960];
        for _ in 0..15 {
            shared_tr.pcm_ring.push_slice(&silence, 2);
            fill_audio_callback_with_meter(&mut out, &shared_tr, 2, &mut dsp_tr);
        }
        assert!(shared_tr.meters().transient_strength < tr_peak * 0.25);

        // 4. AudioEngine get_state / get_progress mirror PlaybackState and PlaybackProgress meters.
        let state_m = Mutex::new(PlaybackState {
            is_playing: true,
            ..PlaybackState::default()
        });
        let live = live_state(&state_m, &shared_tr).expect("live state");
        assert!((live.meters.level - live.level).abs() < 1e-6);
        assert!(
            (live.meters.transient_strength - shared_tr.meters().transient_strength).abs() < 1e-6
        );
    }

    #[test]
    fn output_fade_ramps_pause_and_resume_without_discontinuity() {
        let shared = SharedAudio::new();
        shared.set_volume(1.0);
        shared.is_playing.store(true, Ordering::Release);
        let mut dsp = CallbackState::at_full_gain(48_000);

        let dc = vec![0.5_f32; 960];
        shared.pcm_ring.push_slice(&dc, 2);
        let mut out = vec![0.0_f32; 960];

        let ack_before = shared.output_fade_ack.load(Ordering::Acquire);
        shared
            .output_fade_target_bits
            .store(0.0_f32.to_bits(), Ordering::Release);
        fill_audio_callback_with_meter(&mut out, &shared, 2, &mut dsp);

        assert_eq!(out[out.len() - 1], 0.0);
        let max_step = out
            .windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0_f32, f32::max);
        assert!(max_step <= 0.5 / 192.0 + 1e-6);
        assert!(shared.output_fade_ack.load(Ordering::Acquire) > ack_before);

        shared.is_playing.store(false, Ordering::Release);
        shared
            .output_fade_target_bits
            .store(1.0_f32.to_bits(), Ordering::Release);
        shared.is_playing.store(true, Ordering::Release);
        shared.pcm_ring.push_slice(&dc, 2);
        fill_audio_callback_with_meter(&mut out, &shared, 2, &mut dsp);
        assert_eq!(out[0], 0.0);
        assert!((out[out.len() - 1] - 0.5).abs() < 1e-4);
        let max_step = out
            .windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0_f32, f32::max);
        assert!(max_step <= 0.5 / 192.0 + 1e-6);
    }

    #[test]
    fn volume_changes_ramp_across_callbacks_without_a_step() {
        let shared = SharedAudio::new();
        shared.set_volume(1.0);
        shared.is_playing.store(true, Ordering::Release);
        let mut dsp = CallbackState::at_full_gain(48_000);
        let dc = vec![0.5_f32; 960 * 2];
        let mut out = vec![0.0_f32; 960 * 2];

        shared.pcm_ring.push_slice(&dc, 2);
        fill_audio_callback_with_meter(&mut out, &shared, 2, &mut dsp);
        assert!(out.iter().all(|&s| (s - 0.5).abs() < 1e-4));

        // Drop volume to half: the callback must ramp over ~10 ms (480 frames) instead of jumping.
        shared.set_volume(0.5);
        shared.pcm_ring.push_slice(&dc, 2);
        out.fill(0.0);
        fill_audio_callback_with_meter(&mut out, &shared, 2, &mut dsp);
        let max_step = out
            .windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0_f32, f32::max);
        assert!(
            max_step <= 0.5 / 480.0 + 1e-6,
            "volume change stepped {max_step} between frames"
        );
        assert!(
            (out[2 * 240] - 0.25).abs() < 0.01,
            "midpoint {}",
            out[2 * 240]
        );
        assert!((out[out.len() - 1] - 0.25).abs() < 1e-4);

        // Mute and unmute use the same ramp in both directions.
        shared.set_volume(0.0);
        shared.is_muted.store(true, Ordering::Release);
        shared.pcm_ring.push_slice(&dc, 2);
        out.fill(0.0);
        fill_audio_callback_with_meter(&mut out, &shared, 2, &mut dsp);
        assert_eq!(out[out.len() - 1], 0.0);
        assert!(out[0] > 0.2, "mute jumped to silence: {}", out[0]);

        shared.set_volume(0.5);
        shared.is_muted.store(false, Ordering::Release);
        shared.pcm_ring.push_slice(&dc, 2);
        out.fill(0.0);
        fill_audio_callback_with_meter(&mut out, &shared, 2, &mut dsp);
        assert!(out[0] < 0.02, "unmute started hot: {}", out[0]);
        assert!((out[out.len() - 1] - 0.25).abs() < 1e-4);
    }

    #[test]
    fn callback_pressure_full_dsp_chain_stays_finite_bounded_and_fast() {
        let shared = Arc::new(SharedAudio::new());
        shared.set_volume(0.82);
        shared.is_playing.store(true, Ordering::Release);
        let build_eq = || EqSettings {
            enabled: true,
            bands: [-12.0, 12.0, -6.0, 9.0, -12.0, 12.0, -10.0, 8.0, -4.0, 6.0],
            parametric_bands: (0..MAX_PARAMETRIC_BANDS)
                .map(|i| ParametricFilter {
                    kind: [
                        FilterKind::Peak,
                        FilterKind::LowShelf,
                        FilterKind::HighShelf,
                        FilterKind::HighPass,
                        FilterKind::LowPass,
                    ][i % 5],
                    frequency: 20.0 * 1.22_f32.powi(i as i32),
                    gain_db: if i % 2 == 0 { 6.0 } else { -6.0 },
                    q: 0.7 + (i % 4) as f32 * 0.8,
                })
                .collect(),
            multiband: MultibandConfig {
                enabled: true,
                low_crossover_hz: 220.0,
                high_crossover_hz: 2_800.0,
                low: MultibandBandConfig {
                    threshold_db: -20.0,
                    ratio: 3.0,
                    attack_ms: 8.0,
                    release_ms: 90.0,
                    makeup_db: 2.0,
                },
                mid: MultibandBandConfig {
                    threshold_db: -18.0,
                    ratio: 2.0,
                    attack_ms: 10.0,
                    release_ms: 120.0,
                    makeup_db: 1.0,
                },
                high: MultibandBandConfig {
                    threshold_db: -16.0,
                    ratio: 2.5,
                    attack_ms: 5.0,
                    release_ms: 80.0,
                    makeup_db: 0.5,
                },
            },
            auto_eq: Some(crate::models::AutoEqProfile {
                name: "pressure".into(),
                preamp_db: -6.0,
                filters: (0..MAX_AUTOEQ_FILTERS)
                    .map(|i| ParametricFilter {
                        kind: FilterKind::Peak,
                        frequency: 40.0 * 1.3_f32.powi(i as i32),
                        gain_db: if i % 2 == 0 { -4.0 } else { 4.0 },
                        q: 1.2 + (i % 3) as f32,
                    })
                    .collect(),
            }),
            auto_eq_enabled: true,
            bass_gain_db: 6.0,
            bass_frequency_hz: 105.0,
            balance: 0.35,
            loudness: true,
            ..Default::default()
        };
        let pub_shared = Arc::clone(&shared);
        let stop = Arc::new(AtomicBool::new(false));
        let pub_stop = Arc::clone(&stop);
        let publisher = thread::spawn(move || {
            let mut tick = 0_u32;
            while !pub_stop.load(Ordering::Acquire) {
                let _ = pub_shared.set_volume([0.0, 0.25, 0.75, 1.0][tick as usize % 4]);
                if tick % 3 == 0 {
                    let mut eq = build_eq();
                    eq.balance = if tick % 6 == 0 { -0.4 } else { 0.4 };
                    pub_shared.apply_equalizer(&eq);
                }
                pub_shared
                    .meter_enabled
                    .store(tick % 2 == 0, Ordering::Relaxed);
                pub_shared.output_fade_target_bits.store(
                    (if tick % 17 == 0 { 0.0_f32 } else { 1.0_f32 }).to_bits(),
                    Ordering::Release,
                );
                tick = tick.wrapping_add(1);
                thread::sleep(Duration::from_millis(1));
            }
        });

        // ~6.4 s of full-load audio: 10-band + 32 parametric + 20 AutoEQ + multiband,
        // with volume, EQ, fade and meter gates changing concurrently.
        let frames = 512usize;
        let callbacks = 600usize;
        let mut input = vec![0.0_f32; frames * 2];
        let mut out = vec![0.0_f32; frames * 2];
        let mut dsp = CallbackState::new(48_000);
        let mut noise_state = 0x9e37_79b9_u32;
        let mut frame_index = 0u64;
        let started = Instant::now();
        for iteration in 0..callbacks {
            for f in 0..frames {
                let t = (frame_index + f as u64) as f32 / 48_000.0;
                noise_state = noise_state
                    .wrapping_mul(1_664_525)
                    .wrapping_add(1_013_904_223);
                let noise = ((noise_state >> 8) as f32 / (1_u32 << 24) as f32) * 2.0 - 1.0;
                let signal = 0.35 * (2.0 * PI * 60.0 * t).sin()
                    + 0.35 * (2.0 * PI * 440.0 * t).sin()
                    + 0.2 * (2.0 * PI * 12_000.0 * t).sin()
                    + 0.1 * noise
                    + if f % 97 == 0 { 0.45 } else { 0.0 };
                input[f * 2] = signal;
                input[f * 2 + 1] = signal * 0.9;
            }
            if iteration % 50 == 0 {
                input[7] = f32::NAN;
                input[11] = f32::INFINITY;
            }
            shared.pcm_ring.push_slice(&input, 2);
            fill_audio_callback_with_meter(&mut out, &shared, 2, &mut dsp);
            for (i, &sample) in out.iter().enumerate() {
                assert!(
                    sample.is_finite(),
                    "non-finite output at iteration {iteration} sample {i}"
                );
                assert!(
                    sample.abs() <= 1.0 + 1e-6,
                    "soft clip escaped bounds: {sample} at iteration {iteration}"
                );
            }
            frame_index += frames as u64;
        }
        let elapsed = started.elapsed();
        stop.store(true, Ordering::Release);
        publisher.join().expect("publisher thread");

        let m = shared.meters();
        for (name, value) in [
            ("level", m.level),
            ("level_low", m.level_low),
            ("level_mid", m.level_mid),
            ("level_high", m.level_high),
            ("kick", m.kick_impulse),
            ("mid_level", m.mid_level),
            ("side_level", m.side_level),
            ("transient", m.transient_strength),
            ("centroid", m.spectral_centroid),
        ] {
            assert!(
                value.is_finite() && (0.0..=1.0).contains(&value),
                "meter {name} out of range: {value}"
            );
        }
        assert!(m.stereo_pan.is_finite() && (-1.0..=1.0).contains(&m.stereo_pan));
        eprintln!(
            "callback pressure: {} frames in {:?} ({:.1}x realtime, {})",
            frame_index,
            elapsed,
            (frame_index as f32 / 48_000.0) / elapsed.as_secs_f32(),
            if cfg!(debug_assertions) {
                "debug"
            } else {
                "release"
            }
        );
    }

    #[test]
    fn output_fade_ack_reports_silence_only() {
        let shared = SharedAudio::new();
        shared.set_volume(1.0);
        shared.is_playing.store(true, Ordering::Release);
        let dc = vec![0.5_f32; 960];
        let mut out = vec![0.0_f32; 960];
        let ack = |shared: &SharedAudio| shared.output_fade_ack.load(Ordering::Acquire);

        let mut dsp = CallbackState::new(48_000);
        shared
            .output_fade_target_bits
            .store(0.0_f32.to_bits(), Ordering::Release);
        shared.pcm_ring.push_slice(&dc, 2);
        let before = ack(&shared);
        fill_audio_callback_with_meter(&mut out, &shared, 2, &mut dsp);
        assert!(ack(&shared) > before);

        let mut dsp = CallbackState::new(48_000);
        shared
            .output_fade_target_bits
            .store(1.0_f32.to_bits(), Ordering::Release);
        shared.pcm_ring.push_slice(&dc, 2);
        let before = ack(&shared);
        fill_audio_callback_with_meter(&mut out, &shared, 2, &mut dsp);
        assert_eq!(dsp.fade.gain, 1.0);
        assert_eq!(ack(&shared), before);

        let mut dsp = CallbackState::at_full_gain(48_000);
        shared
            .output_fade_target_bits
            .store(0.0_f32.to_bits(), Ordering::Release);
        shared.pcm_ring.push_slice(&dc[..96], 2);
        let before = ack(&shared);
        fill_audio_callback_with_meter(&mut out, &shared, 2, &mut dsp);
        assert!(dsp.fade.gain > 0.0);
        assert_eq!(ack(&shared), before);

        let before = ack(&shared);
        fill_audio_callback_with_meter(&mut out, &shared, 2, &mut dsp);
        assert!(ack(&shared) > before);
    }

    #[test]
    fn output_device_selection_dedupes_repeated_requests_without_reopening() {
        let mut ctx = test_worker_context();
        ctx.audio_initialized = true;
        ctx.output_device_name = "Speakers".to_string();
        ctx.requested_device = None;
        assert!(
            ctx.handle_set_output_device(None).is_ok(),
            "the current default selection must not reopen the stream"
        );

        ctx.requested_device = Some("DAC".to_string());
        ctx.preferred_device = Some("DAC".to_string());
        ctx.output_device_name = "DAC".to_string();
        assert!(
            ctx.handle_set_output_device(Some(" DAC ".to_string()))
                .is_ok(),
            "the same device with whitespace must not reopen the stream"
        );
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn wasapi_device_enumeration_survives_owner_thread_exit() {
        // Enumerating needs no physical device. The first thread's COM
        // apartment is gone before the next thread asks WASAPI for devices.
        for _ in 0..2 {
            thread::spawn(list_output_devices)
                .join()
                .expect("device enumeration thread");
        }
    }

    #[test]
    fn output_device_callback_receives_the_resolved_name() {
        let ctx = test_worker_context();
        let seen: Arc<Mutex<Vec<Option<String>>>> = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&seen);
        *ctx.output_device_callback.lock().expect("callback slot") = Some(Arc::new(move |name| {
            sink.lock().expect("seen lock").push(name);
        }));

        ctx.notify_output_device(Some("Speakers".to_string()));
        assert_eq!(
            seen.lock().expect("seen lock").as_slice(),
            &[Some("Speakers".to_string())]
        );
    }

    #[test]
    fn audible_gapless_boundary_notifies_the_player_to_advance() {
        let mut ctx = test_worker_context();
        let (eof_tx, eof_rx) = mpsc::channel();
        ctx.eof_tx = eof_tx;
        *ctx.eof_callback.lock().expect("eof slot") = Some(Arc::new(|_, _| {}));

        let wav = write_test_wav("gapless_boundary_notify", 48_000, 2, 0.1, 440.0);
        ctx.pending_gapless_track = Some(preload_track(&wav));
        ctx.shared.played_frames.store(4_800, Ordering::Release);
        ctx.shared
            .track_transition_count
            .store(1, Ordering::Release);

        ctx.check_gapless_transition();

        let state = ctx.state.lock().expect("state lock");
        assert!(state.current_track.is_some(), "gapless state must promote");
        drop(state);
        assert!(
            eof_rx.recv_timeout(Duration::from_secs(1)).is_ok(),
            "the player needs the transition notification to advance its queue"
        );

        let _ = fs::remove_file(wav);
    }

    #[test]
    fn queue_prune_gate_respects_a_gapless_swap_until_notice_delivery() {
        let mut ctx = test_worker_context();
        let (eof_tx, eof_rx) = mpsc::channel();
        ctx.eof_tx = eof_tx;
        *ctx.eof_callback.lock().unwrap() = Some(Arc::new(|_, _| {}));
        let wav_a = write_test_wav("queue_gate_a", 48_000, 2, 0.05, 440.0);
        let wav_b = write_test_wav("queue_gate_b", 48_000, 2, 0.2, 660.0);
        let a = preload_track(&wav_a);
        let b = preload_track(&wav_b);

        ctx.handle_preload_next(Some(b.clone())).unwrap();
        assert!(ctx.discard_uncommitted_preload());
        assert!(ctx.preloaded.is_none());
        ctx.handle_preload_next(Some(b.clone())).unwrap();
        {
            let dec = SymphoniaDecoder::open(&b.path).unwrap();
            ctx.active_crossfade = Some(ActiveCrossfade::new(dec, b.clone(), 48_000, 2, 1_000));
            assert!(!ctx.discard_uncommitted_preload());
            assert!(ctx.active_crossfade.take().is_some());
            assert!(ctx.preloaded.is_some());
        }

        // Drive the real decoder with a synthetic output boundary. No stream
        // or device is opened: the samples remain in the in-memory ring.
        let dec = SymphoniaDecoder::open(&a.path).unwrap();
        ctx.resampler = Resampler::new(dec.sample_rate(), dec.channels(), 48_000, 2);
        ctx.decoder = Some(dec);
        ctx.current_track_duration_ms = 50;
        ctx.state.lock().unwrap().current_track = Some(a.clone());
        ctx.shared.is_playing.store(true, Ordering::Release);
        ctx.shared.stream_active.store(true, Ordering::Release);
        for _ in 0..1_000 {
            ctx.pump_decoder_once();
            if ctx.pending_gapless_track.is_some() {
                break;
            }
        }
        assert_eq!(
            ctx.pending_gapless_track.as_ref().map(|track| &track.path),
            Some(&b.path)
        );
        assert!(!ctx.discard_uncommitted_preload());
        assert_eq!(
            ctx.state
                .lock()
                .unwrap()
                .current_track
                .as_ref()
                .unwrap()
                .path,
            a.path
        );

        ctx.shared
            .track_transition_count
            .fetch_add(1, Ordering::AcqRel);
        ctx.check_gapless_transition();
        assert!(ctx.pending_gapless_track.is_none());
        assert!(!ctx.discard_uncommitted_preload());
        let notice = eof_rx.recv_timeout(Duration::from_secs(1)).unwrap();
        assert!(
            notice.2,
            "promotion must remain reserved until its callback returns"
        );
        dispatch_eof_notice(&ctx.shared, notice);
        assert!(ctx.discard_uncommitted_preload());
        assert_eq!(
            ctx.state
                .lock()
                .unwrap()
                .current_track
                .as_ref()
                .unwrap()
                .path,
            b.path
        );
        drop(ctx);
        let _ = fs::remove_file(wav_a);
        let _ = fs::remove_file(wav_b);
    }

    fn write_eof_impulse(name: &str) -> PathBuf {
        use std::io::{Seek, SeekFrom};
        let wav = write_test_wav(name, 44_100, 2, 0.05, 0.0);
        let mut file = fs::OpenOptions::new().write(true).open(&wav).unwrap();
        file.seek(SeekFrom::End(-8)).unwrap();
        for _ in 0..2 {
            file.write_all(&26_214i16.to_le_bytes()).unwrap();
        }
        wav
    }

    #[test]
    fn resampled_eof_gapless_boundary_keeps_the_previous_tail() {
        let wav = write_eof_impulse("resampled_tail_gapless");
        let next = write_test_wav("resampled_tail_next", 48_000, 2, 0.05, 660.0);
        let mut ctx = test_worker_context();
        let dec = SymphoniaDecoder::open(&wav.to_string_lossy()).unwrap();
        ctx.resampler = Resampler::new(dec.sample_rate(), dec.channels(), 48_000, 2);
        ctx.decoder = Some(dec);
        ctx.current_track_duration_ms = 50;
        ctx.shared.stream_active.store(true, Ordering::Release);
        ctx.handle_preload_next(Some(preload_track(&next))).unwrap();
        for _ in 0..128 {
            assert!(ctx.pump_decoder_once());
            if ctx.pending_gapless_track.is_some() {
                break;
            }
        }
        assert!(ctx.pending_gapless_track.is_some());
        assert_eq!(
            ctx.shared.gapless_boundary_frames.load(Ordering::Acquire),
            2_400
        );
        let mut pcm = vec![0.0; 2_400 * 2];
        assert_eq!(ctx.shared.pcm_ring.pop_slice(&mut pcm, 2), pcm.len());
        assert!(pcm[(2_400 - 30) * 2..]
            .iter()
            .any(|&sample| sample.abs() > 0.5));
        drop(ctx);
        let _ = fs::remove_file(wav);
        let _ = fs::remove_file(next);
    }

    #[test]
    fn crossfade_resample_drains_the_incoming_clean_eof() {
        let wav = write_eof_impulse("resampled_tail_crossfade");
        let dec = SymphoniaDecoder::open(&wav.to_string_lossy()).unwrap();
        let mut crossfade = ActiveCrossfade::new(dec, preload_track(&wav), 48_000, 2, 3_000);
        crossfade.ensure_next_samples(7_200, ReplayGainMode::Off);
        assert!(crossfade.next_eof);
        assert_eq!(crossfade.next_resampled_buf.len(), 2_400 * 2);
        assert!(crossfade.next_resampled_buf[(2_400 - 30) * 2..]
            .iter()
            .any(|&sample| sample.abs() > 0.5));
        drop(crossfade);
        let _ = fs::remove_file(wav);
    }

    #[test]
    fn headless_gapless_swap_notifies_the_player_to_advance() {
        let mut ctx = test_worker_context();
        let (eof_tx, eof_rx) = mpsc::channel();
        ctx.eof_tx = eof_tx;
        *ctx.eof_callback.lock().expect("eof slot") = Some(Arc::new(|_, _| {}));

        let wav_a = write_test_wav("headless_gapless_a", 48_000, 2, 0.05, 440.0);
        let wav_b = write_test_wav("headless_gapless_b", 48_000, 2, 0.2, 660.0);
        let dec = SymphoniaDecoder::open(&wav_a.to_string_lossy()).expect("open a");
        ctx.resampler = Resampler::new(dec.sample_rate(), dec.channels(), 48_000, 2);
        ctx.decoder = Some(dec);
        ctx.output_rate = 48_000;
        ctx.output_channels = 2;
        ctx.current_track_duration_ms = 50;
        ctx.shared.is_playing.store(true, Ordering::Release);
        ctx.handle_preload_next(Some(preload_track(&wav_b)))
            .expect("preload b");

        let mut promoted = false;
        for _ in 0..10_000 {
            ctx.pump_decoder_once();
            let current = ctx
                .state
                .lock()
                .expect("state lock")
                .current_track
                .as_ref()
                .map(|track| track.path.clone());
            if current.as_deref() == Some(wav_b.to_string_lossy().as_ref()) {
                promoted = true;
                break;
            }
        }
        assert!(promoted, "gapless swap must promote the preloaded track");
        assert!(
            eof_rx.recv_timeout(Duration::from_secs(1)).is_ok(),
            "the player must be told about the silent gapless swap"
        );

        let _ = fs::remove_file(wav_a);
        let _ = fs::remove_file(wav_b);
    }
}
