//! Streaming linear resampler and channel converter for smooth playback across
//! arbitrary source/device sample rates (e.g., 44.1kHz, 48kHz, 96kHz) and channel layouts.

/// Stateful linear resampler + channel upmix/downmix converter.
pub struct Resampler {
    src_rate: u32,
    src_channels: usize,
    dst_rate: u32,
    dst_channels: usize,
    /// Fractional frame position relative to the start of the current input chunk.
    /// Values in `[-1.0, 0.0)` interpolate between `prev_frame` and `chunk[0]`.
    phase: f64,
    /// Last channel-converted frame from the previous chunk for seamless chunk boundaries.
    prev_frame: Vec<f32>,
    has_prev: bool,
    /// Reusable scratch buffer holding channel-converted source frames.
    converted: Vec<f32>,
    /// Anti-alias low-pass used only when decimating (`src_rate > dst_rate`).
    low_pass: Option<AntiAliasLowPass>,
}

impl Resampler {
    pub fn new(src_rate: u32, src_channels: usize, dst_rate: u32, dst_channels: usize) -> Self {
        let src_rate = src_rate.max(1);
        let dst_rate = dst_rate.max(1);
        let src_channels = src_channels.max(1);
        let dst_channels = dst_channels.max(1);

        let mut resampler = Self {
            src_rate,
            src_channels,
            dst_rate,
            dst_channels,
            phase: 0.0,
            prev_frame: vec![0.0; dst_channels],
            has_prev: false,
            converted: Vec::new(),
            low_pass: None,
        };
        resampler.rebuild_low_pass();
        resampler
    }

    fn rebuild_low_pass(&mut self) {
        self.low_pass = (self.src_rate > self.dst_rate)
            .then(|| AntiAliasLowPass::new(self.src_rate, self.dst_rate, self.dst_channels));
    }

    pub fn src_rate(&self) -> u32 {
        self.src_rate
    }

    pub fn src_channels(&self) -> usize {
        self.src_channels
    }

    /// Reconfigures source format and resets interpolation state.
    pub fn reconfigure(&mut self, src_rate: u32, src_channels: usize) {
        self.src_rate = src_rate.max(1);
        self.src_channels = src_channels.max(1);
        self.rebuild_low_pass();
        self.reset();
    }

    /// Resets phase and boundary history (e.g. after seeking or switching tracks).
    pub fn reset(&mut self) {
        self.phase = 0.0;
        self.has_prev = false;
        self.prev_frame.fill(0.0);
        if let Some(filter) = self.low_pass.as_mut() {
            filter.reset();
        }
    }

    /// Processes an interleaved input chunk and appends resampled, channel-converted
    /// interleaved `f32` samples to `out`.
    pub fn process(&mut self, input: &[f32], out: &mut Vec<f32>) {
        let src_frames = input.len() / self.src_channels;
        if src_frames == 0 {
            return;
        }

        // Fast path: identical sample rate and channel count.
        if self.src_rate == self.dst_rate && self.src_channels == self.dst_channels {
            out.extend_from_slice(&input[..src_frames * self.src_channels]);
            return;
        }

        // Convert channels into `self.converted` (length = src_frames * dst_channels).
        self.converted.clear();
        self.converted.reserve(src_frames * self.dst_channels);
        convert_channels(
            &input[..src_frames * self.src_channels],
            self.src_channels,
            self.dst_channels,
            &mut self.converted,
        );

        // Fast path: same sample rate, only channel conversion needed.
        if self.src_rate == self.dst_rate {
            out.extend_from_slice(&self.converted);
            return;
        }

        // Attenuate everything above the destination Nyquist before decimating, or
        // ultrasonic content of 96/192 kHz sources folds back into the audible band.
        if let Some(filter) = self.low_pass.as_mut() {
            filter.process(&mut self.converted, self.dst_channels);
        }

        let step = self.src_rate as f64 / self.dst_rate as f64;
        let dst_ch = self.dst_channels;
        let max_phase = (src_frames - 1) as f64;

        let estimated_out = ((src_frames as f64 / step).ceil() as usize + 2) * dst_ch;
        out.reserve(estimated_out);

        while self.phase <= max_phase {
            if self.phase < 0.0 {
                // Interpolate between `prev_frame` (at -1.0) and `converted[0]` (at 0.0).
                let frac = (self.phase + 1.0) as f32;
                let inv = 1.0 - frac;
                if self.has_prev {
                    for c in 0..dst_ch {
                        let s0 = self.prev_frame[c];
                        let s1 = self.converted[c];
                        out.push(s0 * inv + s1 * frac);
                    }
                } else {
                    for c in 0..dst_ch {
                        out.push(self.converted[c]);
                    }
                }
            } else {
                let idx0 = self.phase.floor() as usize;
                let idx1 = (idx0 + 1).min(src_frames - 1);
                let frac = (self.phase - idx0 as f64) as f32;
                let inv = 1.0 - frac;
                let base0 = idx0 * dst_ch;
                let base1 = idx1 * dst_ch;
                for c in 0..dst_ch {
                    let s0 = self.converted[base0 + c];
                    let s1 = self.converted[base1 + c];
                    out.push(s0 * inv + s1 * frac);
                }
            }
            self.phase += step;
        }

        // Save the last frame for seamless interpolation with the next chunk.
        let last_base = (src_frames - 1) * dst_ch;
        self.prev_frame
            .copy_from_slice(&self.converted[last_base..last_base + dst_ch]);
        self.has_prev = true;
        self.phase -= src_frames as f64;
    }
}

