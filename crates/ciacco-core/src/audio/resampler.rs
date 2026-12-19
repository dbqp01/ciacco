//! Streaming windowed-sinc resampler and channel converter for smooth playback across
//! arbitrary source/device sample rates (e.g., 44.1kHz, 48kHz, 96kHz) and channel layouts.

use symphonia::core::audio::Channels;

/// Polyphase table resolution: kernel rows per source frame of fractional phase.
const KERNEL_PHASES: usize = 512;
/// Half kernel length (source frames) when upsampling: 56-tap Blackman-sinc.
const MIN_HALF_TAPS: usize = 28;
/// Cap for extreme decimation ratios.
const MAX_HALF_TAPS: usize = 128;
/// Cutoff at 0.47 × the lower sample rate (94% of its Nyquist), leaving room for the window transition.
const CUTOFF_RATIO: f64 = 0.47;
/// Blackman transition half-width (cycles/sample) is `1.5 / taps`.
const TRANSITION_HALF_WIDTH: f64 = 1.5;
/// Width (as a fraction of the destination rate) reserved between cutoff and the alias edge.
const DECIMATION_MARGIN: f64 = 0.03;

/// Precomputed polyphase windowed-sinc interpolation kernels for one rate pair.
struct SincKernel {
    half_taps: usize,
    /// `KERNEL_PHASES` rows of `2 * half_taps` weights; row `p` samples the kernel at phase `p / KERNEL_PHASES`.
    weights: Vec<f32>,
}

impl SincKernel {
    fn new(src_rate: u32, dst_rate: u32) -> Self {
        let ratio = src_rate as f64 / dst_rate as f64;
        // Decimation needs the transition band to end before the destination Nyquist:
        // taps >= 2 * 1.5 * ratio / DECIMATION_MARGIN = 100 * ratio (half_taps >= 25 * ratio
        // verifies 1.5 / (2 * half_taps) <= DECIMATION_MARGIN / ratio).
        let half_taps = if ratio <= 1.0 {
            MIN_HALF_TAPS
        } else {
            ((TRANSITION_HALF_WIDTH * ratio / (2.0 * DECIMATION_MARGIN)).ceil() as usize)
                .clamp(MIN_HALF_TAPS, MAX_HALF_TAPS)
        };
        let taps = half_taps * 2;
        let cutoff = CUTOFF_RATIO * src_rate.min(dst_rate) as f64 / src_rate as f64;
        let gain = 2.0 * cutoff;
        let half_f = half_taps as f64;

        let mut weights = vec![0.0_f32; KERNEL_PHASES * taps];
        for (phase_index, row) in weights.chunks_exact_mut(taps).enumerate() {
            let phase = phase_index as f64 / KERNEL_PHASES as f64;
            let mut sum = 0.0_f64;
            for (j, slot) in row.iter_mut().enumerate() {
                // Tap j multiplies source frame `base + j`, where `base = floor(t) - (half_taps - 1)`.
                let x = phase + (half_f - 1.0) - j as f64;
                let u = x / half_f;
                let window = 0.42
                    + 0.5 * (std::f64::consts::PI * u).cos()
                    + 0.08 * (2.0 * std::f64::consts::PI * u).cos();
                let sinc = if x.abs() < 1e-12 {
                    1.0
                } else {
                    let a = std::f64::consts::PI * gain * x;
                    a.sin() / a
                };
                let value = gain * sinc * window;
                *slot = value as f32;
                sum += value;
            }
            // Normalize each phase row so DC gain is exactly 1 for every fractional position.
            let inv = 1.0 / sum;
            for slot in row.iter_mut() {
                *slot = (*slot as f64 * inv) as f32;
            }
        }

        Self { half_taps, weights }
    }
}

/// Stateful windowed-sinc resampler + channel upmix/downmix converter.
pub struct Resampler {
    src_rate: u32,
    src_channels: usize,
    dst_rate: u32,
    dst_channels: usize,
    /// Output position in source frames relative to `buf[0]`.
    phase: f64,
    // Count complete frames for an exact EOF duration, independent of phase roundoff.
    input_frames: u64,
    output_frames: u64,
    /// Channel-converted source frames: kernel history plus not-yet-emitted lookahead.
    buf: Vec<f32>,
    kernel: Option<SincKernel>,
    stereo_mix: StereoMix,
}

