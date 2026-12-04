#!/usr/bin/env python3
"""Render the hicolor PNG app icons from the copied brand SVG.

Uses the same SVG renderer as the design tools: librsvg through PyGObject,
with `currentColor` resolved to the Ink token and each size rendered natively.
The scalable source is packaging/icons/hicolor/scalable/apps/tamatisi.svg.

Usage: python3 packaging/render-icons.py
"""
import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "design" / "tools"))
from svgtools import render  # noqa: E402

SVG = ROOT / "packaging" / "icons" / "hicolor" / "scalable" / "apps" / "tamatisi.svg"
SIZES = (48, 128, 256)


def main():
    for size in SIZES:
        out = ROOT / "packaging" / "icons" / "hicolor" / f"{size}x{size}" / "apps" / "tamatisi.png"
        render(SVG, size).save(out, optimize=True)
        print(f"wrote {out.relative_to(ROOT)} ({size}x{size})")


if __name__ == "__main__":
    main()
