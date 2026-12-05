#!/usr/bin/env python3
"""Render the final Dafhi mark at every set size, the maskable and tray, then
compose the 16 px check sheet."""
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
SIZES = [16, 22, 24, 32, 48, 64, 96, 128, 180, 192, 256, 512, 1024]


def shot(src, name, size):
    wrapper = HELP / f"wrap-{name}-{size}.svg"
    wrapper.write_text(
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{size}" height="{size}">'
        f'<image href="../{src}" width="{size}" height="{size}"/></svg>',
        encoding="utf-8",
    )
    out = PNG / f"{name}-{size}.png"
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


def check_sheet():
    row = [256, 128, 64, 32, 16]
    blow = 192
    gap, margin, top, label_h = 24, 32, 36, 26
    panel_h = top + 256 + 8 + label_h + margin
    width = margin * 2 + sum(row) + gap * (len(row) - 1) + gap + blow
    height = panel_h * 2 + margin
    canvas = Image.new("RGB", (width, height), (255, 255, 255))
    draw = ImageDraw.Draw(canvas)
    font_path = Path(r"C:\Windows\Fonts\segoeuib.ttf")
    font = ImageFont.truetype(str(font_path), 18) if font_path.exists() else ImageFont.load_default()

    for pi, (bg, fg) in enumerate([((255, 255, 255), (60, 60, 60)), ((14, 14, 14), (200, 200, 200))]):
        y0 = pi * panel_h
        draw.rectangle([0, y0, width, y0 + panel_h], fill=bg)
        x = margin
        for s in row:
            img = Image.open(PNG / f"icon-{s}.png").convert("RGBA")
            y = y0 + top + 256 - s
            canvas.paste(img, (x, y), img)
            draw.text((x, y0 + top + 256 + 8), str(s), font=font, fill=fg)
            x += s + gap
        small = Image.open(PNG / "icon-16.png").convert("RGBA")
        big = small.resize((blow, blow), Image.NEAREST)
        canvas.paste(big, (x, y0 + top + 256 - blow), big)
        draw.text((x, y0 + top + 256 + 8), "16 px 12x", font=font, fill=fg)

    out = SHEETS / "check-1.png"
    canvas.save(out)
    print(out)


if __name__ == "__main__":
    for s in SIZES:
        print(shot("concept-b3.svg", "icon", s))
    print(shot("maskable.svg", "maskable", 512))
    shutil.copyfile(PNG / "maskable-512.png", PNG / "icon-512-maskable.png")
    print(shot("tray.svg", "tray", 32))
    check_sheet()