impl Resampler {
    pub fn new(src_rate: u32, src_channels: usize, dst_rate: u32, dst_channels: usize) -> Self {
        let src_rate = src_rate.max(1);
        let dst_rate = dst_rate.max(1);
        let src_channels = src_channels.max(1);
        let dst_channels = dst_channels.max(1);
        let kernel = (src_rate != dst_rate).then(|| SincKernel::new(src_rate, dst_rate));
        Self {
            src_rate,
            src_channels,
            dst_rate,
            dst_channels,
            phase: 0.0,
            input_frames: 0,
            output_frames: 0,
            buf: Vec::new(),
            kernel,
            stereo_mix: StereoMix::default(),
        }
    }

    pub fn src_rate(&self) -> u32 {
        self.src_rate
    }

    pub fn src_channels(&self) -> usize {
        self.src_channels
    }

    /// Reconfigures source format and resets interpolation state. The kernel table
    /// is only rebuilt when the sample rate actually changes.
    pub fn reconfigure(&mut self, src_rate: u32, src_channels: usize) {
        let next_rate = src_rate.max(1);
        if next_rate != self.src_rate {
            self.src_rate = next_rate;
            self.kernel = (self.src_rate != self.dst_rate)
                .then(|| SincKernel::new(self.src_rate, self.dst_rate));
        }
        self.src_channels = src_channels.max(1);
        self.stereo_mix = StereoMix::default();
        self.reset();
    }

    /// Symphonia may report a different layout with the same channel count.
    /// Rebuild only the fold matrix, never discard already converted frames.
    pub(super) fn set_source_layout(&mut self, layout: Channels) {
        if self.dst_channels != 2 || self.src_channels <= 2 {
            return;
        }
        let layout = if layout.count() == self.src_channels {
            layout
        } else {
            Channels::empty()
        };
        if self.stereo_mix.layout != layout {
            self.stereo_mix.layout = layout;
            self.stereo_mix.gains.clear();
            self.stereo_mix
                .gains
                .extend(layout.iter().map(stereo_gains));
        }
    }

    /// Preserve pending filtered audio when a continuous source changes format.
    pub(super) fn reconfigure_with_tail(
        &mut self,
        src_rate: u32,
        src_channels: usize,
        out: &mut Vec<f32>,
    ) {
        self.finish(out);
        self.reconfigure(src_rate, src_channels);
    }

    /// Resets phase and boundary history (e.g. after seeking or switching tracks).
    pub fn reset(&mut self) {
        self.phase = 0.0;
        self.input_frames = 0;
        self.output_frames = 0;
        self.buf.clear();
    }

    /// Processes an interleaved input chunk and appends resampled, channel-converted
    /// interleaved `f32` samples to `out`.
    pub fn process(&mut self, input: &[f32], out: &mut Vec<f32>) {
        let src_frames = input.len() / self.src_channels;
        if src_frames == 0 {
            return;
        }
        let src_range = &input[..src_frames * self.src_channels];

        let Some(kernel) = self.kernel.as_ref() else {
            // Same sample rate: channel conversion only, still neutralizing non-finite samples.
            let start = out.len();
            if self.src_channels == self.dst_channels {
                out.extend_from_slice(src_range);
            } else {
                convert_channels(
                    src_range,
                    self.src_channels,
                    self.dst_channels,
                    &self.stereo_mix.gains,
                    out,
                );
            }
            for sample in &mut out[start..] {
                if !sample.is_finite() {
                    *sample = 0.0;
                }
            }
            return;
        };

        let dst_ch = self.dst_channels;
        self.input_frames += src_frames as u64;
        let half = kernel.half_taps;
        let step = self.src_rate as f64 / self.dst_rate as f64;

        // Convert into the frame buffer and neutralize non-finite samples so one bad
        // packet cannot poison the accumulator.
        let appended_from = self.buf.len();
        convert_channels(
            src_range,
            self.src_channels,
            dst_ch,
            &self.stereo_mix.gains,
            &mut self.buf,
        );
        for sample in &mut self.buf[appended_from..] {
            if !sample.is_finite() {
                *sample = 0.0;
            }
        }
        let frames = self.buf.len() / dst_ch;

        let estimated_out = ((src_frames as f64 / step).ceil() as usize + 2) * dst_ch;
        out.reserve(estimated_out);

        // Emit every output frame whose right kernel context is already buffered.
        let before = out.len();
        while self.phase < frames as f64 - half as f64 {
            emit_sinc_frame::<false>(kernel, &self.buf, dst_ch, self.phase, out);
            self.phase += step;
        }
        self.output_frames += ((out.len() - before) / dst_ch) as u64;

        // Drop frames behind the left kernel reach of the next output position.
        let keep_from = (self.phase.floor() as isize - (half as isize - 1)).max(0) as usize;
        if keep_from > 0 {
            let drop_frames = keep_from.min(frames);
            self.buf.drain(..drop_frames * dst_ch);
            self.phase -= drop_frames as f64;
        }
    }

