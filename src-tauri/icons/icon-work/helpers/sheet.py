#!/usr/bin/env python3
"""Compose the mandatory size review sheet from the rendered PNGs."""
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
PNG = ROOT / "icon-work" / "png"
OUT = ROOT / "icon-work" / "sheets" / "sheet-1.png"

margin = 16
gap = 16
row_h = 256
sizes = [256, 64, 32, 16]
large = Image.open(PNG / "icon-16.png").convert("RGBA").resize((128, 128), Image.NEAREST)
items = [(s, Image.open(PNG / f"icon-{s}.png").convert("RGBA")) for s in sizes]
items.append((128, large))

width = margin + sum(w for w, _ in items) + gap * (len(items) - 1) + margin
height = margin * 2 + row_h * 2 + gap
canvas = Image.new("RGBA", (width, height), (0, 0, 0, 0))

for bg, y0 in [((255, 255, 255, 255), margin), ((30, 30, 30, 255), margin + row_h + gap)]:
    row = Image.new("RGBA", (width, row_h), bg)
    x = margin
    for w, img in items:
        row.alpha_composite(img, (x, (row_h - w) // 2))
        x += w + gap
    canvas.alpha_composite(row, (0, y0))

OUT.parent.mkdir(parents=True, exist_ok=True)
canvas.save(OUT)
print(OUT)