/// 4th-order Butterworth low-pass as two cascaded biquads, one state pair per channel.
struct AntiAliasLowPass {
    stages: [BiquadCoeffs; 2],
    z1: [Vec<f32>; 2],
    z2: [Vec<f32>; 2],
}

#[derive(Clone, Copy)]
struct BiquadCoeffs {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
}

impl BiquadCoeffs {
    /// RBJ low-pass biquad, normalized so `a0 == 1`.
    fn low_pass(sample_rate: f64, cutoff: f64, q: f64) -> Self {
        let w0 = 2.0 * std::f64::consts::PI * cutoff / sample_rate;
        let cos = w0.cos();
        let alpha = w0.sin() / (2.0 * q);
        let a0 = 1.0 + alpha;
        let b0 = (1.0 - cos) / 2.0 / a0;
        Self {
            b0: b0 as f32,
            b1: (2.0 * b0) as f32,
            b2: b0 as f32,
            a1: (-2.0 * cos / a0) as f32,
            a2: ((1.0 - alpha) / a0) as f32,
        }
    }
}

impl AntiAliasLowPass {
    fn new(src_rate: u32, dst_rate: u32, channels: usize) -> Self {
        // 0.45*dst keeps the audible band and leaves margin for the transition band.
        let cutoff = dst_rate as f64 * 0.45;
        Self {
            stages: [
                BiquadCoeffs::low_pass(src_rate as f64, cutoff, 0.541_196_1),
                BiquadCoeffs::low_pass(src_rate as f64, cutoff, 1.306_563),
            ],
            z1: [vec![0.0; channels], vec![0.0; channels]],
            z2: [vec![0.0; channels], vec![0.0; channels]],
        }
    }

    fn reset(&mut self) {
        for state in self.z1.iter_mut().chain(self.z2.iter_mut()) {
            state.fill(0.0);
        }
    }

    fn process(&mut self, buf: &mut [f32], channels: usize) {
        for stage in 0..self.stages.len() {
            let c = self.stages[stage];
            for frame in buf.chunks_exact_mut(channels.max(1)) {
                for (ch, sample) in frame.iter_mut().enumerate() {
                    // A single NaN/Inf would poison the recursive state and mute the
                    // channel until the next reset.
                    let x = if sample.is_finite() { *sample } else { 0.0 };
                    let y = c.b0 * x + self.z1[stage][ch];
                    self.z1[stage][ch] = c.b1 * x - c.a1 * y + self.z2[stage][ch];
                    self.z2[stage][ch] = c.b2 * x - c.a2 * y;
                    *sample = y;
                }
            }
        }
    }
}

