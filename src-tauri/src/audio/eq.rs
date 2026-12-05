//! Zero-allocation 10-band stereo biquad peaking graphic equalizer.
//!
//! Uses Robert Bristow-Johnson's Audio EQ Cookbook peaking EQ transfer function
//! in Direct Form II Transposed (`f64` internal precision for stability at 32/64 Hz)
//! across standard ISO 10-band center frequencies (32 Hz – 16 kHz, Q = 1.41).

use std::f64::consts::PI;

pub const EQ_BAND_COUNT: usize = 10;
pub const EQ_FREQUENCIES: [f64; EQ_BAND_COUNT] = [
    32.0, 64.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0,
];
pub const EQ_Q: f64 = 1.41;
pub const EQ_MIN_GAIN_DB: f32 = -12.0;
pub const EQ_MAX_GAIN_DB: f32 = 12.0;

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
        let clamped_db = clamp_band_gain(gain_db) as f64;
        let sr = sample_rate.max(1) as f64;

        // Bypass flat bands and any band too close to or above Nyquist to remain stable.
        if clamped_db.abs() < 1e-4 || freq_hz <= 0.0 || freq_hz >= sr * 0.49 {
            return Self::IDENTITY;
        }

        let a = 10.0_f64.powf(clamped_db / 40.0);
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

/// Zero-allocation 10-band stereo/multichannel graphic equalizer for real-time audio callbacks.
#[derive(Debug, Clone)]
pub struct TenBandEq {
    enabled: bool,
    sample_rate: u32,
    bands_db: [f32; EQ_BAND_COUNT],
    coeffs: [BiquadCoeffs; EQ_BAND_COUNT],
    states: [[BiquadState; EQ_BAND_COUNT]; MAX_CHANNELS],
    all_flat: bool,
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
                self.reset();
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

    pub fn reset(&mut self) {
        for ch in &mut self.states {
            for st in ch.iter_mut() {
                st.reset();
            }
        }
    }

    fn recompute_coeffs(&mut self) {
        let mut all_flat = true;
        for i in 0..EQ_BAND_COUNT {
            let c =
                BiquadCoeffs::peaking(EQ_FREQUENCIES[i], self.sample_rate, EQ_Q, self.bands_db[i]);
            if !c.bypass {
                all_flat = false;
            }
            self.coeffs[i] = c;
        }
        self.all_flat = all_flat;
    }

    /// Processes an interleaved `f32` buffer in-place with zero heap allocations.
    /// When disabled (or all bands are flat 0 dB), returns immediately at zero cost.
    #[inline]
    pub fn process_interleaved(&mut self, samples: &mut [f32], channels: usize) {
        if !self.enabled || self.all_flat {
            return;
        }

        let ch = channels.max(1);
        let active_ch = ch.min(MAX_CHANNELS);
        let frames = samples.len() / ch;

        for f in 0..frames {
            let base = f * ch;
            for c in 0..active_ch {
                let mut x = samples[base + c] as f64;
                // A single NaN/Inf sample would otherwise poison the band delay lines
                // and mute the channel until the next reset.
                if !x.is_finite() {
                    x = 0.0;
                }
                for band in 0..EQ_BAND_COUNT {
                    let coeff = &self.coeffs[band];
                    if !coeff.bypass {
                        x = self.states[c][band].process(x, coeff);
                    }
                }
                samples[base + c] = soft_clip(x);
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
}
