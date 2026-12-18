"""Loopback-only QA of per-room TLS trust on existing Ciacco Jam guest routes.

This is not a production listener, pairing protocol, or Android client.
Requires Python 3.11+ with cryptography already installed; no app dependency.
Only run against a disposable Jam Debug profile owned by this machine.
"""
from __future__ import annotations
import argparse
import base64
from datetime import datetime, timedelta, timezone
from http.client import HTTPConnection, HTTPSConnection
from http.server import BaseHTTPRequestHandler, HTTPServer
from pathlib import Path
import json
import os
import secrets
import shutil
import socket
import ssl
import subprocess
import time
from tempfile import TemporaryDirectory
from threading import Thread

from cryptography import x509
from cryptography.hazmat.primitives import hashes, serialization
from cryptography.hazmat.primitives.asymmetric import ec
from cryptography.x509.oid import ExtendedKeyUsageOID, NameOID
from ipaddress import IPv4Address

LOOPBACK = "127.0.0.1"
GUEST = "/v1/jam/guest/"
HOST = "/v1/jam/host/"
REDEEM = GUEST + "redeem"
ROUTES = {("GET", GUEST + "shortlist"), ("POST", GUEST + "propose"), ("POST", REDEEM)}
BODY_LIMIT = 1024


def identities(folder: Path) -> tuple[Path, Path, Path]:
    now = datetime.now(timezone.utc)
    root_key = ec.generate_private_key(ec.SECP256R1())
    server_key = ec.generate_private_key(ec.SECP256R1())
    anchor = x509.Name([x509.NameAttribute(NameOID.COMMON_NAME, "Ciacco temporary QA anchor")])
    local = x509.Name([x509.NameAttribute(NameOID.COMMON_NAME, "Ciacco loopback QA")])

    def base(subject, issuer, key):
        return (x509.CertificateBuilder().subject_name(subject).issuer_name(issuer)
                .public_key(key.public_key()).serial_number(x509.random_serial_number())
                .not_valid_before(now - timedelta(minutes=2)).not_valid_after(now + timedelta(hours=1)))

    ca = (base(anchor, anchor, root_key).add_extension(
        x509.BasicConstraints(ca=True, path_length=0), critical=True).sign(root_key, hashes.SHA256()))
    leaf = (base(local, anchor, server_key)
            .add_extension(x509.BasicConstraints(ca=False, path_length=None), critical=True)
            .add_extension(x509.SubjectAlternativeName([x509.IPAddress(IPv4Address(LOOPBACK))]), critical=False)
            .add_extension(x509.ExtendedKeyUsage([ExtendedKeyUsageOID.SERVER_AUTH]), critical=False)
            .sign(root_key, hashes.SHA256()))
    folder.mkdir()
    root, cert, key = (folder / name for name in ("ca.pem", "leaf.pem", "leaf-key.pem"))
    root.write_bytes(ca.public_bytes(serialization.Encoding.PEM))
    cert.write_bytes(leaf.public_bytes(serialization.Encoding.PEM))
    key.write_bytes(server_key.private_bytes(serialization.Encoding.PEM,
                    serialization.PrivateFormat.PKCS8, serialization.NoEncryption()))
    (folder / "leaf.der").write_bytes(leaf.public_bytes(serialization.Encoding.DER))
    (folder / "leaf-key.der").write_bytes(server_key.private_bytes(serialization.Encoding.DER,
                    serialization.PrivateFormat.PKCS8, serialization.NoEncryption()))
    return root, cert, key


def client(anchor: Path) -> ssl.SSLContext:
    # No system trust or arbitrary user-installed CA in this QA context.
    ctx = ssl.SSLContext(ssl.PROTOCOL_TLS_CLIENT)
    ctx.minimum_version = ssl.TLSVersion.TLSv1_3
    ctx.load_verify_locations(cafile=str(anchor))
    return ctx


