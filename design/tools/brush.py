#!/usr/bin/env python3
"""Draw new Tamatisi icons in the hand-drawn style of the traced originals.

Each stroke is a centreline on the 24 px grid. The brush turns it into a
filled outline: ~2 px wide with a slight wobble in width and position and
rounded, blobby ends. The output matches design/icons/*.svg: ink in
currentColor (class tm-ink), red in the accent colour (class tm-accent).

Usage: python3 design/tools/brush.py   (writes the icons listed in ICONS)
"""
import math
import pathlib
import random

ICONS_DIR = pathlib.Path(__file__).resolve().parent.parent / "icons"
ACCENT = "#C7462D"
WIDTH = 2.0


# ---------- geometry -------------------------------------------------------

def catmull_rom(points, step=0.2):
    """Smooth open polyline through points, sampled roughly every `step` units."""
    if len(points) < 3:
        (x0, y0), (x1, y1) = points
        n = max(2, int(math.hypot(x1 - x0, y1 - y0) / step))
        return [(x0 + (x1 - x0) * i / n, y0 + (y1 - y0) * i / n) for i in range(n + 1)]
    pts = [points[0]] + points + [points[-1]]
    out = []
    for i in range(1, len(pts) - 2):
        p0, p1, p2, p3 = pts[i - 1], pts[i], pts[i + 1], pts[i + 2]
        n = max(2, int(math.hypot(p2[0] - p1[0], p2[1] - p1[1]) / step))
        for k in range(n):
            t = k / n
            t2, t3 = t * t, t * t * t
            out.append(tuple(
                0.5 * (2 * p1[j] + (-p0[j] + p2[j]) * t + (2 * p0[j] - 5 * p1[j] + 4 * p2[j] - p3[j]) * t2
                       + (-p0[j] + 3 * p1[j] - 3 * p2[j] + p3[j]) * t3) for j in (0, 1)))
    out.append(points[-1])
    return out


def corner(points, r=0.6):
    """Keep sharp-ish corners: add points just before/after each interior vertex."""
    if len(points) < 3:
        return points
    out = [points[0]]
    for a, b, c in zip(points, points[1:], points[2:]):
        for (px, py), sign in (((a), -1), ((c), 1)):
            d = math.hypot(px - b[0], py - b[1]) or 1
            if sign < 0:
                out.append((b[0] + (px - b[0]) / d * r, b[1] + (py - b[1]) / d * r))
        out.append(b)
        d = math.hypot(c[0] - b[0], c[1] - b[1]) or 1
        out.append((b[0] + (c[0] - b[0]) / d * r, b[1] + (c[1] - b[1]) / d * r))
    out.append(points[-1])
    return out


def ellipse_pts(cx, cy, rx, ry, start=-100, sweep=380, n=16):
    """Open loop that overshoots its start, like a quick pen circle."""
    return [(cx + rx * math.cos(math.radians(start + sweep * i / n)),
             cy + ry * math.sin(math.radians(start + sweep * i / n))) for i in range(n + 1)]


def stroke_outline(points, rng, width=WIDTH, sharp=False, jitter=0.12):
    pts = [(x + rng.uniform(-jitter, jitter), y + rng.uniform(-jitter, jitter)) for x, y in points]
    if sharp:
        pts = corner(pts)
    c = catmull_rom(pts)
    n = len(c)
    phase, freq = rng.uniform(0, 6.28), rng.uniform(1.2, 2.2)
    left, right = [], []
    for i, (x, y) in enumerate(c):
        a, b = c[max(i - 1, 0)], c[min(i + 1, n - 1)]
        tx, ty = b[0] - a[0], b[1] - a[1]
        d = math.hypot(tx, ty) or 1
        nx, ny = -ty / d, tx / d
        t = i / (n - 1)
        taper = 0.9 + 0.1 * min(1, t / 0.12, (1 - t) / 0.12)
        w = width * taper * (1 + 0.07 * math.sin(6.283 * freq * t + phase)) / 2
        left.append((x + nx * w, y + ny * w))
        right.append((x - nx * w, y - ny * w))
    # round caps: half circles around each end
    def cap(center, frm, to, steps=8):
        cx, cy = center
        a0 = math.atan2(frm[1] - cy, frm[0] - cx)
        r = math.hypot(frm[0] - cx, frm[1] - cy) * 1.08  # slightly blobby
        return [(cx + r * math.cos(a0 - math.pi * k / steps), cy + r * math.sin(a0 - math.pi * k / steps))
                for k in range(1, steps)]
    outline = left + cap(c[-1], left[-1], right[-1]) + right[::-1] + cap(c[0], right[0], left[0])
    return "M" + " L".join(f"{x:.2f},{y:.2f}" for x, y in outline) + " Z"