    /// Finish a clean source, treating the missing right-hand filter context as
    /// silence. Emit only positions within the original source duration, not
    /// extra padding. Reset restarts these counters after seeks or transitions.
    pub(crate) fn finish(&mut self, out: &mut Vec<f32>) {
        if let Some(kernel) = &self.kernel {
            let dst = self.dst_rate as u128;
            let src = self.src_rate as u128;
            let total = (self.input_frames as u128 * dst).div_ceil(src);
            let frames = total.saturating_sub(self.output_frames as u128) as usize;
            let step = self.src_rate as f64 / self.dst_rate as f64;
            for _ in 0..frames {
                emit_sinc_frame::<true>(kernel, &self.buf, self.dst_channels, self.phase, out);
                self.phase += step;
            }
        }
        self.reset();
    }
}

#[inline]
fn emit_sinc_frame<const EOF: bool>(
    kernel: &SincKernel,
    input: &[f32],
    channels: usize,
    phase: f64,
    out: &mut Vec<f32>,
) {
    let idx0 = phase.floor() as isize;
    let frac = phase - idx0 as f64;
    let phase_idx = ((frac * KERNEL_PHASES as f64) as usize).min(KERNEL_PHASES - 1);
    let taps = kernel.half_taps * 2;
    let row = &kernel.weights[phase_idx * taps..(phase_idx + 1) * taps];
    let base = idx0 - (kernel.half_taps as isize - 1);
    let first = (-base).max(0) as usize;
    let end = if EOF {
        ((input.len() / channels) as isize - base).clamp(0, taps as isize) as usize
    } else {
        taps
    };
    for channel in 0..channels {
        let mut acc = 0.0_f64;
        for (j, &weight) in row.iter().enumerate().take(end).skip(first) {
            let frame = (base + j as isize) as usize;
            acc += weight as f64 * input[frame * channels + channel] as f64;
        }
        out.push(acc as f32);
    }
}

#[derive(Default)]
struct StereoMix {
    layout: Channels,
    gains: Vec<[f32; 2]>,
}

fn stereo_gains(speaker: Channels) -> [f32; 2] {
    use std::f32::consts::FRAC_1_SQRT_2;
    use symphonia::core::audio::Channels as Ch;
    match speaker {
        Ch::FRONT_LEFT => [1.0, 0.0],
        Ch::FRONT_RIGHT => [0.0, 1.0],
        Ch::FRONT_CENTRE => [FRAC_1_SQRT_2; 2],
        Ch::LFE1 | Ch::LFE2 => [0.0; 2],
        Ch::REAR_LEFT
        | Ch::SIDE_LEFT
        | Ch::FRONT_LEFT_CENTRE
        | Ch::TOP_FRONT_LEFT
        | Ch::TOP_REAR_LEFT
        | Ch::REAR_LEFT_CENTRE
        | Ch::FRONT_LEFT_WIDE
        | Ch::FRONT_LEFT_HIGH => [0.5, 0.0],
        Ch::REAR_RIGHT
        | Ch::SIDE_RIGHT
        | Ch::FRONT_RIGHT_CENTRE
        | Ch::TOP_FRONT_RIGHT
        | Ch::TOP_REAR_RIGHT
        | Ch::REAR_RIGHT_CENTRE
        | Ch::FRONT_RIGHT_WIDE
        | Ch::FRONT_RIGHT_HIGH => [0.0, 0.5],
        _ => [0.5; 2], // rear/top centre
    }
}

/// Preserve the existing convention only for callers with no usable mask.
fn fallback_gains(index: usize, channels: usize) -> [f32; 2] {
    match index {
        0 => [1.0, 0.0],
        1 => [0.0, 1.0],
        2 if channels != 4 => [std::f32::consts::FRAC_1_SQRT_2; 2],
        3 if channels != 4 => [0.0; 2],
        n if n.is_multiple_of(2) => [0.5, 0.0],
        _ => [0.0, 0.5],
    }
}

