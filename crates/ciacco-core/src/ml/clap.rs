//! LAION CLAP (`Xenova/clap-htsat-unfused`) log-mel feature extraction,
//! Windows ONNX Runtime inference, and unit-normalized zero-shot mood anchors.

use std::collections::HashMap;
use std::f32::consts::PI;
use std::path::{Path, PathBuf};

use rustfft::num_complex::Complex32;
use rustfft::FftPlanner;
use serde::Deserialize;

use crate::audio::analysis::AnalysisDraft;
use crate::audio::decoder::SymphoniaDecoder;
use crate::audio::resampler::Resampler;
use crate::contracts::{CoreError, CoreResult};

pub const CLAP_SAMPLE_RATE: u32 = 48_000;
pub const CLAP_DURATION_SECS: usize = 10;
pub const CLAP_TARGET_SAMPLES: usize = CLAP_SAMPLE_RATE as usize * CLAP_DURATION_SECS;
pub const CLAP_N_FFT: usize = 1024;
pub const CLAP_HOP_LENGTH: usize = 480;
pub const CLAP_N_MELS: usize = 64;
pub const CLAP_FRAMES: usize = 1001;
pub const CLAP_FMIN: f32 = 50.0;
pub const CLAP_FMAX: f32 = 14_000.0;
pub const CLAP_EMBED_DIM: usize = 512;

/// Maximum decoded audio read for CLAP preprocessing (30 s at 48 kHz mono).
const MAX_CLAP_DECODE_SAMPLES: usize = CLAP_SAMPLE_RATE as usize * 30;

/// Preprocessed log-mel spectrogram and duration flag for `clap-htsat-unfused`.
#[derive(Debug, Clone)]
pub struct LogMelFeatures {
    /// Row-major tensor of shape `[1, 1, 1001, 64]` (length `64_064`).
    pub input_features: Vec<f32>,
    /// `[true]` when the source track exceeds 10.0 seconds, else `[false]`.
    pub is_longer: [bool; 1],
}

/// Decodes an audio file to mono 48 kHz PCM (up to 30 s) and reports whether
/// the recording exceeds 10.0 s (`is_longer`).
pub fn decode_audio_48k_mono(path: &Path) -> CoreResult<(Vec<f32>, bool)> {
    let path_str = path.to_string_lossy();
    let mut decoder =
        SymphoniaDecoder::open(&path_str).map_err(|err| CoreError::Internal(err.to_string()))?;
    let is_longer_meta = decoder.duration_ms() > (CLAP_DURATION_SECS as u64 * 1000);
    let mut resampler = Resampler::new(
        decoder.sample_rate(),
        decoder.channels(),
        CLAP_SAMPLE_RATE,
        1,
    );

    let mut interleaved = Vec::new();
    let mut converted = Vec::new();
    let mut mono = Vec::new();

    loop {
        interleaved.clear();
        let has_more = decoder
            .decode_next(&mut interleaved)
            .map_err(|err| CoreError::Internal(err.to_string()))?;
        if !has_more {
            break;
        }
        if decoder.sample_rate() != resampler.src_rate()
            || decoder.channels() != resampler.src_channels()
        {
            resampler.reconfigure(decoder.sample_rate(), decoder.channels());
        }
        converted.clear();
        resampler.process(&interleaved, &mut converted);
        mono.extend_from_slice(&converted);
        if mono.len() >= MAX_CLAP_DECODE_SAMPLES {
            mono.truncate(MAX_CLAP_DECODE_SAMPLES);
            break;
        }
    }

    let is_longer = is_longer_meta || mono.len() > CLAP_TARGET_SAMPLES;
    Ok((mono, is_longer))
}

/// Extracts `[1, 1, 1001, 64]` log-mel features from 48 kHz mono samples.
///
/// Automatically sets `is_longer = [samples_48k_mono.len() > 480_000]`.
pub fn extract_log_mel_features(samples_48k_mono: &[f32]) -> LogMelFeatures {
    extract_log_mel_features_with_longer(
        samples_48k_mono,
        samples_48k_mono.len() > CLAP_TARGET_SAMPLES,
    )
}

