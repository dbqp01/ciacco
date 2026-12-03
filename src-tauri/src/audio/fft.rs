//! Real-time FFT spectrum analyzer (`rustfft`) with Hann windowing,
//! logarithmic frequency band mapping, and smooth exponential decay.

use std::f32::consts::PI;
use std::sync::Arc;

use rustfft::num_complex::Complex;
use rustfft::{Fft, FftPlanner};

use crate::models::VisualizerData;

pub const FFT_SIZE: usize = 1024;
const MIN_FREQ_HZ: f32 = 24.0;
const MAX_FREQ_HZ: f32 = 16_000.0;
const MIN_DB: f32 = -60.0;
const MAX_DB: f32 = 0.0;

/// Computes normalized logarithmic spectrum bins and RMS from mono PCM samples.
pub struct SpectrumAnalyzer {
    fft: Arc<dyn Fft<f32>>,
    hann_window: Vec<f32>,
    fft_buf: Vec<Complex<f32>>,
    scratch: Vec<Complex<f32>>,
    prev_bins: Vec<f32>,
    prev_rms: f32,
}

impl SpectrumAnalyzer {
    pub fn new() -> Self {
        let mut planner = FftPlanner::<f32>::new();
        let fft = planner.plan_fft_forward(FFT_SIZE);
        let scratch_len = fft.get_inplace_scratch_len();

        let hann_window = (0..FFT_SIZE)
            .map(|i| 0.5 * (1.0 - (2.0 * PI * i as f32 / (FFT_SIZE - 1) as f32).cos()))
            .collect();

        Self {
            fft,
            hann_window,
            fft_buf: vec![Complex::new(0.0, 0.0); FFT_SIZE],
            scratch: vec![Complex::new(0.0, 0.0); scratch_len],
            prev_bins: Vec::new(),
            prev_rms: 0.0,
        }
    }

    /// Resets smoothed history (e.g. when playback stops).
    pub fn reset(&mut self) {
        self.prev_bins.fill(0.0);
        self.prev_rms = 0.0;
    }

    /// Analyzes `samples` (ideally `FFT_SIZE` mono samples) at `sample_rate` Hz and returns
    /// `bin_count` logarithmically spaced frequency bands normalized to `0.0..=1.0`, plus RMS.
    pub fn analyze(&mut self, samples: &[f32], sample_rate: u32, bin_count: usize) -> VisualizerData {
        let bin_count = bin_count.clamp(1, 256);
        let sample_rate = sample_rate.max(8_000) as f32;

        if self.prev_bins.len() != bin_count {
            self.prev_bins.resize(bin_count, 0.0);
        }

        // Compute RMS and fill Hann-windowed FFT input buffer.
        let mut sum_sq = 0.0_f32;
        let n = samples.len().min(FFT_SIZE);
        for i in 0..FFT_SIZE {
            let s = if i < n { samples[i] } else { 0.0 };
            sum_sq += s * s;
            self.fft_buf[i] = Complex::new(s * self.hann_window[i], 0.0);
        }
        let raw_rms = if n > 0 {
            (sum_sq / n as f32).sqrt().clamp(0.0, 1.0)
        } else {
            0.0
        };

        self.fft
            .process_with_scratch(&mut self.fft_buf, &mut self.scratch);

        // Positive frequency spectrum: indices 1..FFT_SIZE/2.
        // Scale factor accounts for FFT length and Hann window coherent gain (~0.5).
        let nyquist_bin = FFT_SIZE / 2;
        let norm = 2.0 / (FFT_SIZE as f32 * 0.5);
        let freq_per_bin = sample_rate / FFT_SIZE as f32;

        let min_freq = MIN_FREQ_HZ.min(sample_rate * 0.25);
        let max_freq = MAX_FREQ_HZ.min(sample_rate * 0.49).max(min_freq * 2.0);
        let log_min = min_freq.ln();
        let log_max = max_freq.ln();
        let log_span = log_max - log_min;

        let mut bins = vec![0.0_f32; bin_count];

        for b in 0..bin_count {
            let f0 = (log_min + log_span * (b as f32 / bin_count as f32)).exp();
            let f1 = (log_min + log_span * ((b + 1) as f32 / bin_count as f32)).exp();

            let start_idx = ((f0 / freq_per_bin).floor() as usize).clamp(1, nyquist_bin - 1);
            let end_idx = ((f1 / freq_per_bin).ceil() as usize).clamp(start_idx + 1, nyquist_bin);

            let mut peak = 0.0_f32;
            for k in start_idx..end_idx {
                let mag = self.fft_buf[k].norm() * norm;
                if mag > peak {
                    peak = mag;
                }
            }

            let db = 20.0 * (peak + 1e-6).log10();
            let normalized = ((db - MIN_DB) / (MAX_DB - MIN_DB)).clamp(0.0, 1.0);

            // Fast attack, smooth exponential decay.
            let prev = self.prev_bins[b];
            let smoothed = if normalized >= prev {
                prev + (normalized - prev) * 0.72
            } else {
                prev * 0.78 + normalized * 0.22
            };

            let final_val = if smoothed < 0.002 { 0.0 } else { smoothed.clamp(0.0, 1.0) };
            self.prev_bins[b] = final_val;
            bins[b] = final_val;
        }

        let rms = if raw_rms >= self.prev_rms {
            self.prev_rms + (raw_rms - self.prev_rms) * 0.7
        } else {
            self.prev_rms * 0.8 + raw_rms * 0.2
        }
        .clamp(0.0, 1.0);
        self.prev_rms = rms;

        VisualizerData { bins, rms }
    }
}