def request(port, path, token, data=None, context=None):
    conn = (HTTPConnection(LOOPBACK, port, timeout=3) if context is None
            else HTTPSConnection(LOOPBACK, port, timeout=3, context=context))
    method = "GET" if data is None else "POST"
    body = None if data is None else json.dumps(data).encode("utf-8")
    headers = {"Content-Type": "application/json"}
    if token is not None:
        headers["Authorization"] = "Bearer " + token
    try:
        conn.request(method, path, body, headers)
        r = conn.getresponse()
        return r.status, json.loads(r.read(65536))
    finally:
        conn.close()


def handler(agent_port):
    class TestHandler(BaseHTTPRequestHandler):
        def setup(self):
            self.request.settimeout(3)
            super().setup()

        def log_message(self, *args):
            return  # no credentials or request detail in logs

        def do_GET(self):
            self.relay()

        def do_POST(self):
            self.relay()

        def relay(self):
            if (self.command, self.path) not in ROUTES:
                self.send_error(404)
                return
            length = self.headers.get("Content-Length", "0")
            if (not length.isascii() or not length.isdecimal() or len(length) > 4
                    or int(length) > BODY_LIMIT):
                self.send_error(400)
                return
            auth = self.headers.get("Authorization", "")
            if self.path != REDEEM and (len(auth) != 71 or not auth.startswith("Bearer ")):
                self.send_error(401)
                return
            try:
                data = json.loads(self.rfile.read(int(length))) if self.command == "POST" else None
                code, output = request(agent_port, self.path, None if self.path == REDEEM else auth[7:], data)
            except (ValueError, OSError):
                self.send_error(503)
                return
            value = json.dumps(output).encode("utf-8")
            self.send_response(code)
            self.send_header("Content-Type", "application/json")
            self.send_header("Cache-Control", "no-store")
            self.send_header("Content-Length", str(len(value)))
            self.end_headers()
            self.wfile.write(value)

    return TestHandler


def verify_rejected(port, name, trust):
    with socket.create_connection((LOOPBACK, port), timeout=3) as raw:
        try:
            with trust.wrap_socket(raw, server_hostname=name):
                raise RuntimeError("Unexpected acceptance of the QA TLS identity")
        except ssl.SSLCertVerificationError:
            return


def exercise(port, anchor, wrong, folder, agent, admin, invite, offer, java_home, native):
    pinned = client(anchor)
    with socket.create_connection((LOOPBACK, port), timeout=3) as raw:
        with pinned.wrap_socket(raw, server_hostname=LOOPBACK) as conn:
            negotiated = conn.version()
    assert negotiated == "TLSv1.3"
    if native:
        assert request(port, HOST + "status", admin, context=pinned)[0] == 404
        assert request(port, "/v1/status", admin, context=pinned)[0] == 404
    verify_rejected(port, LOOPBACK, client(wrong))
    verify_rejected(port, "different.invalid", pinned)
    payload = {"code": invite["code"]}
    java_host_worked = None
    if java_home is not None:
        bin_dir = java_home.resolve(strict=True) / "bin"
        java = str(bin_dir / ("java.exe" if os.name == "nt" else "java"))
        javac = str(bin_dir / ("javac.exe" if os.name == "nt" else "javac"))
        source = Path(__file__).resolve().parents[2] / "devices/tools/jam-lab/JamPinnedGuest.java"
        subprocess.run([javac, "-encoding", "UTF-8", "-d", str(folder), str(source)],
                       timeout=20, check=True)

        def run_java(ca, action, secret):
            return subprocess.run([java, "-cp", str(folder), "com.ciacco.jamlab.JamPinnedGuest", str(port), str(ca), action],
                                  input=secret+"\n", text=True, capture_output=True, timeout=8)

        redeemed = run_java(anchor, "redeem", invite["code"])
        assert redeemed.returncode == 0, redeemed.stderr
        guest = json.loads(redeemed.stdout)
    else:
        code, guest = request(port, REDEEM, None, payload, pinned)
        assert code == 200
    assert guest["token"] != invite["code"]
    assert request(port, REDEEM, None, payload, pinned)[0] == 401
    code, offers = request(port, GUEST + "shortlist", guest["token"], context=pinned)
    assert code == 200 and [x["id"] for x in offers["offers"]] == [offer["id"]]
    if java_home is not None:
        admitted = run_java(anchor, "shortlist", guest["token"])
        assert admitted.returncode == 0 and json.loads(admitted.stdout) == offers
        rejected = run_java(wrong, "shortlist", guest["token"])
        assert rejected.returncode != 0 and "SSLHandshakeException" in rejected.stderr
        java_host_worked = True
    code, proposal = request(port, GUEST + "propose", guest["token"], offer, pinned)
    assert code == 200
    code, pending = request(agent, HOST + "pending", admin)
    assert code == 200 and [x["id"] for x in pending["proposals"]] == [proposal["id"]]
    assert request(agent, HOST + "revoke", admin, {"id":guest["id"]})[0] == 200
    assert request(port, GUEST + "shortlist", guest["token"], context=pinned)[0] == 401
    print(json.dumps({"protocol":negotiated,"wrong_anchor_rejected":True,
                      "wrong_identity_rejected":True,"invitation_reuse_rejected":True,"proposed_then_revoked":True,
                      "jdk21_guest_correct_and_wrong_ca":java_host_worked, "native_rustls":native}))


