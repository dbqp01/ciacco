#!/usr/bin/env python3
"""Measure a wav2vec2 CTC model as a forced aligner against LRCLIB word timing.

LRCLIB exposes `lyricsfile`, a YAML document with per-word `start_ms` for some
tracks. That timing is heuristic, not ground truth, but it is an independent
reference: this script aligns the same words with wav2vec2 and reports how far
the model's word boundaries land from it.

Setup:
    python -m venv <venv>
    <venv>/Scripts/python -m pip install torch transformers pyyaml numpy
    <venv>/Scripts/python -m pip install huggingface_hub

Usage:
    <venv>/Scripts/python scripts/lyrics/wav2vec2_align_bench.py \
        --audio C:/.../song.wav \
        --lrclib C:/.../lrclib.json \
        --out C:/.../wav2vec2_align.json

The audio must be 16 kHz mono PCM WAV.
"""

from __future__ import annotations

import argparse
import difflib
import json
import math
import re
import statistics
import sys
import unicodedata
import wave
from pathlib import Path

import numpy as np
import yaml

if hasattr(sys.stdout, "reconfigure"):
    sys.stdout.reconfigure(encoding="utf-8")

FRAME_SECONDS = 0.02  # wav2vec2: 16 kHz / 320 samples per frame
MAX_BASELINE_WORD_MS = 3000  # LRCLIB sometimes stretches the last word to song end


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--audio", required=True, help="16 kHz mono WAV")
    parser.add_argument("--lrclib", required=True, help="LRCLIB /api/get JSON")
    parser.add_argument(
        "--model",
        default="jonatasgrosman/wav2vec2-large-xlsr-53-spanish",
        help="HF model id or local directory",
    )
    parser.add_argument("--out", required=True, help="JSON report path")
    parser.add_argument("--window", type=float, default=30.0, help="max window seconds")
    parser.add_argument("--margin", type=float, default=0.3, help="audio margin seconds")
    parser.add_argument("--vosk-lrc", help="optional Ciacco enhanced LRC for comparison")
    parser.add_argument("--onnx", help="optional ONNX model path (skips PyTorch)")
    return parser.parse_args()


def read_lrc(path: Path) -> list[dict]:
    tag = re.compile(r"<(\d+):(\d+\.\d+)>([^<]*)<(\d+):(\d+\.\d+)>")
    words = []
    for line in path.read_text(encoding="utf-8").splitlines():
        for match in tag.finditer(line):
            text = match.group(3).strip()
            if not text:
                continue
            words.append(
                {
                    "text": text,
                    "start_s": int(match.group(1)) * 60 + float(match.group(2)),
                    "end_s": int(match.group(4)) * 60 + float(match.group(5)),
                }
            )
    return words


def normalize(text: str) -> str:
    decomposed = unicodedata.normalize("NFKD", text.lower())
    without_marks = "".join(char for char in decomposed if not unicodedata.combining(char))
    return re.sub(r"[^0-9a-z]+", "", without_marks)


def load_audio(path: Path) -> tuple[np.ndarray, int]:
    with wave.open(str(path), "rb") as handle:
        if handle.getnchannels() != 1 or handle.getframerate() != 16000:
            raise SystemExit("audio must be mono 16 kHz PCM WAV")
        frames = handle.readframes(handle.getnframes())
    return np.frombuffer(frames, dtype=np.int16).astype(np.float32) / 32768.0, 16000


def parse_lrclib(path: Path) -> tuple[list[dict], list[dict]]:
    payload = json.loads(path.read_text(encoding="utf-8"))
    document = yaml.safe_load(payload.get("lyricsfile") or "")
    lines: list[dict] = []
    for raw in (document or {}).get("lines") or []:
        words = []
        raw_words = raw.get("words") or []
        for index, word in enumerate(raw_words):
            start = word.get("start_ms")
            if start is None:
                continue
            end = (
                raw_words[index + 1].get("start_ms")
                if index + 1 < len(raw_words)
                else raw.get("end_ms")
            )
            if end is None:
                end = start
            words.append(
                {
                    "text": str(word.get("text", "")).strip(),
                    "start_ms": int(round(start)),
                    "end_ms": int(round(end)),
                }
            )
        if words:
            lines.append(
                {
                    "text": str(raw.get("text", "")).strip(),
                    "start_ms": int(round(raw.get("start_ms") or words[0]["start_ms"])),
                    "end_ms": int(round(raw.get("end_ms") or words[-1]["end_ms"])),
                    "words": words,
                }
            )
    synced = []
    for line in (payload.get("syncedLyrics") or "").splitlines():
        match = re.match(r"\[(\d+):(\d+\.\d+)\](.*)", line)
        if not match:
            continue
        start_ms = int((int(match.group(1)) * 60 + float(match.group(2))) * 1000)
        text = match.group(3).strip()
        if text:
            synced.append({"text": text, "start_ms": start_ms})
    return lines, synced


