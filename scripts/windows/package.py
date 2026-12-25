"""Stage and verify the standalone Rust desktop, then optionally package it with NSIS."""
import argparse
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import tomllib
import zipfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]


def verify_loader(exe):
    # The native app currently exits 1 after displaying --help (no window, no audio,
    # no profile access). This checks the real executable and DLL loader without
    # claiming visual parity on a runner that may lack a hardware D3D11 device.
    env = dict(os.environ, PATH=str(Path(os.environ["SystemRoot"]) / "System32"))
    result = subprocess.run([exe, "--help"], env=env, cwd=exe.parent,
                            capture_output=True, text=True, errors="replace", timeout=30)
    if result.returncode != 1 or "--profile" not in result.stderr or "--smoke-ms" not in result.stderr:
        raise SystemExit(f"Standalone native desktop loader check failed ({result.returncode}): {result.stderr}")


def stage_payload(executable, stage):
    stage.mkdir()
    exe = stage / "ciacco_desktop.exe"  # Preserve the registered v5 shortcut and install filename.
    shutil.copy2(executable, exe)
    (stage / "licenses").mkdir()
    for name in ("Opus.txt", "Symphonia-Opus-adapter-MIT.txt"):
        shutil.copy2(HERE / "licenses" / name, stage / "licenses" / name)
    shutil.copy2(ROOT / "LICENSE", stage / "licenses/Ciacco-MIT.txt")
    verify_loader(exe)


def removal_list(stage, remove):
    budget = len(r"\Uninstall.exe")
    with remove.open("w", encoding="utf-8-sig") as stream:
        for path in sorted(stage.rglob("*"), reverse=True):
            rel = str(path.relative_to(stage))
            is_dir = path.is_dir()
            budget = max(budget, 1 + len(rel.encode("utf-16-le")) // 2 + (12 if is_dir else 0))
            escaped = rel.replace("$", "$$")
            print(f'{("RMDir" if is_dir else "Delete")} "$INSTDIR\\{escaped}"', file=stream)
    return budget


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("executable", type=Path)
    parser.add_argument("--makensis", default="makensis")
    parser.add_argument("--output", type=Path)
    parser.add_argument("--portable", type=Path, help="Also package the standalone payload as a ZIP")
    parser.add_argument("--verify-only", action="store_true")
    args = parser.parse_args()
    version = tomllib.loads((ROOT / "crates/ciacco-core/Cargo.toml").read_text(encoding="utf-8"))["package"]["version"]
    output = args.output.resolve() if args.output else ROOT / "target" / f"Ciacco_{version}_x64-setup.exe"
    with tempfile.TemporaryDirectory() as work:
        stage = Path(work) / "app"
        stage_payload(args.executable.resolve(strict=True), stage)
        if args.verify_only:
            print("Standalone Rust desktop loader verified; visual smoke requires a hardware D3D11 device.")
            return
        remove = Path(work) / "remove.nsh"
        budget = removal_list(stage, remove)
        output.parent.mkdir(parents=True, exist_ok=True)
        subprocess.run([args.makensis, "/V2", f"/DVERSION={version}", f"/DPAYLOAD={stage}",
                        f"/DPAYLOAD_PATH_BUDGET={budget}", f"/DREMOVE_LIST={remove}",
                        f"/DOUTPUT={output}", HERE / "desktop.nsi"], check=True)
        if args.portable:
            portable = args.portable.resolve()
            portable.parent.mkdir(parents=True, exist_ok=True)
            with zipfile.ZipFile(portable, "w", compression=zipfile.ZIP_DEFLATED) as archive:
                for path in sorted(stage.rglob("*")):
                    if path.is_file():
                        archive.write(path, path.relative_to(stage))
            print(portable)
    print(output)


if __name__ == "__main__":
    main()