def usb_lease_dir(raw):
    import re
    from tempfile import gettempdir
    path = Path(raw).resolve(strict=True)
    if (path.parent != Path(gettempdir()).resolve(strict=True)
            or not re.fullmatch(r"ciacco-jam-usb-lease-[0-9a-f]{32}", path.name)
            or not path.is_dir()):
        raise RuntimeError("Refusing an unowned USB QA lease location")
    return path


def write_lease(path, data):
    temporary = path.with_suffix(".next")
    with temporary.open("x", encoding="utf-8") as out:
        json.dump(data, out)
    for attempt in range(4):
        try:
            temporary.replace(path)
            return
        except PermissionError:
            if attempt == 3:
                raise
            time.sleep(0.04)


def hold_usb_lease(raw_path, port, anchor, agent, admin, track_id):
    """Keep the verified, native TLS listener ready for a separate lab client."""
    path = usb_lease_dir(raw_path)
    if any(file.name not in {"test-out.txt", "test-err.txt"} or not file.is_file()
           or file.is_symlink() for file in path.iterdir()):
        raise RuntimeError("Unexpected contents inside the USB QA lease directory")
    # The Rust TestServer uses a disabled audio device. A fixture queue is
    # still needed so approval can verify insertion without playing real audio.
    status, owner_queue = request(agent, "/v1/playback/play", admin, {"trackId": track_id})
    assert status == 200 and owner_queue["queueLen"] == 1
    code, invite = request(agent, HOST + "invite", admin, {})
    assert code == 200
    ttl = min(45, invite["expires_in_seconds"])
    assert ttl > 0
    expires = time.monotonic() + ttl
    public_der = x509.load_pem_x509_certificate(anchor.read_bytes()).public_bytes(serialization.Encoding.DER)
    descriptor = path / "invite.json"
    command_slot = path / "moderate.json"
    result = "ready"
    try:
        write_lease(descriptor, {"host": LOOPBACK, "port": port,
                    "public_der_base64": base64.b64encode(public_der).decode("ascii"),
                    "one_use_code": invite["code"], "expires_at_unix": time.time() + ttl})
        while time.monotonic() < expires and not (path / "stop").is_file():
            if shutil.disk_usage(path).free < 3758096384:
                raise RuntimeError("USB QA lease closed at the 3.5 GiB disk floor")
            code, state = request(agent, HOST + "status", admin)
            assert code == 200 and state["open"]
            if command_slot.exists():
                try:
                    if command_slot.stat().st_size > 512:
                        raise ValueError("oversized command")
                    command = json.loads(command_slot.read_text(encoding="utf-8"))
                    action, row = command["action"], command["id"]
                    if (type(row) is not int or row <= 0 or action not in {"approve", "revoke"}):
                        raise ValueError("unsupported moderation action")
                    allowed = (row in state["guests"] if action == "revoke"
                               else any(x["id"] == row for x in state["proposals"]))
                    if not allowed:
                        raise ValueError("not in this room")
                    reply, data = request(agent, HOST + action, admin, {"id": row})
                    result = action if reply == 200 else f"refused ({reply})"
                    if action == "approve" and reply == 200:
                        code, owner_queue = request(agent, "/v1/playback", admin)
                        assert code == 200
                        result = f"approved; queue={owner_queue['queueLen']}"
                except (KeyError, ValueError, TypeError, OSError):
                    result = "ignored invalid command"
                finally:
                    command_slot.unlink(missing_ok=True)
            write_lease(path / "status.json", {"open": True, "guests": state["guests"],
                        "proposals": state["proposals"], "last_action": result})
            time.sleep(0.25)
    finally:
        descriptor.unlink(missing_ok=True)
        command_slot.unlink(missing_ok=True)
        write_lease(path / "status.json", {"open": False, "last_action": "closed"})


