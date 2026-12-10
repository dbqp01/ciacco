#!/usr/bin/env python3
"""Insert ♪ markers into an LRC for long instrumental gaps (intro, interludes, outro)."""

from __future__ import annotations

import argparse
import os
import re
import subprocess

TIME_TAG = re.compile(r"\[(\d+):(\d+(?:\.\d+)?)\]")
WORD_TAG = re.compile(r"<(\d+):(\d+(?:\.\d+)?)>")


def parse_time(minutes: str, seconds: str) -> float:
    return int(minutes) * 60 + float(seconds)


def lrc_time(seconds: float) -> str:
    centis = max(0, round(seconds * 100))
    return f"{centis // 6000:02d}:{(centis // 100) % 60:02d}.{centis % 100:02d}"


def audio_duration(path: str) -> float | None:
    try:
        out = subprocess.check_output(
            [
                "ffprobe",
                "-v",
                "error",
                "-show_entries",
                "format=duration",
                "-of",
                "default=noprint_wrappers=1:nokey=1",
                path,
            ],
            text=True,
        )
        return float(out.strip())
    except Exception:
        return None


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("lrc")
    parser.add_argument("audio", nargs="?", help="used only to know the outro length")
    parser.add_argument("--gap", type=float, default=8.0)
    parser.add_argument("--out", default=None)
    args = parser.parse_args()

    rows = []
    for raw in open(args.lrc, "r", encoding="utf-8-sig").read().splitlines():
        match = TIME_TAG.match(raw.strip())
        if not match:
            continue
        start = parse_time(match.group(1), match.group(2))
        words = [parse_time(m.group(1), m.group(2)) for m in WORD_TAG.finditer(raw)]
        rows.append((start, words[-1] if words else start, raw))
    if not rows:
        return 1

    out = []
    if rows[0][0] >= args.gap:
        out.append("[00:00.00]♪")

    previous_end = None
    for start, end, line in rows:
        if previous_end is not None and start - previous_end >= args.gap:
            out.append(f"[{lrc_time(previous_end)}]♪")
        out.append(line)
        previous_end = end

    duration = audio_duration(args.audio) if args.audio else None
    if duration is not None and duration - (previous_end or 0) >= args.gap:
        out.append(f"[{lrc_time(previous_end or 0)}]♪")

    target = args.out or args.lrc
    os.makedirs(os.path.dirname(target) or ".", exist_ok=True)
    with open(target, "w", encoding="utf-8", newline="\n") as handle:
        handle.write("\n".join(out) + "\n")
    print(f"{target}: {len(rows)} líneas de letra, {len(out) - len(rows)} marcadores instrumentales")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