/// Extracts `[1, 1, 1001, 64]` log-mel features with an explicit `is_longer` flag.
pub fn extract_log_mel_features_with_longer(
    samples_48k_mono: &[f32],
    is_longer: bool,
) -> LogMelFeatures {
    let fixed = normalize_audio_length(samples_48k_mono);
    let pad = CLAP_N_FFT / 2;
    let mut padded = vec![0.0_f32; fixed.len() + 2 * pad];
    padded[pad..pad + fixed.len()].copy_from_slice(&fixed);
    for i in 0..pad {
        padded[i] = fixed[pad - i];
        padded[pad + fixed.len() + i] = fixed[fixed.len() - 2 - i];
    }

    let window = hann_periodic(CLAP_N_FFT);
    let mut planner = FftPlanner::<f32>::new();
    let fft = planner.plan_fft_forward(CLAP_N_FFT);
    let mut fft_buf = vec![Complex32::new(0.0, 0.0); CLAP_N_FFT];
    let mut scratch = vec![Complex32::new(0.0, 0.0); fft.get_inplace_scratch_len()];

    let n_bins = CLAP_N_FFT / 2 + 1;
    let mel_fb = build_slaney_mel_filterbank(
        CLAP_SAMPLE_RATE,
        CLAP_N_FFT,
        CLAP_N_MELS,
        CLAP_FMIN,
        CLAP_FMAX,
    );
    let mut power_spec = vec![0.0_f32; n_bins];
    let mut features = vec![0.0_f32; CLAP_FRAMES * CLAP_N_MELS];

    for frame in 0..CLAP_FRAMES {
        let offset = frame * CLAP_HOP_LENGTH;
        for i in 0..CLAP_N_FFT {
            fft_buf[i] = Complex32::new(padded[offset + i] * window[i], 0.0);
        }
        fft.process_with_scratch(&mut fft_buf, &mut scratch);

        for (bin, slot) in power_spec.iter_mut().enumerate() {
            let c = fft_buf[bin];
            let p = c.re * c.re + c.im * c.im;
            *slot = if p.is_finite() { p } else { 0.0 };
        }

        let row = &mut features[frame * CLAP_N_MELS..(frame + 1) * CLAP_N_MELS];
        for (mel_idx, weights) in mel_fb.iter().enumerate() {
            let energy: f32 = weights
                .iter()
                .map(|&(bin, weight)| power_spec[bin] * weight)
                .sum();
            row[mel_idx] = 10.0 * energy.max(1e-10).log10();
        }
    }

    LogMelFeatures {
        input_features: features,
        is_longer: [is_longer],
    }
}

fn normalize_audio_length(samples: &[f32]) -> Vec<f32> {
    let mut out = vec![0.0_f32; CLAP_TARGET_SAMPLES];
    if samples.is_empty() {
        return out;
    }
    if samples.len() >= CLAP_TARGET_SAMPLES {
        let start = (samples.len() - CLAP_TARGET_SAMPLES) / 2;
        for (dst, &src) in out
            .iter_mut()
            .zip(&samples[start..start + CLAP_TARGET_SAMPLES])
        {
            *dst = if src.is_finite() { src } else { 0.0 };
        }
    } else {
        let n = samples.len();
        // repeatpad repeats only whole clips and leaves the final partial copy silent.
        let repeated = CLAP_TARGET_SAMPLES / n * n;
        for (i, dst) in out[..repeated].iter_mut().enumerate() {
            let src = samples[i % n];
            *dst = if src.is_finite() { src } else { 0.0 };
        }
    }
    out
}

fn hann_periodic(length: usize) -> Vec<f32> {
    (0..length)
        .map(|i| 0.5 - 0.5 * (2.0 * PI * i as f32 / length as f32).cos())
        .collect()
}

fn hz_to_slaney_mel(hz: f32) -> f32 {
    const F_SP: f32 = 200.0 / 3.0;
    const MIN_LOG_HZ: f32 = 1000.0;
    const MIN_LOG_MEL: f32 = MIN_LOG_HZ / F_SP;
    let logstep = 6.4_f32.ln() / 27.0;
    if hz >= MIN_LOG_HZ {
        MIN_LOG_MEL + (hz / MIN_LOG_HZ).ln() / logstep
    } else {
        hz / F_SP
    }
}

