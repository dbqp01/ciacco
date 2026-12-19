//! Zero-allocation DSP equalizer & multiband dynamics chain for real-time callbacks.
//!
//! Uses Robert Bristow-Johnson's Audio EQ Cookbook transfer functions in Direct
//! Form II Transposed (`f64` internal precision with denormal flushing and anti-zipper
//! coefficient smoothing), plus a 3-band Linkwitz-Riley (LR4) multiband compressor
//! and final `soft_clip` limiter.

use std::f64::consts::{FRAC_1_SQRT_2, PI};

use crate::models::{
    EqSettings, FilterKind, MultibandBandConfig, MultibandConfig, ParametricFilter,
};

pub const EQ_BAND_COUNT: usize = 10;
pub const EQ_FREQUENCIES: [f64; EQ_BAND_COUNT] = [
    32.0, 64.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0,
];
pub const EQ_Q: f64 = 1.41;
pub const EQ_MIN_GAIN_DB: f32 = -12.0;
pub const EQ_MAX_GAIN_DB: f32 = 12.0;

/// AutoEQ curves are applied as a cascade of at most this many biquads.
pub const MAX_AUTOEQ_FILTERS: usize = 20;
/// Maximum number of user-configurable parametric EQ bands.
pub const MAX_PARAMETRIC_BANDS: usize = 32;

pub const AUTOEQ_MIN_GAIN_DB: f32 = -24.0;
pub const AUTOEQ_MAX_GAIN_DB: f32 = 24.0;
pub const AUTOEQ_MIN_FREQ_HZ: f32 = 10.0;
pub const AUTOEQ_MAX_FREQ_HZ: f32 = 20_000.0;
pub const BASS_MIN_FREQ_HZ: f32 = 40.0;
pub const BASS_MAX_FREQ_HZ: f32 = 250.0;
pub const BASS_DEFAULT_FREQ_HZ: f32 = 105.0;
pub const BASS_Q: f64 = 0.7;

const LOUDNESS_LOW_FREQ_HZ: f64 = 90.0;
const LOUDNESS_HIGH_FREQ_HZ: f64 = 12_000.0;
const LOUDNESS_Q: f64 = 0.7;
const LOUDNESS_MAX_LOW_DB: f32 = 12.0;
const LOUDNESS_MAX_HIGH_DB: f32 = 4.0;
const LOUDNESS_STEP_DB: f32 = 0.5;

/// Anti-zipper biquad coefficient ramp duration when audio is already flowing.
const COEFF_SMOOTH_MS: f64 = 10.0;
/// Denormal threshold for `f64` recursive filter and envelope states.
const DENORMAL_THRESHOLD: f64 = 1e-24;
/// Maximum number of interleaved output channels supported with zero heap allocation.
const MAX_CHANNELS: usize = 8;
/// Soft-limiter knee threshold; linear pass-through below this level, smooth tanh ceiling up to 1.0.
const SOFT_CLIP_KNEE: f64 = 0.98;

#[inline(always)]
fn flush_denormal(v: f64) -> f64 {
    if v.abs() < DENORMAL_THRESHOLD {
        0.0
    } else {
        v
    }
}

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

