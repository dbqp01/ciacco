"""Stage metadata for the separately built, locally supplied Android bridge.

Never downloads artifacts or copies Windows executables. Release publishers must
make corresponding GPL source for the recorded revision available separately.
"""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[1]
BRIDGE_NAME = "libciacco_ytm_bridge.so"
ABIS = ("arm64-v8a", "x86_64")
SOURCE_REPO = "https://github.com/dbqp01/ciacco-ytm-bridge"


def git(repo, *args):
    return subprocess.check_output(["git", "-C", str(repo), *args], text=True).strip()


def git_bytes(repo, *args):
    return subprocess.check_output(["git", "-C", str(repo), *args])


def source_snapshot(repo, expected_revision, working_tree=False, expected_patch_sha=None):
    revision = git(repo, "rev-parse", "HEAD")
    if revision != expected_revision:
        raise ValueError("Bridge source must match the exact build base revision")
    tree = git(repo, "rev-parse", "HEAD^{tree}")
    status = git(repo, "status", "--porcelain", "--untracked-files=normal")
    if not working_tree:
        if (status or expected_patch_sha is not None
                or git_bytes(repo, "ls-files", "--others", "-z", "--", "src/")):
            raise ValueError("Bridge source must match the exact clean build revision")
        return {"sourceKind": "clean", "revision": revision, "tree": tree}, None
    if (git_bytes(repo, "ls-files", "--others", "--exclude-standard", "-z")
            or git_bytes(repo, "ls-files", "--others", "-z", "--", "src/")):
        raise ValueError("Refusing to omit untracked files from working-tree source provenance")
    changed = git_bytes(repo, "diff", "--name-only", "--no-renames", "-z", "HEAD", "--").split(b"\0")
    paths = [name for name in changed if name]
    # This emergency local-build mode is restricted to tracked Rust source;
    # never embed profile files, generated assets, credentials or arbitrary data.
    if not paths or any(not (name.startswith(b"src/") and name.endswith(b".rs")) for name in paths):
        raise ValueError("Working-tree source patch must contain only Rust source files under src/")
    patch = git_bytes(repo, "diff", "--binary", "--full-index", "--no-ext-diff",
                      "--no-textconv", "--no-color", "HEAD", "--")
    digest = hashlib.sha256(patch).hexdigest()
    if not patch or digest != expected_patch_sha:
        raise ValueError("Working-tree patch SHA-256 differs from the actual binary build")
    return {
        "sourceKind": "workingTree", "baseRevision": revision, "baseTree": tree,
        "patchFile": "source.patch", "patchSha256": digest,
    }, patch


def stage(repo, expected_revision, working_tree=False, expected_patch_sha=None):
    snapshot, source_patch = source_snapshot(repo, expected_revision, working_tree, expected_patch_sha)
    native = ROOT / "app/src/main/jniLibs"
    binaries = {}
    for abi in ABIS:
        path = native / abi / BRIDGE_NAME
        if not path.is_file():
            raise ValueError(f"Missing local Android binary: {abi}/{BRIDGE_NAME}")
        binaries[abi] = hashlib.sha256(path.read_bytes()).hexdigest()
    manifest = json.loads((repo / "plugin/manifest.json").read_text(encoding="utf-8"))
    if manifest["id"] != "yt-music" or manifest["license"] != "GPL-3.0-or-later":
        raise ValueError("Unexpected bridge identity/license")
    # The APK communicates via HTTP alone. No service installer, Windows
    # artifacts, custom endpoints or bearer-token configuration belong here.
    manifest.pop("service", None)
    manifest.update(runtime="http", endpoint="http://127.0.0.1:47910",
                    allowLocalhost=True, allowedDomains=[], defaultEnabled=False,
                    configSchema=[])
    manifest["description"] = (
        "Fuente comunitaria de YouTube Music. Servicio HTTP local empaquetado "
        "como ejecutable separado GPL-3.0-or-later, sin integrarlo en el núcleo MIT."
    )
    notice = (repo / "NOTICE").read_bytes()
    license_text = (repo / "LICENSE").read_bytes()
    source = {
        "repository": SOURCE_REPO,
        **snapshot,
        "license": manifest["license"],
        "binarySha256": binaries,
        "distribution": ("Local build; any distributor must provide corresponding GPL "
                         "source for this exact source state and its dependencies."),
    }
    destination = ROOT / "app/src/main/assets/plugins/yt-music"
    destination.mkdir(parents=True, exist_ok=True)
    for name, value in {
        "manifest.json": (json.dumps(manifest, ensure_ascii=False, indent=2) + "\n").encode(),
        "source.json": (json.dumps(source, indent=2) + "\n").encode(),
        "NOTICE": notice,
        "LICENSE": license_text,
    }.items():
        (destination / name).write_bytes(value)
    patch_path = destination / "source.patch"
    if source_patch is not None:
        patch_path.write_bytes(source_patch)
    else:
        # Remove only our generated stale patch, never source or credentials.
        patch_path.unlink(missing_ok=True)
    print(f"Staged GPL sidecar metadata for {expected_revision} ({snapshot['sourceKind']}, both ABIs)")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("bridge_repo", type=Path)
    parser.add_argument("--revision", required=True, help="Full commit used to build both Android PIEs")
    parser.add_argument("--working-tree", action="store_true",
                        help="Include the exact tracked Rust source patch on top of --revision")
    parser.add_argument("--patch-sha256", help="Exact raw Git patch SHA-256 recorded at binary build time")
    args = parser.parse_args()
    stage(args.bridge_repo.resolve(strict=True), args.revision, args.working_tree, args.patch_sha256)
