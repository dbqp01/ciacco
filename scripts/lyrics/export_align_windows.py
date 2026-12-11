#!/usr/bin/env python3
"""Export window specs for the Rust wav2vec2 alignment prototype.

Reuses the same LRCLIB parsing and window grouping as wav2vec2_align_bench.py so
the Rust run can be compared word for word with the Python benchmark.

Usage:
    python scripts/lyrics/export_align_windows.py \
        --lrclib C:/.../lrclib_apoc.json \
        --out C:/.../windows_apoc.json
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import wav2vec2_align_bench as bench  # noqa: E402


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lrclib", required=True)
    parser.add_argument("--out", required=True)
    parser.add_argument("--window", type=float, default=30.0)
    parser.add_argument("--margin", type=float, default=0.3)
    parser.add_argument("--outro-from", type=float, default=170.0)
    parser.add_argument(
        "--full",
        action="store_true",
        help="write a full-text spec for fixed overlapping windows instead",
    )
    parser.add_argument(
        "--lines",
        action="store_true",
        help="window by synced line starts, like the app will",
    )
    parser.add_argument("--overlap", type=float, default=2.0)
    args = parser.parse_args()

    lines, synced = bench.parse_lrclib(Path(args.lrclib))
    if args.full:
        spec = {
            "full_text": " ".join(line["text"] for line in synced),
            "window": args.window,
            "overlap": args.overlap,
        }
        Path(args.out).write_text(json.dumps(spec, ensure_ascii=False, indent=2), encoding="utf-8")
        print(f"full_text words={len(spec['full_text'].split())} out={args.out}")
        return 0
    if args.lines:
        groups: list[list[dict]] = []
        current: list[dict] = []
        for line in synced:
            if current and line["start_ms"] - current[0]["start_ms"] > args.window * 1000:
                groups.append(current)
                current = []
            current.append(line)
        if current:
            groups.append(current)
        windows = []
        for index, group in enumerate(groups):
            start = max(0.0, group[0]["start_ms"] / 1000 - args.margin)
            end = (
                groups[index + 1][0]["start_ms"] / 1000 - args.margin
                if index + 1 < len(groups)
                else group[-1]["start_ms"] / 1000 + 8.0
            )
            end = min(end, start + args.window + 5.0)
            windows.append(
                {
                    "start_s": start,
                    "end_s": end,
                    "text": " ".join(line["text"] for line in group),
                }
            )
        spec = {"window": args.window, "margin": args.margin, "windows": windows}
        Path(args.out).write_text(json.dumps(spec, ensure_ascii=False, indent=2), encoding="utf-8")
        print(f"line windows={len(windows)} out={args.out}")
        return 0

    groups: list[list[dict]] = []
    current: list[dict] = []
    for line in lines:
        line_end = line["words"][-1]["end_ms"]
        if current and line_end / 1000 - current[0]["start_ms"] / 1000 > args.window:
            groups.append(current)
            current = []
        current.append(line)
    if current:
        groups.append(current)

    windows = [
        {
            "start_s": max(0.0, group[0]["start_ms"] / 1000 - args.margin),
            "end_s": group[-1]["words"][-1]["end_ms"] / 1000 + args.margin,
            "text": " ".join(line["text"] for line in group),
        }
        for group in groups
    ]

    outro = [line for line in synced if line["start_ms"] >= args.outro_from * 1000]
    outro_spec = None
    if outro:
        outro_spec = {
            "start_s": max(0.0, outro[0]["start_ms"] / 1000 - args.margin),
            "end_s": outro[-1]["start_ms"] / 1000 + 8.0,
            "text": " ".join(line["text"] for line in outro),
        }

    spec = {"window": args.window, "margin": args.margin, "windows": windows, "outro": outro_spec}
    Path(args.out).write_text(json.dumps(spec, ensure_ascii=False, indent=2), encoding="utf-8")
    print(f"windows={len(windows)} outro={bool(outro_spec)} out={args.out}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
