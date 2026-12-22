"""Disposable artist benchmark. Reuse the application's strict-identity HTTP fixture."""
import argparse
import json
from pathlib import Path
import select
import socket
import struct
import sys
import threading
import time
import zlib
from urllib.parse import parse_qs, urlsplit

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "desktop/tests/fixtures"))
from native_music_source import NativeFixture, ThreadingHTTPServer, WAV  # noqa: E402


def library(path, rapid=False):
    # Two owned albums, each with a separately corroborated title; never source tags
    # or artwork from the host library. Same evidence as createCuartetoSearchFixture.
    def png_chunk(tag, data):
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data))

    header = struct.pack(">2I5B", 64, 64, 8, 2, 0, 0, 0)
    row = bytes([0]) + bytes([205, 75, 37]) * 42 + bytes([24, 98, 186]) * 22
    cover = b"\x89PNG\r\n\x1a\n" + png_chunk(b"IHDR", header) + png_chunk(b"IDAT", zlib.compress(row * 64)) + png_chunk(b"IEND", b"")
    releases = [("Cuaderno norte", ["Patio de papel", "Vuelta lenta"]),
                            ("Cuaderno sur", ["Circuito abierto", "Doble reflejo"])]
    if rapid:
        releases.extend([("Umbral", ["Segundo artista"]), ("Umbral dos", ["Otra pista"])])
    for release, tracks in releases:
        album = path / release
        album.mkdir(parents=True)
        (album / "cover.png").write_bytes(cover)
        for index, title in enumerate(tracks):
            credit = "Zeta Sintetica" if release.startswith("Umbral") else "El Cuarteto de Nos"
            tags = {"TPE1": credit, "TPE2": credit,
                    "TALB": release, "TIT2": title, "TRCK": str(index + 1)}
            frames = b"".join(key.encode() + struct.pack(">I", len(val) + 1) + b"\0\0\0" + val.encode("ascii") for key, val in tags.items())
            size = bytes((len(frames) >> shift) & 127 for shift in (21, 14, 7, 0))
            tag = b"ID3\x03\0\0" + size + frames
            body = WAV[8:] + b"id3 " + struct.pack("<I", len(tag)) + tag + b"\0" * (len(tag) % 2)
            (album / f"{index + 1}.wav").write_bytes(b"RIFF" + struct.pack("<I", len(body)) + body)


class Source(NativeFixture):
    def do_GET(self):
        if self.path == "/bench/seen":
            with self.server.audit_lock:
                self.result(dict(self.server.seen))
            return
        group = ("art" if self.path.startswith("/art.svg") else "catalog"
                 if self.path.startswith(("/v1/search", "/v1/artists/", "/v1/albums/")) else "other")
        with self.server.audit_lock:
            self.server.seen[group] += 1
            if "/tracks?" in self.path:
                self.server.seen["pages"] += 1
        if group == "catalog":
            if self.server.scenario == "rapid" and self.path.startswith("/v1/search"):
                query = parse_qs(urlsplit(self.path).query).get("q", [""])[0].casefold()
                key = "searchB" if query == "zeta sintetica" else "searchA" if "cuarteto" in query else None
                if key:
                    with self.server.audit_lock:
                        seen = self.server.seen
                        seen[key] += 1
                        seen["delayedActive"] += 1
                        seen["peakServerSearch"] = max(seen["peakServerSearch"], seen["delayedActive"])
                    # Count peer disconnects before writing anything. A server worker can
                    # briefly overlap the next client permit; its peak isn't the semaphore.
                    deadline = time.monotonic() + 2.5
                    try:
                        while (remaining := deadline - time.monotonic()) > 0:
                            if select.select([self.connection], [], [], min(remaining, .025))[0]:
                                try:
                                    closed = not self.connection.recv(1, socket.MSG_PEEK)
                                except ConnectionResetError:
                                    closed = True
                                if closed:
                                    with self.server.audit_lock:
                                        seen["peerClosed"] += 1
                                    self.close_connection = True
                                    return
                    finally:
                        with self.server.audit_lock:
                            seen["delayedActive"] -= 1
            if self.server.scenario == "failed":
                self.result({}, 503)
                return
            if self.server.scenario == "slow" and (self.path.startswith("/v1/search") or "/tracks?" in self.path):
                with self.server.audit_lock:
                    self.server.seen["delayedActive"] += 1
                try:
                    time.sleep(0.55)
                finally:
                    with self.server.audit_lock:
                        self.server.seen["delayedActive"] -= 1
        super().do_GET()

    def do_POST(self):
        with self.server.audit_lock:
            self.server.seen["post"] += 1
        super().do_POST()

    def log_message(self, *args):
        # Counters suffice; avoid storing full URLs.
        pass


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("scenario", choices=("slow", "failed", "offline", "rapid"))
    args = parser.parse_args()
    # Only a previously nonexistent scratch directory is accepted.
    args.root.mkdir()
    library(args.root / "media", args.scenario == "rapid")
    profile = args.root / "profile"
    plugin = profile / "plugins" / "fixture-nube-proof"
    plugin.mkdir(parents=True)
    settings = dict(onboardingVersion=1, theme="dark", reducedMotion=True, volume=0,
                    internetEnabled=args.scenario != "offline", autoCheckUpdates=False,
                    pluginCatalogueOnline=False, downloadArtistInformation=False,
                    enableDiscordRichPresence=False, downloadLyricsOnline=False,
                    autoAnalyzeLibrary=False, floatingPlayerEnabled=False)
    (profile / "v5-settings.json").write_text(json.dumps(settings), encoding="utf-8")
    with ThreadingHTTPServer(("127.0.0.1", 0), Source) as server:
        server.seen = dict(catalog=0, art=0, other=0, post=0, pages=0, delayedActive=0)
        if args.scenario == "rapid":
            server.seen.update(searchA=0, searchB=0, peakServerSearch=0, peerClosed=0)
        server.audit_lock = threading.Lock()
        server.artist_requests = dict(catalog=0, art=0, resolve=0)
        server.scenario = args.scenario
        server.unified = server.artist_release_proof = True
        server.peer = server.account = server.fail_home_second = False
        server.delay_catalog_ms = server.delay_last_ms = 0
        manifest = dict(id=plugin.name, name="Fuente de prueba", version="1", apiVersion=1,
                        runtime="http", defaultEnabled=True, allowLocalhost=True,
                        endpoint=f"http://127.0.0.1:{server.server_port}",
                        capabilities=["search", "stream", "artist_tracks"])
        (plugin / "manifest.json").write_text(json.dumps(manifest), encoding="utf-8")
        if args.scenario == "rapid":
            second = plugin.with_name("fixture-zeta-proof")
            second.mkdir()
            (second / "manifest.json").write_text(
                json.dumps(dict(manifest, id=second.name, name="Segunda fuente de prueba")), encoding="utf-8")
        port_file = args.root / "port.tmp"
        port_file.write_text(str(server.server_port), encoding="ascii")
        port_file.rename(args.root / "port")
        server.serve_forever()


if __name__ == "__main__":
    main()