fn slaney_mel_to_hz(mel: f32) -> f32 {
    const F_SP: f32 = 200.0 / 3.0;
    const MIN_LOG_HZ: f32 = 1000.0;
    const MIN_LOG_MEL: f32 = MIN_LOG_HZ / F_SP;
    let logstep = 6.4_f32.ln() / 27.0;
    if mel >= MIN_LOG_MEL {
        MIN_LOG_HZ * (logstep * (mel - MIN_LOG_MEL)).exp()
    } else {
        F_SP * mel
    }
}

fn build_slaney_mel_filterbank(
    sample_rate: u32,
    n_fft: usize,
    n_mels: usize,
    f_min: f32,
    f_max: f32,
) -> Vec<Vec<(usize, f32)>> {
    let n_bins = n_fft / 2 + 1;
    let mel_min = hz_to_slaney_mel(f_min);
    let mel_max = hz_to_slaney_mel(f_max.min(sample_rate as f32 * 0.5));
    let mel_points: Vec<f32> = (0..n_mels + 2)
        .map(|i| {
            let t = i as f32 / (n_mels + 1) as f32;
            slaney_mel_to_hz(mel_min + t * (mel_max - mel_min))
        })
        .collect();

    let fft_freqs: Vec<f32> = (0..n_bins)
        .map(|bin| bin as f32 * sample_rate as f32 / n_fft as f32)
        .collect();

    let mut filters = vec![Vec::new(); n_mels];
    for m in 0..n_mels {
        let f_left = mel_points[m];
        let f_center = mel_points[m + 1];
        let f_right = mel_points[m + 2];
        let lower_slope_span = (f_center - f_left).max(1e-6);
        let upper_slope_span = (f_right - f_center).max(1e-6);
        let enorm = 2.0 / (f_right - f_left).max(1e-6);

        for (bin, &freq) in fft_freqs.iter().enumerate() {
            let down = (freq - f_left) / lower_slope_span;
            let up = (f_right - freq) / upper_slope_span;
            let w = down.min(up).max(0.0) * enorm;
            if w > 0.0 && w.is_finite() {
                filters[m].push((bin, w));
            }
        }
    }
    filters
}

/// Resolves `<models_dir>/clap-htsat-unfused/audio_model_quantized.onnx`
/// (with an `onnx/` subfolder fallback if unpacked directly from HuggingFace).
pub fn clap_model_path(models_dir: &Path) -> PathBuf {
    let direct = models_dir
        .join("clap-htsat-unfused")
        .join("audio_model_quantized.onnx");
    if direct.is_file() {
        return direct;
    }
    let nested = models_dir
        .join("clap-htsat-unfused")
        .join("onnx")
        .join("audio_model_quantized.onnx");
    if nested.is_file() {
        return nested;
    }
    direct
}

#[cfg(target_os = "windows")]
pub fn find_ort_dylib(models_dir: &Path) -> Option<PathBuf> {
    let mut candidates = vec![
        models_dir
            .join("clap-htsat-unfused")
            .join("onnxruntime.dll"),
        models_dir.join("wav2vec2").join("onnxruntime.dll"),
        models_dir.join("ort").join("onnxruntime.dll"),
        models_dir.join("onnxruntime.dll"),
    ];
    if let Some(wav_home) = std::env::var_os("CIACCO_WAV2VEC2_HOME") {
        candidates.push(
            PathBuf::from(wav_home)
                .join("models")
                .join("wav2vec2")
                .join("onnxruntime.dll"),
        );
    }
    if let Some(env_dll) = std::env::var_os("ORT_DYLIB_PATH") {
        candidates.push(PathBuf::from(env_dll));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("onnxruntime.dll"));
        }
    }
    candidates.into_iter().find(|path| path.is_file())
}

