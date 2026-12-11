//! Throwaway prototype: wav2vec2 CTC forced alignment through ONNX Runtime.
//!
//! Mirrors scripts/lyrics/wav2vec2_align_bench.py (window grouping, audio
//! normalization, CTC Viterbi) to check that a Rust implementation with the
//! int8 ONNX model reproduces the Python benchmark results.
//!
//! Usage:
//!   cargo run --release --manifest-path scripts/lyrics/align-proto/Cargo.toml -- \
//!     --wav C:/.../song.wav \
//!     --model C:/.../wav2vec2-onnx-int8/onnx/model_int8.onnx \
//!     --vocab C:/.../wav2vec2-onnx-int8/vocab.json \
//!     --dll C:/.../onnxruntime/capi/onnxruntime.dll \
//!     --spec C:/.../windows_apoc.json \
//!     --out C:/.../wav2vec2_apoc_rust.json

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Instant;

use ort::session::Session;
use ort::value::TensorRef;
use serde::{Deserialize, Serialize};

const SAMPLE_RATE: f32 = 16_000.0;
const FRAME_SECONDS: f32 = 0.02;

#[derive(Deserialize)]
struct Spec {
    #[serde(default)]
    full_text: Option<String>,
    #[serde(default)]
    window: f32,
    #[serde(default)]
    overlap: f32,
    #[serde(default)]
    windows: Vec<Window>,
    #[serde(default)]
    outro: Option<Window>,
}

#[derive(Deserialize)]
struct Window {
    start_s: f32,
    end_s: f32,
    text: String,
}

#[derive(Serialize)]
struct Span {
    text: String,
    start_s: Option<f32>,
    end_s: Option<f32>,
}

#[derive(Serialize)]
struct Report {
    model: String,
    load_ms: u128,
    elapsed_ms: u128,
    per_window_ms: Vec<u128>,
    windows: Vec<Vec<Span>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    outro: Option<Vec<Span>>,
}

struct TargetWord {
    text: String,
    token_start: usize,
    token_end: usize,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut wav_path = PathBuf::new();
    let mut model_path = PathBuf::new();
    let mut vocab_path = PathBuf::new();
    let mut dll_path = PathBuf::new();
    let mut spec_path = PathBuf::new();
    let mut out_path = PathBuf::new();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let value = args.next().ok_or_else(|| format!("{arg} needs a value"))?;
        match arg.as_str() {
            "--wav" => wav_path = value.into(),
            "--model" => model_path = value.into(),
            "--vocab" => vocab_path = value.into(),
            "--dll" => dll_path = value.into(),
            "--spec" => spec_path = value.into(),
            "--out" => out_path = value.into(),
            other => return Err(format!("unknown argument {other}").into()),
        }
    }

    let spec: Spec = serde_json::from_str(&std::fs::read_to_string(&spec_path)?)?;
    let vocab: HashMap<String, i64> = serde_json::from_str(&std::fs::read_to_string(&vocab_path)?)?;
    let audio = read_wav(&wav_path)?;

    let load_start = Instant::now();
    let env = ort::init_from(&dll_path)?.build()?;
    let mut session = Session::builder(&env)?.commit_from_file(&model_path)?;
    let load_ms = load_start.elapsed().as_millis();

    let align_start = Instant::now();
    let mut per_window_ms = Vec::with_capacity(spec.windows.len() + 1);
    let (windows, outro) = match &spec.full_text {
        Some(text) => {
            let tick = Instant::now();
            let spans = align_full(
                &mut session,
                &audio,
                text,
                spec.window.max(1.0),
                spec.overlap.max(0.0),
                &vocab,
            )?;
            per_window_ms.push(tick.elapsed().as_millis());
            (vec![spans], None)
        }
        None => {
            let mut windows = Vec::with_capacity(spec.windows.len());
            for window in &spec.windows {
                let tick = Instant::now();
                windows.push(align_window(&mut session, &audio, window, &vocab)?);
                per_window_ms.push(tick.elapsed().as_millis());
            }
            let outro = match &spec.outro {
                Some(window) => {
                    let tick = Instant::now();
                    let spans = align_window(&mut session, &audio, window, &vocab)?;
                    per_window_ms.push(tick.elapsed().as_millis());
                    Some(spans)
                }
                None => None,
            };
            (windows, outro)
        }
    };

    let report = Report {
        model: model_path.display().to_string(),
        load_ms,
        elapsed_ms: align_start.elapsed().as_millis(),
        per_window_ms,
        windows,
        outro,
    };
    std::fs::write(&out_path, serde_json::to_string_pretty(&report)?)?;
    println!(
        "windows={} load={}ms align={}ms out={}",
        report.windows.len(),
        report.load_ms,
        report.elapsed_ms,
        out_path.display()
    );
    Ok(())
}

