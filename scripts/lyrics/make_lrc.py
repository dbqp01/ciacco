#!/usr/bin/env python3
"""Generate enhanced LRC (A2 word timings) with faster-whisper.

Local:  python scripts/lyrics/make_lrc.py song.flac ... --out .lyrics-pilot/local
Colab:  python scripts/lyrics/make_lrc.py          # reads /content/in, writes /content/out
"""

from __future__ import annotations

import argparse
import glob
import json
import os
import sys
import time


def add_windows_cuda_dll_dirs() -> None:
    """Make pip-installed NVIDIA DLLs visible before ctranslate2 loads them."""
    if os.name != "nt":
        return
    import site

    dirs = []
    for site_dir in list(site.getsitepackages()) + [site.getusersitepackages()]:
        if not site_dir or not os.path.isdir(site_dir):
            continue
        for parts in (("nvidia", "cublas", "bin"), ("nvidia", "cudnn", "bin")):
            path = os.path.join(site_dir, *parts)
            if os.path.isdir(path):
                dirs.append(path)
    for path in dirs:
        os.add_dll_directory(path)
        os.environ["PATH"] = path + os.pathsep + os.environ.get("PATH", "")


add_windows_cuda_dll_dirs()

import ctranslate2  # noqa: E402
from faster_whisper import WhisperModel  # noqa: E402

AUDIO_EXTS = {".flac", ".mp3", ".wav", ".m4a", ".ogg", ".opus", ".aac", ".wma", ".webm"}
MAX_WORDS_PER_LINE = 10
PAUSE_SPLIT_SECONDS = 0.7
SENTENCE_END = (".", "!", "?", "…")


def lrc_time(seconds: float) -> str:
    centis = max(0, round(seconds * 100))
    return f"{centis // 6000:02d}:{(centis // 100) % 60:02d}.{centis % 100:02d}"


def build_lines(segments):
    lines = []
    pending = []  # (start, end, text)

    def flush():
        nonlocal pending
        if pending:
            lines.append(
                {
                    "start": pending[0][0],
                    "words": [(start, text) for start, _, text in pending],
                    "text": " ".join(text for _, _, text in pending),
                }
            )
            pending = []

    for segment in segments:
        if getattr(segment, "no_speech_prob", 0.0) > 0.8:
            continue
        words = getattr(segment, "words", None) or []
        if not words:
            flush()
            text = segment.text.strip()
            if text:
                lines.append({"start": segment.start, "words": None, "text": text})
            continue
        for word in words:
            text = word.word.strip()
            if not text:
                continue
            if pending and (
                word.start - pending[-1][1] > PAUSE_SPLIT_SECONDS
                or pending[-1][2].endswith(SENTENCE_END)
                or len(pending) >= MAX_WORDS_PER_LINE
            ):
                flush()
            pending.append((word.start, word.end, text))
        flush()
    flush()
    return lines


def write_lrc(path: str, lines) -> None:
    out = []
    for line in lines:
        head = f"[{lrc_time(line['start'])}]"
        if line["words"]:
            body = " ".join(f"<{lrc_time(start)}>{text}" for start, text in line["words"])
        else:
            body = line["text"]
        out.append(head + body)
    with open(path, "w", encoding="utf-8", newline="\n") as handle:
        handle.write("\n".join(out) + "\n")


def load_model(args):
    try:
        use_cuda = args.device == "cuda" or (
            args.device == "auto" and ctranslate2.get_cuda_device_count() > 0
        )
        if use_cuda:
            compute = args.compute if args.compute != "auto" else "float16"
            model = WhisperModel(
                args.model, device="cuda", compute_type=compute, download_root=args.cache
            )
            return model, "cuda", compute
    except Exception as error:
        print(f"[warn] CUDA unavailable ({error}); falling back to CPU int8", flush=True)
    compute = args.compute if args.compute not in ("auto", "float16") else "int8"
    model = WhisperModel(
        args.model, device="cpu", compute_type=compute, download_root=args.cache
    )
    return model, "cpu", compute


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("inputs", nargs="*")
    parser.add_argument("--out", default=None)
    parser.add_argument("--model", default=os.environ.get("LYRICS_MODEL", "turbo"))
    parser.add_argument("--language", default="es")
    parser.add_argument("--device", default="auto", choices=["auto", "cuda", "cpu"])
    parser.add_argument("--compute", default="auto")
    parser.add_argument(
        "--no-vad",
        action="store_true",
        default=os.environ.get("LYRICS_NO_VAD") == "1",
    )
    parser.add_argument(
        "--cache", default=os.path.join(os.path.expanduser("~"), ".cache", "ciacco-whisper")
    )
    parser.add_argument("--json", dest="stats_json", default=None)
    # In a Jupyter kernel sys.argv is ipykernel's own (-f connection-file.json).
    argv = [] if "ipykernel" in sys.modules else sys.argv[1:]
    args = parser.parse_args(argv)

    inputs = args.inputs or sorted(glob.glob("/content/in/*"))
    inputs = [p for p in inputs if os.path.splitext(p)[1].lower() in AUDIO_EXTS]
    out_dir = args.out or ("/content/out" if not args.inputs else "out")
    os.makedirs(out_dir, exist_ok=True)
    os.makedirs(args.cache, exist_ok=True)
    if not inputs:
        print("No audio inputs found", file=sys.stderr)
        return 1

    model, device, compute = load_model(args)
    stats = []
    for path in inputs:
        started = time.perf_counter()
        segments, info = model.transcribe(
            path,
            language=args.language or None,
            beam_size=5,
            vad_filter=not args.no_vad,
            vad_parameters={"min_silence_duration_ms": 300},
            condition_on_previous_text=False,
            word_timestamps=True,
        )
        lines = build_lines(segments)
        entry = {
            "file": os.path.basename(path),
            "device": device,
            "compute": compute,
            "audio_seconds": round(info.duration, 2),
            "elapsed_seconds": round(time.perf_counter() - started, 2),
            "lines": len(lines),
            "words": sum(len(line["words"]) for line in lines if line["words"]),
        }
        if lines:
            target = os.path.join(
                out_dir, os.path.splitext(os.path.basename(path))[0] + ".lrc"
            )
            write_lrc(target, lines)
            entry["lrc"] = target
        else:
            entry["lrc"] = None
            entry["note"] = "no speech detected (instrumental?)"
        stats.append(entry)
        print(json.dumps(entry, ensure_ascii=False), flush=True)

    if args.stats_json:
        with open(args.stats_json, "w", encoding="utf-8") as handle:
            json.dump(stats, handle, ensure_ascii=False, indent=2)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