def clean_text(text: str) -> str:
    text = unicodedata.normalize("NFC", text.lower())
    text = re.sub(r"[^\w\sáéíóúüñ]", " ", text, flags=re.UNICODE)
    return re.sub(r"\s+", " ", text).strip()


def build_targets(tokenizer, text: str) -> tuple[list[int], list[dict]]:
    delimiter = tokenizer.word_delimiter_token or "|"
    delimiter_id = tokenizer.convert_tokens_to_ids(delimiter)
    vocab = tokenizer.get_vocab()
    targets: list[int] = []
    words: list[dict] = []
    for word in clean_text(text).split():
        ids = [vocab[char] for char in word if char in vocab]
        if not ids:
            continue
        if targets:
            targets.append(delimiter_id)
        start = len(targets)
        targets.extend(ids)
        words.append({"text": word, "token_start": start, "token_end": len(targets)})
    return targets, words


def ctc_align(log_probs: np.ndarray, targets: list[int], blank: int) -> list[int]:
    """Viterbi forced alignment over the CTC state graph; returns state per frame."""
    frames = log_probs.shape[0]
    count = len(targets)
    if count == 0 or frames == 0:
        return []
    states = 2 * count + 1
    logp = np.full((frames, states), -np.inf, dtype=np.float64)
    for state in range(states):
        if state % 2 == 0:
            logp[:, state] = log_probs[:, blank]
        else:
            logp[:, state] = log_probs[:, targets[state // 2]]

    back = np.zeros((frames, states), dtype=np.int8)
    dp = np.full(states, -np.inf, dtype=np.float64)
    dp[0] = logp[0, 0]
    if states > 1:
        dp[1] = logp[0, 1]
    for frame in range(1, frames):
        previous = dp
        dp = np.full(states, -np.inf, dtype=np.float64)
        for state in range(states):
            best = previous[state]
            move = 0
            if state > 0 and previous[state - 1] > best:
                best = previous[state - 1]
                move = 1
            if (
                state % 2 == 1
                and state > 1
                and targets[state // 2] != targets[state // 2 - 1]
                and previous[state - 2] > best
            ):
                best = previous[state - 2]
                move = 2
            dp[state] = best + logp[frame, state]
            back[frame, state] = move
    end = states - 1
    if states > 1 and dp[states - 2] > dp[states - 1]:
        end = states - 2
    path = [0] * frames
    state = end
    for frame in range(frames - 1, -1, -1):
        path[frame] = state
        state -= int(back[frame, state])
    return path


def word_spans(path: list[int], words: list[dict]) -> list[dict]:
    spans = []
    for word in words:
        first_state = word["token_start"] * 2 + 1
        last_state = word["token_end"] * 2 - 1
        frames = [index for index, state in enumerate(path) if first_state <= state <= last_state]
        spans.append(
            {
                "text": word["text"],
                "start_s": frames[0] * FRAME_SECONDS if frames else None,
                "end_s": (frames[-1] + 1) * FRAME_SECONDS if frames else None,
            }
        )
    return spans


def percentile(values: list[float], fraction: float) -> float:
    if not values:
        return float("nan")
    ordered = sorted(values)
    index = min(len(ordered) - 1, max(0, math.ceil(fraction * len(ordered)) - 1))
    return ordered[index]


def summarize(pairs: list[dict]) -> dict:
    starts = [abs(pair["pred"]["start_s"] * 1000 - pair["base"]["start_ms"]) for pair in pairs]
    timed = [
        pair
        for pair in pairs
        if pair["pred"]["start_s"] is not None
        and pair["pred"]["end_s"] is not None
        and pair["base"]["end_ms"] - pair["base"]["start_ms"] <= MAX_BASELINE_WORD_MS
    ]
    ends = [abs(pair["pred"]["end_s"] * 1000 - pair["base"]["end_ms"]) for pair in timed]
    durations = [
        pair["pred"]["end_s"] - pair["pred"]["start_s"]
        for pair in pairs
        if pair["pred"]["start_s"] is not None and pair["pred"]["end_s"] is not None
    ]
    return {
        "words": len(pairs),
        "start_median_ms": round(statistics.median(starts), 1) if starts else None,
        "start_p90_ms": round(percentile(starts, 0.9), 1) if starts else None,
        "start_over_500": sum(1 for delta in starts if delta > 500),
        "end_words": len(ends),
        "baseline_long_ends": len(pairs) - len(timed),
        "end_median_ms": round(statistics.median(ends), 1) if ends else None,
        "end_p90_ms": round(percentile(ends, 0.9), 1) if ends else None,
        "end_over_500": sum(1 for delta in ends if delta > 500),
        "non_positive_durations": sum(1 for duration in durations if duration <= 0),
    }


def align_window(
    model,
    processor,
    audio: np.ndarray,
    text: str,
    offset_s: float,
    onnx_session=None,
) -> list[dict]:
    if onnx_session is not None:
        inputs = processor(audio, sampling_rate=16000, return_tensors="np")
        name = onnx_session.get_inputs()[0].name
        logits = onnx_session.run(None, {name: inputs["input_values"]})[0][0]
        shifted = logits - logits.max(axis=-1, keepdims=True)
        log_probs = shifted - np.log(np.exp(shifted).sum(axis=-1, keepdims=True))
        blank = 0
    else:
        import torch

        inputs = processor(audio, sampling_rate=16000, return_tensors="pt")
        with torch.inference_mode():
            logits = model(inputs.input_values).logits[0]
        log_probs = torch.log_softmax(logits, dim=-1).cpu().numpy()
        blank = model.config.pad_token_id if model.config.pad_token_id is not None else 0
    targets, words = build_targets(processor.tokenizer, text)
    path = ctc_align(log_probs, targets, blank)
    spans = word_spans(path, words)
    for span in spans:
        if span["start_s"] is not None:
            span["start_s"] += offset_s
            span["end_s"] += offset_s
    return spans


def pair_by_index(predicted: list[dict], baseline: list[dict]) -> list[dict]:
    pairs = []
    for pred, base in zip(predicted, baseline):
        if pred["start_s"] is None or pred["end_s"] is None:
            continue
        if normalize(pred["text"]) != normalize(base["text"]):
            continue
        pairs.append({"pred": pred, "base": base})
    return pairs


def pair_words(predicted: list[dict], baseline: list[dict]) -> list[dict]:
    left = [normalize(word["text"]) for word in baseline]
    right = [normalize(word["text"]) for word in predicted]
    matcher = difflib.SequenceMatcher(None, left, right, autojunk=False)
    pairs = []
    for tag, i1, i2, j1, j2 in matcher.get_opcodes():
        if tag != "equal":
            continue
        for offset in range(i2 - i1):
            pairs.append({"base": baseline[i1 + offset], "pred": predicted[j1 + offset]})
    return pairs


def baseline_words(lines: list[dict]) -> list[dict]:
    return [word for line in lines for word in line["words"]]


def main() -> int:
    args = parse_args()
    from transformers import Wav2Vec2ForCTC, Wav2Vec2Processor

    audio, _ = load_audio(Path(args.audio))
    lines, synced = parse_lrclib(Path(args.lrclib))
    processor = Wav2Vec2Processor.from_pretrained(args.model)
    onnx_session = None
    if args.onnx:
        import onnxruntime as ort

        onnx_session = ort.InferenceSession(args.onnx, providers=["CPUExecutionProvider"])
        model = None
    else:
        model = Wav2Vec2ForCTC.from_pretrained(args.model).eval()

    windows = []
    current: list[dict] = []
    for line in lines:
        line_end = line["words"][-1]["end_ms"]
        if current and line_end / 1000 - current[0]["start_ms"] / 1000 > args.window:
            windows.append(current)
            current = []
        current.append(line)
    if current:
        windows.append(current)

    predicted: list[dict] = []
    for window in windows:
        start = max(0.0, window[0]["start_ms"] / 1000 - args.margin)
        end = window[-1]["words"][-1]["end_ms"] / 1000 + args.margin
        text = " ".join(line["text"] for line in window)
        chunk = audio[int(start * 16000) : int(end * 16000)]
        predicted.extend(align_window(model, processor, chunk, text, start, onnx_session))

    base = baseline_words(lines)
    pairs = pair_words(predicted, base)
    by_time = {
        "verse": [p for p in pairs if p["base"]["start_ms"] < 47_000],
        "background_vocals": [
            p for p in pairs if 47_000 <= p["base"]["start_ms"] < 60_000
        ],
        "chorus": [p for p in pairs if 60_000 <= p["base"]["start_ms"] < 107_000],
        "second_background": [
            p for p in pairs if 107_000 <= p["base"]["start_ms"] < 120_000
        ],
        "late": [p for p in pairs if 120_000 <= p["base"]["start_ms"] < 170_000],
        "outro": [p for p in pairs if p["base"]["start_ms"] >= 170_000],
    }
    report = {
        "audio": args.audio,
        "model": args.model,
        "window": args.window,
        "words": len(base),
        "predicted": len(predicted),
        "pairs": len(pairs),
        "overall": summarize(pairs),
        "sections": {name: summarize(group) for name, group in by_time.items() if group},
        "vosk_vs_lrclib": None,
        "outro_lines": [],
        "notes": "LRCLIB word timing is heuristic, not ground truth.",
    }
    if args.vosk_lrc:
        report["vosk_vs_lrclib"] = summarize(pair_words(read_lrc(Path(args.vosk_lrc)), base))

    outro = [line for line in synced if line["start_ms"] >= 170_000]
    if outro:
        text = " ".join(line["text"] for line in outro)
        start = max(0.0, outro[0]["start_ms"] / 1000 - args.margin)
        end = min(len(audio) / 16000, outro[-1]["start_ms"] / 1000 + 8.0)
        spans = align_window(
            model,
            processor,
            audio[int(start * 16000) : int(end * 16000)],
            text,
            start,
            onnx_session,
        )
        index = 0
        for line in outro:
            tokens = clean_text(line["text"]).split()
            if not tokens or index >= len(spans):
                continue
            span = spans[index]
            if span["start_s"] is not None:
                report["outro_lines"].append(
                    {
                        "text": line["text"],
                        "lrclib_start_s": line["start_ms"] / 1000,
                        "predicted_start_s": round(span["start_s"], 3),
                        "delta_ms": round((span["start_s"] * 1000) - line["start_ms"]),
                    }
                )
            index += len(tokens)

    out = Path(args.out)
    out.write_text(json.dumps(report, ensure_ascii=False, indent=2), encoding="utf-8")
    print(
        "words={words} pairs={pairs} start median={sm} p90={sp} >500={over}".format(
            words=report["words"],
            pairs=report["pairs"],
            sm=report["overall"]["start_median_ms"],
            sp=report["overall"]["start_p90_ms"],
            over=report["overall"]["start_over_500"],
        )
    )
    for name, stats in report["sections"].items():
        print(
            f"  {name:18} n={stats['words']:3} start={stats['start_median_ms']:7}ms "
            f"p90={stats['start_p90_ms']:7}ms >500={stats['start_over_500']:3}"
        )
    if report["vosk_vs_lrclib"]:
        vosk = report["vosk_vs_lrclib"]
        print(
            f"  vosk vs lrclib     n={vosk['words']:3} start={vosk['start_median_ms']:7}ms "
            f"p90={vosk['start_p90_ms']:7}ms >500={vosk['start_over_500']:3}"
        )
    for line in report["outro_lines"]:
        print(
            f"  outro {line['text']!r:45} lrclib={line['lrclib_start_s']:7.2f} "
            f"pred={line['predicted_start_s']:7.2f} d={line['delta_ms']:5}ms"
        )
    print(f"report={out}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
