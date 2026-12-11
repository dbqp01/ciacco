#!/usr/bin/env python3
"""Compare Rust alignment spans against the LRCLIB word-timing baseline.

Prints the same metrics as wav2vec2_align_bench.py so a Rust run can be checked
against the Python benchmark report.

Usage:
    python scripts/lyrics/compare_align_pred.py \
        --pred C:/.../wav2vec2_apoc_rust.json \
        --lrclib C:/.../lrclib_apoc.json \
        [--vosk-lrc C:/.../apocalipsis_auto_ref.lrc]
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import wav2vec2_align_bench as bench  # noqa: E402

SECTIONS = [
    ("verse", 0, 47_000),
    ("background_vocals", 47_000, 60_000),
    ("chorus", 60_000, 107_000),
    ("second_background", 107_000, 120_000),
    ("late", 120_000, 170_000),
    ("outro", 170_000, None),
]


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--pred", required=True)
    parser.add_argument("--lrclib", required=True)
    parser.add_argument("--vosk-lrc")
    args = parser.parse_args()

    pred = json.loads(Path(args.pred).read_text(encoding="utf-8"))
    predicted = [span for window in pred["windows"] for span in window]
    lines, synced = bench.parse_lrclib(Path(args.lrclib))
    base = bench.baseline_words(lines)
    pairs = bench.pair_words(predicted, base)
    overall = bench.summarize(pairs)

    print(
        f"words={len(base)} pairs={len(pairs)} start median={overall['start_median_ms']} "
        f"p90={overall['start_p90_ms']} >500={overall['start_over_500']}"
    )
    for name, low, high in SECTIONS:
        group = [
            pair
            for pair in pairs
            if pair["base"]["start_ms"] >= low
            and (high is None or pair["base"]["start_ms"] < high)
        ]
        if not group:
            continue
        stats = bench.summarize(group)
        print(
            f"  {name:18} n={stats['words']:3} start={stats['start_median_ms']:7}ms "
            f"p90={stats['start_p90_ms']:7}ms >500={stats['start_over_500']:3}"
        )
    if args.vosk_lrc:
        vosk = bench.summarize(bench.pair_words(bench.read_lrc(Path(args.vosk_lrc)), base))
        print(
            f"  vosk vs lrclib     n={vosk['words']:3} start={vosk['start_median_ms']:7}ms "
            f"p90={vosk['start_p90_ms']:7}ms >500={vosk['start_over_500']:3}"
        )

    spans = pred.get("outro") or []
    index = 0
    for line in synced:
        if line["start_ms"] < 170_000:
            continue
        tokens = bench.clean_text(line["text"]).split()
        if not tokens or index >= len(spans):
            continue
        span = spans[index]
        if span["start_s"] is not None:
            delta = round(span["start_s"] * 1000 - line["start_ms"])
            print(
                f"  outro {line['text']!r:45} lrclib={line['start_ms'] / 1000:7.2f} "
                f"pred={span['start_s']:7.2f} d={delta:5}ms"
            )
        index += len(tokens)

    print(f"elapsed_ms={pred.get('elapsed_ms')} per_window_ms={pred.get('per_window_ms')}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