/// Converts interleaved frames from `src_ch` channels to `dst_ch` channels.
fn convert_channels(
    input: &[f32],
    src_ch: usize,
    dst_ch: usize,
    gains: &[[f32; 2]],
    out: &mut Vec<f32>,
) {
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
            let sum: f32 = frame
                .iter()
                .copied()
                .filter(|sample| sample.is_finite())
                .sum();
            out.push(sum / src_ch as f32);
        } else if dst_ch == 2 && src_ch > 2 {
            let mut left = 0.0;
            let mut right = 0.0;
            for (i, &sample) in frame.iter().enumerate() {
                if sample.is_finite() {
                    let [l, r] = gains
                        .get(i)
                        .copied()
                        .unwrap_or_else(|| fallback_gains(i, src_ch));
                    left += l * sample;
                    right += r * sample;
                }
            }
            // Preserve headroom for ReplayGain/volume before the output limiter.
            out.push(left);
            out.push(right);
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
    fn mono_fold_ignores_nonfinite_channels() {
        for dst_rate in [44_100, 48_000] {
            let run = |frames: &[f32]| {
                let mut converter = Resampler::new(48_000, 2, dst_rate, 1);
                let mut out = Vec::new();
                converter.process(frames, &mut out);
                converter.finish(&mut out);
                out
            };
            let good = [0.6, 0., 0., 0.8, -0.4, 0., 0.2, 0.4];
            let bad = [
                0.6,
                f32::NAN,
                f32::INFINITY,
                0.8,
                -0.4,
                f32::NEG_INFINITY,
                0.2,
                0.4,
            ];
            assert_eq!(run(&bad), run(&good), "rate {dst_rate}");
        }
    }

    #[test]
    fn format_change_drains_old_tail_before_new_audio() {
        let mut resampler = Resampler::new(8_000, 1, 48_000, 1);
        let mut output = Vec::new();
        resampler.process(&[0.0, 0.0, 1.0], &mut output);
        assert!(output.is_empty());
        resampler.reconfigure_with_tail(48_000, 1, &mut output);
        assert_eq!(output.len(), 18);
        assert!(output.iter().any(|sample| sample.abs() > 0.01));
        resampler.process(&[0.25], &mut output);
        assert_eq!(output.len(), 19);
        assert_eq!(output[18], 0.25);
    }

    #[test]
    fn eof_preserves_exact_duration_and_final_impulse_across_chunking() {
        let mut input = vec![0.0; 44_100];
        input[44_098] = 0.8;
        let run = |chunk: usize| {
            let mut r = Resampler::new(44_100, 1, 48_000, 1);
            let mut out = Vec::new();
            for slice in input.chunks(chunk) {
                r.process(slice, &mut out);
            }
            assert!(out.len() < 48_000, "a live stream requires lookahead");
            r.finish(&mut out);
            assert_eq!(out.len(), 48_000);
            assert!(out[47_970..].iter().any(|&v| v.abs() > 0.5));
            r.finish(&mut out);
            assert_eq!(out.len(), 48_000, "finishing is idempotent");
            out
        };
        let streamed = run(997);
        let whole = run(input.len());
        assert!(streamed
            .iter()
            .zip(whole)
            .all(|(a, b)| (a - b).abs() < 0.002));
    }

    #[test]
    fn eof_downsampling_drains_short_stereo_input_without_extra_frames() {
        let mut r = Resampler::new(96_000, 2, 48_000, 2);
        let mut input = vec![0.0; 23 * 2];
        input[20 * 2] = 0.8;
        input[20 * 2 + 1] = -0.4;
        let mut out = Vec::new();
        r.process(&input, &mut out);
        assert!(out.is_empty());
        r.finish(&mut out);
        assert_eq!(out.len(), 12 * 2);
        assert!(out[20] > 0.3);
        assert!((out[20] + 2.0 * out[21]).abs() < 1e-6);
    }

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
        let half = resampler.kernel.as_ref().expect("kernel").half_taps;
        let mut out = Vec::new();

        // Feed in small irregular chunks to verify seamless boundary continuity.
        for chunk in src.chunks(513) {
            resampler.process(chunk, &mut out);
        }

        let out_frames = out.len() / 2;
        // The kernel holds `half` source frames of lookahead that are only emitted once
        // more input arrives, so the final partial kernel window is not decoded yet.
        let expected_frames =
            ((total_src_frames - half) as f64 * dst_rate as f64 / src_rate as f64).floor() as usize;
        let diff = (out_frames as isize - expected_frames as isize).abs();
        assert!(
            diff <= 2,
            "Expected ~{} output frames, got {} (diff {})",
            expected_frames,
            out_frames,
            diff
        );

        // Verify left == right and signal matches expected 440Hz sine wave closely.
        // Frames before the left kernel context is full are zero-padded: skip warm-up.
        let warm_up = (half as f32 * dst_rate as f32 / src_rate as f32).ceil() as usize + 10;
        let mut max_err = 0.0_f32;
        for f in warm_up..(out_frames - 10) {
            let l = out[f * 2];
            let r = out[f * 2 + 1];
            assert!((l - r).abs() < 1e-6);
            let expected = (2.0 * PI * freq * f as f32 / dst_rate as f32).sin();
            max_err = max_err.max((l - expected).abs());
        }
        assert!(max_err < 0.01, "Resampler sine error too high: {}", max_err);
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
    fn stereo_follows_speaker_mask_per_impulse_even_when_count_is_unchanged() {
        let mut r = Resampler::new(48_000, 4, 48_000, 2);
        let fronts = Channels::FRONT_LEFT | Channels::FRONT_RIGHT;
        let rear = Channels::REAR_LEFT | Channels::REAR_RIGHT;
        let fc = [std::f32::consts::FRAC_1_SQRT_2; 2];
        let side = Channels::SIDE_LEFT | Channels::SIDE_RIGHT;
        let surround = fronts | Channels::FRONT_CENTRE | Channels::LFE1;
        let impulse = |r: &mut Resampler, layout: Channels, expected: &[[f32; 2]]| {
            r.set_source_layout(layout);
            for (i, pair) in expected.iter().enumerate() {
                let mut frame = vec![0.0; expected.len()];
                frame[i] = 1.0;
                let mut out = Vec::new();
                r.process(&frame, &mut out);
                assert_eq!(&out, pair, "{layout:?}, channel {i}");
            }
        };
        let (l, rgt, sl, sr) = ([1., 0.], [0., 1.], [0.5, 0.], [0., 0.5]);
        impulse(&mut r, surround, &[l, rgt, fc, [0.; 2]]);
        impulse(&mut r, fronts | rear, &[l, rgt, sl, sr]);
        impulse(&mut r, fronts | side, &[l, rgt, sl, sr]);
        r.reconfigure(48_000, 5);
        impulse(
            &mut r,
            fronts | Channels::FRONT_CENTRE | rear,
            &[l, rgt, fc, sl, sr],
        );
        r.reconfigure(48_000, 6);
        impulse(&mut r, surround | side, &[l, rgt, fc, [0.; 2], sl, sr]);
        r.reconfigure(48_000, 8);
        impulse(
            &mut r,
            surround | rear | side,
            &[l, rgt, fc, [0.; 2], sl, sr, sl, sr],
        );
    }

    #[test]
    fn stereo_fold_keeps_headroom_and_ignores_bad_channels() {
        let mut r = Resampler::new(48_000, 4, 48_000, 2);
        r.set_source_layout(
            Channels::FRONT_LEFT
                | Channels::FRONT_RIGHT
                | Channels::REAR_LEFT
                | Channels::REAR_RIGHT,
        );
        let mut out = Vec::new();
        r.process(&[1.0, 0.25, 1.0, f32::NAN], &mut out);
        assert_eq!(out, [1.5, 0.25]);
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

    fn tail_rms(samples: &[f32]) -> f32 {
        let tail = &samples[samples.len() / 2..];
        let sum: f64 = tail.iter().map(|&s| (s as f64).powi(2)).sum();
        (sum / tail.len() as f64).sqrt() as f32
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
    fn upsampling_keeps_high_frequencies_flat() {
        // 44.1 kHz -> 48 kHz is the common desktop path. A linear interpolator loses
        // >3 dB at 16 kHz and >5 dB at 19 kHz; the sinc kernel must stay flat there.
        let reference = tail_rms(&resample_tone(44_100, 48_000, 1_000.0, 0.5));
        for freq in [16_000.0_f32, 19_000.0] {
            let rms = tail_rms(&resample_tone(44_100, 48_000, freq, 0.5));
            let ratio_db = 20.0 * (rms / reference).log10();
            assert!(
                ratio_db > -0.6,
                "{freq} Hz attenuated by {ratio_db:.2} dB during 44.1k->48k upsampling"
            );
        }
    }

    #[test]
    fn downsampling_rejects_near_nyquist_alias_without_dulling_passband() {
        // 48 kHz -> 44.1 kHz: content at 23 kHz would fold to 21.1 kHz and must vanish.
        let alias = tail_rms(&resample_tone(48_000, 44_100, 23_000.0, 0.5));
        assert!(
            alias < 0.02,
            "near-Nyquist alias leaked during 48k->44.1k decimation: {alias}"
        );
        let reference = tail_rms(&resample_tone(48_000, 44_100, 1_000.0, 0.5));
        let passband = tail_rms(&resample_tone(48_000, 44_100, 16_000.0, 0.5));
        let ratio_db = 20.0 * (passband / reference).log10();
        assert!(
            ratio_db > -0.6,
            "16 kHz attenuated by {ratio_db:.2} dB during 48k->44.1k downsampling"
        );
    }

    #[test]
    fn resampler_survives_non_finite_input() {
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
    fn resampler_pressure_handles_exotic_ratios_noise_and_bad_samples() {
        let pairs = [
            (8_000_u32, 48_000_u32),
            (11_025, 48_000),
            (44_100, 48_000),
            (48_000, 44_100),
            (96_000, 48_000),
            (192_000, 44_100),
            (48_000, 48_000),
        ];
        let mut state = 0x1234_5678_u32;
        let mut next_noise = move || {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            ((state >> 8) as f32 / (1_u32 << 24) as f32) * 2.0 - 1.0
        };
        let chunk_frames = [1_usize, 7, 64, 333, 4_096];

        for (src_rate, dst_rate) in pairs {
            let src_frames = (src_rate / 5) as usize; // 0.2 s of source audio per pair
            let mut input = Vec::with_capacity(src_frames * 2);
            for i in 0..src_frames {
                let t = i as f32 / src_rate as f32;
                let base =
                    0.25 * (2.0 * PI * 440.0 * t).sin() + 0.15 * (2.0 * PI * 6_000.0 * t).sin();
                input.push(base + 0.05 * next_noise());
                input.push(base * 0.8 + 0.05 * next_noise());
            }
            // Corrupt early samples; the tail used for RMS checks must stay clean.
            for (idx, bad) in [
                (0_usize, f32::NAN),
                (37, f32::INFINITY),
                (501, f32::NEG_INFINITY),
                (input.len() / 10, 50.0),
            ] {
                input[idx] = bad;
            }

            let mut resampler = Resampler::new(src_rate, 2, dst_rate, 2);
            let mut out = Vec::new();
            let mut cursor_frames = 0_usize;
            let mut k = 0_usize;
            while cursor_frames < src_frames {
                let take = chunk_frames[k % chunk_frames.len()].min(src_frames - cursor_frames);
                k += 1;
                resampler.process(
                    &input[cursor_frames * 2..(cursor_frames + take) * 2],
                    &mut out,
                );
                cursor_frames += take;
            }

            assert!(
                out.iter().all(|sample| sample.is_finite()),
                "{src_rate}->{dst_rate} produced non-finite output"
            );
            let out_frames = out.len() / 2;
            let expected = (src_frames as f64 * dst_rate as f64 / src_rate as f64).floor() as usize;
            assert!(
                out_frames <= expected + 2 && out_frames as f64 >= expected as f64 * 0.9,
                "{src_rate}->{dst_rate} emitted {out_frames} frames, expected ~{expected}"
            );

            let half = resampler.kernel.as_ref().map(|k| k.half_taps).unwrap_or(0);
            let skip = (out_frames / 4)
                .max((half as f64 * dst_rate as f64 / src_rate as f64).ceil() as usize + 8);
            let tail = &out[skip * 2..];
            let sum_sq: f64 = tail.iter().map(|&s| (s as f64).powi(2)).sum();
            let rms = (sum_sq / tail.len() as f64).sqrt();
            assert!(
                (0.03..0.8).contains(&rms),
                "{src_rate}->{dst_rate} steady-state RMS out of range: {rms}"
            );
        }
    }

    #[test]
    fn resampler_downsample_96k_to_48k() {
        let mut resampler = Resampler::new(96_000, 2, 48_000, 2);
        let src_frames = 9600;
        let half = resampler.kernel.as_ref().expect("kernel").half_taps;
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
        let expected = (src_frames - half) / 2;
        assert!(
            (out_frames as isize - expected as isize).abs() <= 2,
            "Expected ~{expected} frames, got {out_frames}"
        );
    }
}
