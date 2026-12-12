//! Zero-allocation 10-band stereo biquad peaking graphic equalizer.
//!
//! Uses Robert Bristow-Johnson's Audio EQ Cookbook peaking EQ transfer function
//! in Direct Form II Transposed (`f64` internal precision for stability at 32/64 Hz)
//! across standard ISO 10-band center frequencies (32 Hz – 16 kHz, Q = 1.41).

use std::f64::consts::PI;

use crate::models::{EqSettings, FilterKind, ParametricFilter};

pub const EQ_BAND_COUNT: usize = 10;
pub const EQ_FREQUENCIES: [f64; EQ_BAND_COUNT] = [
    32.0, 64.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0,
];
pub const EQ_Q: f64 = 1.41;
pub const EQ_MIN_GAIN_DB: f32 = -12.0;
pub const EQ_MAX_GAIN_DB: f32 = 12.0;

/// AutoEQ curves are applied as a cascade of at most this many biquads.
/// ParametricEQ files usually need 5–10; long GraphicEQ curves are downsampled to fit.
pub const MAX_AUTOEQ_FILTERS: usize = 20;
pub const AUTOEQ_MIN_GAIN_DB: f32 = -24.0;
pub const AUTOEQ_MAX_GAIN_DB: f32 = 24.0;
pub const AUTOEQ_MIN_FREQ_HZ: f32 = 10.0;
pub const AUTOEQ_MAX_FREQ_HZ: f32 = 20_000.0;
pub const BASS_MIN_FREQ_HZ: f32 = 40.0;
pub const BASS_MAX_FREQ_HZ: f32 = 250.0;
pub const BASS_DEFAULT_FREQ_HZ: f32 = 105.0;
pub const BASS_Q: f64 = 0.7;

// Loudness compensation: below ~50% master volume the ear loses lows and highs
// first (ISO 226), so two gentle shelves restore the perceived balance. The
// gains grow as volume drops and move at most `LOUDNESS_STEP_DB` per callback,
// which fades them in/out over a few hundred milliseconds.
const LOUDNESS_LOW_FREQ_HZ: f64 = 90.0;
const LOUDNESS_HIGH_FREQ_HZ: f64 = 12_000.0;
const LOUDNESS_Q: f64 = 0.7;
const LOUDNESS_MAX_LOW_DB: f32 = 12.0;
const LOUDNESS_MAX_HIGH_DB: f32 = 4.0;
const LOUDNESS_STEP_DB: f32 = 0.5;

/// Shelf gains for a given master volume: active only below half volume.
#[inline]
pub fn loudness_shelf_gains(volume: f32) -> (f32, f32) {
    let v = if volume.is_finite() {
        volume.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let v_db = 20.0 * (v.max(0.001) as f64).log10();
    let low = (-0.75 * (v_db + 6.0)).clamp(0.0, LOUDNESS_MAX_LOW_DB as f64) as f32;
    let high = (0.3 * low).min(LOUDNESS_MAX_HIGH_DB);
    (low, high)
}

/// Maximum number of interleaved output channels supported with zero heap allocation.
const MAX_CHANNELS: usize = 8;
/// Soft-limiter knee threshold; linear pass-through below this level, smooth tanh ceiling up to 1.0.
const SOFT_CLIP_KNEE: f64 = 0.85;

/// Smooth C1 soft-limiter that guarantees output stays finite and within `[-1.0, 1.0]`.
/// Bit-exact linear pass-through for `|x| <= 0.85`; smooth tanh saturation above `0.85`.
#[inline]
pub fn soft_clip(x: f64) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    let abs_x = x.abs();
    if abs_x <= SOFT_CLIP_KNEE {
        return x as f32;
    }
    let headroom = 1.0 - SOFT_CLIP_KNEE;
    let shaped = SOFT_CLIP_KNEE + headroom * ((abs_x - SOFT_CLIP_KNEE) / headroom).tanh();
    (shaped.copysign(x) as f32).clamp(-1.0, 1.0)
}

/// Clamps an EQ band gain to `[-12.0, 12.0]` dB, sanitizing NaN/Inf to `0.0`.
#[inline]
pub fn clamp_band_gain(gain_db: f32) -> f32 {
    if !gain_db.is_finite() {
        0.0
    } else {
        gain_db.clamp(EQ_MIN_GAIN_DB, EQ_MAX_GAIN_DB)
    }
}

/// Sanitizes and clamps all 10 band gains.
#[inline]
pub fn clamp_bands(bands: &[f32; EQ_BAND_COUNT]) -> [f32; EQ_BAND_COUNT] {
    let mut out = [0.0_f32; EQ_BAND_COUNT];
    for i in 0..EQ_BAND_COUNT {
        out[i] = clamp_band_gain(bands[i]);
    }
    out
}

#[inline]
fn finite_clamped(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        fallback
    }
}

pub fn clamp_auto_filter(filter: ParametricFilter) -> ParametricFilter {
    ParametricFilter {
        kind: filter.kind,
        frequency: finite_clamped(
            filter.frequency,
            AUTOEQ_MIN_FREQ_HZ,
            AUTOEQ_MAX_FREQ_HZ,
            1000.0,
        ),
        gain_db: finite_clamped(filter.gain_db, AUTOEQ_MIN_GAIN_DB, AUTOEQ_MAX_GAIN_DB, 0.0),
        q: finite_clamped(filter.q, 0.1, 10.0, 1.0),
    }
}