/// Smooth C1 soft-limiter that guarantees output stays finite and within `[-1.0, 1.0]`.
/// Bit-exact linear pass-through for `|x| <= 0.98`; smooth tanh saturation above `0.98`.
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
    for (dst, &src) in out.iter_mut().zip(bands.iter()) {
        *dst = clamp_band_gain(src);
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

fn normalize_multiband_band(band: &mut MultibandBandConfig) {
    band.threshold_db = finite_clamped(band.threshold_db, -60.0, 0.0, -18.0);
    band.ratio = finite_clamped(band.ratio, 1.0, 20.0, 2.0);
    band.attack_ms = finite_clamped(band.attack_ms, 0.1, 200.0, 10.0);
    band.release_ms = finite_clamped(band.release_ms, 10.0, 2000.0, 120.0);
    band.makeup_db = finite_clamped(band.makeup_db, -12.0, 24.0, 0.0);
}

pub fn normalize_multiband_config(mb: &mut MultibandConfig) {
    mb.low_crossover_hz = finite_clamped(mb.low_crossover_hz, 40.0, 2_000.0, 220.0);
    let min_high = (mb.low_crossover_hz + 50.0).min(16_000.0);
    mb.high_crossover_hz = finite_clamped(
        mb.high_crossover_hz,
        min_high,
        16_000.0,
        2_800.0_f32.max(min_high),
    );
    normalize_multiband_band(&mut mb.low);
    normalize_multiband_band(&mut mb.mid);
    normalize_multiband_band(&mut mb.high);
}

/// Clamps every DSP-related field so values arriving from disk or UI
/// can never destabilize the filters or dynamics stages.
pub fn normalize_eq_settings(eq: &mut EqSettings) {
    eq.bands = clamp_bands(&eq.bands);
    eq.parametric_bands.truncate(MAX_PARAMETRIC_BANDS);
    for filter in &mut eq.parametric_bands {
        *filter = clamp_auto_filter(*filter);
    }
    normalize_multiband_config(&mut eq.multiband);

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

    const ZERO: Self = Self {
        b0: 0.0,
        b1: 0.0,
        b2: 0.0,
        a1: 0.0,
        a2: 0.0,
        bypass: false,
    };

    fn approx_eq(self, other: Self) -> bool {
        self.bypass == other.bypass
            && (self.b0 - other.b0).abs() < 1e-12
            && (self.b1 - other.b1).abs() < 1e-12
            && (self.b2 - other.b2).abs() < 1e-12
            && (self.a1 - other.a1).abs() < 1e-12
            && (self.a2 - other.a2).abs() < 1e-12
    }

    fn peaking(freq_hz: f64, sample_rate: u32, q: f64, gain_db: f32) -> Self {
        let gain_db = if gain_db.is_finite() {
            gain_db as f64
        } else {
            0.0
        };
        let Some(sr) = Self::ready_gain(freq_hz, sample_rate, q, gain_db) else {
            return Self::IDENTITY;
        };

        let a = 10.0_f64.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq_hz / sr;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q);

        Self::normalized(
            1.0 + alpha * a,
            -2.0 * cos_w0,
            1.0 - alpha * a,
            1.0 + alpha / a,
            -2.0 * cos_w0,
            1.0 - alpha / a,
        )
    }

    fn low_shelf(freq_hz: f64, sample_rate: u32, q: f64, gain_db: f32) -> Self {
        let gain_db = if gain_db.is_finite() {
            gain_db as f64
        } else {
            0.0
        };
        let Some(sr) = Self::ready_gain(freq_hz, sample_rate, q, gain_db) else {
            return Self::IDENTITY;
        };

        let a = 10.0_f64.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq_hz / sr;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q);
        let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;

        Self::normalized(
            a * ((a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha),
            2.0 * a * ((a - 1.0) - (a + 1.0) * cos_w0),
            a * ((a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha),
            (a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha,
            -2.0 * ((a - 1.0) + (a + 1.0) * cos_w0),
            (a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha,
        )
    }

    fn high_shelf(freq_hz: f64, sample_rate: u32, q: f64, gain_db: f32) -> Self {
        let gain_db = if gain_db.is_finite() {
            gain_db as f64
        } else {
            0.0
        };
        let Some(sr) = Self::ready_gain(freq_hz, sample_rate, q, gain_db) else {
            return Self::IDENTITY;
        };

        let a = 10.0_f64.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq_hz / sr;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q);
        let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;

        Self::normalized(
            a * ((a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha),
            -2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w0),
            a * ((a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha),
            (a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha,
            2.0 * ((a - 1.0) - (a + 1.0) * cos_w0),
            (a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha,
        )
    }

    fn low_pass(freq_hz: f64, sample_rate: u32, q: f64) -> Self {
        let Some(sr) = Self::ready_freq_q(freq_hz, sample_rate, q) else {
            return Self::IDENTITY;
        };
        let w0 = 2.0 * PI * freq_hz / sr;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q);
        let one_minus_cos = 1.0 - cos_w0;

        Self::normalized(
            one_minus_cos * 0.5,
            one_minus_cos,
            one_minus_cos * 0.5,
            1.0 + alpha,
            -2.0 * cos_w0,
            1.0 - alpha,
        )
    }

    fn high_pass(freq_hz: f64, sample_rate: u32, q: f64) -> Self {
        let Some(sr) = Self::ready_freq_q(freq_hz, sample_rate, q) else {
            return Self::IDENTITY;
        };
        let w0 = 2.0 * PI * freq_hz / sr;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q);
        let one_plus_cos = 1.0 + cos_w0;

        Self::normalized(
            one_plus_cos * 0.5,
            -one_plus_cos,
            one_plus_cos * 0.5,
            1.0 + alpha,
            -2.0 * cos_w0,
            1.0 - alpha,
        )
    }

    fn all_pass(freq_hz: f64, sample_rate: u32, q: f64) -> Self {
        let Some(sr) = Self::ready_freq_q(freq_hz, sample_rate, q) else {
            return Self::IDENTITY;
        };
        let w0 = 2.0 * PI * freq_hz / sr;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q);

        Self::normalized(
            1.0 - alpha,
            -2.0 * cos_w0,
            1.0 + alpha,
            1.0 + alpha,
            -2.0 * cos_w0,
            1.0 - alpha,
        )
    }

    fn for_filter(filter: &ParametricFilter, sample_rate: u32) -> Self {
        let freq = filter.frequency as f64;
        let q = filter.q as f64;
        match filter.kind {
            FilterKind::Peak => Self::peaking(freq, sample_rate, q, filter.gain_db),
            FilterKind::LowShelf => Self::low_shelf(freq, sample_rate, q, filter.gain_db),
            FilterKind::HighShelf => Self::high_shelf(freq, sample_rate, q, filter.gain_db),
            FilterKind::LowPass => Self::low_pass(freq, sample_rate, q),
            FilterKind::HighPass => Self::high_pass(freq, sample_rate, q),
        }
    }

    fn ready_freq_q(freq_hz: f64, sample_rate: u32, q: f64) -> Option<f64> {
        let sr = sample_rate.max(1) as f64;
        if !freq_hz.is_finite()
            || freq_hz <= 0.0
            || freq_hz >= sr * 0.49
            || !q.is_finite()
            || q <= 0.0
        {
            return None;
        }
        Some(sr)
    }

    /// Rejects flat gain-based bands and frequencies too close to or above Nyquist.
    fn ready_gain(freq_hz: f64, sample_rate: u32, q: f64, gain_db: f64) -> Option<f64> {
        if gain_db.abs() < 1e-4 {
            return None;
        }
        Self::ready_freq_q(freq_hz, sample_rate, q)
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

#[derive(Debug, Clone, Copy)]
struct SmoothedBiquad {
    current: BiquadCoeffs,
    target: BiquadCoeffs,
    step: BiquadCoeffs,
    remaining: u32,
}

impl Default for SmoothedBiquad {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl SmoothedBiquad {
    const IDENTITY: Self = Self {
        current: BiquadCoeffs::IDENTITY,
        target: BiquadCoeffs::IDENTITY,
        step: BiquadCoeffs::ZERO,
        remaining: 0,
    };

    #[inline]
    fn is_bypass(&self) -> bool {
        self.current.bypass && self.remaining == 0
    }

    #[inline]
    fn is_smoothing(&self) -> bool {
        self.remaining > 0
    }

    fn set_target(&mut self, next: BiquadCoeffs, smooth_frames: u32) {
        if self.target.approx_eq(next) && self.remaining == 0 {
            return;
        }
        self.target = next;
        if smooth_frames == 0 {
            self.current = next;
            self.step = BiquadCoeffs::ZERO;
            self.remaining = 0;
            return;
        }
        let inv = 1.0 / smooth_frames as f64;
        self.step = BiquadCoeffs {
            b0: (next.b0 - self.current.b0) * inv,
            b1: (next.b1 - self.current.b1) * inv,
            b2: (next.b2 - self.current.b2) * inv,
            a1: (next.a1 - self.current.a1) * inv,
            a2: (next.a2 - self.current.a2) * inv,
            bypass: false,
        };
        // Keep active during the ramp (even when ramping down to IDENTITY).
        self.current.bypass = false;
        self.remaining = smooth_frames;
    }

    fn set_immediate(&mut self, next: BiquadCoeffs) {
        self.current = next;
        self.target = next;
        self.step = BiquadCoeffs::ZERO;
        self.remaining = 0;
    }

    fn snap_to_target(&mut self) {
        self.current = self.target;
        self.step = BiquadCoeffs::ZERO;
        self.remaining = 0;
    }

    /// Advances coefficient interpolation by one frame. Returns `true` on the
    /// exact frame a ramp settles onto `IDENTITY` (`bypass`).
    #[inline]
    fn advance_frame(&mut self) -> bool {
        if self.remaining == 0 {
            return false;
        }
        self.remaining -= 1;
        if self.remaining == 0 {
            self.current = self.target;
            self.step = BiquadCoeffs::ZERO;
            return self.current.bypass;
        }
        self.current.b0 += self.step.b0;
        self.current.b1 += self.step.b1;
        self.current.b2 += self.step.b2;
        self.current.a1 += self.step.a1;
        self.current.a2 += self.step.a2;
        false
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
        let y = flush_denormal(c.b0 * x + self.z1);
        self.z1 = flush_denormal(c.b1 * x - c.a1 * y + self.z2);
        self.z2 = flush_denormal(c.b2 * x - c.a2 * y);
        y
    }

    #[inline]
    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }
}

#[derive(Debug, Clone, Copy)]
struct BandCompressor {
    threshold_db: f64,
    ratio: f64,
    makeup_db: f64,
    attack_coeff: f64,
    release_coeff: f64,
    env: f64,
}

impl Default for BandCompressor {
    fn default() -> Self {
        Self {
            threshold_db: -18.0,
            ratio: 2.0,
            makeup_db: 0.0,
            attack_coeff: 0.99,
            release_coeff: 0.999,
            env: 0.0,
        }
    }
}

impl BandCompressor {
    fn configure(&mut self, cfg: &MultibandBandConfig, sample_rate: u32) {
        let sr = sample_rate.max(1) as f64;
        self.threshold_db = cfg.threshold_db as f64;
        self.ratio = (cfg.ratio as f64).max(1.0);
        self.makeup_db = cfg.makeup_db as f64;
        self.attack_coeff = (-1.0 / (sr * (cfg.attack_ms as f64 * 0.001))).exp();
        self.release_coeff = (-1.0 / (sr * (cfg.release_ms as f64 * 0.001))).exp();
    }

    #[inline]
    fn reset(&mut self) {
        self.env = 0.0;
    }

    #[inline]
    fn gain(&mut self, detector_peak: f64) -> f64 {
        let coeff = if detector_peak > self.env {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.env = flush_denormal(coeff * self.env + (1.0 - coeff) * detector_peak);
        let env_db = if self.env > 1e-12 {
            20.0 * self.env.log10()
        } else {
            -240.0
        };
        let gr_db = if env_db > self.threshold_db && self.ratio > 1.0 {
            -(env_db - self.threshold_db) * (1.0 - 1.0 / self.ratio)
        } else {
            0.0
        };
        10.0_f64.powf((gr_db + self.makeup_db) / 20.0)
    }
}

/// 3-band Linkwitz-Riley 4th-order (LR4) multiband compressor with all-pass phase
/// alignment on the low band so `low + mid + high` sums to exact 0 dB unity when flat.
#[derive(Debug, Clone)]
struct MultibandCompressor {
    sample_rate: u32,
    config: MultibandConfig,
    low_lp: BiquadCoeffs,
    low_hp: BiquadCoeffs,
    high_lp: BiquadCoeffs,
    high_hp: BiquadCoeffs,
    low_ap: BiquadCoeffs,
    low_lp_s1: [BiquadState; MAX_CHANNELS],
    low_lp_s2: [BiquadState; MAX_CHANNELS],
    low_ap_s: [BiquadState; MAX_CHANNELS],
    low_hp_s1: [BiquadState; MAX_CHANNELS],
    low_hp_s2: [BiquadState; MAX_CHANNELS],
    high_lp_s1: [BiquadState; MAX_CHANNELS],
    high_lp_s2: [BiquadState; MAX_CHANNELS],
    high_hp_s1: [BiquadState; MAX_CHANNELS],
    high_hp_s2: [BiquadState; MAX_CHANNELS],
    bands: [BandCompressor; 3],
}

impl MultibandCompressor {
    fn new(sample_rate: u32) -> Self {
        let mut instance = Self {
            sample_rate: sample_rate.max(1),
            config: MultibandConfig::default(),
            low_lp: BiquadCoeffs::IDENTITY,
            low_hp: BiquadCoeffs::IDENTITY,
            high_lp: BiquadCoeffs::IDENTITY,
            high_hp: BiquadCoeffs::IDENTITY,
            low_ap: BiquadCoeffs::IDENTITY,
            low_lp_s1: [BiquadState::default(); MAX_CHANNELS],
            low_lp_s2: [BiquadState::default(); MAX_CHANNELS],
            low_ap_s: [BiquadState::default(); MAX_CHANNELS],
            low_hp_s1: [BiquadState::default(); MAX_CHANNELS],
            low_hp_s2: [BiquadState::default(); MAX_CHANNELS],
            high_lp_s1: [BiquadState::default(); MAX_CHANNELS],
            high_lp_s2: [BiquadState::default(); MAX_CHANNELS],
            high_hp_s1: [BiquadState::default(); MAX_CHANNELS],
            high_hp_s2: [BiquadState::default(); MAX_CHANNELS],
            bands: [BandCompressor::default(); 3],
        };
        instance.recompute_crossovers();
        instance.recompute_bands();
        instance
    }

    fn reset(&mut self) {
        for states in [
            &mut self.low_lp_s1,
            &mut self.low_lp_s2,
            &mut self.low_ap_s,
            &mut self.low_hp_s1,
            &mut self.low_hp_s2,
            &mut self.high_lp_s1,
            &mut self.high_lp_s2,
            &mut self.high_hp_s1,
            &mut self.high_hp_s2,
        ] {
            *states = [BiquadState::default(); MAX_CHANNELS];
        }
        for band in &mut self.bands {
            band.reset();
        }
    }

    fn set_config(&mut self, config: &MultibandConfig) {
        let mut next = config.clone();
        normalize_multiband_config(&mut next);
        if self.config == next {
            return;
        }
        let was_enabled = self.config.enabled;
        let xo_changed = (self.config.low_crossover_hz - next.low_crossover_hz).abs() > 1e-3
            || (self.config.high_crossover_hz - next.high_crossover_hz).abs() > 1e-3;
        self.config = next;
        if !was_enabled && self.config.enabled {
            self.reset();
        }
        if xo_changed {
            self.recompute_crossovers();
        }
        self.recompute_bands();
    }

    fn recompute_crossovers(&mut self) {
        let sr = self.sample_rate.max(1) as f64;
        let max_f = (sr * 0.44).max(80.0);
        let low_hz = (self.config.low_crossover_hz as f64).clamp(40.0, max_f * 0.6);
        let high_hz =
            (self.config.high_crossover_hz as f64).clamp((low_hz + 20.0).min(max_f), max_f);

        self.low_lp = BiquadCoeffs::low_pass(low_hz, self.sample_rate, FRAC_1_SQRT_2);
        self.low_hp = BiquadCoeffs::high_pass(low_hz, self.sample_rate, FRAC_1_SQRT_2);
        self.high_lp = BiquadCoeffs::low_pass(high_hz, self.sample_rate, FRAC_1_SQRT_2);
        self.high_hp = BiquadCoeffs::high_pass(high_hz, self.sample_rate, FRAC_1_SQRT_2);
        self.low_ap = BiquadCoeffs::all_pass(high_hz, self.sample_rate, FRAC_1_SQRT_2);
    }

    fn recompute_bands(&mut self) {
        self.bands[0].configure(&self.config.low, self.sample_rate);
        self.bands[1].configure(&self.config.mid, self.sample_rate);
        self.bands[2].configure(&self.config.high, self.sample_rate);
    }

    #[inline]
    fn process_frame(&mut self, frame: &mut [f64]) {
        let mut low_ch = [0.0_f64; MAX_CHANNELS];
        let mut mid_ch = [0.0_f64; MAX_CHANNELS];
        let mut high_ch = [0.0_f64; MAX_CHANNELS];
        let mut low_peak = 0.0_f64;
        let mut mid_peak = 0.0_f64;
        let mut high_peak = 0.0_f64;

        for (c, &x) in frame.iter().enumerate() {
            let l1 = self.low_lp_s1[c].process(x, &self.low_lp);
            let l2 = self.low_lp_s2[c].process(l1, &self.low_lp);
            let low = self.low_ap_s[c].process(l2, &self.low_ap);

            let h1 = self.low_hp_s1[c].process(x, &self.low_hp);
            let mh = self.low_hp_s2[c].process(h1, &self.low_hp);

            let m1 = self.high_lp_s1[c].process(mh, &self.high_lp);
            let mid = self.high_lp_s2[c].process(m1, &self.high_lp);

            let hi1 = self.high_hp_s1[c].process(mh, &self.high_hp);
            let high = self.high_hp_s2[c].process(hi1, &self.high_hp);

            low_ch[c] = low;
            mid_ch[c] = mid;
            high_ch[c] = high;
            low_peak = low_peak.max(low.abs());
            mid_peak = mid_peak.max(mid.abs());
            high_peak = high_peak.max(high.abs());
        }

        let g_low = self.bands[0].gain(low_peak);
        let g_mid = self.bands[1].gain(mid_peak);
        let g_high = self.bands[2].gain(high_peak);

        for (c, slot) in frame.iter_mut().enumerate() {
            *slot = low_ch[c] * g_low + mid_ch[c] * g_mid + high_ch[c] * g_high;
        }
    }
}

/// Zero-allocation DSP chain for real-time audio callbacks: manual 10-band EQ,
/// up to 32 parametric EQ bands, optional AutoEQ chain, Bass Tuner low shelf,
/// L/R balance, preamp, loudness compensation, and 3-band multiband compressor,
/// all followed by one final `soft_clip` limiter.
#[derive(Debug, Clone)]
pub struct TenBandEq {
    enabled: bool,
    sample_rate: u32,
    smooth_frames: u32,
    has_processed: bool,
    any_smoothing: bool,
    bands_db: [f32; EQ_BAND_COUNT],
    coeffs: [SmoothedBiquad; EQ_BAND_COUNT],
    states: [[BiquadState; EQ_BAND_COUNT]; MAX_CHANNELS],
    all_flat: bool,
    active_bands: [usize; EQ_BAND_COUNT],
    active_band_count: usize,
    parametric_count: usize,
    parametric_filters: [ParametricFilter; MAX_PARAMETRIC_BANDS],
    parametric_coeffs: [SmoothedBiquad; MAX_PARAMETRIC_BANDS],
    parametric_states: [[BiquadState; MAX_PARAMETRIC_BANDS]; MAX_CHANNELS],
    parametric_all_flat: bool,
    active_parametric: [usize; MAX_PARAMETRIC_BANDS],
    active_parametric_count: usize,
    auto_enabled: bool,
    auto_filter_count: usize,
    auto_filters: [ParametricFilter; MAX_AUTOEQ_FILTERS],
    auto_coeffs: [SmoothedBiquad; MAX_AUTOEQ_FILTERS],
    auto_states: [[BiquadState; MAX_AUTOEQ_FILTERS]; MAX_CHANNELS],
    auto_all_flat: bool,
    active_auto: [usize; MAX_AUTOEQ_FILTERS],
    active_auto_count: usize,
    bass_gain_db: f32,
    bass_frequency_hz: f32,
    bass_coeff: SmoothedBiquad,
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
    multiband: MultibandCompressor,
}

impl TenBandEq {
    pub fn new(sample_rate: u32) -> Self {
        let sr = sample_rate.max(1);
        let smooth_frames = ((sr as f64 * (COEFF_SMOOTH_MS * 0.001)).round() as u32).max(16);
        Self {
            enabled: false,
            sample_rate: sr,
            smooth_frames,
            has_processed: false,
            any_smoothing: false,
            bands_db: [0.0; EQ_BAND_COUNT],
            coeffs: [SmoothedBiquad::IDENTITY; EQ_BAND_COUNT],
            states: [[BiquadState::default(); EQ_BAND_COUNT]; MAX_CHANNELS],
            all_flat: true,
            active_bands: [0; EQ_BAND_COUNT],
            active_band_count: 0,
            parametric_count: 0,
            parametric_filters: std::array::from_fn(|_| ParametricFilter::default()),
            parametric_coeffs: [SmoothedBiquad::IDENTITY; MAX_PARAMETRIC_BANDS],
            parametric_states: [[BiquadState::default(); MAX_PARAMETRIC_BANDS]; MAX_CHANNELS],
            parametric_all_flat: true,
            active_parametric: [0; MAX_PARAMETRIC_BANDS],
            active_parametric_count: 0,
            auto_enabled: false,
            auto_filter_count: 0,
            auto_filters: std::array::from_fn(|_| ParametricFilter::default()),
            auto_coeffs: [SmoothedBiquad::IDENTITY; MAX_AUTOEQ_FILTERS],
            auto_states: [[BiquadState::default(); MAX_AUTOEQ_FILTERS]; MAX_CHANNELS],
            auto_all_flat: true,
            active_auto: [0; MAX_AUTOEQ_FILTERS],
            active_auto_count: 0,
            bass_gain_db: 0.0,
            bass_frequency_hz: BASS_DEFAULT_FREQ_HZ,
            bass_coeff: SmoothedBiquad::IDENTITY,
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
            multiband: MultibandCompressor::new(sr),
        }
    }

    #[inline]
    fn active_smooth_frames(&self) -> u32 {
        if self.has_processed {
            self.smooth_frames
        } else {
            0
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
                self.reset_parametric_states();
                for c in &mut self.coeffs {
                    c.snap_to_target();
                }
                for c in &mut self.parametric_coeffs {
                    c.snap_to_target();
                }
                self.recompute_active_bands();
                self.recompute_active_parametric();
                self.refresh_any_smoothing();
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

    pub fn set_parametric_bands(&mut self, filters: &[ParametricFilter]) {
        let count = filters.len().min(MAX_PARAMETRIC_BANDS);
        let mut next: [ParametricFilter; MAX_PARAMETRIC_BANDS] =
            std::array::from_fn(|_| ParametricFilter::default());
        let mut changed = count != self.parametric_count;
        for (dst, &src) in next.iter_mut().zip(filters.iter().take(count)) {
            let clamped = clamp_auto_filter(src);
            *dst = clamped;
        }
        if !changed {
            changed = next[..count] != self.parametric_filters[..count];
        }
        if !changed {
            return;
        }
        let previous_count = self.parametric_count;
        self.parametric_filters = next;
        self.parametric_count = count;
        if count > previous_count {
            for channel in &mut self.parametric_states {
                for state in &mut channel[previous_count..count] {
                    state.reset();
                }
            }
        }
        self.recompute_parametric_coeffs();
    }

    pub fn parametric_bands(&self) -> &[ParametricFilter] {
        &self.parametric_filters[..self.parametric_count]
    }

    pub fn set_multiband(&mut self, config: &MultibandConfig) {
        self.multiband.set_config(config);
    }

    pub fn multiband(&self) -> &MultibandConfig {
        &self.multiband.config
    }

    pub fn set_auto_enabled(&mut self, enabled: bool) {
        if self.auto_enabled != enabled {
            self.auto_enabled = enabled;
            if enabled {
                self.reset_auto_states();
                for c in &mut self.auto_coeffs {
                    c.snap_to_target();
                }
                self.recompute_active_auto();
                self.refresh_any_smoothing();
            }
        }
    }

    pub fn set_auto_filters(&mut self, filters: &[ParametricFilter]) {
        let count = filters.len().min(MAX_AUTOEQ_FILTERS);
        let mut next: [ParametricFilter; MAX_AUTOEQ_FILTERS] =
            std::array::from_fn(|_| ParametricFilter::default());
        let mut changed = count != self.auto_filter_count;
        for (dst, &src) in next.iter_mut().zip(filters.iter().take(count)) {
            *dst = clamp_auto_filter(src);
        }
        if !changed {
            changed = next[..count] != self.auto_filters[..count];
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
        let next = BiquadCoeffs::low_shelf(frequency as f64, self.sample_rate, BASS_Q, gain);
        let smooth = self.active_smooth_frames();
        self.bass_coeff.set_target(next, smooth);
        if self.bass_coeff.is_bypass() {
            self.bass_states = [BiquadState::default(); MAX_CHANNELS];
        }
        self.refresh_any_smoothing();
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
        self.has_processed = false;
        self.reset_manual_states();
        self.reset_parametric_states();
        self.reset_auto_states();
        self.bass_states = [BiquadState::default(); MAX_CHANNELS];
        self.reset_loudness_states();
        self.multiband.reset();
        for c in &mut self.coeffs {
            c.snap_to_target();
        }
        for c in &mut self.parametric_coeffs {
            c.snap_to_target();
        }
        for c in &mut self.auto_coeffs {
            c.snap_to_target();
        }
        self.bass_coeff.snap_to_target();
        self.recompute_active_bands();
        self.recompute_active_parametric();
        self.recompute_active_auto();
        self.any_smoothing = false;
    }

    fn reset_manual_states(&mut self) {
        for ch in &mut self.states {
            for st in ch.iter_mut() {
                st.reset();
            }
        }
    }

    fn reset_parametric_states(&mut self) {
        for ch in &mut self.parametric_states {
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
        let smooth = if self.enabled {
            self.active_smooth_frames()
        } else {
            0
        };
        for ((slot, &gain), &freq) in self
            .coeffs
            .iter_mut()
            .zip(self.bands_db.iter())
            .zip(EQ_FREQUENCIES.iter())
        {
            let next = BiquadCoeffs::peaking(freq, self.sample_rate, EQ_Q, gain);
            slot.set_target(next, smooth);
        }
        self.recompute_active_bands();
        self.refresh_any_smoothing();
    }

    fn recompute_active_bands(&mut self) {
        let mut count = 0;
        for (i, coeff) in self.coeffs.iter().enumerate() {
            if !coeff.is_bypass() {
                self.active_bands[count] = i;
                count += 1;
            }
        }
        self.active_band_count = count;
        self.all_flat = count == 0;
    }

    fn recompute_parametric_coeffs(&mut self) {
        let smooth = if self.enabled {
            self.active_smooth_frames()
        } else {
            0
        };
        for (i, slot) in self.parametric_coeffs.iter_mut().enumerate() {
            let next = if i < self.parametric_count {
                BiquadCoeffs::for_filter(&self.parametric_filters[i], self.sample_rate)
            } else {
                BiquadCoeffs::IDENTITY
            };
            if smooth == 0 {
                slot.set_immediate(next);
            } else {
                slot.set_target(next, smooth);
            }
        }
        self.recompute_active_parametric();
        self.refresh_any_smoothing();
    }

    fn recompute_active_parametric(&mut self) {
        let mut count = 0;
        for (i, coeff) in self.parametric_coeffs.iter().enumerate() {
            if !coeff.is_bypass() {
                self.active_parametric[count] = i;
                count += 1;
            }
        }
        self.active_parametric_count = count;
        self.parametric_all_flat = count == 0;
    }

    fn recompute_auto_coeffs(&mut self) {
        let smooth = if self.auto_enabled {
            self.active_smooth_frames()
        } else {
            0
        };
        for (i, slot) in self.auto_coeffs.iter_mut().enumerate() {
            let next = if i < self.auto_filter_count {
                BiquadCoeffs::for_filter(&self.auto_filters[i], self.sample_rate)
            } else {
                BiquadCoeffs::IDENTITY
            };
            if smooth == 0 {
                slot.set_immediate(next);
            } else {
                slot.set_target(next, smooth);
            }
        }
        self.recompute_active_auto();
        self.refresh_any_smoothing();
    }

    fn recompute_active_auto(&mut self) {
        let mut count = 0;
        for (i, coeff) in self.auto_coeffs.iter().enumerate() {
            if !coeff.is_bypass() {
                self.active_auto[count] = i;
                count += 1;
            }
        }
        self.active_auto_count = count;
        self.auto_all_flat = count == 0;
    }

    fn refresh_any_smoothing(&mut self) {
        self.any_smoothing = self.coeffs.iter().any(SmoothedBiquad::is_smoothing)
            || self
                .parametric_coeffs
                .iter()
                .any(SmoothedBiquad::is_smoothing)
            || self.auto_coeffs.iter().any(SmoothedBiquad::is_smoothing)
            || self.bass_coeff.is_smoothing();
    }

    fn advance_smoothing_frame(&mut self) {
        let mut settled_band = false;
        for (i, coeff) in self.coeffs.iter_mut().enumerate() {
            if coeff.advance_frame() {
                settled_band = true;
                for ch in &mut self.states {
                    ch[i].reset();
                }
            }
        }
        if settled_band {
            self.recompute_active_bands();
        }

        let mut settled_param = false;
        for (i, coeff) in self.parametric_coeffs.iter_mut().enumerate() {
            if coeff.advance_frame() {
                settled_param = true;
                for ch in &mut self.parametric_states {
                    ch[i].reset();
                }
            }
        }
        if settled_param {
            self.recompute_active_parametric();
        }

        let mut settled_auto = false;
        for (i, coeff) in self.auto_coeffs.iter_mut().enumerate() {
            if coeff.advance_frame() {
                settled_auto = true;
                for ch in &mut self.auto_states {
                    ch[i].reset();
                }
            }
        }
        if settled_auto {
            self.recompute_active_auto();
        }

        if self.bass_coeff.advance_frame() {
            self.bass_states = [BiquadState::default(); MAX_CHANNELS];
        }

        self.refresh_any_smoothing();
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
        let ch = channels.max(1);
        let frames = samples.len() / ch;
        if frames == 0 {
            return;
        }
        self.has_processed = true;

        let manual_active = self.enabled && !self.all_flat;
        let parametric_active = self.enabled && !self.parametric_all_flat;
        let auto_active = self.auto_enabled && !self.auto_all_flat;
        let bass_active = !self.bass_coeff.is_bypass();
        let preamp_active = (self.preamp_linear - 1.0).abs() > 1e-9;
        // Balance only makes sense with distinct left/right channels; a mono
        // stream must not be treated as a fully panned left channel.
        let balance_active = self.balance.abs() > 1e-4 && ch >= 2;
        let loudness_active = !self.loudness_low_coeff.bypass || !self.loudness_high_coeff.bypass;
        let multiband_active = self.multiband.config.enabled;

        if !manual_active
            && !parametric_active
            && !auto_active
            && !bass_active
            && !preamp_active
            && !balance_active
            && !loudness_active
            && !multiband_active
        {
            return;
        }

        let active_ch = ch.min(MAX_CHANNELS);
        let mut frame_buf = [0.0_f64; MAX_CHANNELS];

        for f in 0..frames {
            if self.any_smoothing {
                self.advance_smoothing_frame();
            }
            let base = f * ch;
            for (c, slot) in frame_buf[..active_ch].iter_mut().enumerate() {
                let mut x = samples[base + c] as f64;
                // A single NaN/Inf sample would otherwise poison the delay lines
                // and mute the channel until the next reset.
                if !x.is_finite() {
                    x = 0.0;
                }
                if manual_active {
                    for &band in &self.active_bands[..self.active_band_count] {
                        x = self.states[c][band].process(x, &self.coeffs[band].current);
                    }
                }
                if parametric_active {
                    for &band in &self.active_parametric[..self.active_parametric_count] {
                        x = self.parametric_states[c][band]
                            .process(x, &self.parametric_coeffs[band].current);
                    }
                }
                if auto_active {
                    for &i in &self.active_auto[..self.active_auto_count] {
                        x = self.auto_states[c][i].process(x, &self.auto_coeffs[i].current);
                    }
                }
                if bass_active {
                    x = self.bass_states[c].process(x, &self.bass_coeff.current);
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
                *slot = x;
            }

            if multiband_active {
                self.multiband.process_frame(&mut frame_buf[..active_ch]);
            }

            for (c, &x) in frame_buf[..active_ch].iter().enumerate() {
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
        eq.set_parametric_bands(&[ParametricFilter {
            kind: FilterKind::LowPass,
            frequency: 200.0,
            gain_db: 0.0,
            q: 0.707,
        }]);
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
        let mut bands = [0.0; 10];
        bands[5] = 6.0;
        eq.set_bands(&bands);

        let target = generate_stereo_sine(1000.0, sr, 4800, 0.2);
        let mut target_out = target.clone();
        eq.process_interleaved(&mut target_out, 2);

        let in_rms = rms(&target[target.len() / 2..]);
        let out_rms = rms(&target_out[target_out.len() / 2..]);
        let gain_ratio = out_rms / in_rms;
        assert!(
            (gain_ratio - 1.995).abs() < 0.08,
            "Expected ~2.0x gain at 1kHz (+6 dB), got {gain_ratio:.3}x"
        );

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
        bands[5] = 6.0;
        eq.set_bands(&bands);

        let mut bad = vec![f32::NAN, 0.1];
        eq.process_interleaved(&mut bad, 2);
        assert!(bad.iter().all(|s| s.is_finite()));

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
            parametric_bands: (0..40)
                .map(|i| ParametricFilter {
                    kind: FilterKind::LowPass,
                    frequency: if i == 0 {
                        f32::INFINITY
                    } else {
                        100.0 * i as f32
                    },
                    gain_db: 99.0,
                    q: 0.01,
                })
                .collect(),
            multiband: MultibandConfig {
                enabled: true,
                low_crossover_hz: 5_000.0,
                high_crossover_hz: 500.0,
                low: MultibandBandConfig {
                    threshold_db: 12.0,
                    ratio: 100.0,
                    attack_ms: -5.0,
                    release_ms: 9_999.0,
                    makeup_db: 50.0,
                },
                ..MultibandConfig::default()
            },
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
        assert_eq!(eq.parametric_bands.len(), MAX_PARAMETRIC_BANDS);
        assert_eq!(eq.parametric_bands[0].frequency, 1000.0);
        assert_eq!(eq.parametric_bands[0].gain_db, AUTOEQ_MAX_GAIN_DB);
        assert_eq!(eq.parametric_bands[0].q, 0.1);
        assert_eq!(eq.multiband.low_crossover_hz, 2_000.0);
        assert!(eq.multiband.high_crossover_hz > eq.multiband.low_crossover_hz);
        assert_eq!(eq.multiband.low.threshold_db, 0.0);
        assert_eq!(eq.multiband.low.ratio, 20.0);
        assert_eq!(eq.multiband.low.attack_ms, 0.1);
        assert_eq!(eq.multiband.low.release_ms, 2000.0);
        assert_eq!(eq.multiband.low.makeup_db, 24.0);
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

    #[test]
    fn soft_clip_keeps_normal_levels_linear_and_bounds_hot_peaks() {
        for sample in [-0.97_f64, -0.5, 0.0, 0.5, 0.97] {
            assert_eq!(soft_clip(sample), sample as f32);
        }
        for sample in [-4.0_f64, -1.3, 1.3, 4.0, f64::NAN, f64::INFINITY] {
            let output = soft_clip(sample);
            assert!(output.is_finite() && (-1.0..=1.0).contains(&output));
        }
        assert!(soft_clip(1.3) > 0.99);
        assert!(soft_clip(-1.3) < -0.99);
    }

    #[test]
    fn parametric_32_bands_support_all_five_filter_kinds() {
        let sr = 48_000;
        // 1. Peak, LowShelf, HighShelf, LowPass, HighPass all shape the expected regions.
        let cases = [
            (
                ParametricFilter {
                    kind: FilterKind::Peak,
                    frequency: 1000.0,
                    gain_db: 6.0,
                    q: 1.41,
                },
                1000.0_f32,
                100.0_f32,
                1.8_f32,
            ),
            (
                ParametricFilter {
                    kind: FilterKind::LowShelf,
                    frequency: 300.0,
                    gain_db: 6.0,
                    q: std::f32::consts::FRAC_1_SQRT_2,
                },
                80.0_f32,
                4000.0_f32,
                1.7_f32,
            ),
            (
                ParametricFilter {
                    kind: FilterKind::HighShelf,
                    frequency: 2000.0,
                    gain_db: 6.0,
                    q: std::f32::consts::FRAC_1_SQRT_2,
                },
                8000.0_f32,
                200.0_f32,
                1.7_f32,
            ),
            (
                ParametricFilter {
                    kind: FilterKind::LowPass,
                    frequency: 800.0,
                    gain_db: 0.0,
                    q: std::f32::consts::FRAC_1_SQRT_2,
                },
                200.0_f32,
                6000.0_f32,
                10.0_f32,
            ),
            (
                ParametricFilter {
                    kind: FilterKind::HighPass,
                    frequency: 2000.0,
                    gain_db: 0.0,
                    q: std::f32::consts::FRAC_1_SQRT_2,
                },
                6000.0_f32,
                200.0_f32,
                10.0_f32,
            ),
        ];

        for (filter, pass_hz, stop_hz, min_ratio) in cases {
            let mut eq = TenBandEq::new(sr);
            eq.set_enabled(true);
            eq.set_parametric_bands(&[filter]);

            let pass_in = generate_stereo_sine(pass_hz, sr, 4800, 0.25);
            let mut pass_out = pass_in.clone();
            eq.process_interleaved(&mut pass_out, 2);
            let pass_gain =
                rms(&pass_out[pass_out.len() / 2..]) / rms(&pass_in[pass_in.len() / 2..]);

            eq.reset();
            let stop_in = generate_stereo_sine(stop_hz, sr, 4800, 0.25);
            let mut stop_out = stop_in.clone();
            eq.process_interleaved(&mut stop_out, 2);
            let stop_gain =
                rms(&stop_out[stop_out.len() / 2..]) / rms(&stop_in[stop_in.len() / 2..]);

            assert!(
                pass_gain / stop_gain.max(1e-6) >= min_ratio,
                "{:?} selectivity too small: pass={pass_gain:.3}, stop={stop_gain:.3}",
                filter.kind
            );
        }

        // 2. Full 32-band chain (plus overflow truncated cleanly to 32) stays finite & bounded.
        let mut eq = TenBandEq::new(sr);
        eq.set_enabled(true);
        let filters: Vec<ParametricFilter> = (0..40)
            .map(|i| ParametricFilter {
                kind: match i % 5 {
                    0 => FilterKind::Peak,
                    1 => FilterKind::LowShelf,
                    2 => FilterKind::HighShelf,
                    3 => FilterKind::LowPass,
                    _ => FilterKind::HighPass,
                },
                frequency: 60.0 + i as f32 * 350.0,
                gain_db: if i % 2 == 0 { 3.0 } else { -2.0 },
                q: 1.2,
            })
            .collect();
        eq.set_parametric_bands(&filters);
        assert_eq!(eq.parametric_bands().len(), MAX_PARAMETRIC_BANDS);

        let mut buf = generate_stereo_sine(1000.0, sr, 4800, 0.8);
        eq.process_interleaved(&mut buf, 2);
        assert!(buf
            .iter()
            .all(|s| s.is_finite() && (-1.0..=1.0).contains(s)));
    }

    #[test]
    fn biquad_flushes_denormals_and_smooths_parameter_jumps() {
        // 1. Denormal flushing: feed impulse then long silence, state must snap to exact 0.0.
        let mut state = BiquadState::default();
        let coeff = BiquadCoeffs::peaking(1000.0, 48_000, 1.41, 6.0);
        let _ = state.process(1e-12, &coeff);
        for _ in 0..8_000 {
            let y = state.process(0.0, &coeff);
            assert!(!y.is_subnormal(), "denormal output detected: {y}");
            assert!(!state.z1.is_subnormal(), "denormal z1 detected");
            assert!(!state.z2.is_subnormal(), "denormal z2 detected");
        }
        assert_eq!(state.z1, 0.0);
        assert_eq!(state.z2, 0.0);

        // 2. Anti-zipper smoothing: live gain jump (+0 dB -> +12 dB HighShelf) must ramp without a step.
        let sr = 48_000;
        let mut eq = TenBandEq::new(sr);
        eq.set_enabled(true);
        eq.set_parametric_bands(&[ParametricFilter {
            kind: FilterKind::HighShelf,
            frequency: 2000.0,
            gain_db: 0.0,
            q: std::f32::consts::FRAC_1_SQRT_2,
        }]);

        // Constant non-zero signal highlights any instantaneous b0 coefficient jump.
        let mut block1 = vec![0.3_f32; 512];
        eq.process_interleaved(&mut block1, 2);
        let last_sample = block1[block1.len() - 2];

        // Jump +12 dB while audio is running (unsmoothed b0 would jump from 1.0 to >3.0).
        eq.set_parametric_bands(&[ParametricFilter {
            kind: FilterKind::HighShelf,
            frequency: 2000.0,
            gain_db: 12.0,
            q: std::f32::consts::FRAC_1_SQRT_2,
        }]);
        let mut block2 = vec![0.3_f32; 2048];
        eq.process_interleaved(&mut block2, 2);

        let boundary_jump = (block2[0] - last_sample).abs();
        assert!(
            boundary_jump < 0.01,
            "parameter change caused a zipper step jump at boundary: {boundary_jump}"
        );
        assert!(block2
            .iter()
            .all(|s| s.is_finite() && (-1.0..=1.0).contains(s)));
    }

    #[test]
    fn multiband_compressor_lr4_unity_when_flat_and_compresses_above_threshold() {
        let sr = 48_000;

        // 1. Flat unity crossover (ratio 1.0, makeup 0.0) sums to unity across bands.
        let mut flat_eq = TenBandEq::new(sr);
        flat_eq.set_multiband(&MultibandConfig {
            enabled: true,
            low_crossover_hz: 220.0,
            high_crossover_hz: 2_800.0,
            low: MultibandBandConfig {
                ratio: 1.0,
                makeup_db: 0.0,
                ..MultibandBandConfig::default()
            },
            mid: MultibandBandConfig {
                ratio: 1.0,
                makeup_db: 0.0,
                ..MultibandBandConfig::default()
            },
            high: MultibandBandConfig {
                ratio: 1.0,
                makeup_db: 0.0,
                ..MultibandBandConfig::default()
            },
        });
        for freq in [80.0_f32, 220.0, 1000.0, 2800.0, 6000.0] {
            flat_eq.reset();
            let input = generate_stereo_sine(freq, sr, 9600, 0.3);
            let mut out = input.clone();
            flat_eq.process_interleaved(&mut out, 2);
            let ratio = rms(&out[out.len() / 2..]) / rms(&input[input.len() / 2..]);
            assert!(
                (ratio - 1.0).abs() < 0.03,
                "LR4 unity sum failed at {freq} Hz: ratio={ratio:.4}"
            );
        }

        // 2. Compression above threshold reduces loud band level while soft_clip bounds extreme makeup.
        let mut comp_eq = TenBandEq::new(sr);
        comp_eq.set_multiband(&MultibandConfig {
            enabled: true,
            low_crossover_hz: 220.0,
            high_crossover_hz: 2_800.0,
            low: MultibandBandConfig {
                threshold_db: -24.0,
                ratio: 8.0,
                attack_ms: 1.0,
                release_ms: 50.0,
                makeup_db: 0.0,
            },
            mid: MultibandBandConfig {
                ratio: 1.0,
                makeup_db: 0.0,
                ..MultibandBandConfig::default()
            },
            high: MultibandBandConfig {
                ratio: 1.0,
                makeup_db: 24.0,
                ..MultibandBandConfig::default()
            },
        });

        let loud_low = generate_stereo_sine(80.0, sr, 9600, 0.7);
        let mut comp_low = loud_low.clone();
        comp_eq.process_interleaved(&mut comp_low, 2);
        let low_ratio = rms(&comp_low[comp_low.len() / 2..]) / rms(&loud_low[loud_low.len() / 2..]);
        assert!(
            low_ratio < 0.4,
            "multiband low compressor should attenuate loud 80 Hz signal, got {low_ratio:.3}x"
        );

        comp_eq.reset();
        let loud_high = generate_stereo_sine(6000.0, sr, 4800, 0.9);
        let mut clipped_high = loud_high.clone();
        comp_eq.process_interleaved(&mut clipped_high, 2);
        assert!(
            clipped_high
                .iter()
                .all(|s| s.is_finite() && (-1.0..=1.0).contains(s)),
            "multiband +24 dB makeup must remain bounded by final soft_clip"
        );
    }
}
