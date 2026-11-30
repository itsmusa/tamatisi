#!/usr/bin/env python3
"""Shared helpers for the icon tools: render SVGs, measure glyphs, make contact sheets.

Needs librsvg's Python bindings (PyGObject: gi, Rsvg, GdkPixbuf) and Pillow.

Contact sheet:
  python3 design/tools/svgtools.py sheet OUT.png CELL_PX BG_HEX FILE.svg...
Line thickness (calibrated: a true 2 px stroke reads about 1.6):
  python3 design/tools/svgtools.py thick FILE.svg...
"""
import io
import math
import re
import sys

import gi

gi.require_version("Rsvg", "2.0")
gi.require_version("GdkPixbuf", "2.0")
from gi.repository import Rsvg  # noqa: E402
from PIL import Image, ImageDraw, ImageFilter  # noqa: E402

INK = (0x2E, 0x3B, 0x43)
RED = (0xC7, 0x46, 0x2D)


def render(path, size):
    """Render an SVG to a square RGBA image; currentColor previews as ink."""
    src = open(path, encoding="utf-8").read().replace("currentColor", "#2E3B43")
    src = re.sub(r'(<svg[^>]*?)\swidth="[^"]*"', r"\1", src, count=1)
    src = re.sub(r'(<svg[^>]*?)\sheight="[^"]*"', r"\1", src, count=1)
    src = src.replace("<svg", f'<svg width="{size}" height="{size}"', 1)
    pixbuf = Rsvg.Handle.new_from_data(src.encode()).get_pixbuf()
    _, buf = pixbuf.save_to_bufferv("png", [], [])
    return Image.open(io.BytesIO(buf)).convert("RGBA")


def view_box(path):
    m = re.search(r'viewBox="([^"]+)"', open(path, encoding="utf-8").read())
    return [float(v) for v in m.group(1).split()]


def ink_bbox(path, res=1200):
    """Bounding box of the drawn pixels, in the SVG's own viewBox units."""
    x0, y0, w, h = view_box(path)
    alpha = render(path, res).split()[3].point(lambda p: 255 if p > 8 else 0)
    bb = alpha.getbbox()
    sx, sy = w / res, h / res
    return (x0 + bb[0] * sx, y0 + bb[1] * sy, x0 + bb[2] * sx, y0 + bb[3] * sy)


def _mask(path, res, color):
    im = render(path, res)
    px = im.load()
    m = Image.new("L", im.size, 0)
    mp = m.load()
    for y in range(im.height):
        for x in range(im.width):
            r, g, b, a = px[x, y]
            if a > 128 and (color is None or abs(r - color[0]) + abs(g - color[1]) + abs(b - color[2]) < 60):
                mp[x, y] = 255
    return m


def weight(path, color=None, res=1200):
    """Quick stroke-weight estimate (2 x area / perimeter), in viewBox units."""
    m = _mask(path, res, color)
    area = sum(1 for v in m.getdata() if v)
    per = sum(1 for v in m.filter(ImageFilter.FIND_EDGES).getdata() if v)
    return (2 * area / per if per else 0) * view_box(path)[2] / res


def thickness(path, color=None, res=480):
    """Erosion-based thickness in px at 24. Calibrated: a true 2 px stroke reads ~1.6."""
    m = _mask(path, res, color)
    a0 = sum(1 for v in m.getdata() if v)
    if not a0:
        return 0
    k = 0
    while sum(1 for v in m.getdata() if v) >= 0.5 * a0:
        m = m.filter(ImageFilter.MinFilter(3))
        k += 1
    return 4 * k / (res / 24)


def contact_sheet(out, cell, bg, files):
    cols = min(len(files), 6)
    rows = math.ceil(len(files) / cols)
    pad, label = 16, 18
    img = Image.new("RGBA", (cols * (cell + pad) + pad, rows * (cell + pad + label) + pad), "#" + bg)
    d = ImageDraw.Draw(img)
    for i, f in enumerate(files):
        x = pad + (i % cols) * (cell + pad)
        y = pad + (i // cols) * (cell + pad + label)
        d.rectangle([x, y, x + cell, y + cell], outline=(0, 0, 0, 40))
        d.line([x + cell // 2, y, x + cell // 2, y + cell], fill=(255, 0, 0, 50))
        d.line([x, y + cell // 2, x + cell, y + cell // 2], fill=(255, 0, 0, 50))
        img.alpha_composite(render(f, cell), (x, y))
        d.text((x, y + cell + 3), f.split("/")[-1].removesuffix(".svg")[:24], fill=(40, 40, 40, 255))
    img.save(out)
    return out


if __name__ == "__main__":
    if len(sys.argv) > 1 and sys.argv[1] == "sheet":
        print(contact_sheet(sys.argv[2], int(sys.argv[3]), sys.argv[4], sys.argv[5:]))
    elif len(sys.argv) > 1 and sys.argv[1] == "thick":
        for f in sys.argv[2:]:
            print(f"{f:28} ink {thickness(f, INK):.2f}  accent {thickness(f, RED):.2f}")
    else:
        sys.exit(__doc__)