/// Clamps every DSP-related field so values arriving from disk or the renderer
/// can never destabilize the filters.
pub fn normalize_eq_settings(eq: &mut EqSettings) {
    eq.bands = clamp_bands(&eq.bands);
    eq.bass_gain_db = clamp_band_gain(eq.bass_gain_db);
    eq.bass_frequency_hz = finite_clamped(
        eq.bass_frequency_hz,
        BASS_MIN_FREQ_HZ,
        BASS_MAX_FREQ_HZ,
        BASS_DEFAULT_FREQ_HZ,
    );
    eq.balance = finite_clamped(eq.balance, -1.0, 1.0, 0.0);

    match eq.auto_eq.as_mut() {
        Some(profile) => {
            profile.preamp_db = finite_clamped(profile.preamp_db, -24.0, 12.0, 0.0);
            profile.filters.truncate(MAX_AUTOEQ_FILTERS);
            for filter in &mut profile.filters {
                *filter = clamp_auto_filter(*filter);
            }
            if profile.filters.is_empty() {
                eq.auto_eq_enabled = false;
            }
        }
        None => eq.auto_eq_enabled = false,
    }
}

#[derive(Debug, Clone, Copy)]
struct BiquadCoeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    bypass: bool,
}

impl BiquadCoeffs {
    const IDENTITY: Self = Self {
        b0: 1.0,
        b1: 0.0,
        b2: 0.0,
        a1: 0.0,
        a2: 0.0,
        bypass: true,
    };

    fn peaking(freq_hz: f64, sample_rate: u32, q: f64, gain_db: f32) -> Self {
        let gain_db = if gain_db.is_finite() {
            gain_db as f64
        } else {
            0.0
        };
        let Some(sr) = Self::ready(freq_hz, sample_rate, q, gain_db) else {
            return Self::IDENTITY;
        };

        let a = 10.0_f64.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq_hz / sr;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / (2.0 * q);

        let b0 = 1.0 + alpha * a;
        let b1 = -2.0 * cos_w0;
        let b2 = 1.0 - alpha * a;
        let a0 = 1.0 + alpha / a;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha / a;

        Self::normalized(b0, b1, b2, a0, a1, a2)
    }

    fn low_shelf(freq_hz: f64, sample_rate: u32, q: f64, gain_db: f32) -> Self {
        let gain_db = if gain_db.is_finite() {
            gain_db as f64
        } else {
            0.0
        };
        let Some(sr) = Self::ready(freq_hz, sample_rate, q, gain_db) else {
            return Self::IDENTITY;
        };

        let a = 10.0_f64.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq_hz / sr;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q);
        let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;