fn read_wav(path: &PathBuf) -> Result<Vec<f32>, Box<dyn std::error::Error>> {
    let mut reader = hound::WavReader::open(path)?;
    let spec = reader.spec();
    if spec.sample_rate != SAMPLE_RATE as u32 || spec.channels != 1 || spec.bits_per_sample != 16 {
        return Err(format!("expected 16 kHz mono 16-bit WAV, got {spec:?}").into());
    }
    Ok(reader
        .samples::<i16>()
        .map(|sample| sample.map(|value| value as f32 / 32768.0))
        .collect::<Result<Vec<f32>, _>>()?)
}

fn align_window(
    session: &mut Session,
    audio: &[f32],
    window: &Window,
    vocab: &HashMap<String, i64>,
) -> Result<Vec<Span>, Box<dyn std::error::Error>> {
    let start = ((window.start_s * SAMPLE_RATE) as usize).min(audio.len());
    let end = ((window.end_s * SAMPLE_RATE) as usize).min(audio.len());
    let (logits, frames, classes) = infer_logits(session, &audio[start..end])?;
    let (targets, words) = build_targets(vocab, &window.text);
    let path = ctc_align(&logits, frames, classes, &targets, 0);
    Ok(word_spans(&path, &words, frames, window.start_s))
}

/// Align the whole lyric with fixed overlapping windows: infer each window,
/// stitch the logits (dropping the overlap already seen), then one Viterbi.
fn align_full(
    session: &mut Session,
    audio: &[f32],
    text: &str,
    window_s: f32,
    overlap_s: f32,
    vocab: &HashMap<String, i64>,
) -> Result<Vec<Span>, Box<dyn std::error::Error>> {
    let duration_s = audio.len() as f32 / SAMPLE_RATE;
    let step = (window_s - overlap_s).max(0.5);
    let skip_frames = (overlap_s / FRAME_SECONDS).round() as usize;
    let mut all_logits = Vec::new();
    let mut total_frames = 0usize;
    let mut classes = 0usize;
    let mut start = 0.0f32;
    loop {
        let end = (start + window_s).min(duration_s);
        let first = ((start * SAMPLE_RATE) as usize).min(audio.len());
        let last = ((end * SAMPLE_RATE) as usize).min(audio.len());
        let (logits, frames, width) = infer_logits(session, &audio[first..last])?;
        if classes == 0 {
            classes = width;
        } else if width != classes {
            return Err("logits class count changed between windows".into());
        }
        let skip = if start > 0.0 {
            skip_frames.min(frames)
        } else {
            0
        };
        all_logits.extend_from_slice(&logits[skip * width..]);
        total_frames += frames - skip;
        if end >= duration_s {
            break;
        }
        start += step;
    }

    let (targets, words) = build_targets(vocab, text);
    let path = ctc_align(&all_logits, total_frames, classes, &targets, 0);
    Ok(word_spans(&path, &words, total_frames, 0.0))
}

fn infer_logits(
    session: &mut Session,
    samples: &[f32],
) -> Result<(Vec<f32>, usize, usize), Box<dyn std::error::Error>> {
    let normalized = normalize(samples);
    let input = TensorRef::from_array_view(([1usize, normalized.len()], normalized.as_slice()))?;
    let outputs = session.run(ort::inputs!["input_values" => input])?;
    let (shape, logits) = outputs["logits"].try_extract_tensor::<f32>()?;
    let dims = &**shape;
    if dims.len() != 3 || dims[0] != 1 || dims[2] <= 0 {
        return Err(format!("unexpected logits shape {dims:?}").into());
    }
    let frames = dims[1] as usize;
    let classes = dims[2] as usize;
    if logits.len() != frames * classes {
        return Err("logits shape does not match data length".into());
    }
    Ok((logits.to_vec(), frames, classes))
}

fn normalize(samples: &[f32]) -> Vec<f32> {
    if samples.is_empty() {
        return Vec::new();
    }
    let count = samples.len() as f64;
    let mean = samples.iter().map(|&value| value as f64).sum::<f64>() / count;
    let variance = samples
        .iter()
        .map(|&value| {
            let delta = value as f64 - mean;
            delta * delta
        })
        .sum::<f64>()
        / count;
    let denominator = (variance + 1e-7).sqrt() as f32;
    samples
        .iter()
        .map(|&value| (value - mean as f32) / denominator)
        .collect()
}

