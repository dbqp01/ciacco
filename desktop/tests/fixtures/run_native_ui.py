"""Run the Qt integration suite with isolated, synthetic loopback providers."""
from contextlib import ExitStack, contextmanager
from pathlib import Path
import os
import subprocess
import sys
import tempfile
import time


FIXTURES = Path(__file__).resolve().parent


def read_port(path: Path) -> str:
    value = path.read_text(encoding="ascii").strip()
    if not value.isascii() or not value.isdecimal() or not 0 < int(value) <= 65535:
        raise ValueError(f"Invalid fixture port in {path.name}")
    return value


@contextmanager
def service(directory: Path, name: str, script: str, *options: str):
    ready = directory / f"{name}.port"
    log_path = directory / f"{name}.log"
    with log_path.open("wb") as log:
        proc = subprocess.Popen(
            [sys.executable, "-I", str(FIXTURES / script), "--ready-file", str(ready), *options],
            stdout=log,
            stderr=subprocess.STDOUT,
        )
        try:
            deadline = time.monotonic() + 12
            while time.monotonic() < deadline:
                if proc.poll() is not None:
                    break
                try:
                    port = read_port(ready)
                except (FileNotFoundError, ValueError):
                    time.sleep(0.04)
                else:
                    yield port
                    return
            details = log_path.read_text(encoding="utf-8", errors="replace").strip()
            raise RuntimeError(f"Could not start the {name} fixture ({proc.poll()}): {details}")
        finally:
            if proc.poll() is None:
                proc.terminate()
                try:
                    proc.wait(timeout=3)
                except subprocess.TimeoutExpired:
                    proc.kill()
                    proc.wait()


def main() -> int:
    if len(sys.argv) < 2:
        raise SystemExit("Usage: run_native_ui.py <ciacco_ui_tests> [Qt test arguments...]")
    provider = "native_music_source.py"
    env = os.environ.copy()
    with tempfile.TemporaryDirectory(prefix="ciacco-ui-fixtures-") as temp, ExitStack() as stack:
        directory = Path(temp)
        refused = directory / "refused.port"

        def start(variable: str, name: str, script: str, *args: str):
            env[variable] = stack.enter_context(service(directory, name, script, *args))

        start("CIACCO_TEST_REGISTRY_PORT", "registry", "native_registry_catalogue.py")
        start("CIACCO_TEST_NATIVE_SOURCE_PORT", "source", provider, "--delay-last-ms", "550", "--fresh-gap")
        start("CIACCO_TEST_NATIVE_BROWSER_PORT", "browser", provider, "--delay-last-ms", "550")
        start("CIACCO_TEST_TRANSPORT_REGRESSION_PORT", "step", provider, "--delay-last-ms", "800")
        start("CIACCO_TEST_DOWNLOAD_REGRESSION_PORT", "save", provider, "--unified", "--delay-last-ms", "800")
        start("CIACCO_TEST_UNIFIED_PRIMARY_PORT", "primary", provider, "--unified")
        start("CIACCO_TEST_ARTIST_RELEASE_PROOF_PORT", "artist-proof", provider, "--unified", "--artist-release-proof")
        start("CIACCO_TEST_UNIFIED_PEER_PORT", "peer", provider, "--unified", "--delay-catalog-ms", "650", "--peer")
        # The retry test must own the second Home request, independent of
        # earlier artist and search suites using the ordinary peer.
        start("CIACCO_TEST_UNIFIED_RETRY_PORT", "retry-peer", provider, "--unified", "--delay-catalog-ms", "650",
              "--fail-home-second", "--refused-port-file", str(refused))
        env["CIACCO_TEST_UNIFIED_REFUSED_PORT"] = read_port(refused)
        account_delay = ("--account-real-timeout",) if env.get("CIACCO_TEST_ACCOUNT_REAL_TIMEOUT") == "1" else ()
        start("CIACCO_TEST_ACCOUNT_PORT", "account", provider, "--account", "allowed", *account_delay)
        start("CIACCO_TEST_ACCOUNT_DENIED_PORT", "account-denied", provider, "--account", "denied")
        return subprocess.run(sys.argv[1:], env=env, timeout=480).returncode


if __name__ == "__main__":
    raise SystemExit(main())