        let b0 = a * ((a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha);
        let b1 = 2.0 * a * ((a - 1.0) - (a + 1.0) * cos_w0);
        let b2 = a * ((a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha);
        let a0 = (a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha;
        let a1 = -2.0 * ((a - 1.0) + (a + 1.0) * cos_w0);
        let a2 = (a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha;

        Self::normalized(b0, b1, b2, a0, a1, a2)
    }

    fn high_shelf(freq_hz: f64, sample_rate: u32, q: f64, gain_db: f32) -> Self {
        let gain_db = if gain_db.is_finite() {
            gain_db as f64
        } else {
            0.0
        };
        let Some(sr) = Self::ready(freq_hz, sample_rate, q, gain_db) else {
            return Self::IDENTITY;
        };

        let a = 10.0_f64.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq_hz / sr;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q);
        let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;

        let b0 = a * ((a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha);
        let b1 = -2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w0);
        let b2 = a * ((a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha);
        let a0 = (a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha;
        let a1 = 2.0 * ((a - 1.0) - (a + 1.0) * cos_w0);
        let a2 = (a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha;

        Self::normalized(b0, b1, b2, a0, a1, a2)
    }

    fn for_filter(filter: &ParametricFilter, sample_rate: u32) -> Self {
        let freq = filter.frequency as f64;
        let q = filter.q as f64;
        match filter.kind {
            FilterKind::Peak => Self::peaking(freq, sample_rate, q, filter.gain_db),
            FilterKind::LowShelf => Self::low_shelf(freq, sample_rate, q, filter.gain_db),
            FilterKind::HighShelf => Self::high_shelf(freq, sample_rate, q, filter.gain_db),
        }
    }

    /// Rejects flat bands and frequencies too close to or above Nyquist.
    fn ready(freq_hz: f64, sample_rate: u32, q: f64, gain_db: f64) -> Option<f64> {
        let sr = sample_rate.max(1) as f64;
        if gain_db.abs() < 1e-4
            || !freq_hz.is_finite()
            || freq_hz <= 0.0
            || freq_hz >= sr * 0.49
            || !q.is_finite()
            || q <= 0.0
        {
            return None;
        }
        Some(sr)
    }

    fn normalized(b0: f64, b1: f64, b2: f64, a0: f64, a1: f64, a2: f64) -> Self {
        let inv_a0 = 1.0 / a0;
        Self {
            b0: b0 * inv_a0,
            b1: b1 * inv_a0,
            b2: b2 * inv_a0,
            a1: a1 * inv_a0,
            a2: a2 * inv_a0,
            bypass: false,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    #[inline(always)]
    fn process(&mut self, x: f64, c: &BiquadCoeffs) -> f64 {
        let y = c.b0 * x + self.z1;
        self.z1 = c.b1 * x - c.a1 * y + self.z2;
        self.z2 = c.b2 * x - c.a2 * y;
        y
    }

    #[inline]
    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }
}

/// Zero-allocation DSP chain for real-time audio callbacks: manual 10-band EQ,
/// optional AutoEQ parametric chain, Bass Tuner low shelf, L/R balance and preamp,
/// all followed by one soft limiter.
#[derive(Debug, Clone)]
pub struct TenBandEq {
    enabled: bool,
    sample_rate: u32,
    bands_db: [f32; EQ_BAND_COUNT],
    coeffs: [BiquadCoeffs; EQ_BAND_COUNT],
    states: [[BiquadState; EQ_BAND_COUNT]; MAX_CHANNELS],
    all_flat: bool,
    active_bands: [usize; EQ_BAND_COUNT],
    active_band_count: usize,
    auto_enabled: bool,
    auto_filter_count: usize,
    auto_filters: [ParametricFilter; MAX_AUTOEQ_FILTERS],
    auto_coeffs: [BiquadCoeffs; MAX_AUTOEQ_FILTERS],
    auto_states: [[BiquadState; MAX_AUTOEQ_FILTERS]; MAX_CHANNELS],
    auto_all_flat: bool,
    active_auto: [usize; MAX_AUTOEQ_FILTERS],
    active_auto_count: usize,
    bass_gain_db: f32,
    bass_frequency_hz: f32,
    bass_coeff: BiquadCoeffs,
    bass_states: [BiquadState; MAX_CHANNELS],
    preamp_db: f32,
    preamp_linear: f64,
    balance: f32,
    left_gain: f32,
    right_gain: f32,
    loudness_enabled: bool,
    loudness_last_volume: f32,
    loudness_settled: bool,
    loudness_low_db: f32,
    loudness_high_db: f32,
    loudness_low_coeff: BiquadCoeffs,
    loudness_high_coeff: BiquadCoeffs,
    loudness_low_states: [BiquadState; MAX_CHANNELS],
    loudness_high_states: [BiquadState; MAX_CHANNELS],
}

impl TenBandEq {
    pub fn new(sample_rate: u32) -> Self {
        Self {
            enabled: false,
            sample_rate: sample_rate.max(1),
            bands_db: [0.0; EQ_BAND_COUNT],
            coeffs: [BiquadCoeffs::IDENTITY; EQ_BAND_COUNT],
            states: [[BiquadState::default(); EQ_BAND_COUNT]; MAX_CHANNELS],
            all_flat: true,
            active_bands: [0; EQ_BAND_COUNT],
            active_band_count: 0,
            auto_enabled: false,
            auto_filter_count: 0,
            auto_filters: std::array::from_fn(|_| ParametricFilter::default()),
            auto_coeffs: [BiquadCoeffs::IDENTITY; MAX_AUTOEQ_FILTERS],
            auto_states: [[BiquadState::default(); MAX_AUTOEQ_FILTERS]; MAX_CHANNELS],
            auto_all_flat: true,
            active_auto: [0; MAX_AUTOEQ_FILTERS],
            active_auto_count: 0,
            bass_gain_db: 0.0,
            bass_frequency_hz: BASS_DEFAULT_FREQ_HZ,
            bass_coeff: BiquadCoeffs::IDENTITY,
            bass_states: [BiquadState::default(); MAX_CHANNELS],
            preamp_db: 0.0,
            preamp_linear: 1.0,
            balance: 0.0,
            left_gain: 1.0,
            right_gain: 1.0,
            loudness_enabled: false,
            loudness_last_volume: f32::NAN,
            loudness_settled: false,
            loudness_low_db: 0.0,
            loudness_high_db: 0.0,
            loudness_low_coeff: BiquadCoeffs::IDENTITY,
            loudness_high_coeff: BiquadCoeffs::IDENTITY,
            loudness_low_states: [BiquadState::default(); MAX_CHANNELS],
            loudness_high_states: [BiquadState::default(); MAX_CHANNELS],
        }
    }

    #[inline]
    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        if self.enabled != enabled {
            self.enabled = enabled;
            if enabled {
                // Clear stale delay lines when re-enabling to prevent clicks.
                self.reset_manual_states();
            }
        }
    }

    pub fn set_bands(&mut self, bands: &[f32; EQ_BAND_COUNT]) {
        let clamped = clamp_bands(bands);
        if self.bands_db != clamped {
            self.bands_db = clamped;
            self.recompute_coeffs();
        }
    }

    pub fn bands(&self) -> [f32; EQ_BAND_COUNT] {
        self.bands_db
    }

    pub fn set_auto_enabled(&mut self, enabled: bool) {
        if self.auto_enabled != enabled {
            self.auto_enabled = enabled;
            if enabled {
                self.reset_auto_states();
            }
        }
    }

    pub fn set_auto_filters(&mut self, filters: &[ParametricFilter]) {
        let count = filters.len().min(MAX_AUTOEQ_FILTERS);
        let mut next: [ParametricFilter; MAX_AUTOEQ_FILTERS] =
            std::array::from_fn(|_| ParametricFilter::default());
        let mut changed = count != self.auto_filter_count;
        for i in 0..count {
            next[i] = clamp_auto_filter(filters[i]);
            if next[i] != self.auto_filters[i] {
                changed = true;
            }
        }
        if !changed {
            return;
        }
        let previous_count = self.auto_filter_count;
        self.auto_filters = next;
        self.auto_filter_count = count;
        // Delay lines stay valid across a coefficient swap; zeroing all of them
        // turns a profile change into an audible pop. Only slots entering
        // service start clean.
        if count > previous_count {
            for channel in &mut self.auto_states {
                for state in &mut channel[previous_count..count] {
                    state.reset();
                }
            }
        }
        self.recompute_auto_coeffs();
    }

    pub fn set_bass(&mut self, gain_db: f32, frequency_hz: f32) {
        let gain = clamp_band_gain(gain_db);
        let frequency = finite_clamped(
            frequency_hz,
            BASS_MIN_FREQ_HZ,
            BASS_MAX_FREQ_HZ,
            BASS_DEFAULT_FREQ_HZ,
        );
        if (gain - self.bass_gain_db).abs() < 1e-4
            && (frequency - self.bass_frequency_hz).abs() < 1e-3
        {
            return;
        }
        self.bass_gain_db = gain;
        self.bass_frequency_hz = frequency;
        self.bass_coeff = BiquadCoeffs::low_shelf(frequency as f64, self.sample_rate, BASS_Q, gain);
        if self.bass_coeff.bypass {
            self.bass_states = [BiquadState::default(); MAX_CHANNELS];
        }
    }

    pub fn set_preamp_db(&mut self, db: f32) {
        let db = finite_clamped(db, -24.0, 12.0, 0.0);
        if (db - self.preamp_db).abs() < 1e-4 {
            return;
        }
        self.preamp_db = db;
        self.preamp_linear = 10.0_f64.powf(db as f64 / 20.0);
    }

    pub fn set_balance(&mut self, balance: f32) {
        let balance = finite_clamped(balance, -1.0, 1.0, 0.0);
        if (balance - self.balance).abs() < 1e-4 {
            return;
        }
        self.balance = balance;
        self.left_gain = if balance > 0.0 { 1.0 - balance } else { 1.0 };
        self.right_gain = if balance < 0.0 { 1.0 + balance } else { 1.0 };
    }

    pub fn set_loudness_enabled(&mut self, enabled: bool) {
        if self.loudness_enabled == enabled {
            return;
        }
        self.loudness_enabled = enabled;
        self.loudness_settled = false;
        // Disabling fades out in `set_loudness_volume`; only a cold start needs
        // clean delay lines.
        if enabled && self.loudness_low_db < 1e-4 && self.loudness_high_db < 1e-4 {
            self.reset_loudness_states();
        }
    }

    /// Steps the loudness shelves toward what `volume` needs (flat when
    /// disabled, so toggling fades instead of jumping). Called once per
    /// callback; the per-call step limits the fade to a few hundred ms.
    pub fn set_loudness_volume(&mut self, volume: f32) {
        if self.loudness_settled && self.loudness_last_volume.to_bits() == volume.to_bits() {
            return;
        }
        self.loudness_last_volume = volume;
        let (target_low, target_high) = if self.loudness_enabled {
            loudness_shelf_gains(volume)
        } else {
            (0.0, 0.0)
        };
        let prev_low = self.loudness_low_db;
        let prev_high = self.loudness_high_db;
        self.loudness_low_db +=
            (target_low - self.loudness_low_db).clamp(-LOUDNESS_STEP_DB, LOUDNESS_STEP_DB);
        self.loudness_high_db +=
            (target_high - self.loudness_high_db).clamp(-LOUDNESS_STEP_DB, LOUDNESS_STEP_DB);
        if (self.loudness_low_db - prev_low).abs() > 1e-4 {
            self.loudness_low_coeff = BiquadCoeffs::low_shelf(
                LOUDNESS_LOW_FREQ_HZ,
                self.sample_rate,
                LOUDNESS_Q,
                self.loudness_low_db,
            );
            if self.loudness_low_coeff.bypass {
                self.loudness_low_states = [BiquadState::default(); MAX_CHANNELS];
            }
        }
        if (self.loudness_high_db - prev_high).abs() > 1e-4 {
            self.loudness_high_coeff = BiquadCoeffs::high_shelf(
                LOUDNESS_HIGH_FREQ_HZ,
                self.sample_rate,
                LOUDNESS_Q,
                self.loudness_high_db,
            );
            if self.loudness_high_coeff.bypass {
                self.loudness_high_states = [BiquadState::default(); MAX_CHANNELS];
            }
        }
        self.loudness_settled = (self.loudness_low_db - target_low).abs() <= 1e-4
            && (self.loudness_high_db - target_high).abs() <= 1e-4;
    }

    pub fn reset(&mut self) {
        self.reset_manual_states();
        self.reset_auto_states();
        self.bass_states = [BiquadState::default(); MAX_CHANNELS];
        self.reset_loudness_states();
    }

    fn reset_manual_states(&mut self) {
        for ch in &mut self.states {
            for st in ch.iter_mut() {
                st.reset();
            }
        }
    }

    fn reset_auto_states(&mut self) {
        for ch in &mut self.auto_states {
            for st in ch.iter_mut() {
                st.reset();
            }
        }
    }

    fn reset_loudness_states(&mut self) {
        self.loudness_low_states = [BiquadState::default(); MAX_CHANNELS];
        self.loudness_high_states = [BiquadState::default(); MAX_CHANNELS];
    }

    fn recompute_coeffs(&mut self) {
        let mut count = 0;
        for (i, coeff) in self.coeffs.iter_mut().enumerate() {
            let c =
                BiquadCoeffs::peaking(EQ_FREQUENCIES[i], self.sample_rate, EQ_Q, self.bands_db[i]);
            if !c.bypass {
                self.active_bands[count] = i;
                count += 1;
            }
            *coeff = c;
        }
        self.active_band_count = count;
        self.all_flat = count == 0;
    }

    fn recompute_auto_coeffs(&mut self) {
        let mut count = 0;
        for i in 0..self.auto_filter_count {
            let c = BiquadCoeffs::for_filter(&self.auto_filters[i], self.sample_rate);
            if !c.bypass {
                self.active_auto[count] = i;
                count += 1;
            }
            self.auto_coeffs[i] = c;
        }
        for c in self.auto_coeffs[self.auto_filter_count..].iter_mut() {
            *c = BiquadCoeffs::IDENTITY;
        }
        self.active_auto_count = count;
        self.auto_all_flat = count == 0;
    }

    /// Processes an interleaved `f32` buffer in-place with zero heap allocations,
    /// limiting the output to [-1, 1]. Returns immediately when every stage is inactive.
    #[inline]
    pub fn process_interleaved(&mut self, samples: &mut [f32], channels: usize) {
        self.process_interleaved_inner(samples, channels, true);
    }

    /// Same DSP chain without the output limiter. The real-time callback uses
    /// this and limits after the master volume, so EQ boosts get headroom
    /// before attenuation instead of clipping first.
    #[inline]
    pub fn process_interleaved_linear(&mut self, samples: &mut [f32], channels: usize) {
        self.process_interleaved_inner(samples, channels, false);
    }

    fn process_interleaved_inner(&mut self, samples: &mut [f32], channels: usize, limit: bool) {
        let manual_active = self.enabled && !self.all_flat;
        let auto_active = self.auto_enabled && self.auto_filter_count > 0 && !self.auto_all_flat;
        let bass_active = !self.bass_coeff.bypass;
        let preamp_active = (self.preamp_linear - 1.0).abs() > 1e-9;
        let ch = channels.max(1);
        // Balance only makes sense with distinct left/right channels; a mono
        // stream must not be treated as a fully panned left channel.
        let balance_active = self.balance.abs() > 1e-4 && ch >= 2;
        let loudness_active = !self.loudness_low_coeff.bypass || !self.loudness_high_coeff.bypass;
        if !manual_active
            && !auto_active
            && !bass_active
            && !preamp_active
            && !balance_active
            && !loudness_active
        {
            return;
        }

        let active_ch = ch.min(MAX_CHANNELS);
        let frames = samples.len() / ch;

        for f in 0..frames {
            let base = f * ch;
            for c in 0..active_ch {
                let mut x = samples[base + c] as f64;
                // A single NaN/Inf sample would otherwise poison the delay lines
                // and mute the channel until the next reset.
                if !x.is_finite() {
                    x = 0.0;
                }
                if manual_active {
                    for &band in &self.active_bands[..self.active_band_count] {
                        x = self.states[c][band].process(x, &self.coeffs[band]);
                    }
                }
                if auto_active {
                    for &i in &self.active_auto[..self.active_auto_count] {
                        x = self.auto_states[c][i].process(x, &self.auto_coeffs[i]);
                    }
                }
                if bass_active {
                    x = self.bass_states[c].process(x, &self.bass_coeff);
                }
                if preamp_active {
                    x *= self.preamp_linear;
                }
                if balance_active {
                    x *= match c {
                        0 => self.left_gain as f64,
                        1 => self.right_gain as f64,
                        _ => 1.0,
                    };
                }
                if loudness_active {
                    if !self.loudness_low_coeff.bypass {
                        x = self.loudness_low_states[c].process(x, &self.loudness_low_coeff);
                    }
                    if !self.loudness_high_coeff.bypass {
                        x = self.loudness_high_states[c].process(x, &self.loudness_high_coeff);
                    }
                }
                samples[base + c] = if limit { soft_clip(x) } else { x as f32 };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::PI as F32_PI;

    fn generate_stereo_sine(freq_hz: f32, sample_rate: u32, frames: usize, amp: f32) -> Vec<f32> {
        let mut buf = Vec::with_capacity(frames * 2);
        for i in 0..frames {
            let s = amp * (2.0 * F32_PI * freq_hz * i as f32 / sample_rate as f32).sin();
            buf.push(s);
            buf.push(s);
        }
        buf
    }

    fn rms(samples: &[f32]) -> f32 {
        if samples.is_empty() {
            return 0.0;
        }
        let sum_sq: f64 = samples.iter().map(|&s| (s as f64) * (s as f64)).sum();
        (sum_sq / samples.len() as f64).sqrt() as f32
    }

    #[test]
    fn flat_eq_is_exact_identity() {
        let mut eq = TenBandEq::new(48_000);
        eq.set_enabled(true);
        eq.set_bands(&[0.0; 10]);

        let original = generate_stereo_sine(1000.0, 48_000, 2048, 0.5);
        let mut processed = original.clone();
        eq.process_interleaved(&mut processed, 2);

        for (a, b) in original.iter().zip(processed.iter()) {
            assert!((a - b).abs() < 1e-7, "Flat EQ altered sample: {a} vs {b}");
        }
    }

    #[test]
    fn disabled_eq_bypasses_even_with_extreme_gains() {
        let mut eq = TenBandEq::new(48_000);
        eq.set_bands(&[12.0; 10]);
        eq.set_enabled(false);

        let original = generate_stereo_sine(1000.0, 48_000, 1024, 0.25);
        let mut processed = original.clone();
        eq.process_interleaved(&mut processed, 2);

        assert_eq!(original, processed);
    }

    #[test]
    fn boost_amplifies_target_frequency_and_leaves_far_frequency_near_unity() {
        let sr = 48_000;
        let mut eq = TenBandEq::new(sr);
        eq.set_enabled(true);
        // Band 5 = 1000 Hz, +6 dB (~2x amplitude)
        let mut bands = [0.0; 10];
        bands[5] = 6.0;
        eq.set_bands(&bands);

        let target = generate_stereo_sine(1000.0, sr, 4800, 0.2);
        let mut target_out = target.clone();
        eq.process_interleaved(&mut target_out, 2);

        // Measure steady-state second half to ignore initial transient
        let in_rms = rms(&target[target.len() / 2..]);
        let out_rms = rms(&target_out[target_out.len() / 2..]);
        let gain_ratio = out_rms / in_rms;
        // +6 dB -> ~1.995x amplitude
        assert!(
            (gain_ratio - 1.995).abs() < 0.08,
            "Expected ~2.0x gain at 1kHz (+6 dB), got {gain_ratio:.3}x"
        );

        // Reset and test a far-away frequency (64 Hz) — should remain ~1.0x
        eq.reset();
        let far = generate_stereo_sine(64.0, sr, 9600, 0.2);
        let mut far_out = far.clone();
        eq.process_interleaved(&mut far_out, 2);
        let far_ratio = rms(&far_out[far_out.len() / 2..]) / rms(&far[far.len() / 2..]);
        assert!(
            (far_ratio - 1.0).abs() < 0.05,
            "Expected ~1.0x gain at 64Hz when only 1kHz is boosted, got {far_ratio:.3}x"
        );
    }

    #[test]
    fn clamps_band_gains_to_minus_12_through_plus_12_and_sanitizes_nan() {
        let mut eq = TenBandEq::new(44_100);
        eq.set_bands(&[
            -25.0,
            25.0,
            f32::NAN,
            f32::INFINITY,
            f32::NEG_INFINITY,
            -12.0,
            12.0,
            3.5,
            -4.25,
            0.0,
        ]);

        assert_eq!(
            eq.bands(),
            [-12.0, 12.0, 0.0, 0.0, 0.0, -12.0, 12.0, 3.5, -4.25, 0.0]
        );
    }

    #[test]
    fn non_finite_input_does_not_poison_filter_state() {
        let mut eq = TenBandEq::new(48_000);
        eq.set_enabled(true);
        let mut bands = [0.0; 10];
        bands[5] = 6.0; // 1 kHz
        eq.set_bands(&bands);

        // One NaN frame on the left channel must be sanitized, not stored in the filter state.
        let mut bad = vec![f32::NAN, 0.1];
        eq.process_interleaved(&mut bad, 2);
        assert!(bad.iter().all(|s| s.is_finite()));

        // Both channels must keep playing afterwards instead of staying muted.
        let mut sine = generate_stereo_sine(1000.0, 48_000, 4800, 0.2);
        eq.process_interleaved(&mut sine, 2);
        let tail = &sine[sine.len() / 2..];
        let left_peak = tail.iter().step_by(2).fold(0.0_f32, |m, s| m.max(s.abs()));
        let right_peak = tail
            .iter()
            .skip(1)
            .step_by(2)
            .fold(0.0_f32, |m, s| m.max(s.abs()));
        assert!(
            left_peak > 0.01,
            "left channel muted after NaN: peak {left_peak}"
        );
        assert!(
            right_peak > 0.01,
            "right channel muted after NaN: peak {right_peak}"
        );
    }

    #[test]
    fn max_boost_eq_output_is_soft_clamped_within_unit_bounds() {
        let mut eq = TenBandEq::new(48_000);
        eq.set_enabled(true);
        eq.set_bands(&[12.0; 10]);

        let mut buf = generate_stereo_sine(1000.0, 48_000, 4096, 1.0);
        eq.process_interleaved(&mut buf, 2);

        for &s in &buf {
            assert!(s.is_finite(), "EQ produced non-finite sample: {s}");
            assert!(
                (-1.0..=1.0).contains(&s),
                "EQ output exceeded [-1.0, 1.0]: {s}"
            );
        }
    }

    #[test]
    fn auto_eq_peak_boosts_target_frequency_without_touching_manual_bands() {
        let sr = 48_000;
        let mut eq = TenBandEq::new(sr);
        eq.set_auto_filters(&[ParametricFilter {
            kind: FilterKind::Peak,
            frequency: 1000.0,
            gain_db: 6.0,
            q: 1.41,
        }]);
        eq.set_auto_enabled(true);

        let input = generate_stereo_sine(1000.0, sr, 4800, 0.2);
        let mut output = input.clone();
        eq.process_interleaved(&mut output, 2);

        let ratio = rms(&output[output.len() / 2..]) / rms(&input[input.len() / 2..]);
        assert!(
            (ratio - 1.995).abs() < 0.1,
            "AutoEQ +6 dB should roughly double 1 kHz, got {ratio:.3}x"
        );
    }

    #[test]
    fn bass_shelf_and_preamp_shape_low_end_as_configured() {
        let sr = 48_000;
        let mut eq = TenBandEq::new(sr);
        eq.set_bass(6.0, 200.0);
        eq.set_preamp_db(-6.1);

        let low = generate_stereo_sine(100.0, sr, 9600, 0.2);
        let mut low_out = low.clone();
        eq.process_interleaved(&mut low_out, 2);
        let low_ratio = rms(&low_out[low_out.len() / 2..]) / rms(&low[low.len() / 2..]);

        let high = generate_stereo_sine(4000.0, sr, 9600, 0.2);
        let mut high_out = high.clone();
        eq.process_interleaved(&mut high_out, 2);
        let high_ratio = rms(&high_out[high_out.len() / 2..]) / rms(&high[high.len() / 2..]);

        assert!(
            low_ratio > high_ratio * 1.5,
            "bass shelf should favor 100 Hz: low {low_ratio:.3}x vs high {high_ratio:.3}x"
        );
        assert!(
            (high_ratio - 0.495).abs() < 0.05,
            "preamp -6.1 dB should give ~0.5x at 4 kHz, got {high_ratio:.3}x"
        );
    }

    #[test]
    fn balance_attenuates_only_the_opposite_channel() {
        let mut eq = TenBandEq::new(48_000);
        eq.set_balance(1.0);

        let mut buf = generate_stereo_sine(1000.0, 48_000, 2048, 0.5);
        eq.process_interleaved(&mut buf, 2);

        let left_peak = buf.iter().step_by(2).fold(0.0_f32, |m, s| m.max(s.abs()));
        let right_peak = buf
            .iter()
            .skip(1)
            .step_by(2)
            .fold(0.0_f32, |m, s| m.max(s.abs()));
        assert!(
            left_peak < 1e-6,
            "left channel should be muted: {left_peak}"
        );
        assert!(right_peak > 0.4, "right channel should pass: {right_peak}");
    }

    #[test]
    fn balance_does_not_mute_a_mono_stream() {
        let mut eq = TenBandEq::new(48_000);
        eq.set_balance(1.0);

        let mut buf: Vec<f32> = (0..1024)
            .map(|i| 0.4 * (2.0 * F32_PI * 1000.0 * i as f32 / 48_000.0).sin())
            .collect();
        let original = buf.clone();
        eq.process_interleaved(&mut buf, 1);

        assert_eq!(buf, original, "mono audio must ignore balance");
    }

    #[test]
    fn extreme_auto_filters_stay_finite_and_bounded() {
        let mut eq = TenBandEq::new(48_000);
        eq.set_auto_filters(&[
            ParametricFilter {
                kind: FilterKind::Peak,
                frequency: 10.0,
                gain_db: 24.0,
                q: 10.0,
            },
            ParametricFilter {
                kind: FilterKind::LowShelf,
                frequency: 30.0,
                gain_db: -24.0,
                q: 0.1,
            },
            ParametricFilter {
                kind: FilterKind::HighShelf,
                frequency: 19_000.0,
                gain_db: 24.0,
                q: 0.7,
            },
        ]);
        eq.set_auto_enabled(true);

        let mut buf = generate_stereo_sine(60.0, 48_000, 24_000, 0.9);
        for i in (0..buf.len()).step_by(3001) {
            buf[i] = f32::NAN;
        }
        eq.process_interleaved(&mut buf, 2);

        assert!(
            buf.iter()
                .all(|s| s.is_finite() && (-1.0..=1.0).contains(s)),
            "extreme AutoEQ chain produced an out-of-bounds sample"
        );
    }

    #[test]
    fn profile_swap_keeps_shared_filter_states() {
        let mut eq = TenBandEq::new(48_000);
        eq.set_auto_filters(&[
            ParametricFilter {
                kind: FilterKind::Peak,
                frequency: 1000.0,
                gain_db: 6.0,
                q: 1.0,
            },
            ParametricFilter {
                kind: FilterKind::Peak,
                frequency: 3000.0,
                gain_db: -4.0,
                q: 1.0,
            },
        ]);
        eq.set_auto_enabled(true);

        let mut buf = generate_stereo_sine(1000.0, 48_000, 4096, 0.3);
        eq.process_interleaved(&mut buf, 2);
        assert!(
            eq.auto_states[0][0].z1.abs() > 0.0 || eq.auto_states[0][0].z2.abs() > 0.0,
            "processing should populate the filter state"
        );

        eq.set_auto_filters(&[
            ParametricFilter {
                kind: FilterKind::Peak,
                frequency: 1200.0,
                gain_db: 5.0,
                q: 1.2,
            },
            ParametricFilter {
                kind: FilterKind::Peak,
                frequency: 2800.0,
                gain_db: -3.0,
                q: 1.2,
            },
        ]);
        assert!(
            eq.auto_states[0][0].z1.abs() > 0.0 || eq.auto_states[0][0].z2.abs() > 0.0,
            "delay lines must survive a same-count profile swap to avoid a pop"
        );
    }

    #[test]
    fn normalize_eq_settings_clamps_hostile_values_and_filter_count() {
        let mut eq = EqSettings {
            bass_gain_db: 99.0,
            bass_frequency_hz: f32::NAN,
            balance: -5.0,
            auto_eq_enabled: true,
            auto_eq: Some(crate::models::AutoEqProfile {
                name: "Hostile".to_string(),
                preamp_db: -99.0,
                filters: (0..30)
                    .map(|i| ParametricFilter {
                        kind: FilterKind::Peak,
                        frequency: if i == 0 {
                            f32::INFINITY
                        } else {
                            100.0 * i as f32
                        },
                        gain_db: f32::NAN,
                        q: 99.0,
                    })
                    .collect(),
            }),
            ..EqSettings::default()
        };

        normalize_eq_settings(&mut eq);

        assert_eq!(eq.bass_gain_db, 12.0);
        assert_eq!(eq.bass_frequency_hz, BASS_DEFAULT_FREQ_HZ);
        assert_eq!(eq.balance, -1.0);
        let profile = eq.auto_eq.expect("profile stays loaded");
        assert_eq!(profile.preamp_db, -24.0);
        assert_eq!(profile.filters.len(), MAX_AUTOEQ_FILTERS);
        assert_eq!(profile.filters[0].frequency, 1000.0);
        assert_eq!(profile.filters[0].gain_db, 0.0);
        assert_eq!(profile.filters[0].q, 10.0);
        assert!(eq.auto_eq_enabled);
    }

    #[test]
    fn loudness_shelves_follow_volume_curve() {
        assert_eq!(loudness_shelf_gains(1.0), (0.0, 0.0));

        let (low, high) = loudness_shelf_gains(0.25);
        assert!(
            (low - 4.53).abs() < 0.05 && (high - 1.36).abs() < 0.05,
            "volume 0.25 should need ~4.5/1.4 dB, got {low:.2}/{high:.2}"
        );

        let (low, high) = loudness_shelf_gains(0.05);
        assert!(
            (low - 12.0).abs() < 1e-3 && (high - 3.6).abs() < 1e-3,
            "near-mute volume should cap at 12/3.6 dB, got {low:.2}/{high:.2}"
        );
    }

    #[test]
    fn loudness_boosts_bass_at_low_volume_and_off_stays_flat() {
        let sr = 48_000;
        let mut on = TenBandEq::new(sr);
        on.set_loudness_enabled(true);
        for _ in 0..40 {
            on.set_loudness_volume(0.05);
        }

        let mut off = TenBandEq::new(sr);
        off.set_loudness_enabled(false);

        let source = generate_stereo_sine(90.0, sr, 9600, 0.1);
        let mut on_out = source.clone();
        let mut off_out = source.clone();
        on.process_interleaved(&mut on_out, 2);
        off.process_interleaved(&mut off_out, 2);

        let ratio = rms(&on_out[on_out.len() / 2..]) / rms(&off_out[off_out.len() / 2..]);
        assert!(
            ratio > 1.6,
            "loudness at 5% volume should lift 90 Hz noticeably, got {ratio:.2}x"
        );
    }

    #[test]
    fn linear_processing_keeps_headroom_for_post_volume_limiting() {
        let sr = 48_000;
        let mut clipped = TenBandEq::new(sr);
        clipped.set_bass(12.0, BASS_DEFAULT_FREQ_HZ);
        let mut limited = TenBandEq::new(sr);
        limited.set_bass(12.0, BASS_DEFAULT_FREQ_HZ);

        let source = generate_stereo_sine(30.0, sr, 4800, 0.5);
        let mut clipped_out = source.clone();
        let mut linear_out = source.clone();
        clipped.process_interleaved(&mut clipped_out, 2);
        limited.process_interleaved_linear(&mut linear_out, 2);

        assert!(
            clipped_out.iter().all(|s| s.abs() <= 1.0),
            "limiting variant must stay inside [-1, 1]"
        );
        assert!(
            linear_out.iter().any(|s| s.abs() > 1.05),
            "linear variant must expose the boosted peak for the post-volume limiter"
        );
    }
}