fn clean_words(text: &str) -> Vec<String> {
    let mut cleaned = String::with_capacity(text.len());
    for character in text.to_lowercase().chars() {
        if character.is_alphanumeric() {
            cleaned.push(character);
        } else {
            cleaned.push(' ');
        }
    }
    cleaned.split_whitespace().map(str::to_string).collect()
}

fn build_targets(vocab: &HashMap<String, i64>, text: &str) -> (Vec<i64>, Vec<TargetWord>) {
    let delimiter = vocab.get("|").copied().unwrap_or(4);
    let mut targets = Vec::new();
    let mut words = Vec::new();
    for word in clean_words(text) {
        let ids: Vec<i64> = word
            .chars()
            .filter_map(|character| vocab.get(&character.to_string()).copied())
            .collect();
        if ids.is_empty() {
            continue;
        }
        if !targets.is_empty() {
            targets.push(delimiter);
        }
        let start = targets.len();
        targets.extend_from_slice(&ids);
        words.push(TargetWord {
            text: word,
            token_start: start,
            token_end: targets.len(),
        });
    }
    (targets, words)
}

/// CTC Viterbi forced alignment over the known target sequence; returns the
/// state visited at every frame.
fn ctc_align(
    logits: &[f32],
    frames: usize,
    classes: usize,
    targets: &[i64],
    blank: i64,
) -> Vec<usize> {
    if targets.is_empty() || frames == 0 {
        return Vec::new();
    }
    let states = targets.len() * 2 + 1;
    let mut back = vec![0u8; frames * states];
    let mut emissions = vec![0f32; classes];
    let mut prev = vec![f32::NEG_INFINITY; states];
    let mut current = vec![f32::NEG_INFINITY; states];

    fill_emissions(&logits[..classes], &mut emissions);
    prev[0] = emissions[blank as usize];
    if states > 1 {
        prev[1] = emissions[targets[0] as usize];
    }

    for frame in 1..frames {
        fill_emissions(
            &logits[frame * classes..(frame + 1) * classes],
            &mut emissions,
        );
        for state in 0..states {
            let mut best = prev[state];
            let mut movement = 0u8;
            if state > 0 && prev[state - 1] > best {
                best = prev[state - 1];
                movement = 1;
            }
            if state % 2 == 1
                && state > 1
                && targets[state / 2] != targets[state / 2 - 1]
                && prev[state - 2] > best
            {
                best = prev[state - 2];
                movement = 2;
            }
            let token = if state % 2 == 0 {
                blank
            } else {
                targets[state / 2]
            };
            current[state] = best + emissions[token as usize];
            back[frame * states + state] = movement;
        }
        std::mem::swap(&mut prev, &mut current);
    }

    let mut state = states - 1;
    if states > 1 && prev[states - 2] > prev[states - 1] {
        state = states - 2;
    }
    let mut path = vec![0usize; frames];
    for frame in (0..frames).rev() {
        path[frame] = state;
        state -= back[frame * states + state] as usize;
    }
    path
}

fn fill_emissions(row: &[f32], emissions: &mut [f32]) {
    let max = row.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let sum: f32 = row.iter().map(|value| (value - max).exp()).sum();
    let log_sum = sum.ln();
    for (slot, value) in emissions.iter_mut().zip(row) {
        *slot = value - max - log_sum;
    }
}

fn word_spans(path: &[usize], words: &[TargetWord], frames: usize, offset_s: f32) -> Vec<Span> {
    let mut token_word = vec![usize::MAX; words.last().map_or(0, |word| word.token_end)];
    for (index, word) in words.iter().enumerate() {
        for slot in token_word
            .iter_mut()
            .take(word.token_end)
            .skip(word.token_start)
        {
            *slot = index;
        }
    }
    let mut first = vec![usize::MAX; words.len()];
    let mut last = vec![usize::MAX; words.len()];
    for frame in (0..frames).rev() {
        let state = path[frame];
        if state % 2 == 1 {
            let word = token_word[state / 2];
            if word != usize::MAX {
                if last[word] == usize::MAX {
                    last[word] = frame;
                }
                first[word] = frame;
            }
        }
    }
    words
        .iter()
        .enumerate()
        .map(|(index, word)| Span {
            text: word.text.clone(),
            start_s: (first[index] != usize::MAX)
                .then(|| first[index] as f32 * FRAME_SECONDS + offset_s),
            end_s: (last[index] != usize::MAX)
                .then(|| (last[index] + 1) as f32 * FRAME_SECONDS + offset_s),
        })
        .collect()
}
