#!/usr/bin/env python3
"""Pack the rendered PNGs into the full icon set and, with --apply, the Tauri paths."""
import shutil
import struct
import sys
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
WORK = ROOT / "icon-work"
PNG = WORK / "png"
SET = ROOT / "dafhi"

ICO_SIZES = [16, 24, 32, 48, 64, 128, 256]
ICNS_ENTRIES = [
    ("icp4", 16), ("icp5", 32), ("ic11", 32), ("icp6", 64), ("ic12", 64),
    ("ic07", 128), ("ic08", 256), ("ic13", 256), ("ic09", 512), ("ic14", 512),
    ("ic10", 1024),
]
LINUX_SIZES = [16, 22, 24, 32, 48, 64, 96, 128, 192, 256, 512]


def write_ico(path, sizes):
    pngs = [(s, (PNG / f"icon-{s}.png").read_bytes()) for s in sizes]
    out = bytearray(struct.pack("<HHH", 0, 1, len(pngs)))
    offset = 6 + 16 * len(pngs)
    for s, data in pngs:
        w = 0 if s == 256 else s
        out += struct.pack("<BBBBHHII", w, w, 0, 0, 1, 32, len(data), offset)
        offset += len(data)
    for _, data in pngs:
        out += data
    path.write_bytes(out)


def write_icns(path):
    body = bytearray()
    for typ, size in ICNS_ENTRIES:
        data = (PNG / f"icon-{size}.png").read_bytes()
        body += typ.encode() + struct.pack(">I", 8 + len(data)) + data
    path.write_bytes(b"icns" + struct.pack(">I", 8 + len(body)) + body)


def make_trays():
    src = Image.open(PNG / "tray-32.png").convert("RGBA")
    src.save(PNG / "tray_black.png")
    white = Image.new("RGBA", src.size, (255, 255, 255, 0))
    white.putalpha(src.getchannel("A"))
    white.save(PNG / "tray_white.png")
    (SET / "tray").mkdir(parents=True, exist_ok=True)
    shutil.copyfile(PNG / "tray_black.png", SET / "tray" / "tray_black.png")
    shutil.copyfile(PNG / "tray_white.png", SET / "tray" / "tray_white.png")


def main():
    for d in ["windows", "macos", "linux/scalable/apps", "web", "tray"]:
        (SET / d).mkdir(parents=True, exist_ok=True)
    for s in LINUX_SIZES:
        d = SET / "linux" / "hicolor" / f"{s}x{s}" / "apps"
        d.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(PNG / f"icon-{s}.png", d / "dafhi.png")

    shutil.copyfile(PNG / "icon-1024.png", SET / "icon-1024.png")
    shutil.copyfile(WORK / "concept.svg", SET / "icon.svg")
    shutil.copyfile(WORK / "concept.svg", SET / "linux" / "scalable" / "apps" / "dafhi.svg")
    shutil.copyfile(WORK / "concept.svg", SET / "web" / "favicon.svg")

    write_ico(SET / "windows" / "dafhi.ico", ICO_SIZES)
    write_icns(SET / "macos" / "dafhi.icns")

    (SET / "linux" / "dafhi.desktop").write_text(
        "[Desktop Entry]\n"
        "Type=Application\n"
        "Name=Dafhi\n"
        "Comment=Dafhi music player\n"
        "Icon=dafhi\n"
        "Exec=dafhi\n"
        "Categories=AudioVideo;Audio;Player;\n",
        encoding="utf-8",
    )

    write_ico(SET / "web" / "favicon.ico", [16, 32, 48])
    for src, dst in [
        ("icon-180.png", "apple-touch-icon.png"),
        ("icon-192.png", "icon-192.png"),
        ("icon-512.png", "icon-512.png"),
        ("icon-512-maskable.png", "icon-maskable-512.png"),
    ]:
        shutil.copyfile(PNG / src, SET / "web" / dst)

    (SET / "web" / "site.webmanifest").write_text(
        '{\n'
        '  "name": "Dafhi",\n'
        '  "short_name": "Dafhi",\n'
        '  "icons": [\n'
        '    {"src": "icon-192.png", "sizes": "192x192", "type": "image/png"},\n'
        '    {"src": "icon-512.png", "sizes": "512x512", "type": "image/png"},\n'
        '    {"src": "icon-maskable-512.png", "sizes": "512x512", '
        '"type": "image/png", "purpose": "maskable"}\n'
        '  ]\n'
        '}\n',
        encoding="utf-8",
    )
    (SET / "web" / "head.html").write_text(
        '<link rel="icon" href="/favicon.ico" sizes="48x48">\n'
        '<link rel="icon" type="image/svg+xml" href="/favicon.svg">\n'
        '<link rel="apple-touch-icon" href="/apple-touch-icon.png">\n'
        '<link rel="manifest" href="/site.webmanifest">\n',
        encoding="utf-8",
    )

    make_trays()

    if "--apply" in sys.argv:
        mapping = {
            "32x32.png": PNG / "icon-32.png",
            "128x128.png": PNG / "icon-128.png",
            "128x128@2x.png": PNG / "icon-256.png",
            "icon.png": PNG / "icon-1024.png",
            "icon.ico": SET / "windows" / "dafhi.ico",
            "icon.icns": SET / "macos" / "dafhi.icns",
            "tray_black.png": PNG / "tray_black.png",
            "tray_white.png": PNG / "tray_white.png",
        }
        for dst, src in mapping.items():
            shutil.copyfile(src, ROOT / dst)
            print("applied", dst)

    print("set:", SET)


if __name__ == "__main__":
    main()