impl Default for SpectrumAnalyzer {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fft_silence_produces_zero_bins() {
        let mut analyzer = SpectrumAnalyzer::new();
        let silence = vec![0.0_f32; FFT_SIZE];
        let data = analyzer.analyze(&silence, 48_000, 32);
        assert_eq!(data.bins.len(), 32);
        assert!(data.bins.iter().all(|&b| b == 0.0));
        assert_eq!(data.rms, 0.0);
    }

    #[test]
    fn fft_sine_wave_peak_detection_and_normalization() {
        let mut analyzer = SpectrumAnalyzer::new();
        let sample_rate = 48_000u32;
        let freq = 1000.0_f32;
        let samples: Vec<f32> = (0..FFT_SIZE)
            .map(|i| (2.0 * PI * freq * i as f32 / sample_rate as f32).sin())
            .collect();

        // Run twice so attack smoothing settles near full amplitude.
        let _ = analyzer.analyze(&samples, sample_rate, 64);
        let data = analyzer.analyze(&samples, sample_rate, 64);

        assert_eq!(data.bins.len(), 64);
        assert!(data.bins.iter().all(|&b| (0.0..=1.0).contains(&b)));
        assert!(data.rms > 0.5 && data.rms <= 1.0);

        // Locate peak bin and verify it matches ~1000 Hz in the logarithmic scale.
        let (peak_idx, &peak_val) = data
            .bins
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.partial_cmp(b.1).unwrap())
            .unwrap();

        assert!(peak_val > 0.75, "Expected strong peak > 0.75, got {}", peak_val);

        let log_min = MIN_FREQ_HZ.ln();
        let log_max = MAX_FREQ_HZ.ln();
        let expected_frac = (freq.ln() - log_min) / (log_max - log_min);
        let expected_bin = (expected_frac * 64.0) as isize;
        assert!(
            (peak_idx as isize - expected_bin).abs() <= 2,
            "Expected 1kHz peak near bin {}, found at bin {}",
            expected_bin,
            peak_idx
        );
    }

    #[test]
    fn fft_smooth_decay_on_silence() {
        let mut analyzer = SpectrumAnalyzer::new();
        let samples: Vec<f32> = (0..FFT_SIZE)
            .map(|i| (2.0 * PI * 440.0 * i as f32 / 48_000.0).sin())
            .collect();
        let active = analyzer.analyze(&samples, 48_000, 32);
        let peak_active = active.bins.iter().copied().fold(0.0_f32, f32::max);

        let silence = vec![0.0_f32; FFT_SIZE];
        let decayed = analyzer.analyze(&silence, 48_000, 32);
        let peak_decayed = decayed.bins.iter().copied().fold(0.0_f32, f32::max);

        assert!(
            peak_decayed < peak_active && peak_decayed > 0.0,
            "Expected smooth decay: active={}, decayed={}",
            peak_active,
            peak_decayed
        );
    }
}
