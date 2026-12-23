"""Synthetic, unauthenticated HTTP provider for tst_plugin_native_flow.qml.

For the native flow, use --ready-file in a scratch directory, --fresh-gap
and --delay-last-ms 550 for the cancellation cases. Set CIACCO_TEST_NATIVE_SOURCE_PORT to the chosen
loopback port and stop this process when Qt tests finish.
No provider, music service, other workstation or profile data is involved.
"""
import argparse
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import io
import json
from pathlib import Path
import re
import socket
import threading
import time
import wave
from urllib.parse import parse_qs, urlsplit

def pcm():
    out = io.BytesIO()
    with wave.open(out, "wb") as file:
        file.setparams((2, 2, 44_100, 0, "NONE", "not compressed"))
        file.writeframes(b"\x00" * (44_100 * 4 * 8))
    return out.getvalue()

WAV = pcm()
SVG = (b'<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64">'
       b'<rect width="64" height="64" fill="#572370"/></svg>')

class NativeFixture(BaseHTTPRequestHandler):
    home_checks = 0
    gap_resolves = 0
    manual_retry_attempts = 0
    gap_fresh = False
    empty_searches = 0
    account_page_failures = 0
    radio_probe_resolves = 0
    radio_probe_media = 0

    def origin(self):
        return f"http://127.0.0.1:{self.server.server_port}"

    def tracks(self):
        return [{"remoteId": key, "title": title, "artists": ["Synthetic"],
                 "album": "Fixture album", "durationMs": 8000,
                 "artworkUrl": f"{self.origin()}/art.svg"}
                for key, title in (("first", "Primer pulso"), ("gap", "Segundo pulso"),
                                   ("last", "Tercer pulso"))]

    def cuarteto(self):
        # The delayed peer and the primary deliberately share a display name,
        # but each detail is only served by its own stable identity.
        artist_id = "cuarteto-rio" if self.server.peer else "cuarteto-nube"
        title = "Marea de vidrio" if self.server.peer else "Nubes de tinta"
        artist = {"remoteId": artist_id, "name": "El Cuartéto de Nos" if self.server.artist_release_proof
                  else "El Cuarteto de Nos"}
        song = {"remoteId": artist_id + "-track", "title": title, "artists": [artist["name"]],
                "album": "Edición en directo", "durationMs": 8000,
                "artworkUrl": f"{self.origin()}/art.svg"}
        return artist, song

    def artist_release_evidence(self):
        return [
            ({"remoteId": "artist-proof-a", "title": "Cuaderno norte", "year": 2025,
              "artists": ["El Cuartéto de Nos"]},
             {"remoteId": "proof-song-a", "title": "\u2060Patio de papel", "artists": ["El Cuartéto de Nos"]}),
            ({"remoteId": "artist-proof-b", "title": "Cuaderno sur", "year": 2024,
              "artists": ["El Cuartéto de Nos"]},
             {"remoteId": "proof-song-b", "title": "Circuito abierto", "artists": ["El Cuartéto de Nos"]})
        ]

    def send(self, status, content, mime="application/json", headers=()):
        self.send_response(status)
        self.send_header("Content-Type", mime)
        self.send_header("Content-Length", str(len(content)))
        for key, value in headers:
            self.send_header(key, value)
        self.end_headers()
        self.wfile.write(content)

    def result(self, value, status=200):
        self.send(status, json.dumps(value).encode())

    def do_GET(self):
        path = self.path.split("?", 1)[0]
        if self.server.artist_release_proof:
            if path == "/test/artist-requests":
                # The observer has its own route, excluded from the counters.
                with self.server.audit_lock:
                    counts = dict(self.server.artist_requests)
                self.result(counts)
                return
            group = ("art" if path == "/art.svg" else
                     "catalog" if path.startswith(("/v1/search", "/v1/albums/", "/v1/artists/")) else None)
            if group:
                with self.server.audit_lock:
                    self.server.artist_requests[group] += 1
        if self.server.account:
            if path == "/v1/auth/status":
                self.result({"authenticated": self.server.account == "allowed",
                             "state": "connected", "libraryImportAvailable": True})
                return
            if path in ("/v1/user/likes", "/v1/user/playlists"):
                self.account_page(path)
                return
        if path == "/v1/health":
            if self.empty_searches:
                self.result({"status": "unexpected_empty_search"}, 409)
                return
            self.result({"status": "degraded" if self.home_checks == 1 else "ok"})
        elif path == "/v1/home":
            type(self).home_checks += 1
            if self.server.delay_catalog_ms:
                time.sleep(self.server.delay_catalog_ms / 1000)
            if self.home_checks == 2 and (not self.server.unified or self.server.fail_home_second):
                self.result({}, 503)
                return
            self.result({"shelves": [{"id":"real-shelf", "title":"Fixture shelf", "items":[
                {"kind":"album", "remoteId":"record", "title":("Primer álbum" if self.server.unified else "Fixture album"), "trackCount": len(self.tracks())},
                *([{"kind":"album", "remoteId":"saved", "title":"Guardable", "trackCount": 2},
                   {"kind":"artist", "remoteId":"who", "name":"Primer artista"},
                   {"kind":"playlist", "remoteId":"list", "title":"Primera lista"},
                   {"kind":"track", **self.tracks()[0]},
                   {"kind":"track", "remoteId":"local-copy", "title":"Primer acorde",
                    "artists":[], "album":"", "durationMs":4000,
                    "artworkUrl": f"{self.origin()}/art.svg"}] if self.server.unified else [])
            ]}]})
        elif self.server.artist_release_proof and path.startswith("/v1/albums/artist-proof-"):
            for album, track in self.artist_release_evidence():
                if path == "/v1/albums/" + album["remoteId"]:
                    self.result({"album": album, "tracks": [track]})
                    return
            self.result({}, 404)
        elif path == "/v1/albums/record":
            self.result({"album":{"remoteId":"record", "title":"Fixture album"}, "tracks":self.tracks()})
        elif self.server.unified and path == "/v1/artists/who":
            self.result({"artist": {"remoteId": "who", "name": "Primer artista",
                                    "artworkUrl": f"{self.origin()}/art.svg"},
                         "description": "Biografía del artista de prueba",
                         "tracks": self.tracks()})
        elif self.server.unified and path == "/v1/playlists/list":
            self.result({"playlist": {"remoteId": "list", "title": "Primera lista",
                                      "trackCount": 3, "artworkUrl": f"{self.origin()}/art.svg"},
                         "tracks": self.tracks()})
        elif self.server.unified and path == "/v1/artists/cuarteto-nube/tracks":
            artist, song = self.cuarteto()
            page = parse_qs(urlsplit(self.path).query).get("page", ["0"])[0]
            if artist["remoteId"] != "cuarteto-nube" or page not in ("0", "1"):
                self.result({}, 404)
            else:
                track = {**song, "remoteId": "cuarteto-nube-pagina-" + page, "title": "Publicado " + page}
                self.result({"tracks": [song, track], "nextPage": 1 if page == "0" else None,
                             "coverage": "published", "incomplete": False})
        elif self.server.artist_release_proof and path == "/v1/artists/cuarteto-homonym":
            self.result({"artist": {"remoteId": "cuarteto-homonym", "name": "El Cuartéto de Nos"},
                         "tracks": [{"remoteId": "different-artist", "title": "Proyecto distinto"}],
                         "albums": [self.artist_release_evidence()[0][0]]})
        elif self.server.unified and path == "/v1/artists/UC-ajay":
            # Simulate real ytm-bridge artist stub: canonicalized remoteId, no inline tracks, artwork only on search item.
            self.result({"artist": {"remoteId": "UC-ajay-canon", "name": "Ajay Prasanna"},
                         "tracks": [],
                         "albums": [{"remoteId": "alb-ajay-live", "title": "Live Bansuri", "year": 2024,
                                     "artworkUrl": f"{self.origin()}/art.svg"}]})
        elif self.server.unified and path == "/v1/artists/UC-ajay-canon/tracks":
            self.result({"tracks": [{"remoteId": "ajay-yaman", "title": "Raga Yaman",
                                     "artists": ["Ajay Prasanna"], "durationMs": 240000,
                                     "artworkUrl": f"{self.origin()}/art.svg"}],
                         "nextPage": None, "coverage": "popular", "incomplete": True})
        elif self.server.unified and path.startswith("/v1/artists/cuarteto-"):
            artist, song = self.cuarteto()
            if path == "/v1/artists/" + artist["remoteId"]:
                tracks = [song]
                if not self.server.peer:
                    tracks.append({**song, "remoteId": "cuarteto-nube-detail-only",
                                   "title": "Solo en la ficha"})
                self.result({"artist": {**artist, "artworkUrl": f"{self.origin()}/art.svg"},
                             **({"description": (
                                 "Biografía de muestra del catálogo de prueba. Dos grabaciones comparten "
                                 "el mismo grupo de músicos, pero pertenecen a etapas distintas.\n\n"
                                 "La primera edición reúne piezas escritas para un escenario pequeño. "
                                 "La segunda vuelve sobre esas canciones con otros arreglos."
                             )} if self.server.artist_release_proof else {}),
                             "tracks": tracks, "albums":
                    [album for album, _ in self.artist_release_evidence()] if self.server.artist_release_proof else [
                    {"remoteId": "record", "title": "Edición en directo", "artists": [artist["name"]], "year": 2025,
                     "artworkUrl": f"{self.origin()}/art.svg"}
                ]})
            else:
                self.result({}, 404)
        elif self.server.unified and path == "/v1/albums/mixed-page":
            # The second occurrence is *not* the mapped recording: IDs are opaque.
            self.result({"album": {"remoteId": "mixed-page", "title": "Guardable",
                                   "artists": ["Synthetic"]}, "nextPage": 1,
                         "tracks": [{"remoteId": rid, "title": "Recomendada B",
                                     "artists": ["Synthetic"], "album": "Guardable"}
                                    for rid in ("radio-b", "Radio-b", "radio-b")]})
        elif path == "/v1/albums/saved":
            self.result({"album":{"remoteId":"saved", "title":"Guardable",
                                  "artists":["Synthetic"],
                                  "artworkUrl":f"{self.origin()}/art.svg"},
                         "tracks":[
                             {"remoteId":"radio-a", "title":"Recomendada A",
                              "artists":["Synthetic"], "album":"Guardable",
                              "durationMs":8000,
                              "artworkUrl":f"{self.origin()}/art.svg"},
                             {"remoteId":"radio-b", "title":"Recomendada B",
                              "artists":["Synthetic"], "album":"Guardable",
                              "durationMs":8000,
                              "artworkUrl":f"{self.origin()}/art.svg"},
                         ]})
        elif path == "/v1/search":
            query = parse_qs(urlsplit(self.path).query).get("q", [""])[0].strip()
            guest_reactions = {
                "pista no recomendada": ("reaction-reject", "Pista no recomendada"),
                "pista preferida": ("reaction-like", "Pista preferida"),
                "semilla de reacciones": ("reaction-seed", "Semilla de reacciones"),
            }
            if self.server.unified and not self.server.peer and query.lower() in guest_reactions:
                remote_id, title = guest_reactions[query.lower()]
                self.result({"items": [{"kind": "track", "remoteId": remote_id,
                                        "title": title, "durationMs": 180000}]})
                return
            if query in ("radio-probe-before", "radio-probe-after"):
                counts = f"{self.radio_probe_resolves}:{self.radio_probe_media}"
                self.result({"items": [{"kind": "track", "remoteId": "radio-traffic-counts",
                                        "title": counts, "durationMs": 8000}]})
                return
            if not query:
                type(self).empty_searches += 1
                self.result({}, 400)
                return
            if self.server.delay_catalog_ms:
                time.sleep(self.server.delay_catalog_ms / 1000)
            kind = parse_qs(urlsplit(self.path).query).get("kind", ["track"])[0]
            if self.server.unified and query.casefold() in ("amane", "amanec", "amanece"):
                items = []
                suffix = "peer" if self.server.peer else "primary"
                if kind in ("all", "main", "album") and (suffix == "primary" or query.casefold() != "amane"):
                    items.append({"kind": "album", "remoteId": "prefix-album-" + suffix,
                                  "title": query.title(), "artists": ["Otro Proyecto"]})
                if kind in ("all", "main", "track") and query.casefold() == "amanece" and suffix == "primary":
                    items.append({"kind": "track", "remoteId": "prefix-exact-song",
                                  "title": query.title(), "artists": ["Otro Proyecto"], "durationMs": 8000})
                self.result({"items": items})
                return
            if self.server.unified and query.casefold() in ("patio de p", "patio de pa"):
                suffix = "peer" if self.server.peer else "primary"
                items = [
                    {"kind": "track", "remoteId": "phrase-track-" + suffix,
                     "title": "Patio soleado", "artists": ["Otro Proyecto"], "durationMs": 8000},
                    {"kind": "album", "remoteId": "phrase-album-" + suffix,
                     "title": "Un patio nuevo", "artists": ["Otro Proyecto"]},
                    {"kind": "artist", "remoteId": "phrase-artist-" + suffix,
                     "title": "Patio", "name": "Patio"},
                ]
                if suffix == "primary":
                    items.append({"kind": "track", "remoteId": "phrase-related",
                                  "title": "Patio de papel (En vivo)", "durationMs": 8000})
                self.result({"items": [item for item in items if kind in ("all", "main", item["kind"])]})
                return
            if self.server.unified and query.lower() == "ajay prasanna":
                if kind == "artist":
                    self.result({"items": []})
                else:
                    self.result({"items": [{"kind": "artist", "remoteId": "UC-ajay",
                                            "name": "Pandit Ajay Prasanna - Topic",
                                            "artworkUrl": f"{self.origin()}/art.svg?v=2"}]})
                return
            if self.server.unified and query.lower().removeprefix("el ") == "cuarteto de nos":
                artist, song = self.cuarteto()
                items = []
                if kind in ("all", "main", "artist"):
                    items.append({"kind": "artist", **artist})
                    if self.server.artist_release_proof:
                        items.append({"kind": "artist", "remoteId": "cuarteto-homonym", "name": artist["name"]})
                if kind in ("all", "main", "track"):
                    items.append({"kind": "track", **song})
                    items.append({"kind": "track", **song, "remoteId": artist["remoteId"] + "-local-copy",
                                  "title": "Patio de papel", "album": "Cuaderno norte", "durationMs": 4000})
                    items.append({"kind": "track", "remoteId": artist["remoteId"] + "-noise",
                                  "title": "Noche con Cuarteto de Nos", "artists": ["Otro Proyecto"],
                                  "album": "No pertenece al artista", "durationMs": 8000})
                self.result({"items": items})
                return
            if self.server.unified and kind in ("all", "main"):
                items = [{"kind": "track", **track} for track in self.tracks()
                         if query.lower() in track["title"].lower()]
                if "primer" in query.lower() or "acorde" in query.lower():
                    items.append({"kind": "track", "remoteId": "local-copy",
                                  "title": "Primer acorde", "artists": [],
                                  "album": "", "durationMs": 4000,
                                  "artworkUrl": f"{self.origin()}/art.svg"})
                if query.lower() == "cuarto":
                    items.append({"kind": "track", "remoteId": "stale-only",
                                  "title": "Resultado obsoleto", "artists": ["Synthetic"],
                                  "album": "", "durationMs": 8000,
                                  "artworkUrl": f"{self.origin()}/art.svg"})
                items.extend([
                    {"kind": "album", "remoteId": "record", "title": "Primer álbum"},
                    {"kind": "artist", "remoteId": "who", "name": "Primer artista"},
                    {"kind": "playlist", "remoteId": "list", "title": "Primera lista"},
                ])
                self.result({"items": items})
                return
            if self.server.unified and kind in ("album", "artist", "playlist"):
                row = {"album": {"remoteId": "record", "title": "Primer álbum"},
                       "artist": {"remoteId": "who", "name": "Primer artista"},
                       "playlist": {"remoteId": "list", "title": "Primera lista"}}[kind]
                self.result({"items": [{"kind": kind, **row}]})
            else:
                items = [{"kind": "track", **track} for track in self.tracks()
                         if query.lower() in track["title"].lower()]
                if self.server.unified and query.lower() == "cuarto":
                    items.append({"kind": "track", "remoteId": "stale-only",
                                  "title": "Resultado obsoleto", "artists": ["Synthetic"],
                                  "album": "", "durationMs": 8000,
                                  "artworkUrl": f"{self.origin()}/art.svg"})
                self.result({"items": items})
        elif path == "/v1/lyrics/first":
            self.result({"remoteId":"first", "lrc":"[00:00.20]La luz cae\n[00:02.10]<00:02.10>Luz <00:02.40>azul",
                         "footer":"Original de prueba"})
        elif path == "/v1/lyrics/gap":
            self.result({"remoteId":"gap", "body":"Una estrofa sin tiempos"})
        elif path == "/v1/lyrics/last":
            self.result({"remoteId":"wrong", "body":"No debe aparecer"})
        elif path.startswith("/v1/radio/track/"):
            seed = path.rsplit("/", 1)[-1]
            if seed in ("reaction-seed", "reaction-reject"):
                self.result({"tracks": [
                    {"remoteId": "reaction-neutral", "title": "Pista neutral", "artists": ["Artista de prueba"], "durationMs": 180000},
                    {"remoteId": "reaction-reject", "title": "Pista no recomendada", "durationMs": 180000},
                    {"remoteId": "reaction-like", "title": "Pista preferida", "durationMs": 180000},
                ]})
                return
            if seed == "sparse-radio-seed":
                page = int(parse_qs(urlsplit(self.path).query).get("page", ["0"])[0])
                # Three pages contain only the playing track; only the fourth
                # page can provide a successor, and Related is empty.
                if 0 <= page < 3:
                    self.result({"tracks": [{"remoteId": seed, "title": "Repeated seed"}],
                                 "nextPage": page + 1})
                elif page == 3:
                    self.result({"tracks": [{"remoteId": "sparse-radio-next",
                                             "title": "Unplayed successor", "durationMs": 8000}]})
                else:
                    self.result({}, 404)
                return
            if seed == "radio-probe-seed":
                self.result({"tracks": [{"remoteId": "radio-probe-recommendation",
                                         "title": "Network probe recommendation", "durationMs": 8000}]})
                return
            if seed in ("continuous-seed", "radio-delayed"):
                query = parse_qs(urlsplit(self.path).query)
                page = int(query.get("page", ["0"])[0])
                def track(remote_id, title=None):
                    return {"remoteId": remote_id, "title": title or f"Radio {remote_id}",
                            "artists": ["Synthetic Radio"], "durationMs": 8000}
                if seed == "radio-delayed":
                    time.sleep(0.85)
                    self.result({"tracks": [track("delayed-recommendation")]})
                elif page == 0:
                    self.result({"tracks": [track(f"continuation-{i}") for i in range(50)],
                                 "nextPage": 1})
                elif page == 1:
                    self.result({"tracks": [track("continuation-0"),
                                             track("alternate-recording-id", "Radio continuation-1"),
                                             track("continuation-50")],
                                 "nextPage": 2})
                else:
                    self.result({"tracks": [track("continuation-50"), track("continuation-51")]})
                return
            self.result({"tracks": [
                {"remoteId": seed, "title": "Seed again", "artists": ["Synthetic"],
                 "album": "Radio", "durationMs": 8000,
                 "artworkUrl": f"{self.origin()}/art.svg"},
                {"remoteId": "radio-a", "title": "Recomendada A", "artists": ["Synthetic"],
                 "album": "Radio", "durationMs": 8000,
                 "artworkUrl": f"{self.origin()}/art.svg"},
                {"remoteId": "radio-b", "title": "Recomendada B", "artists": ["Synthetic"],
                 "album": "Radio", "durationMs": 8000,
                 "artworkUrl": f"{self.origin()}/art.svg"},
            ], "nextPage": None})
        elif path.startswith("/v1/related/"):
            if path == "/v1/related/sparse-radio-seed":
                self.result({"tracks": [], "otherVersions": [], "albums": [],
                             "artists": [], "playlists": []})
                return
            self.result({"tracks": [
                {"remoteId": "related-a", "title": "Relacionada", "artists": ["Synthetic"],
                 "album": "Relacionadas", "durationMs": 8000,
                 "artworkUrl": f"{self.origin()}/art.svg"},
            ], "otherVersions": [], "albums": [], "artists": [], "playlists": []})
        elif path == "/art.svg":
            if "Authorization" in self.headers or "Cookie" in self.headers:
                self.result({}, 403)
                return
            self.send(200, SVG, "image/svg+xml")
        elif path == "/generated.wav":
            if parse_qs(urlsplit(self.path).query).get("radio-probe") == ["1"]:
                type(self).radio_probe_media += 1
            pick = re.fullmatch(r"bytes=(\d+)-(\d*)", self.headers.get("Range", ""))
            if not pick:
                self.send(200, WAV, "audio/wav")
                return
            first = int(pick[1])
            last = min(int(pick[2]) if pick[2] else len(WAV) - 1, len(WAV) - 1)
            if first > last:
                self.result({}, 416)
                return
            self.send(206, WAV[first:last + 1], "audio/wav",
                      (("Content-Range", f"bytes {first}-{last}/{len(WAV)}"),))
        else:
            self.result({}, 404)

    def account_page(self, path):
        if self.server.account != "allowed":
            self.result({"unexpected": "The account must not be queried"}, 403)
            return
        page = parse_qs(urlsplit(self.path).query).get("page", [""])[0]
        if path == "/v1/user/likes" and page == "0":
            self.result({"tracks": [
                {"remoteId": "first", "title": "Primer acorde", "durationMs": 4000},
                {"remoteId": "last", "title": "Pista de la cuenta", "durationMs": 8000},
                {"remoteId": "", "title": "Sin ID utilizable"}
            ], "nextPage": None})
        elif path == "/v1/user/playlists" and page == "0":
            self.result({"playlists": [{"remoteId": "private/first", "title": "Primera lista privada",
                                        "trackCount": 2}], "nextPage": 1})
        elif path == "/v1/user/playlists" and page == "1":
            if not type(self).account_page_failures:
                type(self).account_page_failures += 1
                if self.server.account_real_timeout:
                    time.sleep(31.5)
                try:
                    self.result({}, 504)
                except (BrokenPipeError, ConnectionResetError):
                    # For the opt-in native timeout the Rust client already closed.
                    pass
                return
            self.result({"playlists": [{"remoteId": "private/second", "title": "Segunda lista privada"}]})
        else:
            self.result({}, 404)

    def do_POST(self):
        if self.server.artist_release_proof and self.path == "/v1/streams/resolve":
            with self.server.audit_lock:
                self.server.artist_requests["resolve"] += 1
        if self.path != "/v1/streams/resolve":
            self.result({}, 404)
            return
        size = int(self.headers.get("Content-Length", "0"))
        if not 0 < size < 4096:
            self.result({}, 400)
            return
        request = json.loads(self.rfile.read(size))
        row = request.get("remoteId")
        if self.server.fresh_gap and row == "manual-gap":
            type(self).manual_retry_attempts += 1
            if self.manual_retry_attempts == 1:
                self.result({}, 503)
                return
        if row == "gap" and not self.server.fresh_gap:
            type(self).gap_resolves += 1
            if self.gap_resolves <= 2:
                self.result({}, 503)
                return
        if self.server.fresh_gap and row == "gap" and not self.gap_fresh:
            # Only a fresh resolve can recover the transition. A second
            # ordinary resolve must not make the fixture green by accident.
            if request.get("forceRefresh") is not True:
                self.result({}, 503)
                return
            type(self).gap_fresh = True
        artist_track = self.server.unified and row == self.cuarteto()[1]["remoteId"]
        radio_track = isinstance(row, str) and re.fullmatch(r"continuation-\d{1,2}", row)
        manual_track = self.server.fresh_gap and row == "manual-gap"
        if not (artist_track or radio_track or manual_track) and row not in (
                "first", "gap", "last", "radio-a", "radio-b", "related-a",
                "continuous-seed", "radio-delayed", "delayed-recommendation",
                "radio-probe-seed", "radio-probe-recommendation",
                "sparse-radio-seed", "sparse-radio-next",
                "reaction-seed", "reaction-reject", "reaction-like", "reaction-neutral"):
            self.result({}, 404)
            return
        if row == "last" and self.server.delay_last_ms:
            time.sleep(self.server.delay_last_ms / 1000)
        probe = ""
        if row == "radio-probe-recommendation":
            type(self).radio_probe_resolves += 1
            probe = "?radio-probe=1"
        self.result({"url": f"{self.origin()}/generated.wav{probe}", "mime": "audio/wav"})

