"""Measure local Windows alignment against speech or annotated corpus onsets.

Generate original short phrases with offline installed SAPI voices. A 10 ms
energy gate labels each independently rendered word. Run packaged alignment
through Ciacco's authenticated localhost API with a disposable profile.
With --corpus, consume already-authorized audio and held-out annotations instead.
"""
from __future__ import annotations

import argparse
from difflib import SequenceMatcher
from array import array
import hashlib
import json
import math
import os
import shutil
from pathlib import Path
import statistics
import subprocess
import tempfile
import time
import unicodedata
from urllib.request import ProxyHandler, Request, build_opener
import wave


PHRASES = {
    "es": [["luz", "sobre", "el", "cristal"], ["sigue", "viva", "la", "canción"]],
    "en": [["light", "across", "the", "glass"], ["keep", "the", "music", "close"]],
}

SAPI = r"""
$ErrorActionPreference='Stop'
$items=$env:CIACCO_QA_VOICE_INPUT | ConvertFrom-Json
$voice=New-Object -ComObject SAPI.SpVoice
$tokens=@($voice.GetVoices() | Where-Object {
    $_.GetAttribute('Language').Split(';')[0] -match $env:CIACCO_QA_VOICE_LANGUAGE
})
if (!$tokens) { throw 'Required offline voice not installed' }
$voice.Voice=$tokens[0]
$voice.Rate=-1
foreach ($item in $items) {
    $stream=New-Object -ComObject SAPI.SpFileStream
    $stream.Open($item.path,3,$false)
    try { $voice.AudioOutputStream=$stream; $null=$voice.Speak($item.word) }
    finally { $stream.Close() }
}
"""


