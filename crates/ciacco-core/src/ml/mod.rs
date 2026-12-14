//! Mood v2 analyzer (CLAP ONNX on Windows + DSP fallback everywhere) and similarity ranking.

pub mod clap;

use std::path::Path;

use crate::audio::analysis::{analyze_file, AnalysisDraft, ANALYZER_VERSION};
use crate::contracts::{AudioAnalyzer, CoreError, CoreResult, MoodResult};
use crate::models::{key_label, SimilarTrack, Track, TrackAnalysis};

/// Unified mood and audio analyzer combining DSP features with Windows CLAP ONNX embeddings.
#[derive(Debug, Default, Clone, Copy)]
pub struct MoodAnalyzer;

impl MoodAnalyzer {
    pub fn new() -> Self {
        Self
    }

    /// Analyzes an audio track, running DSP on all platforms and refining with
    /// CLAP (`clap-htsat-unfused`) on Windows when the model and runtime exist.
    pub fn analyze_track(&self, path: &Path, models_dir: &Path) -> CoreResult<MoodResult> {
        let (result, _) = self.analyze_track_with_source(path, models_dir)?;
        Ok(result)
    }

    /// Same as [`Self::analyze_track`], also returning `"clap+dsp"` or `"dsp"` as `mood_source`.
    pub fn analyze_track_with_source(
        &self,
        path: &Path,
        models_dir: &Path,
    ) -> CoreResult<(MoodResult, &'static str)> {
        let path_str = path.to_string_lossy();
        let draft = analyze_file(&path_str).map_err(|err| CoreError::Internal(err.to_string()))?;

        Ok(self.score_track(path, models_dir, &draft))
    }

    fn score_track(
        &self,
        path: &Path,
        models_dir: &Path,
        draft: &AnalysisDraft,
    ) -> (MoodResult, &'static str) {
        let dsp_inst = clap::estimate_dsp_instrumentalness(draft);
        let mut result = MoodResult {
            embedding: Vec::new(),
            valence: draft.valence,
            energy: draft.energy,
            instrumentalness: dsp_inst,
            tempo_bpm: (draft.bpm > 0.0 && draft.bpm.is_finite()).then_some(draft.bpm),
            key: Some(key_label(draft.key_root, draft.mode)),
            tags: clap::build_tags(draft, draft.valence, draft.energy, dsp_inst, &[]),
        };

        let source = maybe_refine_with_clap(path, models_dir, draft, &mut result);
        (result, source)
    }

    /// Runs analysis and builds a full [`TrackAnalysis`] record suitable for persistence.
    pub fn analyze_to_track_analysis(
        &self,
        path: &Path,
        models_dir: &Path,
        audio_hash: &str,
        file_size: i64,
        file_mtime: i64,
    ) -> CoreResult<TrackAnalysis> {
        let path_str = path.to_string_lossy();
        let draft = analyze_file(&path_str).map_err(|err| CoreError::Internal(err.to_string()))?;

        let (result, mood_source) = self.score_track(path, models_dir, &draft);
        let analyzed_at = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);

        Ok(TrackAnalysis {
            audio_hash: audio_hash.to_string(),
            track_path: path_str.into_owned(),
            file_size,
            file_mtime,
            bpm: draft.bpm,
            key_root: draft.key_root,
            mode: draft.mode.to_string(),
            key: key_label(draft.key_root, draft.mode),
            energy: result.energy,
            valence: result.valence,
            arousal: draft.arousal,
            instrumentalness: result.instrumentalness,
            mood_label: draft.mood_label.to_string(),
            mood_source: mood_source.to_string(),
            mood_confidence: draft.mood_confidence,
            tags: result.tags,
            clap_embedding: result.embedding,
            sampled: draft.sampled,
            analyzer_version: ANALYZER_VERSION,
            analyzed_at,
            features: draft.features,
        })
    }
}

impl AudioAnalyzer for MoodAnalyzer {
    fn supports_clap(&self) -> bool {
        cfg!(target_os = "windows")
    }
}

#[cfg(target_os = "windows")]
fn maybe_refine_with_clap(
    path: &Path,
    models_dir: &Path,
    draft: &AnalysisDraft,
    result: &mut MoodResult,
) -> &'static str {
    if !clap::clap_model_path(models_dir).is_file() {
        return "dsp";
    }
    let Ok((samples, is_longer)) = clap::decode_audio_48k_mono(path) else {
        return "dsp";
    };
    let features = clap::extract_log_mel_features_with_longer(&samples, is_longer);
    let embedding = match clap::infer_clap_embedding(models_dir, &features) {
        Ok(embed) => embed,
        Err(err) => {
            log::debug!("CLAP inference unavailable, using DSP fallback: {err}");
            return "dsp";
        }
    };

    let anchors = clap::ZeroShotAnchors::load_or_default(models_dir);
    let scored = anchors.score(&embedding, draft);
    result.embedding = embedding;
    result.valence = scored.valence;
    result.energy = scored.energy;
    result.instrumentalness = scored.instrumentalness;
    result.tags = scored.tags;
    "clap+dsp"
}