def blob(points, rng, jitter=0.12):
    """Filled hand-drawn shape through `points` (closed), softly rounded."""
    pts = [(x + rng.uniform(-jitter, jitter), y + rng.uniform(-jitter, jitter)) for x, y in points]
    pts = corner(pts + [pts[0]], r=0.45)[:-1]
    loop = catmull_rom(pts + pts[:3], step=0.25)
    n = len(catmull_rom(pts[:1] + pts[1:] + pts[:1], step=0.25))
    loop = loop[:n]
    return "M" + " L".join(f"{x:.2f},{y:.2f}" for x, y in loop) + " Z"


def dot(cx, cy, r, rng):
    """Filled hand-drawn dot: smooth, slightly out of round."""
    p1, p2 = rng.uniform(0, 6.28), rng.uniform(0, 6.28)
    pts = []
    for k in range(48):
        a = 6.283 * k / 48
        rr = r * (1 + 0.035 * math.sin(2 * a + p1) + 0.02 * math.sin(3 * a + p2))
        pts.append((cx + rr * math.cos(a), cy + rr * math.sin(a)))
    return "M" + " L".join(f"{x:.2f},{y:.2f}" for x, y in pts) + " Z"


def capsule(x0, y0, x1, y1, n=6):
    """Points round a horizontal capsule (the pill window) from (x0, y0) to (x1, y1)."""
    r = (y1 - y0) / 2
    cy = y0 + r
    right = [(x1 - r + r * math.cos(a), cy + r * math.sin(a))
             for a in (-math.pi / 2 + math.pi * i / n for i in range(n + 1))]
    left = [(x0 + r + r * math.cos(a), cy + r * math.sin(a))
            for a in (math.pi / 2 + math.pi * i / n for i in range(n + 1))]
    return [(round(x, 2), round(y, 2)) for x, y in right + left]


# ---------- icons ----------------------------------------------------------
# Each icon: list of (kind, colour, data, options).
# kind: line | loop | dot | fill. colour: ink | accent | paper.

