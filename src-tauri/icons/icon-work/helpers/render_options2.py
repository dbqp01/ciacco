#!/usr/bin/env python3
"""Render the three directions at 512 and build the option sheet from them."""
import shutil
import subprocess
import tempfile
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parents[2]
WORK = ROOT / "icon-work"
PNG = WORK / "png"
HELP = WORK / "helpers"
SHEETS = WORK / "sheets"
CHROME = Path(r"C:\Program Files\Google\Chrome\Application\chrome.exe")
CONCEPTS = [("b1", "B1 · Impulso"), ("b2", "B2 · Crescendo"), ("b3", "B3 · Eco")]


def shot(key, size):
    wrapper = HELP / f"wrap-{key}-{size}.svg"
    wrapper.write_text(
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{size}" height="{size}">'
        f'<image href="../concept-{key}.svg" width="{size}" height="{size}"/></svg>',
        encoding="utf-8",
    )
    out = PNG / f"{key}-{size}.png"
    if out.exists():
        out.unlink()
    profile = Path(tempfile.mkdtemp(prefix="icon-creator-browser-dafhi-"))
    args = [
        str(CHROME), "--headless=new", "--disable-gpu", "--hide-scrollbars",
        "--mute-audio", "--no-first-run", f"--user-data-dir={profile}",
        "--disable-extensions", "--disable-sync", "--disable-background-networking",
        "--disable-component-update", "--no-pings", "--default-background-color=00000000",
        f"--window-size={size},{size}", f"--screenshot={out}", str(wrapper),
    ]
    try:
        subprocess.run(args, timeout=45, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    except subprocess.TimeoutExpired:
        pass
    shutil.rmtree(profile, ignore_errors=True)
    if not out.exists():
        raise SystemExit(f"no screenshot for {out.name}")
    with Image.open(out) as im:
        if im.size != (size, size):
            raise SystemExit(f"{out.name}: {im.size}, expected {(size, size)}")
    return out


def sheet():
    margin, gap, header, row_small = 24, 32, 40, 128
    col = 512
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
            (64, big.resize((64, 64), Image.LANCZOS)),
            (32, big.resize((32, 32), Image.LANCZOS)),
            (16, big.resize((16, 16), Image.LANCZOS)),
            (128, big.resize((16, 16), Image.LANCZOS).resize((128, 128), Image.NEAREST)),
        ]
        total = sum(w for w, _ in small) + 16 * (len(small) - 1)
        sx = x + (col - total) // 2
        for w, img in small:
            canvas.paste(img, (sx, y + (row_small - w) // 2), img)
            sx += w + 16

    out = SHEETS / "options-2.png"
    canvas.save(out)
    print(out)


if __name__ == "__main__":
    for key, _ in CONCEPTS:
        print(shot(key, 512))
    sheet()
