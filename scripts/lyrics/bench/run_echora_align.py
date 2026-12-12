#!/usr/bin/env python3
"""Force-align a plain lyric with Echora's singing CTC aligner.

Usage: run_echora_align.py <model_dir> <audio16k.wav> <reference.txt> <out.json>
The text is lowercased, accents stripped and mapped to Echora's a-z vocab.
"""
from __future__ import annotations

import json
import sys
import time
import unicodedata
from pathlib import Path

import numpy as np
import torch
from transformers import Wav2Vec2ForCTC

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
import wav2vec2_align_bench as bench  # noqa: E402

BLANK = 29
WINDOW = 30.0
OVERLAP = 2.0
FRAME = 0.02


def normalize(samples: np.ndarray) -> np.ndarray:
    return ((samples - samples.mean()) / (samples.std() + 1e-7)).astype(np.float32)


def fold(word: str) -> str:
    text = unicodedata.normalize("NFKD", word.lower())
    return "".join(char for char in text if "a" <= char <= "z" or char == "'")


def main() -> int:
    model_dir, audio_path, ref_path, out_path = map(Path, sys.argv[1:5])
    vocab = json.loads((model_dir / "vocab.json").read_text(encoding="utf-8"))
    delimiter = vocab["|"]

    audio, rate = bench.load_audio(audio_path)
    assert rate == 16_000
    targets: list[int] = []
    words: list[dict] = []
    lines: list[dict] = []
    for line_index, line in enumerate(ref_path.read_text(encoding="utf-8").splitlines()):
        line_words = []
        for word in bench.clean_text(line).split():
            ids = [vocab[char] for char in fold(word) if char in vocab]
            if not ids:
                continue
            if targets:
                targets.append(delimiter)
            line_words.append(
                {
                    "text": word,
                    "line": line_index,
                    "token_start": len(targets),
                    "token_end": len(targets) + len(ids),
                }
            )
            targets.extend(ids)
        if line_words:
            words.extend(line_words)
            lines.append({"index": line_index, "text": line.strip()})

    started = time.perf_counter()
    model = Wav2Vec2ForCTC.from_pretrained(model_dir, local_files_only=True)
    model.eval()
    print(f"model loaded in {time.perf_counter() - started:.1f}s", flush=True)

    duration = len(audio) / 16_000
    skip_frames = round(OVERLAP / FRAME)
    chunks = []
    start = 0.0
    while True:
        end = min(start + WINDOW, duration)
        chunk = normalize(audio[int(start * 16_000) : int(end * 16_000)])
        with torch.inference_mode():
            logits = model(torch.from_numpy(chunk)[None, :]).logits[0].numpy()
        skip = min(skip_frames, logits.shape[0]) if start > 0 else 0
        chunks.append(logits[skip:])
        print(f"chunk {start:.0f}-{end:.0f}s frames={logits.shape[0]}", flush=True)
        if end >= duration:
            break
        start += WINDOW - OVERLAP

    logits = np.concatenate(chunks, axis=0)
    shifted = logits - logits.max(axis=1, keepdims=True)
    log_probs = shifted - np.log(np.exp(shifted).sum(axis=1, keepdims=True))

    started = time.perf_counter()
    path = bench.ctc_align(log_probs, targets, BLANK)
    spans = bench.word_spans(path, words)
    for span, word in zip(spans, words):
        span["line"] = word["line"]
    line_starts = []
    for line in lines:
        line_words = [span for span in spans if span["line"] == line["index"]]
        started_words = [span for span in line_words if span["start_s"] is not None]
        line_starts.append(
            {
                "text": line["text"],
                "start_s": started_words[0]["start_s"] if started_words else None,
                "end_s": started_words[-1]["end_s"] if started_words else None,
            }
        )
    print(f"viterbi in {time.perf_counter() - started:.1f}s", flush=True)
    print(
        json.dumps(
            {
                "words": len(words),
                "aligned": sum(span["start_s"] is not None for span in spans),
                "frames": log_probs.shape[0],
                "seconds": round(duration, 2),
            },
            ensure_ascii=False,
        ),
        flush=True,
    )
    out_path.write_text(
        json.dumps({"lines": line_starts, "words": spans}, ensure_ascii=False),
        encoding="utf-8",
    )
    for line in line_starts:
        if line["start_s"] is not None:
            print(f"{line['start_s']:7.2f} {line['text'][:80]}", flush=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