if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--ready-file", type=Path, required=True)
    parser.add_argument("--delay-last-ms", default=0, type=int)
    parser.add_argument("--fresh-gap", action="store_true")
    parser.add_argument("--unified", action="store_true")
    parser.add_argument("--artist-release-proof", action="store_true")
    parser.add_argument("--delay-catalog-ms", default=0, type=int)
    parser.add_argument("--peer", action="store_true")
    parser.add_argument("--fail-home-second", action="store_true")
    parser.add_argument("--refused-port-file", type=Path)
    parser.add_argument("--account", choices=("allowed", "denied"))
    parser.add_argument("--account-real-timeout", action="store_true")
    args = parser.parse_args()
    if not (0 <= args.delay_last_ms <= 2000 and 0 <= args.delay_catalog_ms <= 2000):
        parser.error("delays must be between 0 and 2000 ms")
    with socket.socket() as refused, ThreadingHTTPServer(("127.0.0.1", 0), NativeFixture) as fixture:
        if args.refused_port_file:
            # Reserve the address, but deliberately never listen on it.
            refused.bind(("127.0.0.1", 0))
            args.refused_port_file.write_text(str(refused.getsockname()[1]), encoding="ascii")
        fixture.delay_last_ms = args.delay_last_ms
        fixture.fresh_gap = args.fresh_gap
        fixture.delay_catalog_ms = args.delay_catalog_ms
        fixture.unified = args.unified
        fixture.artist_release_proof = args.artist_release_proof
        fixture.audit_lock = threading.Lock()
        fixture.artist_requests = {"catalog": 0, "art": 0, "resolve": 0}
        fixture.peer = args.peer or args.fail_home_second
        fixture.fail_home_second = args.fail_home_second
        fixture.account = args.account
        fixture.account_real_timeout = args.account_real_timeout
        args.ready_file.write_text(str(fixture.server_port), encoding="ascii")
        fixture.serve_forever()