ICONS = {
    "task": [  # to-do row: solid soft dot
        ("dot", "accent", (12, 12, 7.6), {}),
    ],
    "task-done": [  # done row: dot with a paper check spilling past its top-right
        ("dot", "accent", (11.4, 12.6, 7.6), {}),
        ("line", "paper", [(7.4, 12.4), (10.6, 15.6), (19.6, 5.2)], {"sharp": True, "width": 2.4}),
    ],
    "edit": [  # solid pencil, tip bottom-left
        ("fill", "ink", [(15.4, 4.2), (19.8, 8.6), (9.4, 19.0), (5.0, 14.6)], {}),
        ("fill", "ink", [(4.4, 15.6), (8.4, 19.6), (3.6, 20.4)], {}),
    ],
    "delete": [  # thin straight x for list rows
        ("line", "ink", [(6.4, 6.4), (17.6, 17.6)], {"jitter": 0.06, "width": 1.7}),
        ("line", "ink", [(17.6, 6.4), (6.4, 17.6)], {"jitter": 0.06, "width": 1.7}),
    ],
    "chevron-up": [
        ("line", "ink", [(6.5, 14.8), (12, 9.2), (17.5, 14.8)], {"sharp": True}),
    ],
    "chevron-down": [
        ("line", "ink", [(6.5, 9.2), (12, 14.8), (17.5, 9.2)], {"sharp": True}),
    ],
    "chevron-left": [
        ("line", "ink", [(14.8, 6.5), (9.2, 12), (14.8, 17.5)], {"sharp": True}),
    ],
    "chevron-right": [
        ("line", "ink", [(9.2, 6.5), (14.8, 12), (9.2, 17.5)], {"sharp": True}),
    ],
    "grip": [  # drag handle: grab a task row to reorder it
        ("dot", "ink", (9.2, 6.4, 1.6), {}),
        ("dot", "ink", (14.8, 6.4, 1.6), {}),
        ("dot", "ink", (9.2, 12.0, 1.6), {}),
        ("dot", "ink", (14.8, 12.0, 1.6), {}),
        ("dot", "ink", (9.2, 17.6, 1.6), {}),
        ("dot", "ink", (14.8, 17.6, 1.6), {}),
    ],
    "caret-down": [  # month picker
        ("fill", "ink", [(6.6, 9.4), (17.4, 9.4), (12, 15.4)], {}),
    ],
    "calendar": [  # dark frame and header band, red grid
        ("fill", "ink", [(3.4, 4.4), (20.6, 4.4), (20.6, 9.2), (3.4, 9.2)], {}),
        ("line", "ink", [(3.9, 6.0), (3.8, 20.0), (20.2, 19.9), (20.1, 6.0)], {"sharp": True}),
        ("line", "accent", [(7.9, 9.6), (7.9, 19.0)], {"width": 1.2, "jitter": 0.04}),
        ("line", "accent", [(12.0, 9.6), (12.0, 19.0)], {"width": 1.2, "jitter": 0.04}),
        ("line", "accent", [(16.1, 9.6), (16.1, 19.0)], {"width": 1.2, "jitter": 0.04}),
        ("line", "accent", [(4.9, 12.8), (19.1, 12.8)], {"width": 1.2, "jitter": 0.04}),
        ("line", "accent", [(4.9, 16.0), (19.1, 16.0)], {"width": 1.2, "jitter": 0.04}),
    ],
    "expand": [  # pill -> full window: two corners pulling outwards
        ("line", "ink", [(13.6, 4.6), (19.4, 4.6), (19.4, 10.4)], {"sharp": True}),
        ("line", "ink", [(19.0, 5.0), (13.8, 10.2)], {}),
        ("line", "ink", [(10.4, 19.4), (4.6, 19.4), (4.6, 13.6)], {"sharp": True}),
        ("line", "ink", [(5.0, 19.0), (10.2, 13.8)], {}),
    ],
    "skip": [  # end the break early: play triangle against a bar
        ("fill", "ink", [(5.6, 5.4), (15.0, 12.0), (5.6, 18.6)], {}),
        ("line", "ink", [(18.4, 5.2), (18.4, 18.8)], {"width": 2.4}),
    ],
    "settings": [  # three sliders, red knobs
        ("line", "ink", [(3.8, 6.8), (20.2, 6.8)], {"width": 1.8}),
        ("line", "ink", [(3.8, 12.0), (20.2, 12.0)], {"width": 1.8}),
        ("line", "ink", [(3.8, 17.2), (20.2, 17.2)], {"width": 1.8}),
        ("dot", "accent", (15.2, 6.8, 2.6), {}),
        ("dot", "accent", (8.6, 12.0, 2.6), {}),
        ("dot", "accent", (12.8, 17.2, 2.6), {}),
    ],
    "mini": [  # full window -> pill: window outline with a red capsule docked bottom-right
        ("line", "ink", [(4.0, 8.6), (4.0, 4.4), (20.0, 4.4), (20.0, 9.4)], {"sharp": True}),
        ("line", "ink", [(4.0, 8.6), (4.0, 19.6), (9.0, 19.6)], {"sharp": True}),
        ("fill", "accent", capsule(11.4, 12.8, 21.0, 19.4), {}),
    ],
}


def render_icon(name, parts):
    rng = random.Random(name)  # stable per icon
    paths = []
    for kind, colour, data, opts in parts:
        if kind == "line":
            d = stroke_outline(data, rng, **opts)
        elif kind == "loop":
            d = stroke_outline(ellipse_pts(*data), rng, **opts)
        elif kind == "fill":
            d = blob(data, rng, **opts)
        else:
            d = dot(*data, rng)
        fill, cls = {"ink": ("currentColor", "tm-ink"), "accent": (ACCENT, "tm-accent"),
                     "paper": ("#FFFFFF", "tm-on-accent")}[colour]
        paths.append(f'<path d="{d}" fill="{fill}" class="{cls}" fill-rule="nonzero"/>')
    title = f"Tamatisi {name.replace('-', ' ')}"
    return ('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24" fill="none">\n'
            f"<title>{title}</title>\n<g>\n" + "\n".join(paths) + "\n</g>\n</svg>\n")


def main():
    for name, parts in ICONS.items():
        (ICONS_DIR / f"{name}.svg").write_text(render_icon(name, parts), encoding="utf-8")
    print("wrote", ", ".join(ICONS))


if __name__ == "__main__":
    main()
