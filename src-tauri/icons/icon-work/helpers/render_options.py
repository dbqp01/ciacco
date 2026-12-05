#!/usr/bin/env python3
"""Render the three minimalist directions and one comparison sheet."""
import shutil
import subprocess
import tempfile
import time
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parents[2]
WORK = ROOT / "icon-work"
PNG = WORK / "png"
HELP = WORK / "helpers"
SHEETS = WORK / "sheets"
CHROME = Path(r"C:\Program Files\Google\Chrome\Application\chrome.exe")

CONCEPTS = [("a", "A · Monograma"), ("b", "B · Pulso"), ("c", "C · Ecualizador")]
SIZES = [512, 64, 32, 16]


def wrapper(name, src, size):
    path = HELP / f"wrap-{name}-{size}.svg"
    path.write_text(
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{size}" height="{size}">'
        f'<image href="../{src}" width="{size}" height="{size}"/></svg>',
        encoding="utf-8",
    )
    return path


def shot(wrapper_path, out_path, size):
    out_path.parent.mkdir(parents=True, exist_ok=True)
    if out_path.exists():
        out_path.unlink()
    profile = Path(tempfile.mkdtemp(prefix="icon-creator-browser-dafhi-"))
    args = [
        str(CHROME),
        "--headless=new",
        "--disable-gpu",
        "--hide-scrollbars",
        "--mute-audio",
        "--no-first-run",
        f"--user-data-dir={profile}",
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
    proc = subprocess.Popen(
        args, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
        creationflags=subprocess.CREATE_NO_WINDOW,
    )
    try:
        proc.wait(timeout=60)
    except subprocess.TimeoutExpired:
        proc.kill()
        proc.wait()
    for _ in range(40):
        if out_path.exists() and out_path.stat().st_size > 0:
            break
        time.sleep(0.05)
    time.sleep(0.15)
    shutil.rmtree(profile, ignore_errors=True)
    if not out_path.exists():
        raise SystemExit(f"no screenshot for {out_path.name}")
    with Image.open(out_path) as im:
        actual = im.size
    if actual != (size, size):
        raise SystemExit(f"{out_path.name}: {actual}, expected {(size, size)}")
    return out_path


def render():
    for key, _ in CONCEPTS:
        for size in SIZES:
            w = wrapper(key, f"concept-{key}.svg", size)
            shot(w, PNG / f"{key}-{size}.png", size)
            print(key, size)


def sheet():
    margin, gap, header = 24, 32, 40
    col = 512
    row_small = 128
    width = margin * 2 + col * 3 + gap * 2
    height = margin + header + 16 + col + 24 + row_small + margin
    canvas = Image.new("RGB", (width, height), (255, 255, 255))
    draw = ImageDraw.Draw(canvas)
    font_path = Path(r"C:\Windows\Fonts\segoeuib.ttf")
    font = ImageFont.truetype(str(font_path), 26) if font_path.exists() else ImageFont.load_default()

    for i, (key, label) in enumerate(CONCEPTS):
        x = margin + i * (col + gap)
        draw.text((x + col // 2, margin + 12), label, font=font, fill=(24, 24, 27), anchor="ma")
        big = Image.open(PNG / f"{key}-512.png").convert("RGBA")
        canvas.paste(big, (x, margin + header + 16), big)

        y = margin + header + 16 + col + 24
        small = [
            (64, Image.open(PNG / f"{key}-64.png").convert("RGBA")),
            (32, Image.open(PNG / f"{key}-32.png").convert("RGBA")),
            (16, Image.open(PNG / f"{key}-16.png").convert("RGBA")),
            (128, Image.open(PNG / f"{key}-16.png").convert("RGBA").resize((128, 128), Image.NEAREST)),
        ]
        total = sum(w for w, _ in small) + 16 * (len(small) - 1)
        sx = x + (col - total) // 2
        for w, img in small:
            canvas.paste(img, (sx, y + (row_small - w) // 2), img)
            sx += w + 16

    out = SHEETS / "options-1.png"
    canvas.save(out)
    print(out)


if __name__ == "__main__":
    render()
    sheet()