/// Converts interleaved frames from `src_ch` channels to `dst_ch` channels.
fn convert_channels(input: &[f32], src_ch: usize, dst_ch: usize, out: &mut Vec<f32>) {
    if src_ch == dst_ch {
        out.extend_from_slice(input);
        return;
    }

    for frame in input.chunks_exact(src_ch) {
        if src_ch == 1 {
            // Mono -> N channels: duplicate mono sample across all channels.
            let m = frame[0];
            for _ in 0..dst_ch {
                out.push(m);
            }
        } else if dst_ch == 1 {
            // N channels -> Mono: average all channels.
            let sum: f32 = frame.iter().copied().sum();
            out.push(sum / src_ch as f32);
        } else if dst_ch == 2 && src_ch > 2 {
            // Multichannel -> stereo downmix: FL/FR direct, then fold the rest in.
            let mut l = frame[0];
            let mut r = frame[1];
            if src_ch == 4 {
                // Quad (FL, FR, BL, BR): rear channels at -6 dB.
                l += 0.5 * frame[2];
                r += 0.5 * frame[3];
            } else {
                // 5.1/7.1: FC at -3 dB to both, LFE skipped, surrounds alternate L/R at -6 dB.
                l += std::f32::consts::FRAC_1_SQRT_2 * frame[2];
                r += std::f32::consts::FRAC_1_SQRT_2 * frame[2];
                for (c, &s) in frame.iter().enumerate().skip(4) {
                    if (c - 4) % 2 == 0 {
                        l += 0.5 * s;
                    } else {
                        r += 0.5 * s;
                    }
                }
            }
            out.push(l.clamp(-1.0, 1.0));
            out.push(r.clamp(-1.0, 1.0));
        } else {
            for c in 0..dst_ch {
                out.push(frame.get(c).copied().unwrap_or(0.0));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::PI;

    #[test]
    fn resampler_identity_passthrough() {
        let mut r = Resampler::new(48_000, 2, 48_000, 2);
        let input = vec![0.1, -0.2, 0.3, -0.4, 0.5, -0.6];
        let mut out = Vec::new();
        r.process(&input, &mut out);
        assert_eq!(out, input);
    }

    #[test]
    fn resampler_mono_to_stereo_upmix() {
        let mut r = Resampler::new(44_100, 1, 44_100, 2);
        let input = vec![0.25, -0.5, 0.75];
        let mut out = Vec::new();
        r.process(&input, &mut out);
        assert_eq!(out, vec![0.25, 0.25, -0.5, -0.5, 0.75, 0.75]);
    }

    #[test]
    fn resampler_upsample_ratio_and_sine_fidelity() {
        // Upsample 44.1kHz mono 440Hz sine wave -> 48kHz stereo across multiple chunks.
        let src_rate = 44_100;
        let dst_rate = 48_000;
        let freq = 440.0_f32;
        let duration_secs = 0.5;
        let total_src_frames = (src_rate as f32 * duration_secs) as usize;

        let src: Vec<f32> = (0..total_src_frames)
            .map(|i| (2.0 * PI * freq * i as f32 / src_rate as f32).sin())
            .collect();

        let mut resampler = Resampler::new(src_rate, 1, dst_rate, 2);
        let mut out = Vec::new();

        // Feed in small irregular chunks to verify seamless boundary continuity.
        for chunk in src.chunks(513) {
            resampler.process(chunk, &mut out);
        }

        let out_frames = out.len() / 2;
        let expected_frames = (dst_rate as f32 * duration_secs) as usize;
        let diff = (out_frames as isize - expected_frames as isize).abs();
        assert!(
            diff <= 4,
            "Expected ~{} output frames, got {} (diff {})",
            expected_frames,
            out_frames,
            diff
        );

        // Verify left == right and signal matches expected 440Hz sine wave closely.
        let mut max_err = 0.0_f32;
        for f in 10..(out_frames - 10) {
            let l = out[f * 2];
            let r = out[f * 2 + 1];
            assert!((l - r).abs() < 1e-6);
            let expected = (2.0 * PI * freq * f as f32 / dst_rate as f32).sin();
            max_err = max_err.max((l - expected).abs());
        }
        assert!(
            max_err < 0.01,
            "Linear resampler sine error too high: {}",
            max_err
        );
    }

    #[test]
    fn seven_one_downmix_folds_center_and_surrounds_into_stereo() {
        // 7.1: FL, FR, FC, LFE, BL, BR, SL, SR.
        let mut r = Resampler::new(48_000, 8, 48_000, 2);
        let frame = [0.1_f32, 0.2, 0.4, 0.5, 0.3, 0.25, 0.2, 0.15];
        let mut out = Vec::new();
        r.process(&frame, &mut out);

        let expected_l = (0.1_f32 + std::f32::consts::FRAC_1_SQRT_2 * 0.4 + 0.5 * 0.3 + 0.5 * 0.2)
            .clamp(-1.0, 1.0);
        let expected_r =
            (0.2_f32 + std::f32::consts::FRAC_1_SQRT_2 * 0.4 + 0.5 * 0.25 + 0.5 * 0.15)
                .clamp(-1.0, 1.0);
        assert_eq!(out.len(), 2);
        assert!((out[0] - expected_l).abs() < 1e-5, "left = {}", out[0]);
        assert!((out[1] - expected_r).abs() < 1e-5, "right = {}", out[1]);
    }

    #[test]
    fn quad_downmix_folds_rear_channels_into_stereo() {
        // Quad: FL, FR, BL, BR.
        let mut r = Resampler::new(48_000, 4, 48_000, 2);
        let frame = [0.1_f32, 0.2, 0.4, 0.5];
        let mut out = Vec::new();
        r.process(&frame, &mut out);

        assert_eq!(out.len(), 2);
        assert!(
            (out[0] - (0.1 + 0.5 * 0.4)).abs() < 1e-6,
            "left = {}",
            out[0]
        );
        assert!(
            (out[1] - (0.2 + 0.5 * 0.5)).abs() < 1e-6,
            "right = {}",
            out[1]
        );
    }

    fn resample_tone(src_rate: u32, dst_rate: u32, freq: f32, seconds: f32) -> Vec<f32> {
        let frames = (src_rate as f32 * seconds) as usize;
        let src: Vec<f32> = (0..frames)
            .map(|i| (2.0 * PI * freq * i as f32 / src_rate as f32).sin())
            .collect();
        let mut resampler = Resampler::new(src_rate, 1, dst_rate, 1);
        let mut out = Vec::new();
        for chunk in src.chunks(1024) {
            resampler.process(chunk, &mut out);
        }
        out
    }

    fn peak(samples: &[f32]) -> f32 {
        samples.iter().fold(0.0_f32, |max, s| max.max(s.abs()))
    }

    #[test]
    fn decimation_low_pass_keeps_audio_and_rejects_ultrasonic_aliases() {
        // 1 kHz must pass; 40 kHz would fold to 8 kHz at 48 kHz and must be attenuated.
        let passband = resample_tone(96_000, 48_000, 1_000.0, 0.5);
        assert!(
            peak(&passband[1000..]) > 0.9,
            "passband too quiet: {}",
            peak(&passband[1000..])
        );

        let stopband = resample_tone(96_000, 48_000, 40_000.0, 0.5);
        let alias_peak = peak(&stopband[1000..]);
        assert!(
            alias_peak < 0.15,
            "anti-alias filter leaked the 40 kHz alias: {alias_peak}"
        );
    }

    #[test]
    fn decimation_filter_survives_non_finite_input() {
        let mut resampler = Resampler::new(96_000, 1, 48_000, 1);
        let mut chunk = vec![0.5_f32; 2048];
        chunk[100] = f32::NAN;
        chunk[101] = f32::INFINITY;
        let mut out = Vec::new();
        resampler.process(&chunk, &mut out);
        resampler.process(&vec![0.5_f32; 2048], &mut out);
        assert!(
            out.iter().all(|sample| sample.is_finite()),
            "a non-finite input sample poisoned the filter state"
        );
        // The clean chunk after the bad samples must still carry signal.
        assert!(peak(&out[out.len() / 2..]) > 0.3);
    }

    #[test]
    fn resampler_downsample_96k_to_48k() {
        let mut resampler = Resampler::new(96_000, 2, 48_000, 2);
        let src_frames = 9600;
        let mut src = Vec::with_capacity(src_frames * 2);
        for i in 0..src_frames {
            let v = (2.0 * PI * 1000.0 * i as f32 / 96_000.0).sin();
            src.push(v);
            src.push(-v);
        }

        let mut out = Vec::new();
        for chunk in src.chunks(1024) {
            resampler.process(chunk, &mut out);
        }

        let out_frames = out.len() / 2;
        assert!(
            (out_frames as isize - 4800).abs() <= 2,
            "Expected ~4800 frames, got {}",
            out_frames
        );
    }
}
