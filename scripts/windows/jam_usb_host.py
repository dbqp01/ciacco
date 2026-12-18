"""Run the verified Windows-native Jam fixture as a short, local USB lab host.

No ADB, no device discovery, no firewall, no non-loopback binding. For use
after separate permission for an actual phone. The checked-in self-test uses
only an ordinary Windows loopback HTTPS client.
"""
from __future__ import annotations
import argparse
import base64
import hashlib
import json
import os
from pathlib import Path
import shutil
import socket
import ssl
import subprocess
import sys
from tempfile import gettempdir
import time
from uuid import uuid4

# -I disables the sibling script folder in sys.path. Load only the pinned
# repository helper, not same-named modules from an arbitrary directory.
import importlib.util
spec = importlib.util.spec_from_file_location("ciacco_tls_qa", Path(__file__).with_name("jam_tls_loopback.py"))
assert spec and spec.loader
qa = importlib.util.module_from_spec(spec)
spec.loader.exec_module(qa)

RUST_SHA = "0d118dcc1c4f75bfbe03384fbc8da257ca290f801eaf59e1eeb27d325fd4f47b"
RUST_TEST = "agent_api::tests::jam_tls_guest_redeems_one_time_invite"
SYSTEM_FLOOR = 3758096384


def call(path, predicate, deadline, child):
    while time.monotonic() < deadline:
        if child.poll() is not None:
            diagnostic = (path.parent / "test-out.txt").read_text(encoding="utf-8", errors="replace")
            diagnostic += (path.parent / "test-err.txt").read_text(encoding="utf-8", errors="replace")
            raise RuntimeError("Native QA host exited before the expected state: " + diagnostic[-2500:])
        try:
            state = json.loads(path.read_text(encoding="utf-8"))
            if predicate(state):
                return state
        except (OSError, json.JSONDecodeError):
            pass
        time.sleep(0.12)
    raise RuntimeError(f"Timed out waiting for {path.name}")


def self_test(path, invite, child):
    port = invite["port"]
    if invite["host"] != qa.LOOPBACK:
        raise RuntimeError("Refusing non-loopback address")
    public = path / "client-anchor.pem"
    public.write_text(ssl.DER_cert_to_PEM_cert(base64.b64decode(invite["public_der_base64"])), encoding="ascii")
    tls = qa.client(public)
    data = {"code": invite["one_use_code"]}
    status, guest = qa.request(port, qa.REDEEM, None, data, tls)
    assert status == 200
    assert qa.request(port, qa.REDEEM, None, data, tls)[0] == 401
    status, response = qa.request(port, qa.GUEST + "shortlist", guest["token"], context=tls)
    assert status == 200 and len(response["offers"]) == 1
    offer = response["offers"][0]["id"]
    status, proposal = qa.request(port, qa.GUEST + "propose", guest["token"], {"id": offer}, tls)
    assert status == 200
    status_path = path / "status.json"
    deadline = time.monotonic()+12
    call(status_path, lambda r:any(x["id"] == proposal["id"] for x in r["proposals"]), deadline, child)
    qa.write_lease(path / "moderate.json", {"action":"approve","id":proposal["id"]})
    call(status_path, lambda r:r.get("last_action") == "approved; queue=2", deadline, child)
    qa.write_lease(path / "moderate.json", {"action":"revoke","id":guest["id"]})
    call(status_path, lambda r:r.get("last_action") == "revoke", deadline, child)
    assert qa.request(port, qa.GUEST + "shortlist", guest["token"], context=tls)[0] == 401
    (path / "stop").touch(exist_ok=False)


def clean_folder(path):
    qa.usb_lease_dir(path)
    for name in ("client-anchor.pem", "invite.json", "invite.next", "moderate.json", "moderate.next",
                 "status.json", "status.next", "test-out.txt", "test-err.txt", "stop"):
        file = path / name
        if file.is_symlink():
            raise RuntimeError("Unexpected link inside local QA directory")
        file.unlink(missing_ok=True)
    path.rmdir()


def run(check_only):
    repo = Path(__file__).resolve().parents[2]
    native = repo / "target/debug/deps/ciacco_core-e03d31eb46ec6741.exe"
    if shutil.disk_usage(repo).free < SYSTEM_FLOOR + 64 * 1024 * 1024:
        raise RuntimeError("Hold at least 3.5 GiB plus a small scratch margin before QA")
    with native.open("rb") as executable:
        if hashlib.file_digest(executable, "sha256").hexdigest() != RUST_SHA:
            raise RuntimeError("Expected the verified native Jam test executable, no rebuild attempted")
    path = Path(gettempdir()).resolve() / ("ciacco-jam-usb-lease-" + uuid4().hex)
    path.mkdir()
    child = None
    try:
        env = dict(os.environ, CIACCO_JAM_TLS_PYTHON=sys.executable, CIACCO_JAM_USB_QA_LEASE_DIR=str(path))
        env.pop("CIACCO_JAM_TLS_JAVA_HOME", None)
        env["PATH"] = r"C:\Qt\Tools\mingw1510_64\bin" + os.pathsep + env.get("PATH", "")
        out_path, err_path = path / "test-out.txt", path / "test-err.txt"
        with out_path.open("wb") as output, err_path.open("wb") as errors:
            child = subprocess.Popen(
                [str(native), RUST_TEST, "--ignored", "--nocapture"], cwd=repo, env=env,
                stdout=output, stderr=errors,
            )
            invite = call(path / "invite.json", lambda r:r.get("host") == qa.LOOPBACK,
                          time.monotonic()+16, child)
            if check_only:
                self_test(path, invite, child)
            else:
                print("Local Rust TLS host ready; descriptor at", path / "invite.json", flush=True)
                print("This lease is valid for no more than 45 s; send stop in", path, flush=True)
            code = child.wait(timeout=62)
        result = out_path.read_text(encoding="utf-8", errors="replace")
        if code != 0 or '"native_rustls":true' not in result:
            raise RuntimeError("Native QA fixture did not report success: " + err_path.read_text(errors="replace")[-800:])
        if (path / "invite.json").exists():
            raise RuntimeError("Invitation was not cleaned up on shutdown")
        try:
            with socket.create_connection((qa.LOOPBACK, invite["port"]), timeout=2):
                raise RuntimeError("Local TLS listener unexpectedly still open")
        except (ConnectionRefusedError, TimeoutError):
            # Also verified by the Rust fixture before successful exit.
            pass
        if check_only:
            print("Native TLS 1.3: start, join once, queue=2 moderation, revocation, shutdown verified.")
    finally:
        if child and child.poll() is None:
            (path / "stop").touch(exist_ok=True)
            try:
                child.wait(timeout=7)
            except subprocess.TimeoutExpired:
                child.kill()
                child.wait(timeout=5)
        clean_folder(path)


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--self-test", action="store_true", help="moderate a synthetic Windows HTTPS guest, no ADB")
    run(ap.parse_args().self_test)
