"""Synthetic loopback registry. Run with --ready-file in a scratch directory."""
import argparse
import json
from http.server import BaseHTTPRequestHandler, HTTPServer
from pathlib import Path

class RegistryHandler(BaseHTTPRequestHandler):
    registry_checks = 0

    def do_GET(self):
        if self.path == "/registry.json":
            type(self).registry_checks += 1
            if self.registry_checks == 1:
                payload = json.dumps({"plugins": [{
                    "id": "catalogue-fixture", "name": "Catálogo de prueba", "version": "1",
                    "allowLocalhost": True, "capabilities": ["home"],
                    "downloadUrl": f"http://127.0.0.1:{self.server.server_port}/must-not-install.zip"
                }]}).encode()
                self.send_response(200)
                self.send_header("Content-Type", "application/json")
                self.send_header("ETag", '"native-catalogue-1"')
                self.send_header("Content-Length", str(len(payload)))
                self.end_headers()
                self.wfile.write(payload)
            else:
                self.send_error(503)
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
