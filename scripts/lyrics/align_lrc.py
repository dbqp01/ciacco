#!/usr/bin/env python3
"""Align known lyrics (plain text or .lrc) to audio at word level with stable-ts.

Usage:
  python align_lrc.py song.flac lyrics.txt --out aligned [--model turbo] [--language es]
"""

from __future__ import annotations

import argparse
import json
import os
import re
import sys
import time

META_TAG = re.compile(r"^\[[a-zA-Z#]+:[^\]]*\]\s*")
STAMP_TAGS = re.compile(r"^(\[\d+:\d+(?:\.\d+)?\])+\s*")


def lrc_time(seconds: float) -> str:
    centis = max(0, round(seconds * 100))
    return f"{centis // 6000:02d}:{(centis // 100) % 60:02d}.{centis % 100:02d}"


def read_reference(path: str) -> list[str]:
    raw = open(path, "r", encoding="utf-8-sig").read()
    lines = []
    for line in raw.splitlines():
        text = META_TAG.sub("", line.strip()).strip()
        text = STAMP_TAGS.sub("", text).strip()
        if not text or text in {"♪", "..."}:
            continue
        lines.append(text)
    return lines


def default_device() -> str:
    try:
        import torch

        return "cuda" if torch.cuda.is_available() else "cpu"
    except Exception:
        return "cpu"


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("audio")
    parser.add_argument("reference")
    parser.add_argument("--out", default="aligned")
    parser.add_argument("--model", default=os.environ.get("ALIGN_MODEL", "turbo"))
    parser.add_argument("--language", default="es")
    parser.add_argument("--device", default=default_device())
    parser.add_argument("--json", dest="stats_json", default=None)
    args = parser.parse_args()

    lines = read_reference(args.reference)
    if not lines:
        print("Reference has no lyric lines", file=sys.stderr)
        return 1

    import stable_whisper

    started = time.perf_counter()
    model = stable_whisper.load_model(args.model, device=args.device)
    result = model.align(
        args.audio, "\n".join(lines), args.language, original_split=True
    )
    if result is None:
        print("Alignment failed", file=sys.stderr)
        return 2

    out_lines = []
    words_total = 0
    zero_duration = 0
    for segment in result.segments:
        words = [
            (word.word.strip(), word.start, word.end)
            for word in (segment.words or [])
            if word.word and word.word.strip() and word.start is not None
        ]
        if not words:
            continue
        words_total += len(words)
        zero_duration += sum(1 for _, start, end in words if end - start <= 0.001)
        head = f"[{lrc_time(words[0][1])}]"
        parts = []
        for index, (text, start, end) in enumerate(words):
            if index:
                parts.append(" ")
            parts.append(f"<{lrc_time(start)}>{text}")
            next_start = words[index + 1][1] if index + 1 < len(words) else None
            # Only write an explicit end when the word lasts past the next word
            # (held vowels, pauses); otherwise the next start is the end.
            if (
                end is not None
                and end - start >= 0.01
                and (next_start is None or end + 0.02 < next_start)
            ):
                parts.append(f"<{lrc_time(end)}>")
        out_lines.append(head + "".join(parts))

    os.makedirs(args.out, exist_ok=True)
    stem = os.path.splitext(os.path.basename(args.audio))[0]
    target = os.path.join(args.out, stem + ".lrc")
    with open(target, "w", encoding="utf-8", newline="\n") as handle:
        handle.write("\n".join(out_lines) + "\n")

    entry = {
        "file": os.path.basename(args.audio),
        "reference_lines": len(lines),
        "aligned_lines": len(out_lines),
        "words": words_total,
        "zero_duration_words": zero_duration,
        "device": args.device,
        "elapsed_seconds": round(time.perf_counter() - started, 2),
        "lrc": target,
    }
    print(json.dumps(entry, ensure_ascii=False), flush=True)
    if args.stats_json:
        with open(args.stats_json, "w", encoding="utf-8") as fh:
            json.dump(entry, fh, ensure_ascii=False, indent=2)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
