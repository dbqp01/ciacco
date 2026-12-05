#!/usr/bin/env python3
"""Render concept.svg through image-mode wrappers with headless Edge."""
import os
import subprocess
import tempfile
import time
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
WORK = ROOT / "icon-work"
PNG = WORK / "png"
EDGE = Path(r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe")
PROFILE = Path(tempfile.gettempdir()) / f"icon-creator-browser-dafhi-{os.getpid()}"
PROFILE.mkdir(parents=True, exist_ok=True)


def wrapper(name, src, size, bg=None, inset=1.0):
    path = WORK / "helpers" / f"{name}-{size}.svg"
    if bg:
        inner = int(round(size * inset))
        offset = (size - inner) // 2
        content = (
            f'<rect width="{size}" height="{size}" fill="{bg}"/>'
            f'<image href="../{src}" x="{offset}" y="{offset}" '
            f'width="{inner}" height="{inner}"/>'
        )
    else:
        content = f'<image href="../{src}" width="{size}" height="{size}"/>'
    path.write_text(
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{size}" height="{size}">{content}</svg>',
        encoding="utf-8",
    )
    return path


def shot(wrapper_path, out_path, size):
    out_path.parent.mkdir(parents=True, exist_ok=True)
    if out_path.exists():
        out_path.unlink()
    args = [
        "--headless=new",
        "--disable-gpu",
        "--hide-scrollbars",
        "--mute-audio",
        "--no-first-run",
        f"--user-data-dir={PROFILE}",
        "--disable-extensions",
        "--disable-sync",
        "--disable-background-networking",
        "--disable-component-update",
        "--no-pings",
        "--default-background-color=00000000",
        f"--window-size={size},{size}",
        f"--screenshot={out_path}",
        str(wrapper_path),
    ]
    arglist = ",".join("'%s'" % a.replace("'", "''") for a in args)
    ps = (
        f"Start-Process -FilePath '{EDGE}' -ArgumentList {arglist} "
        "-WindowStyle Hidden -Wait"
    )
    subprocess.run(["powershell", "-NoProfile", "-Command", ps], check=True, timeout=180)
    for _ in range(100):
        if out_path.exists() and out_path.stat().st_size > 0:
            break
        time.sleep(0.1)
    time.sleep(0.2)
    with Image.open(out_path) as im:
        actual = im.size
    if actual != (size, size):
        raise SystemExit(f"{out_path.name}: {actual}, expected {(size, size)}")
    return out_path


def icon(size, bg=None, inset=1.0, tag=""):
    w = wrapper(f"wrap{tag}", "concept.svg", size, bg, inset)
    return shot(w, PNG / f"icon-{size}{tag}.png", size)


def tray(size):
    w = wrapper("wrap-tray", "tray.svg", size)
    return shot(w, PNG / f"tray-{size}.png", size)


if __name__ == "__main__":
    for s in [16, 22, 24, 32, 48, 64, 96, 128, 192, 256, 512, 1024]:
        print(icon(s))
    print(icon(180, bg="#1b1b1b"))
    print(icon(512, bg="#1b1b1b", inset=0.8, tag="-maskable"))
    print(tray(32))
