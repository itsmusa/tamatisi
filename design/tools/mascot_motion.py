#!/usr/bin/env python3
"""Make the calm mascot's animation: key poses as SVGs plus a preview GIF.

The calm mood is on screen for the whole focus block, so its motion is small:
breathe in, blink, settle. It plays once when a focus block starts (and may
repeat rarely while idle); it never loops continuously.

Reads  design/illustrations/mascot/calm.svg
Writes design/illustrations/mascot/animations/calm/{1-rest,2-breathe,3-blink,4-settle}.svg, preview.gif

design/illustrations/ is git-ignored (the mascot follows third-party mock-ups),
so this tool stops with a message when it is missing.

Usage: python3 design/tools/mascot_motion.py
"""
import io
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
MASCOT = ROOT / "design" / "illustrations" / "mascot"
SRC = MASCOT / "calm.svg"
OUT = MASCOT / "animations" / "calm"

# pivots, in the source art's own coordinates (inside its outer transform)
BASE = (174.0, 375.0)   # bottom centre: squash and stretch sit on the ground
STEM = (192.0, 90.0)    # where the leaves meet the body

# key poses: body scale (sx, sy), leaf rotation (deg), face shift (px), eye openness (1 = open)
POSES = {
    "1-rest":    dict(sx=1.000, sy=1.000, leaves=0.0, face=0.0, eyes=1.00),
    "2-breathe": dict(sx=0.985, sy=1.030, leaves=4.0, face=-3.0, eyes=1.00),
    "3-blink":   dict(sx=1.005, sy=0.995, leaves=1.0, face=-1.0, eyes=0.10),
    "4-settle":  dict(sx=1.010, sy=0.990, leaves=-2.0, face=1.0, eyes=1.00),
}
# timeline (ms -> pose); 2 s, then hold the rest pose
TIMELINE = [(0, "1-rest"), (400, "2-breathe"), (800, "3-blink"), (950, "2-breathe"),
            (1400, "4-settle"), (2000, "1-rest")]
FRAME_MS = 50


def load():
    if not SRC.exists():
        sys.exit(f"{SRC.relative_to(ROOT)} is missing. design/illustrations/ is git-ignored and local only.")
    return SRC.read_text(encoding="utf-8")


def group(svg, gid):
    """The full <g id=...>...</g> element for a top-level mascot group."""
    i = svg.index(f'<g id="{gid}">')
    depth, j = 0, i
    for m in re.finditer(r"<g[\s>]|</g>", svg[i:]):
        depth += 1 if m.group().startswith("<g") else -1
        if depth == 0:
            j = i + m.end()
            break
    return svg[i:j]


def bbox(d):
    nums = [float(v) for v in re.findall(r"-?\d+\.?\d*", d)]
    xs, ys = nums[0::2], nums[1::2]
    return min(xs), min(ys), max(xs), max(ys)


def split_face(face):
    """Face is one path with three subpaths: two eyes and the mouth."""
    d = re.search(r'<path d="([^"]*)"', face).group(1)
    attrs = re.search(r'<path d="[^"]*"([^>]*)/?>', face).group(1).rstrip("/")
    subs = ["M" + p for p in d.split("M") if p.strip()]
    by_area = sorted(subs, key=lambda p: (lambda b: (b[2] - b[0]) * (b[3] - b[1]))(bbox(p)))
    eyes, mouth = by_area[:2], by_area[2:]
    return eyes, mouth, attrs


def pose_svg(svg, name, p):
    head = svg[: svg.index('<g id="mascot-calm-tint">')]
    tail = "</g></svg>\n"
    head = head.replace("<title>Tamatisi mascot calm</title>", f"<title>Tamatisi mascot calm {name}</title>")
    bx, by = BASE
    body = f"translate({bx},{by}) scale({p['sx']:.4f},{p['sy']:.4f}) translate({-bx},{-by})"
    sx, sy = STEM
    leaves = f"rotate({p['leaves']:.2f} {sx} {sy})"
    eyes, mouth, attrs = split_face(group(svg, "mascot-calm-face"))
    eye_paths = []
    for e in eyes:
        x0, y0, x1, y1 = bbox(e)
        cx, cy = (x0 + x1) / 2, (y0 + y1) / 2
        t = f"translate({cx:.2f},{cy:.2f}) scale(1,{p['eyes']:.3f}) translate({-cx:.2f},{-cy:.2f})"
        eye_paths.append(f'<path d="{e}"{attrs} transform="{t}"/>')
    face = (f'<g id="calm-face"><g transform="translate(0,{p["face"]:.2f})">'
            + "".join(eye_paths) + "".join(f'<path d="{m}"{attrs}/>' for m in mouth) + "</g></g>")
    parts = [group(svg, "mascot-calm-tint"), group(svg, "mascot-calm-outline"),
             f'<g transform="{leaves}">' + group(svg, "mascot-calm-leaves") + group(svg, "mascot-calm-leaf-overlap")
             + "</g>", face]
    body_g = f'<g transform="{body}">' + "".join(parts) + "</g>"
    return head + body_g.replace('id="mascot-calm-', f'id="{name.split("-", 1)[1]}-') + tail


def ease(t):
    return t * t * (3 - 2 * t)  # smoothstep


def at(ms):
    for (t0, a), (t1, b) in zip(TIMELINE, TIMELINE[1:]):
        if t0 <= ms <= t1:
            k = ease((ms - t0) / (t1 - t0))
            return {f: POSES[a][f] + (POSES[b][f] - POSES[a][f]) * k for f in POSES[a]}
    return dict(POSES[TIMELINE[-1][1]])


def gif(svg):
    import gi
    gi.require_version("Rsvg", "2.0")
    gi.require_version("GdkPixbuf", "2.0")
    from gi.repository import Rsvg
    from PIL import Image

    frames = []
    for ms in range(0, TIMELINE[-1][0], FRAME_MS):
        src = pose_svg(svg, "1-frame", at(ms)).replace('width="740" height="800"', 'width="592" height="640"', 1)
        _, buf = Rsvg.Handle.new_from_data(src.encode()).get_pixbuf().save_to_bufferv("png", [], [])
        im = Image.open(io.BytesIO(buf)).convert("RGBA")
        bg = Image.new("RGBA", im.size, (255, 255, 255, 255))
        frames.append(Image.alpha_composite(bg, im).convert("P", palette=Image.ADAPTIVE))
    frames[0].save(OUT / "preview.gif", save_all=True, append_images=frames[1:], duration=FRAME_MS, loop=0)
    return len(frames)


def main():
    svg = load()
    OUT.mkdir(parents=True, exist_ok=True)
    for name, p in POSES.items():
        (OUT / f"{name}.svg").write_text(pose_svg(svg, name, p), encoding="utf-8")
    count = gif(svg)
    print(f"wrote {', '.join(POSES)} and preview.gif ({count} frames) to {OUT.relative_to(ROOT)}")


if __name__ == "__main__":
    main()