#[cfg(target_os = "windows")]
pub fn infer_clap_embedding(models_dir: &Path, features: &LogMelFeatures) -> CoreResult<Vec<f32>> {
    use std::sync::{Mutex, OnceLock};

    use ort::session::Session;
    use ort::value::TensorRef;

    use crate::integrations::local_align::wav2vec2;

    if features.input_features.len() != CLAP_FRAMES * CLAP_N_MELS {
        return Err(CoreError::InvalidArgument(format!(
            "Expected {} CLAP log-mel values, got {}",
            CLAP_FRAMES * CLAP_N_MELS,
            features.input_features.len()
        )));
    }

    let model_path = clap_model_path(models_dir);
    if !model_path.is_file() {
        return Err(CoreError::NotFound(format!(
            "CLAP model not found at {}",
            model_path.display()
        )));
    }
    let dll_path = find_ort_dylib(models_dir).ok_or_else(|| {
        CoreError::NotFound("ONNX Runtime (onnxruntime.dll) is not installed".to_string())
    })?;

    static SESSION_CACHE: OnceLock<Mutex<Option<(PathBuf, Session)>>> = OnceLock::new();
    let cache = SESSION_CACHE.get_or_init(|| Mutex::new(None));
    let mut guard = cache
        .lock()
        .map_err(|_| CoreError::Internal("CLAP session lock poisoned".to_string()))?;

    let needs_load = guard
        .as_ref()
        .is_none_or(|(cached_path, _)| cached_path != &model_path);
    if needs_load {
        let env = wav2vec2::environment(&dll_path).map_err(CoreError::Internal)?;
        // DirectML 1.24.4 crashes inside CreateSession on this quantized graph,
        // before it can return an error. Keep the lyrics GPU path independent.
        let session = Session::builder(env)
            .map_err(|err| CoreError::Internal(err.to_string()))?
            .commit_from_file(&model_path)
            .map_err(|err| CoreError::Internal(format!("CLAP session failed: {err}")))?;
        *guard = Some((model_path.clone(), session));
    }

    let (_, session) = guard
        .as_mut()
        .ok_or_else(|| CoreError::Internal("CLAP session missing".to_string()))?;

    let input_features = TensorRef::from_array_view((
        [1usize, 1, CLAP_FRAMES, CLAP_N_MELS],
        features.input_features.as_slice(),
    ))
    .map_err(|err| CoreError::Internal(format!("CLAP feature tensor failed: {err}")))?;
    // Xenova's quantized unfused export has exactly one input (no is_longer).
    let outputs = session
        .run(ort::inputs!["input_features" => input_features])
        .map_err(|err| CoreError::Internal(format!("CLAP inference failed: {err}")))?;

    let fallback_first = if outputs.contains_key("audio_embeds") {
        None
    } else {
        outputs.values().next()
    };
    let output_val = outputs
        .get("audio_embeds")
        .or(fallback_first.as_deref())
        .ok_or_else(|| CoreError::Internal("CLAP produced no output tensor".to_string()))?;

    let (shape, values) = output_val
        .try_extract_tensor::<f32>()
        .map_err(|err| CoreError::Internal(format!("CLAP output extraction failed: {err}")))?;

    let dims = &**shape;
    if values.len() != CLAP_EMBED_DIM || dims.last().copied() != Some(CLAP_EMBED_DIM as i64) {
        return Err(CoreError::Internal(format!(
            "Unexpected CLAP audio_embeds shape {dims:?}"
        )));
    }

    let mut embed: Vec<f32> = values
        .iter()
        .map(|&v| if v.is_finite() { v } else { 0.0 })
        .collect();
    if !l2_normalize(&mut embed) {
        return Err(CoreError::Internal(
            "CLAP produced a zero-norm audio embedding".to_string(),
        ));
    }
    Ok(embed)
}

/// L2-normalizes a slice in-place. Returns `false` if the vector has zero/non-finite norm.
pub fn l2_normalize(vec: &mut [f32]) -> bool {
    let norm_sq: f64 = vec
        .iter()
        .map(|&x| {
            let x = if x.is_finite() { x as f64 } else { 0.0 };
            x * x
        })
        .sum();
    let norm = norm_sq.sqrt();
    if !norm.is_finite() || norm <= 1e-12 {
        return false;
    }
    let inv = (1.0 / norm) as f32;
    for x in vec.iter_mut() {
        *x = if x.is_finite() { *x * inv } else { 0.0 };
    }
    true
}

