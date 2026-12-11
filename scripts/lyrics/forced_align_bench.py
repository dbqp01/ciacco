#!/usr/bin/env python3
"""Compare a forced aligner's word boundaries with Ciacco's current LRC.

This is a measurement tool, not part of the app. It runs Qwen3-ForcedAligner
(ONNX) over a track and the same reference lyric Ciacco used, then pairs the
words against an enhanced LRC produced by the current Vosk + DP pipeline.

Setup:
    python -m venv <venv>
    <venv>/Scripts/python -m pip install qwen-asr

Usage:
    <venv>/Scripts/python scripts/lyrics/forced_align_bench.py \
        --audio C:/.../song.wav \
        --text C:/.../reference.txt \
        --lrc C:/.../ciacco.lrc \
        --out C:/.../qwen_align.json

The LRC must carry A2 word tags: <mm:ss.xx>word<mm:ss.xx>.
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

if hasattr(sys.stdout, "reconfigure"):
    sys.stdout.reconfigure(encoding="utf-8")

WORD_TAG = re.compile(r"<(\d+):(\d+\.\d+)>([^<]*)<(\d+):(\d+\.\d+)>")


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--audio", required=True, help="16 kHz mono WAV")
    parser.add_argument("--text", required=True, help="reference lyric, one line per phrase")
    parser.add_argument("--lrc", required=True, help="Ciacco enhanced LRC to compare against")
    parser.add_argument(
        "--model",
        default="Qwen/Qwen3-ForcedAligner-0.6B",
        help="HF model id or local directory",
    )
    parser.add_argument("--language", default="Spanish")
    parser.add_argument("--out", required=True, help="JSON report path")
    return parser.parse_args()


def lrc_seconds(minutes: str, seconds: str) -> float:
    return int(minutes) * 60.0 + float(seconds)


def read_lrc(path: Path) -> list[dict]:
    words = []
    for line in path.read_text(encoding="utf-8").splitlines():
        for match in WORD_TAG.finditer(line):
            text = match.group(3).strip()
            if not text:
                continue
            words.append(
                {
                    "text": text,
                    "start_s": lrc_seconds(match.group(1), match.group(2)),
                    "end_s": lrc_seconds(match.group(4), match.group(5)),
                }
            )
    return words


def normalize(text: str) -> str:
    decomposed = unicodedata.normalize("NFKD", text.lower())
    without_marks = "".join(char for char in decomposed if not unicodedata.combining(char))
    return re.sub(r"[^0-9a-z]+", "", without_marks)


def audio_duration(path: Path) -> float:
    with wave.open(str(path), "rb") as handle:
        return handle.getnframes() / float(handle.getframerate())


def field(item, name):
    if isinstance(item, dict):
        return item.get(name)
    return getattr(item, name, None)


def qwen_words(audio: str, text: str, model: str, language: str) -> tuple[list[dict], dict]:
    import torch
    from qwen_asr import Qwen3ForcedAligner

    # CPU measurement: boundaries do not depend on the execution provider.
    # The app would use the ONNX export (there is a q4 build of this model).
    aligner = Qwen3ForcedAligner.from_pretrained(
        model,
        device_map="cpu",
        dtype=torch.float32,
    )
    results = aligner.align(audio=audio, text=text, language=language)
    items = results[0]
    raw = []
    for item in items:
        word = field(item, "text")
        start = field(item, "start_time")
        end = field(item, "end_time")
        if word is None or start is None or end is None:
            continue
        raw.append({"text": str(word), "start_s": float(start), "end_s": float(end)})

    duration = audio_duration(Path(audio))
    scale = 1.0
    if raw:
        largest = max(word["end_s"] for word in raw)
        if largest > duration * 1.5 and largest / 1000.0 <= duration * 1.5:
            scale = 1.0 / 1000.0
    if scale != 1.0:
        for word in raw:
            word["start_s"] *= scale
            word["end_s"] *= scale
    return raw, {"raw_count": len(items), "time_scale": scale, "duration_s": duration}


def pair_words(reference: list[dict], candidate: list[dict]) -> list[dict]:
    left = [normalize(word["text"]) for word in reference]
    right = [normalize(word["text"]) for word in candidate]
    matcher = difflib.SequenceMatcher(None, left, right, autojunk=False)
    pairs = []
    for tag, i1, i2, j1, j2 in matcher.get_opcodes():
        if tag != "equal":
            continue
        for offset in range(i2 - i1):
            pairs.append((reference[i1 + offset], candidate[j1 + offset]))
    return pairs


def percentile(values: list[float], fraction: float) -> float:
    if not values:
        return float("nan")
    ordered = sorted(values)
    index = min(len(ordered) - 1, max(0, math.ceil(fraction * len(ordered)) - 1))
    return ordered[index]


def summarize(words: list[dict]) -> dict:
    starts = [word["start_s"] for word in words]
    durations = [word["end_s"] - word["start_s"] for word in words]
    backwards = sum(1 for previous, current in zip(starts, starts[1:]) if current < previous)
    negative = sum(1 for duration in durations if duration <= 0)
    return {
        "words": len(words),
        "backwards_starts": backwards,
        "non_positive_durations": negative,
        "duration_over_3s": sum(1 for duration in durations if duration > 3.0),
        "last_start_s": starts[-1] if starts else None,
    }


def main() -> int:
    args = parse_args()
    audio = Path(args.audio)
    reference_text = Path(args.text).read_text(encoding="utf-8").strip()
    lrc_words = read_lrc(Path(args.lrc))
    candidate, run_info = qwen_words(args.audio, reference_text, args.model, args.language)
    pairs = pair_words(lrc_words, candidate)

    start_deltas = [abs(candidate_word["start_s"] - lrc_word["start_s"]) * 1000.0 for lrc_word, candidate_word in pairs]
    end_deltas = [abs(candidate_word["end_s"] - lrc_word["end_s"]) * 1000.0 for lrc_word, candidate_word in pairs]
    large_starts = sum(1 for delta in start_deltas if delta > 500.0)
    large_ends = sum(1 for delta in end_deltas if delta > 500.0)

    report = {
        "audio": str(audio),
        "model": args.model,
        "language": args.language,
        "run": run_info,
        "candidate": summarize(candidate),
        "lrc": summarize(lrc_words),
        "pairs": len(pairs),
        "unmatched_candidate": len(candidate) - len(pairs),
        "unmatched_lrc": len(lrc_words) - len(pairs),
        "candidate_words": candidate,
        "lrc_words": lrc_words,
        "start_delta_ms": {
            "median": statistics.median(start_deltas) if start_deltas else None,
            "p90": percentile(start_deltas, 0.9),
            "over_500": large_starts,
        },
        "end_delta_ms": {
            "median": statistics.median(end_deltas) if end_deltas else None,
            "p90": percentile(end_deltas, 0.9),
            "over_500": large_ends,
        },
        "tail": [
            {
                "lrc": lrc_word,
                "candidate": candidate_word,
                "delta_start_ms": round((candidate_word["start_s"] - lrc_word["start_s"]) * 1000.0),
                "delta_end_ms": round((candidate_word["end_s"] - lrc_word["end_s"]) * 1000.0),
            }
            for lrc_word, candidate_word in pairs[-24:]
        ],
    }

    out = Path(args.out)
    out.write_text(json.dumps(report, ensure_ascii=False, indent=2), encoding="utf-8")

    print(
        f"candidate={report['candidate']['words']} lrc={report['lrc']['words']} "
        f"pairs={report['pairs']} unmatched(candidate/lrc)="
        f"{report['unmatched_candidate']}/{report['unmatched_lrc']}"
    )
    print(
        "start delta ms: median={:.0f} p90={:.0f} >500ms={} | "
        "end delta ms: median={:.0f} p90={:.0f} >500ms={}".format(
            report["start_delta_ms"]["median"] or 0.0,
            report["start_delta_ms"]["p90"],
            large_starts,
            report["end_delta_ms"]["median"] or 0.0,
            report["end_delta_ms"]["p90"],
            large_ends,
        )
    )
    print(
        "backwards starts: candidate={} lrc={} | non-positive durations: candidate={} lrc={} | "
        "durations >3s: candidate={} lrc={}".format(
            report["candidate"]["backwards_starts"],
            report["lrc"]["backwards_starts"],
            report["candidate"]["non_positive_durations"],
            report["lrc"]["non_positive_durations"],
            report["candidate"]["duration_over_3s"],
            report["lrc"]["duration_over_3s"],
        )
    )
    print("tail (lrc start -> candidate start):")
    for row in report["tail"]:
        print(
            f"  {row['lrc']['text']!r:>14} {row['lrc']['start_s']:8.3f} -> "
            f"{row['candidate']['start_s']:8.3f}  "
            f"Δstart={row['delta_start_ms']:5d}ms Δend={row['delta_end_ms']:5d}ms"
        )
    print(f"report={out}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