def make_track(media: Path, scratch: Path, language: str):
    lines = PHRASES[language]
    clips = [{"word": word, "path": str(scratch / f"{language}-{i}.wav")}
             for i, word in enumerate(word for line in lines for word in line)]
    env = dict(os.environ, CIACCO_QA_VOICE_INPUT=json.dumps(clips, ensure_ascii=False),
               CIACCO_QA_VOICE_LANGUAGE=r"0[aA]$" if language == "es" else r"^409$")
    subprocess.run(["pwsh", "-NoProfile", "-NonInteractive", "-Command", SAPI],
                   env=env, check=True, timeout=30, creationflags=subprocess.CREATE_NO_WINDOW)
    wav = media / f"fixture-{language}.wav"
    expected, ref = [], []
    cursor = 0
    with wave.open(str(wav), "wb") as out:
        for i, clip in enumerate(clips):
            with wave.open(clip["path"], "rb") as raw:
                fmt = (raw.getnchannels(), raw.getsampwidth(), raw.getframerate())
                if i == 0:
                    out.setnchannels(fmt[0])
                    out.setsampwidth(fmt[1])
                    out.setframerate(fmt[2])
                    out.writeframes(b"\0" * (fmt[0] * fmt[1] * fmt[2] // 2))
                    cursor = fmt[2] // 2
                    format_first = fmt
                if fmt != format_first or fmt[:2] != (1, 2):
                    raise RuntimeError(f"Expected consistent mono PCM16 from SAPI, got {fmt}")
                samples = array("h")
                samples.frombytes(raw.readframes(raw.getnframes()))
            window = fmt[2] // 100
            peak = max(abs(x) for x in samples)
            onset = next(base for base in range(0, len(samples), window)
                         if statistics.fmean(abs(x) for x in samples[base:base + window]) > peak * 0.025)
            ms = round(1000 * (cursor + onset) / fmt[2])
            expected.append((clip["word"], ms))
            if i in (0, len(lines[0])):
                j = int(i > 0)
                marker = (ms + 80) / 1000
                ref.append(f"[00:{marker:05.2f}]{' '.join(lines[j])}")
            out.writeframes(samples.tobytes())
            gap = fmt[2] * (5 if i == len(lines[0])-1 else 2) // 10
            out.writeframes(b"\0" * (2 * gap))
            cursor += len(samples) + gap
    return wav, expected, "\n".join(ref)


def import_corpus(media: Path, corpus: Path, language: str):
    """Use local JamendoLyrics-style word/line annotations, never fetch audio."""
    source = corpus / f"{language}.mp3"
    item = json.loads((corpus / f"{language}.json").read_text(encoding="utf-8"))
    expected = [(w["text"], round(w["start"] * 1000)) for w in item["words"]]
    anchors = []
    for line in item["lines"]:
        start = float(line["start"])
        minute, second = divmod(start, 60)
        anchors.append(f"[{int(minute):02d}:{second:05.2f}]{line['text']}")
    # Word-level marks are held back from the model.
    wav = media / f"fixture-{language}.mp3"
    shutil.copyfile(source, wav)
    return wav, expected, "\n".join(anchors)


def normalize(text: str) -> str:
    return "".join(c for c in unicodedata.normalize("NFD", text.lower()) if c.isalnum())


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("executable", type=Path)
    ap.add_argument("models_home", type=Path, help="Existing folder containing models/wav2vec2; read only")
    ap.add_argument("--hybrid", action="store_true", help="Allow already-installed Whisper under models_home")
    ap.add_argument("--corpus", type=Path, help="Local es/en MP3 and word/line JSON pairs; never downloaded")
    ap.add_argument("--same-order-substitutions", action="store_true",
                    help="For controlled word substitutions only: pair by position, never reorder repeated words")
    args = ap.parse_args()
    if args.same_order_substitutions and not args.corpus:
        ap.error("--same-order-substitutions requires a controlled --corpus fixture")
    exe, models = args.executable.resolve(strict=True), args.models_home.resolve(strict=True)
    if not (models / "models/wav2vec2/model_int8.onnx").is_file():
        ap.error("No existing wav2vec2 model; this experiment does not download models")
    with tempfile.TemporaryDirectory(prefix="ciacco-spoken-onset-") as work:
        scratch = Path(work)
        profile, media = scratch / "profile", scratch / "media"
        profile.mkdir()
        media.mkdir()
        fixtures = {lang: (import_corpus(media, args.corpus, lang) if args.corpus
                           else make_track(media, scratch, lang)) for lang in PHRASES}
        settings = dict(theme="dark", accentColor="#dedede", followAlbumCoverColor=True,
                        gaplessPlayback=True, saveLyricsToLrc=False, downloadArtistInformation=False,
                        internetEnabled=False, autoCheckUpdates=False, enableDiscordRichPresence=False,
                        onboardingVersion=1, autoAnalyzeLibrary=False, downloadLyricsOnline=False, volume=0)
        (profile / "v5-settings.json").write_text(json.dumps(settings), encoding="utf-8")
        env = dict(os.environ, QT_QPA_PLATFORM="offscreen", QT_QUICK_BACKEND="software",
                   QT_QPA_FONTDIR=str(Path(os.environ["SystemRoot"]) / "Fonts"),
                   CIACCO_WAV2VEC2_HOME=str(models), CIACCO_WHISPER_HOME=str(models if args.hybrid else profile))
        with subprocess.Popen([exe, "--no-audio", "--no-sync", "--app-data", profile, "--import", media],
                              cwd=exe.parent, env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                              creationflags=subprocess.CREATE_NO_WINDOW) as child:
            try:
                marker = profile / "agent.json"
                until = time.monotonic() + 20
                while not marker.is_file() and child.poll() is None and time.monotonic() < until:
                    time.sleep(0.1)
                info = json.loads(marker.read_text(encoding="utf-8"))
                if info["pid"] != child.pid or not 1024 <= info["port"] <= 65535:
                    raise RuntimeError("Unexpected owner of disposable profile")
                opener = build_opener(ProxyHandler({}))
                base = f"http://127.0.0.1:{info['port']}/v1"

                def api(path, payload=None):
                    bytes_ = None if payload is None else json.dumps(payload).encode()
                    headers = {"Authorization": f"Bearer {info['token']}", "Content-Type": "application/json"}
                    with opener.open(Request(base + path, data=bytes_, headers=headers), timeout=5) as response:
                        result = json.load(response)
                    return result.get("data", result) if isinstance(result, dict) else result

                until = time.monotonic() + 20
                tracks = []
                while time.monotonic() < until:
                    tracks = api("/library/tracks")["tracks"]
                    if len(tracks) == len(fixtures):
                        break
                    time.sleep(0.25)
                if len(tracks) != len(fixtures):
                    raise RuntimeError(f"Expected {len(fixtures)} synthetic tracks; got {len(tracks)}")
                for lang, (wav, expected, ref) in fixtures.items():
                    track = next(x for x in tracks if Path(x["path"]).name == wav.name)
                    track_id = track["id"]
                    original = hashlib.sha256(wav.read_bytes()).digest()
                    start = time.monotonic()
                    job = api(f"/lyrics/{track_id}/align", {"text": ref})["jobId"]
                    state = {}
                    while time.monotonic() - start < (180 if args.corpus else 100):
                        state = api(f"/jobs/{job}")
                        if state.get("state") in {"done", "failed", "cancelled"}:
                            break
                        time.sleep(0.25)
                    result = api(f"/lyrics/{track_id}") if state.get("state") == "done" else {}
                    predicted = [(w["text"], w["timeMs"], w.get("synthetic", False))
                                 for line in result.get("lines", []) for w in line.get("words", [])]
                    observed = [normalize(w[0]) for w in predicted]
                    expected_normalized = [normalize(w[0]) for w in expected]
                    if args.same_order_substitutions:
                        if len(observed) != len(expected_normalized):
                            raise RuntimeError("Controlled substitution fixture lost the expected word order/length")
                        paired = [(i, i) for i, (a, b) in enumerate(zip(observed, expected_normalized)) if a == b]
                    else:
                        matches = SequenceMatcher(None, observed, expected_normalized, autojunk=False)
                        paired = [(i + k, j + k) for i, j, count in matches.get_matching_blocks()
                                  for k in range(count)]
                    signed_errors = [predicted[i][1] - expected[j][1]
                                     for i, j in paired if not predicted[i][2]]
                    errors = sorted(map(abs, signed_errors))
                    assert original == hashlib.sha256(wav.read_bytes()).digest()
                    print(json.dumps(dict(language=lang, expected_words=len(expected), measured_words=len(errors),
                                         output_words=len(predicted), matched_words=len(paired),
                                         synthetic_matched_words=len(paired) - len(errors),
                                         median_ms=statistics.median(errors) if errors else None,
                                         p90_ms=errors[math.ceil(0.9 * len(errors))-1] if errors else None,
                                         median_bias_ms=statistics.median(signed_errors) if errors else None,
                                         early_over_100ms=sum(x < -100 for x in signed_errors),
                                         late_over_100ms=sum(x > 100 for x in signed_errors),
                                         within_100ms=sum(x <= 100 for x in errors), corpus=bool(args.corpus),
                                         seconds=round(time.monotonic()-start, 2), job_state=state.get("state"),
                                         job_error=state.get("error"), requested_mode="hybrid-if-eligible" if args.hybrid else "ctc"),
                                     ensure_ascii=False), flush=True)
            finally:
                if child.poll() is None:
                    child.terminate()
                    child.wait(timeout=10)


if __name__ == "__main__":
    main()