/// Cosine similarity in `[-1.0, 1.0]` for equal-length vectors (`0.0` on empty/mismatch).
pub fn cosine_similarity(a: &[f32], b: &[f32]) -> f32 {
    if a.is_empty() || a.len() != b.len() {
        return 0.0;
    }
    let mut dot = 0.0_f64;
    let mut na = 0.0_f64;
    let mut nb = 0.0_f64;
    for (&x, &y) in a.iter().zip(b.iter()) {
        if x.is_finite() && y.is_finite() {
            let xf = x as f64;
            let yf = y as f64;
            dot += xf * yf;
            na += xf * xf;
            nb += yf * yf;
        }
    }
    let denom = (na * nb).sqrt();
    if denom <= 1e-12 {
        0.0
    } else {
        (dot / denom).clamp(-1.0, 1.0) as f32
    }
}

#[derive(Debug, Deserialize)]
struct ExternalTextAnchors {
    #[serde(default)]
    valence_pos: Vec<f32>,
    #[serde(default)]
    valence_neg: Vec<f32>,
    #[serde(default)]
    energy_high: Vec<f32>,
    #[serde(default)]
    energy_low: Vec<f32>,
    #[serde(default)]
    instrumental: Vec<f32>,
    #[serde(default)]
    vocal: Vec<f32>,
    #[serde(default)]
    tags: HashMap<String, Vec<f32>>,
}

type Direction = [f32; CLAP_EMBED_DIM];
type Axis = (Direction, Direction);

#[derive(Debug, Clone, Default)]
pub struct ZeroShotAnchors {
    valence: Option<Axis>,
    energy: Option<Axis>,
    instrumentalness: Option<Axis>,
    tag_anchors: Vec<(String, Direction)>,
}

#[derive(Debug, Clone)]
pub struct ClapScores {
    pub valence: f32,
    pub energy: f32,
    pub instrumentalness: f32,
    pub tags: Vec<String>,
}

impl ZeroShotAnchors {
    pub fn load_or_default(models_dir: &Path) -> Self {
        let path = models_dir.join("clap-htsat-unfused/text_anchors.json");
        if path.exists() {
            return std::fs::read(path)
                .ok()
                .and_then(|raw| serde_json::from_slice(&raw).ok())
                .map(Self::from_external)
                .unwrap_or_default();
        }
        // Precomputed with scripts/clap-anchors.py; no runtime text model required.
        static BUNDLED: std::sync::OnceLock<ZeroShotAnchors> = std::sync::OnceLock::new();
        BUNDLED
            .get_or_init(|| {
                serde_json::from_slice(include_bytes!("text_anchors.json"))
                    .map(Self::from_external)
                    .unwrap_or_default()
            })
            .clone()
    }

    fn from_external(ext: ExternalTextAnchors) -> Self {
        let axis = |a: &[f32], b: &[f32]| to_unit_512(a).zip(to_unit_512(b));
        Self {
            valence: axis(&ext.valence_pos, &ext.valence_neg),
            energy: axis(&ext.energy_high, &ext.energy_low),
            instrumentalness: axis(&ext.instrumental, &ext.vocal),
            tag_anchors: ext
                .tags
                .into_iter()
                .filter_map(|(name, v)| to_unit_512(&v).map(|dir| (name, dir)))
                .collect(),
        }
    }

    // Only opposing text embeddings give an audio-space direction semantic meaning.
    fn blend(embedding: &[f32], axis: Option<&Axis>, dsp: f32) -> f32 {
        let Some((pos, neg)) = axis else { return dsp };
        let projection = (0.5
            + 0.5 * (cosine_similarity(embedding, pos) - cosine_similarity(embedding, neg)))
        .clamp(0.0, 1.0);
        0.70 * projection + 0.30 * dsp
    }

