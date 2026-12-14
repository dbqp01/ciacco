#!/usr/bin/env python3
"""Exercise the Audius adapter with Ciacco's real CLI + Boa, no network or user profile.

    CIACCO_CLI=/path/to/ciacco python scripts/test-audius.py -v

The fixture plugin has no allowed hosts. Its only HTTP implementation is the
in-memory function below; the production source is not modified on disk.
"""
import json
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
import unittest

ROOT = Path(__file__).resolve().parents[1]
SOURCE = ROOT / "plugins" / "audius"
CLI = Path(os.environ.get("CIACCO_CLI", ROOT / "target" / "debug" /
                          ("ciacco.exe" if os.name == "nt" else "ciacco"))).resolve()

RATE_LIMITED = "La fuente recibió demasiadas solicitudes. Espera un momento antes de volver a intentar."
TEMPORARILY_UNAVAILABLE = "La fuente no está disponible temporalmente. Inténtalo más tarde."
NOT_AVAILABLE = "El contenido no está disponible en esta fuente."
RESTRICTED = "La fuente restringe el acceso a este contenido."
GENERIC = "No se pudo completar la operación en esta fuente."

FIXTURE = r"""
function fixtureFetch(url, options) {
  const prefix = "https://api.audius.co/v1/tracks/";
  if (!url.startsWith(prefix) || options.method !== "GET"
      || options.headers.Accept !== "application/json") throw new Error("bad request");
  const path = url.slice(prefix.length);
  const sample = {
    id: "Ab2", title: "  Luz\nazul ", duration: 123.456,
    user: {name: "Ámbar", handle: "ambar", is_available: true, is_deactivated: false},
    is_available: true, is_streamable: true, is_stream_gated: false,
    is_unlisted: false, is_delete: false, is_scheduled_release: false,
    access: {stream: true, download: false}, stream_conditions: null, allowed_api_keys: [],
    album_backlink: {playlist_name: "Noche"},
    stream: {url: "https://ignored.invalid/mock"}, artwork: {"150x150": "ignored"}
  };
  const track = (id, props) => Object.assign({}, sample, {id}, props);
  const response = data => ({ok: true, status: 200, body: JSON.stringify({data})});
  if (path === "trending?time=week&limit=20&offset=0") return response([sample]);
  if (path === "search?query=Azul%20%23%2B%25%20%C3%B1&limit=20&offset=40") {
    return response(Array.from({length: 20}, (_, i) => track("r" + i)));
  }
  if (path === "search?query=vac%C3%ADo&limit=20&offset=0") return response([]);
  if (path === "search?query=fixture&limit=20&offset=0") {
    return response([null, {}, sample, sample, track("ab2", {
      title: "Nube", album_backlink: null, user: {...sample.user, name: " "}, duration: -3
    }), track("other", {title: ""}), track("other2", {user: null}),
    track("bad/id"), track("d", {duration: 2147484})]);
  }
  const exclusions = [
    {is_available: false}, {is_streamable: false}, {is_stream_gated: true}, {is_delete: true},
    {access: {stream: false, download: true}}, {access: null}, {stream_conditions: {}},
    {is_unlisted: true}, {is_scheduled_release: true}, {is_hidden: true}, {is_private: true},
    {allowed_api_keys: ["restricted"]}, {user: {...sample.user, is_deactivated: true}},
    {user: {...sample.user, is_available: false}}, {is_stream_gated: null}, {is_unlisted: null}
  ];
  if (path === "search?query=excluded&limit=20&offset=0") {
    return response(exclusions.map((row, i) => track("x" + i, row)));
  }
  if (path === "search?query=bad&limit=20&offset=0") return response({});
  if (path === "Ab2" || path === "ab2") return response(track(path));
  if (path === "wrongId") return response(sample);
  if (path === "locked") return response(track(path, {is_stream_gated: true}));
  if (path === "private") return response(track(path, {is_unlisted: true}));
  if (path === "removed") return response(track(path, {is_delete: true}));
  if (path === "malformed") return {ok: true, status: 200, body: "DO_NOT_ECHO"};
  if (path === "missing") return response(null);
  if (/^e[0-9]{3}$/.test(path)) return {ok: false, status: +path.slice(1), body: "DO_NOT_ECHO"};
  throw new Error("DO_NOT_ECHO");
}
"""