#[cfg(not(target_os = "windows"))]
fn maybe_refine_with_clap(
    _path: &Path,
    _models_dir: &Path,
    _draft: &AnalysisDraft,
    _result: &mut MoodResult,
) -> &'static str {
    "dsp"
}

/// Ranks candidate tracks against `target` in descending similarity (`0.0..=1.0`).
///
/// Uses cosine similarity over 512d `clap_embedding` when both tracks carry
/// non-empty embeddings of equal length, blended with normalized DSP distance
/// (BPM, circle-of-fifths key distance, energy, valence, arousal).
pub fn find_similar_tracks_scored(
    target: &(Track, TrackAnalysis),
    candidates: &[(Track, TrackAnalysis)],
    limit: usize,
) -> Vec<SimilarTrack> {
    if limit == 0 {
        return Vec::new();
    }

    let (target_track, target_analysis) = target;
    let mut scored: Vec<SimilarTrack> = candidates
        .iter()
        .filter(|(track, _)| {
            let same_id = target_track.id != 0 && track.id == target_track.id;
            let same_path = !target_track.path.is_empty() && track.path == target_track.path;
            !(same_id || same_path)
        })
        .map(|(track, analysis)| SimilarTrack {
            track: track.clone(),
            score: pair_similarity(target_analysis, analysis),
        })
        .collect();

    scored.sort_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then_with(|| a.track.id.cmp(&b.track.id))
            .then_with(|| a.track.path.cmp(&b.track.path))
    });
    scored.truncate(limit);
    scored
}