    /// Scores a 512d unit embedding and validates/blends with DSP features.
    pub fn score(&self, embedding: &[f32], dsp: &AnalysisDraft) -> ClapScores {
        let dsp_inst = estimate_dsp_instrumentalness(dsp);
        if embedding.len() != CLAP_EMBED_DIM {
            return ClapScores {
                valence: dsp.valence,
                energy: dsp.energy,
                instrumentalness: dsp_inst,
                tags: build_tags(dsp, dsp.valence, dsp.energy, dsp_inst, &[]),
            };
        }

        let valence = Self::blend(embedding, self.valence.as_ref(), dsp.valence);
        let energy = Self::blend(embedding, self.energy.as_ref(), dsp.energy);
        let instrumentalness = Self::blend(embedding, self.instrumentalness.as_ref(), dsp_inst);
        let mut extra_tags = Vec::new();
        if !self.tag_anchors.is_empty() {
            let mut scored_tags: Vec<(&str, f32)> = self
                .tag_anchors
                .iter()
                .map(|(tag, dir)| (tag.as_str(), cosine_similarity(embedding, dir)))
                .collect();
            scored_tags.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(b.0)));
            for (tag, score) in scored_tags.into_iter().take(3) {
                if score > 0.10 {
                    extra_tags.push(tag.to_string());
                }
            }
        }

        let tags = build_tags(dsp, valence, energy, instrumentalness, &extra_tags);
        ClapScores {
            valence,
            energy,
            instrumentalness,
            tags,
        }
    }
}

fn to_unit_512(src: &[f32]) -> Option<[f32; CLAP_EMBED_DIM]> {
    if src.len() != CLAP_EMBED_DIM {
        return None;
    }
    let mut arr = [0.0_f32; CLAP_EMBED_DIM];
    arr.copy_from_slice(src);
    l2_normalize(&mut arr).then_some(arr)
}

/// Heuristic instrumentalness estimate in `[0.0, 1.0]` from spectral DSP features.
pub fn estimate_dsp_instrumentalness(dsp: &AnalysisDraft) -> f32 {
    let vocal_centroid = ((dsp.features.spectral_centroid - 350.0) / 2200.0).clamp(0.0, 1.0);
    let flux_activity = (dsp.features.spectral_flux * 5.0).clamp(0.0, 1.0);
    let vocal_presence = vocal_centroid * flux_activity;
    (1.0 - 0.75 * vocal_presence).clamp(0.0, 1.0)
}

