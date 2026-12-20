"""Synthetic loopback catalogue and autonomous JS plugin. Never contacts any real provider."""
import argparse
import hashlib
import io
import json
from http.server import BaseHTTPRequestHandler, HTTPServer
from pathlib import Path
from zipfile import ZipFile


def standalone_package():
    manifest = {
        "id": "catalogue-standalone", "name": "Fuente autónoma de prueba", "version": "1.0.0",
        "apiVersion": 1, "runtime": "js", "entry": "index.js", "capabilities": ["home"],
        "defaultEnabled": True,
    }
    buf = io.BytesIO()
    with ZipFile(buf, "w") as package:
        package.writestr("manifest.json", json.dumps(manifest))
        package.writestr("index.js", "globalThis.plugin = { getHome() { return { shelves: [] }; } };")
    return buf.getvalue()


ZIP = standalone_package()
SHA256 = hashlib.sha256(ZIP).hexdigest()


def upgrade_package(version, capabilities):
    manifest = {
        "id": "catalogue-upgrade", "name": "Fuente actualizable de prueba", "version": version,
        "apiVersion": 1, "runtime": "js", "entry": "index.js",
        "capabilities": capabilities, "sessionOnly": True,
    }
    buf = io.BytesIO()
    with ZipFile(buf, "w") as package:
        package.writestr("manifest.json", json.dumps(manifest))
        package.writestr("index.js", "globalThis.plugin = {};")
    return buf.getvalue()


UPGRADES = {
    "0.5.4": (["search"], upgrade_package("0.5.4", ["search"])),
    "0.5.5": (["search", "artist_tracks"], upgrade_package("0.5.5", ["search", "artist_tracks"])),
}


class RegistryHandler(BaseHTTPRequestHandler):
    registry_checks = 0

    def reply(self, payload, content_type, etag=None):
        self.send_response(200)
        self.send_header("Content-Type", content_type)
        if etag:
            self.send_header("ETag", etag)
        self.send_header("Content-Length", str(len(payload)))
        self.end_headers()
        self.wfile.write(payload)

    def do_GET(self):
        if self.path == "/registry.json":
            type(self).registry_checks += 1
            if self.registry_checks != 1:
                self.send_error(503)
                return
            base = f"http://127.0.0.1:{self.server.server_port}"
            payload = json.dumps({"plugins": [
                {"id": "catalogue-standalone", "name": "Fuente autónoma de prueba", "version": "1.0.0",
                 "runtime": "js", "description": "Plugin sintético sin servicios propios.",
                 "capabilities": ["home"], "sha256": SHA256, "downloadUrl": f"{base}/standalone.zip"},
                {"id": "catalogue-dependent", "name": "Descriptor de prueba", "version": "1.0.0",
                 "runtime": "http", "allowLocalhost": True, "capabilities": ["search"],
                 "sha256": "0" * 64, "downloadUrl": f"{base}/do-not-download.zip"},
            ]}).encode()
            self.reply(payload, "application/json", '"native-catalogue-1"')
        elif self.path in ("/legacy/registry.json", "/upgrade/registry.json"):
            def entry(version):
                capabilities, package = UPGRADES[version]
                base = f"http://127.0.0.1:{self.server.server_port}"
                return {"id": "catalogue-upgrade", "name": "Fuente actualizable de prueba",
                        "version": version, "runtime": "js", "sessionOnly": True,
                        "capabilities": capabilities, "sha256": hashlib.sha256(package).hexdigest(),
                        "downloadUrl": f"{base}/upgrade-{version}.zip"}
            payload = {"plugins": [entry("0.5.4")]}
            if self.path.startswith("/upgrade/"):
                payload["pluginsV2"] = [entry("0.5.5")]
            self.reply(json.dumps(payload).encode(), "application/json")
        elif self.path in ("/upgrade-0.5.4.zip", "/upgrade-0.5.5.zip"):
            self.reply(UPGRADES[self.path[len("/upgrade-"):-len(".zip")]][1], "application/zip")
        elif self.path == "/standalone.zip":
            self.reply(ZIP, "application/zip")
        elif self.path == "/missing/registry.json":
            self.send_error(404)
        else:
            self.send_error(400, "Unexpected request")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--ready-file", type=Path, required=True)
    args = parser.parse_args()
    with HTTPServer(("127.0.0.1", 0), RegistryHandler) as server:
        args.ready_file.write_text(str(server.server_port), encoding="ascii")
        server.serve_forever()
