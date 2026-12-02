#!/usr/bin/env python3
"""Render the Brand page of the FigCraft file to the README images.

Writes docs/brand/banner.png and docs/brand/palette.png at 2x, with transparent
rounded corners. The Brand page holds only our own art (no mascot), so these
images can be published.

Usage: python3 design/tools/render_brand.py
"""
import json
import pathlib
import subprocess
import tempfile

from PIL import Image, ImageDraw

ROOT = pathlib.Path(__file__).resolve().parents[1].parent
DESIGN = ROOT / "design" / "tamatisi.figcraft"
OUT = ROOT / "docs" / "brand"
T = json.loads((ROOT / "design" / "tokens.json").read_text())
BW = int(T["brand"]["banner"]["width"]["$value"][:-2])
BH = int(T["brand"]["banner"]["height"]["$value"][:-2])
PALETTE_Y, PALETTE_H = BH + 80, 200  # as in design/edits/2026-11-30-17-brand-page.generator.py
SCALE, RADIUS = 2, 24


def rounded(im, r):
    mask = Image.new("L", im.size, 0)
    ImageDraw.Draw(mask).rounded_rectangle((0, 0, im.width - 1, im.height - 1), r, fill=255)
    im.putalpha(mask)
    return im


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as tmp:
        page = pathlib.Path(tmp) / "brand.png"
        subprocess.run(["figcraft-cli", "render", str(DESIGN), "--page", "Brand", "--scale", str(SCALE),
                        "-o", str(page)], check=True, capture_output=True)
        im = Image.open(page).convert("RGBA")
    for name, y, h in (("banner", 0, BH), ("palette", PALETTE_Y, PALETTE_H)):
        part = im.crop((0, y * SCALE, BW * SCALE, (y + h) * SCALE))
        rounded(part, RADIUS * SCALE).save(OUT / f"{name}.png", optimize=True)
        print(f"wrote {(OUT / f'{name}.png').relative_to(ROOT)} {part.size}")


if __name__ == "__main__":
    main()