def run(profile: Path, track_id: int, java_home: Path | None, native_dir=None, native_port=None):
    info = json.loads((profile / "agent.json").read_text("utf-8"))
    agent = int(info["port"])
    admin = info["token"]
    if not 1024 <= agent <= 65535 or not isinstance(admin, str) or len(admin) != 64:
        raise ValueError("Invalid local agent marker")
    status, value = request(agent, HOST + "status", admin)
    if status != 200 or value != {"open":False,"scope":"loopback"}:
        raise RuntimeError("Expected a fresh, closed loopback Jam lab")
    assert request(agent, HOST + "open", admin, {})[0] == 200
    try:
        status, offer = request(agent, HOST + "publish", admin, {"track_id":track_id})
        assert status == 200
        status, invite = request(agent, HOST + "invite", admin, {})
        assert status == 200 and 0 < invite["expires_in_seconds"] <= 120
        with TemporaryDirectory(prefix="ciacco-jam-tls-qa-") as temp:
            folder = Path(temp)
            wrong, _, _ = identities(folder / secrets.token_hex(6))
            if native_dir is not None:
                exercise(native_port, native_dir / "ca.pem", wrong, folder,
                         agent, admin, invite, offer, java_home, True)
                if lease := os.environ.get("CIACCO_JAM_USB_QA_LEASE_DIR"):
                    hold_usb_lease(lease, native_port, native_dir / "ca.pem", agent, admin, track_id)
                return
            anchor, cert, key = identities(folder / secrets.token_hex(6))
            server_ctx = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
            server_ctx.minimum_version = ssl.TLSVersion.TLSv1_3
            server_ctx.load_cert_chain(cert, key)
            with HTTPServer((LOOPBACK, 0), handler(agent)) as bridge:
                bridge.socket = server_ctx.wrap_socket(bridge.socket, server_side=True)
                port = bridge.server_address[1]
                thread = Thread(target=bridge.serve_forever, daemon=True)
                thread.start()
                try:
                    exercise(port, anchor, wrong, folder, agent, admin, invite, offer, java_home, False)
                finally:
                    bridge.shutdown()
                    thread.join(timeout=3)
    finally:
        request(agent, HOST + "close", admin, {})


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("profile", type=Path, nargs="?")
    ap.add_argument("track_id", type=int, nargs="?")
    ap.add_argument("--material-dir", type=Path, help="Generate disposable native TLS QA material")
    ap.add_argument("--native-dir", type=Path)
    ap.add_argument("--native-port", type=int)
    ap.add_argument("--java-home", type=Path, help="Optional JDK for an independent Java guest")
    args = ap.parse_args()
    if args.material_dir:
        path = args.material_dir.resolve()
        if not path.parent.name.startswith("ciacco-agent-api-") or path.name != "tls-material":
            ap.error("Refusing to create test key material outside an isolated agent test")
        identities(path)
        return
    if args.profile is None or args.track_id is None:
        ap.error("Provide the disposable profile and track ID")
    if (args.native_dir is None) != (args.native_port is None):
        ap.error("Native QA requires both certificate directory and port")
    if args.native_port is not None and not 1024 <= args.native_port <= 65535:
        ap.error("Invalid loopback port")
    profile = args.profile.resolve(strict=True)
    if not profile.name.startswith("ciacco-jam-tls-qa-"):
        ap.error("Refusing a non-QA profile")
    run(profile, args.track_id, args.java_home, args.native_dir, args.native_port)


if __name__ == "__main__":
    main()