def fixture_source():
    source = (SOURCE / "index.js").read_text(encoding="utf-8")
    # Substitute HTTP only. In particular, never fabricate the host's policy.
    return (FIXTURE + "\n(function(ciacco) {\n" + source
            + "\n})({sessionOnly:ciacco.sessionOnly,http:{fetch:fixtureFetch}});\n")


class AudiusTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        if not CLI.is_file():
            raise RuntimeError("Build the Ciacco CLI first, or set CIACCO_CLI.")
        cls.tmp = TemporaryDirectory(prefix="ciacco-audius-test-")
        cls.addClassCleanup(cls.tmp.cleanup)
        root = Path(cls.tmp.name)
        cls.profile = root / "profile"
        cls.profile.mkdir()
        plugin = root / "fixture"
        plugin.mkdir()
        manifest = json.loads((SOURCE / "manifest.json").read_text(encoding="utf-8"))
        cls.manifest = manifest.copy()
        manifest["allowedDomains"] = []
        (plugin / "manifest.json").write_text(json.dumps(manifest), encoding="utf-8")
        (plugin / "index.js").write_text(fixture_source(), encoding="utf-8")
        installed = cls.run_cli("install", str(plugin))
        if installed["enabled"]:
            raise AssertionError("Session-only source activated without review")
        cls.run_cli("accept-session", "audius")

    @classmethod
    def run_cli(cls, *args, error=None, profile=None):
        profile = profile or cls.profile
        proc = subprocess.run(
            [str(CLI), "--app-data", str(profile), "--agent", str(profile / "none.json"),
             "--no-launch", "--json", "plugin", *args],
            cwd=cls.tmp.name, capture_output=True, encoding="utf-8", timeout=15,
        )
        output = proc.stdout + proc.stderr
        if "DO_NOT_ECHO" in output or "ignored.invalid" in output:
            raise AssertionError("Raw provider response escaped the plugin boundary")
        if error is not None:
            if not proc.returncode or error not in output:
                raise AssertionError(f"Expected error {error!r}; got {output!r}")
            return None
        if proc.returncode:
            raise AssertionError(output)
        return json.loads(proc.stdout)

    def search(self, query, page=0, kind="track", error=None):
        return self.run_cli("search", "audius", query, "--page", str(page), "--kind", kind, error=error)

    def test_manifest_and_installation(self):
        self.assertEqual(self.manifest["id"], "audius")
        self.assertEqual(self.manifest["capabilities"], ["search", "stream"])
        self.assertEqual(self.manifest["allowedDomains"], ["api.audius.co"])
        self.assertFalse(self.manifest["allowLocalhost"])
        self.assertTrue(self.manifest["sessionOnly"])
        self.assertEqual(self.manifest["configSchema"], [])
        [info] = self.run_cli("list")
        self.assertTrue(info["enabled"])
        self.assertEqual(info["manifest"]["allowedDomains"], [])
        self.assertIs(info["manifest"].get("sessionOnly"), True)
        self.assertEqual(info["config"], {})

    def test_refuse_legacy_or_non_session_host_before_network(self):
        root = Path(self.tmp.name)
        legacy, profile = root / "legacy", root / "profile-old"
        legacy.mkdir()
        profile.mkdir()
        manifest = dict(self.manifest, allowedDomains=[], sessionOnly=False)
        (legacy / "manifest.json").write_text(json.dumps(manifest), encoding="utf-8")
        (legacy / "index.js").write_bytes((SOURCE / "index.js").read_bytes())
        self.run_cli("install", str(legacy), profile=profile)
        for operation in ("search", "resolve"):
            self.run_cli(operation, "audius", "Ab2", error="actualiza Ciacco", profile=profile)

    def test_search_maps_opaque_ids_metadata_and_integer_duration(self):
        result = self.search("fixture")
        self.assertIsNone(result["nextPage"])
        first, second, third = result["items"]
        self.assertEqual(first, dict(kind="track", remoteId="Ab2", title="Luz azul",
                                     artists=["Ámbar"], album="Noche", durationMs=123456, artworkUrl=None))
        self.assertEqual(second["remoteId"], "ab2")
        self.assertEqual(second["artists"], ["ambar"])
        self.assertEqual(second["album"], "Audius")
        self.assertEqual(second["durationMs"], 0)
        self.assertEqual(third["durationMs"], 0)

    def test_discovery_and_paging(self):
        self.assertEqual(self.search("   ")["items"][0]["remoteId"], "Ab2")
        page = self.search(" Azul #+% ñ  ", 2)
        self.assertEqual(page["nextPage"], 3)
        self.assertEqual([item["remoteId"] for item in page["items"]], [f"r{i}" for i in range(20)])
        self.assertEqual(self.search("vacío"), {"items": [], "nextPage": None})
        self.assertEqual(self.search("anything", kind="album"), {"items": [], "nextPage": None})

    def test_unsupported_inputs(self):
        self.search("x" * 257, error=GENERIC)
        self.search("x", 10001, error=GENERIC)
        self.search("bad", error=GENERIC)
        for remote_id in ("../Ab2", "Ab2?raw=1", "x" * 65, "Ab2#"):
            with self.subTest(remote_id=remote_id):
                self.run_cli("resolve", "audius", remote_id, error=GENERIC)

    def test_visibility_and_revalidation(self):
        self.assertEqual(self.search("excluded")["items"], [])
        for remote_id in ("locked", "wrongId", "private", "removed"):
            with self.subTest(remote_id=remote_id):
                expected = RESTRICTED if remote_id == "locked" else NOT_AVAILABLE
                self.run_cli("resolve", "audius", remote_id, error=expected)
        for remote_id in ("Ab2", "ab2"):
            stream = self.run_cli("resolve", "audius", remote_id)
            self.assertEqual(stream["url"], f"https://api.audius.co/v1/tracks/{remote_id}/stream")
            self.assertEqual(stream["mime"], "audio/mpeg")
            self.assertEqual(stream["headers"], {})

    def test_provider_errors_are_actionable_not_raw(self):
        for value, error in {
            "e401": RESTRICTED, "e403": RESTRICTED, "e404": NOT_AVAILABLE,
            "e410": NOT_AVAILABLE, "e429": RATE_LIMITED, "e503": TEMPORARILY_UNAVAILABLE,
            "e408": TEMPORARILY_UNAVAILABLE, "offline": TEMPORARILY_UNAVAILABLE,
            "e400": GENERIC, "malformed": GENERIC, "missing": GENERIC,
        }.items():
            with self.subTest(value=value):
                self.run_cli("resolve", "audius", value, error=error)

    def test_session_host_masks_unrecognized_errors_and_non_errors(self):
        root = Path(self.tmp.name)
        sample, profile = root / "redaction", root / "profile-redaction"
        sample.mkdir()
        profile.mkdir()
        manifest = dict(self.manifest, allowedDomains=[])
        (sample / "manifest.json").write_text(json.dumps(manifest), encoding="utf-8")
        (sample / "index.js").write_text("""
globalThis.plugin = {
  search(query) {
    if (query === "string") throw "rate_limited";
    if (query === "object") throw {message:"restricted", details:"DO_NOT_ECHO"};
    if (query === "suffix") throw new Error("not_available DO_NOT_ECHO");
    if (query === "space") throw new Error(" temporarily_unavailable");
    throw new Error("DO_NOT_ECHO");
  }
};
""", encoding="utf-8")
        self.run_cli("install", str(sample), profile=profile)
        self.run_cli("accept-session", "audius", profile=profile)
        for query in ("string", "object", "suffix", "space", "other"):
            with self.subTest(query=query):
                self.run_cli("search", "audius", query, "--page", "0", error=GENERIC, profile=profile)


if __name__ == "__main__":
    unittest.main()
