#!/usr/bin/env python3
"""Fetch LRCLIB references for every library track (benchmark set builder).

Writes <out>/<slug>.json with the LRCLIB payload for each track that has
human-synced lines, and <out>/index.json listing them.
"""
from __future__ import annotations

import json
import os
import re
import sqlite3
import sys
import time
import urllib.parse
import urllib.request
from pathlib import Path

OUT = Path(sys.argv[1] if len(sys.argv) > 1 else "bench-data/refs")
DB = Path(os.path.expandvars(r"%APPDATA%\Ciacco\Ciacco.db"))


def slug(text: str) -> str:
    return re.sub(r"[^a-z0-9]+", "-", text.lower()).strip("-")[:60]


def get(params: dict) -> dict | None:
    url = "https://lrclib.net/api/get?" + urllib.parse.urlencode(params)
    req = urllib.request.Request(url, headers={"User-Agent": "Ciacco-bench/1.0"})
    try:
        with urllib.request.urlopen(req, timeout=20) as resp:
            return json.loads(resp.read().decode("utf-8"))
    except Exception:
        return None


def main() -> int:
    OUT.mkdir(parents=True, exist_ok=True)
    rows = sqlite3.connect(DB).execute(
        "select Artists, TrackTitle, AlbumTitle, Duration, Path from Track"
    ).fetchall()
    index = []
    for artists, title, album, duration, path in rows:
        artist = next((a for a in (artists or "").split(";") if a), "")
        if not artist or not title or not Path(path).exists():
            continue
        data = get(
            {
                "artist_name": artist,
                "track_name": title,
                "album_name": album or "",
                "duration": round((duration or 0) / 1000),
            }
        )
        time.sleep(0.2)
        if not data or not data.get("syncedLyrics"):
            continue
        name = slug(f"{artist}-{title}")
        (OUT / f"{name}.json").write_text(json.dumps(data, ensure_ascii=False), encoding="utf-8")
        word_sync = bool(data.get("hasWordSync"))
        lines = sum(1 for l in data["syncedLyrics"].splitlines() if re.match(r"\[\d+:\d+", l))
        index.append({"slug": name, "artist": artist, "title": title, "path": path,
                      "duration": round((duration or 0) / 1000), "lines": lines, "word_sync": word_sync})
        print(f"{name}: lines={lines} word_sync={word_sync}", flush=True)
    (OUT / "index.json").write_text(json.dumps(index, ensure_ascii=False, indent=1), encoding="utf-8")
    print(f"{len(index)} tracks with synced lyrics")
    return 0


if __name__ == "__main__":
    sys.exit(main())