/// Builds deterministic, deduplicated mood and acoustic tags.
pub fn build_tags(
    dsp: &AnalysisDraft,
    valence: f32,
    energy: f32,
    instrumentalness: f32,
    extra_tags: &[String],
) -> Vec<String> {
    let mut tags = Vec::new();
    let mut push_unique = |tag: &str| {
        if !tag.is_empty() && !tags.iter().any(|existing: &String| existing == tag) {
            tags.push(tag.to_string());
        }
    };

    push_unique(dsp.mood_label);
    for tag in extra_tags {
        push_unique(tag);
    }
    if instrumentalness >= 0.72 {
        push_unique("instrumental");
    } else if instrumentalness <= 0.38 {
        push_unique("vocal");
    }
    if energy >= 0.70 {
        push_unique("energetic");
    } else if energy <= 0.35 {
        push_unique("chill");
    }
    if valence >= 0.65 {
        push_unique("upbeat");
    } else if valence <= 0.35 {
        push_unique("melancholic");
    }
    if dsp.features.spectral_centroid >= 2600.0 {
        push_unique("bright");
    } else if dsp.features.spectral_centroid > 0.0 && dsp.features.spectral_centroid <= 900.0 {
        push_unique("warm");
    }
    tags.truncate(6);
    tags
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn log_mel_shape_and_finiteness_on_sine_and_silence() {
        let sine: Vec<f32> = (0..CLAP_SAMPLE_RATE * 3)
            .map(|i| 0.4 * (2.0 * PI * 440.0 * i as f32 / CLAP_SAMPLE_RATE as f32).sin())
            .collect();
        let sine_feat = extract_log_mel_features(&sine);
        assert_eq!(sine_feat.input_features.len(), CLAP_FRAMES * CLAP_N_MELS);
        assert_eq!(sine_feat.is_longer, [false]);
        assert!(sine_feat.input_features.iter().all(|v| v.is_finite()));

        let silence = vec![0.0_f32; (CLAP_SAMPLE_RATE * 12) as usize];
        let silence_feat = extract_log_mel_features(&silence);
        assert_eq!(silence_feat.input_features.len(), CLAP_FRAMES * CLAP_N_MELS);
        assert_eq!(silence_feat.is_longer, [true]);
        assert!(silence_feat.input_features.iter().all(|v| v.is_finite()));

        // A 440 Hz tone must produce higher log-mel energy than pure silence.
        let sine_mean =
            sine_feat.input_features.iter().sum::<f32>() / sine_feat.input_features.len() as f32;
        let silence_mean = silence_feat.input_features.iter().sum::<f32>()
            / silence_feat.input_features.len() as f32;
        assert!(
            sine_mean > silence_mean + 10.0,
            "sine_mean={sine_mean}, silence_mean={silence_mean}"
        );
    }

    #[test]
    fn unfused_log_mel_matches_reference_at_edges_and_padding() {
        // ClapFeatureExtractor(frequency_min=50, truncation="rand_trunc", padding="repeatpad"), 48 kHz.
        let samples = [0.0, 0.25, 0.5, 0.25, 0.0, -0.25, -0.5, -0.25].repeat(18_000);
        let mel = extract_log_mel_features(&samples).input_features;
        for (frame, band, db) in [
            (0, 0, -16.78189),
            (0, 47, -0.3628626),
            (50, 48, 10.978256),
            (950, 48, -100.0),
        ] {
            let value = mel[frame * CLAP_N_MELS + band];
            assert!((value - db).abs() < 0.01, "{frame}/{band}: {value} != {db}");
        }
    }

    #[test]
    fn bundled_text_encoder_matches_audio_dimensions() {
        let anchors = ZeroShotAnchors::load_or_default(Path::new("no-models-in-this-test"));
        assert!(anchors.tag_anchors.len() >= 6);
        for axis in [anchors.valence, anchors.energy, anchors.instrumentalness] {
            let (pos, neg) = axis.unwrap();
            assert!(cosine_similarity(&pos, &neg) < 0.999);
        }
    }

    #[test]
    fn partial_anchors_only_change_complete_axes() {
        let mut pos = vec![0.0; CLAP_EMBED_DIM];
        pos[0] = 2.0;
        let neg: Vec<_> = pos.iter().map(|x| -x).collect();
        let ext = serde_json::from_value(serde_json::json!({
            "valence_pos": pos, "valence_neg": neg, "energy_high": pos,
            "energy_low": [0.0], "tags": {"test": pos}
        }))
        .unwrap();
        let anchors = ZeroShotAnchors::from_external(ext);
        assert_eq!(anchors.tag_anchors.len(), 1);
        assert_eq!(
            ZeroShotAnchors::blend(&pos, anchors.energy.as_ref(), 0.2),
            0.2
        );
        assert_eq!(
            ZeroShotAnchors::blend(&pos, anchors.instrumentalness.as_ref(), 0.9),
            0.9
        );
        assert!((ZeroShotAnchors::blend(&pos, anchors.valence.as_ref(), 0.2) - 0.76).abs() < 1e-6);
    }

    #[cfg(target_os = "windows")]
    #[tokio::test]
    #[ignore = "requires CIACCO_MODELS_DIR with CLAP ONNX and ONNX Runtime"]
    async fn clap_onnx_smoke() {
        let dir = PathBuf::from(std::env::var_os("CIACCO_MODELS_DIR").expect("CIACCO_MODELS_DIR"));
        if std::env::var("CIACCO_TEST_INSTALL_CLAP").as_deref() == Ok("1") {
            crate::integrations::with_internet_access(
                &crate::network::InternetAccess::new(true),
                crate::integrations::local_align::install_clap(&dir),
            )
            .await
            .unwrap();
        }
        let samples: Vec<_> = (0..CLAP_SAMPLE_RATE)
            .map(|i| (440.0 * 2.0 * PI * i as f32 / CLAP_SAMPLE_RATE as f32).sin())
            .collect();
        let embedding = infer_clap_embedding(&dir, &extract_log_mel_features(&samples)).unwrap();
        assert_eq!(embedding.len(), CLAP_EMBED_DIM);
        assert!((embedding.iter().map(|x| x * x).sum::<f32>() - 1.0).abs() < 1e-4);
    }
}