pub(crate) fn pair_similarity(a: &TrackAnalysis, b: &TrackAnalysis) -> f32 {
    let dsp_sim = dsp_similarity(a, b);
    let has_clap = a.clap_embedding.len() == clap::CLAP_EMBED_DIM
        && a.clap_embedding.len() == b.clap_embedding.len();
    let score = if has_clap {
        let cos = clap::cosine_similarity(&a.clap_embedding, &b.clap_embedding);
        let clap_sim = ((cos + 1.0) * 0.5).clamp(0.0, 1.0);
        0.65 * clap_sim + 0.35 * dsp_sim
    } else {
        dsp_sim
    };
    if score.is_finite() {
        score.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

fn dsp_similarity(a: &TrackAnalysis, b: &TrackAnalysis) -> f32 {
    let d_bpm = if a.bpm > 0.0 && b.bpm > 0.0 && a.bpm.is_finite() && b.bpm.is_finite() {
        ((a.bpm - b.bpm).abs() / 120.0).clamp(0.0, 1.0)
    } else {
        0.5
    };
    let d_key = circle_of_fifths_distance(a.key_root, &a.mode, b.key_root, &b.mode);
    let d_energy = unit_diff(a.energy, b.energy);
    let d_valence = unit_diff(a.valence, b.valence);
    let d_arousal = unit_diff(a.arousal, b.arousal);

    let mean_sq = (d_bpm * d_bpm
        + d_key * d_key
        + d_energy * d_energy
        + d_valence * d_valence
        + d_arousal * d_arousal)
        / 5.0;
    (1.0 - mean_sq.sqrt()).clamp(0.0, 1.0)
}

fn unit_diff(a: f32, b: f32) -> f32 {
    if a.is_finite() && b.is_finite() {
        (a - b).abs().clamp(0.0, 1.0)
    } else {
        0.5
    }
}

/// Normalized circle-of-fifths harmonic distance in `0.0..=1.0` (relative major/minor align).
fn circle_of_fifths_distance(root_a: u8, mode_a: &str, root_b: u8, mode_b: &str) -> f32 {
    let major_root = |root: u8, mode: &str| -> u8 {
        if mode.eq_ignore_ascii_case("minor") {
            (root + 3) % 12
        } else {
            root % 12
        }
    };
    let fifths_pos = |root: u8| -> u8 { (root * 7) % 12 };
    let pos_a = fifths_pos(major_root(root_a, mode_a));
    let pos_b = fifths_pos(major_root(root_b, mode_b));
    let raw = pos_a.abs_diff(pos_b);
    let steps = raw.min(12 - raw) as f32;
    let mode_penalty = if mode_a.eq_ignore_ascii_case(mode_b) {
        0.0
    } else {
        0.5
    };
    ((steps + mode_penalty) / 6.5).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use std::f32::consts::PI;

    use super::*;
    use crate::models::AnalysisFeatures;

    fn write_test_wav(path: &Path, sample_rate: u32, freq_hz: f32, seconds: f32) {
        let total = (sample_rate as f32 * seconds) as usize;
        let data_size = (total * 2) as u32;
        let mut bytes = Vec::with_capacity(44 + data_size as usize);
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&(36 + data_size).to_le_bytes());
        bytes.extend_from_slice(b"WAVE");
        bytes.extend_from_slice(b"fmt ");
        bytes.extend_from_slice(&16u32.to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes());
        bytes.extend_from_slice(&sample_rate.to_le_bytes());
        bytes.extend_from_slice(&(sample_rate * 2).to_le_bytes());
        bytes.extend_from_slice(&2u16.to_le_bytes());
        bytes.extend_from_slice(&16u16.to_le_bytes());
        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&data_size.to_le_bytes());
        for i in 0..total {
            let t = i as f32 / sample_rate as f32;
            let sample = 0.35 * (2.0 * PI * freq_hz * t).sin();
            bytes.extend_from_slice(&((sample * i16::MAX as f32) as i16).to_le_bytes());
        }
        std::fs::write(path, bytes).expect("write test wav");
    }

    fn make_analysis(
        id: i64,
        bpm: f32,
        key: (u8, &str),
        mood: (f32, f32, f32),
        embed: Vec<f32>,
    ) -> (Track, TrackAnalysis) {
        let (key_root, mode) = key;
        let (energy, valence, arousal) = mood;
        let track = Track {
            id,
            path: format!("/music/track_{id}.flac"),
            title: format!("Track {id}"),
            ..Track::default()
        };
        let analysis = TrackAnalysis {
            audio_hash: format!("hash_{id}"),
            track_path: track.path.clone(),
            file_size: 1000,
            file_mtime: 100,
            bpm,
            key_root,
            mode: mode.to_string(),
            key: key_label(key_root, mode),
            energy,
            valence,
            arousal,
            instrumentalness: 0.5,
            mood_label: "neutro".to_string(),
            mood_source: if embed.is_empty() {
                "dsp".to_string()
            } else {
                "clap+dsp".to_string()
            },
            mood_confidence: 0.8,
            tags: Vec::new(),
            clap_embedding: embed,
            sampled: false,
            analyzer_version: 1,
            analyzed_at: 0,
            features: AnalysisFeatures::default(),
        };
        (track, analysis)
    }

    #[test]
    fn mood_analyzer_falls_back_to_dsp_on_synthetic_wav() {
        let dir = std::env::temp_dir().join(format!("ciacco_mood_dsp_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp dir");
        let wav_path = dir.join("tone.wav");
        let empty_models = dir.join("models");
        std::fs::create_dir_all(&empty_models).expect("create models dir");
        write_test_wav(&wav_path, 44_100, 440.0, 2.5);

        let analyzer = MoodAnalyzer::new();
        assert_eq!(analyzer.supports_clap(), cfg!(target_os = "windows"));
        let (mood, source) = analyzer
            .analyze_track_with_source(&wav_path, &empty_models)
            .expect("analyze wav");

        let _ = std::fs::remove_dir_all(&dir);

        assert_eq!(source, "dsp");
        assert!(mood.embedding.is_empty());
        assert!((0.0..=1.0).contains(&mood.valence));
        assert!((0.0..=1.0).contains(&mood.energy));
        assert!((0.0..=1.0).contains(&mood.instrumentalness));
        assert!(mood.key.as_deref().is_some_and(|k| k.starts_with("A ")));
        assert!(!mood.tags.is_empty());
    }

    #[test]
    fn find_similar_tracks_scored_orders_by_clap_and_dsp_descending() {
        let mut target_emb = vec![0.0_f32; clap::CLAP_EMBED_DIM];
        target_emb[0] = 1.0;

        let mut close_emb = vec![0.0_f32; clap::CLAP_EMBED_DIM];
        close_emb[0] = 0.95;
        close_emb[1] = 0.312;

        let mut far_emb = vec![0.0_f32; clap::CLAP_EMBED_DIM];
        far_emb[0] = -0.8;
        far_emb[2] = 0.6;

        let target = make_analysis(1, 120.0, (0, "major"), (0.7, 0.7, 0.6), target_emb);
        let close = make_analysis(2, 122.0, (7, "major"), (0.68, 0.72, 0.58), close_emb);
        let mid = make_analysis(3, 120.0, (9, "minor"), (0.65, 0.65, 0.6), Vec::new());
        let far = make_analysis(4, 70.0, (6, "minor"), (0.15, 0.2, 0.2), far_emb);

        let ranked = find_similar_tracks_scored(&target, &[far, close, target.clone(), mid], 3);
        assert_eq!(ranked.len(), 3);
        assert_eq!(ranked[0].track.id, 2);
        assert_eq!(ranked[2].track.id, 4);
        assert!(ranked.windows(2).all(|w| w[0].score >= w[1].score));
        assert!(ranked
            .iter()
            .all(|item| (0.0..=1.0).contains(&item.score) && item.score.is_finite()));
    }
}
