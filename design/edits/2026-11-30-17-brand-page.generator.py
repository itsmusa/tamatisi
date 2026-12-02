"""Add a Brand page: the README banner and the palette strip.

Only our own art: the tomato icon, the hand-drawn glass pill (copied from the Pill
page), brush strokes and the palette. No mascot, so the renders can be published.
Render them with design/tools/render_brand.py after applying.

Run from the repo root:

    python3 design/edits/2026-11-30-17-brand-page.generator.py
"""
import json
import pathlib
import random
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "design" / "tools"))
import brush  # noqa: E402

OUT = ROOT / "references" / "edits" / (pathlib.Path(__file__).stem.replace(".generator", "") + ".json")
T = json.loads((ROOT / "design" / "tokens.json").read_text())
B = T["brand"]
BW, BH = int(B["banner"]["width"]["$value"][:-2]), int(B["banner"]["height"]["$value"][:-2])
WORD = B["wordmark"]["$value"]
TAG = B["tagline"]["$value"]
PALETTE_Y, PALETTE_H = BH + 80, 200

s = []
n = [0]


def step(cmd, params, as_=None):
    e = {"command": cmd, "params": params}
    if as_:
        e["as"] = as_
    s.append(e)


def ref(k, field=None):
    return {"$ref": k, "field": field} if field else {"$ref": k}


def key(p="k"):
    n[0] += 1
    return f"{p}{n[0]}"


def frame(parent, name, radius_var=None, **props):
    k = key()
    p = {"type": "frame", "name": name, "select": False}
    if parent is not None:
        p["parent"] = ref(parent)
    for dim in ("x", "y", "width", "height"):
        if dim in props:
            p[dim] = props.pop(dim)
    props.setdefault("fills", [])
    props.setdefault("clip", False)
    p["props"] = props
    step("node.create", p, k)
    if radius_var:
        step("variable.bind", {"ids": [ref(k)], "field": "cornerRadius", "variable": radius_var})
    return k


def text(parent, chars, style, colour, raw=None, **props):
    k = key()
    p = {"type": "text", "name": chars, "text": chars, "select": False, "parent": ref(parent)}
    for dim in ("x", "y", "width"):
        if dim in props:
            p[dim] = props.pop(dim)
    step("node.create", p, k)
    step("style.apply", {"ids": [ref(k)], "style": style})
    if raw:  # brand sizes come from tokens.brand, not the UI scale
        step("style.detach", {"ids": [ref(k)], "which": "text"})
        props.update(fontFamily=raw["fontFamily"], fontStyle=raw["fontStyle"],
                     fontSize=int(raw["fontSize"][:-2]), lineHeight=int(raw["lineHeight"][:-2]))
    props["fill"] = {"$var": colour}
    step("node.set", {"ids": [ref(k)], "props": props})
    return k


def vector(parent, name, d, colour, opacity=None, absolute=False, stroke=None):
    k = key()
    props = {"fill": {"$var": colour}}
    if opacity is not None:
        props["opacity"] = opacity
    if stroke:
        props.update(stroke={"$var": stroke}, strokeWeight=1)
    step("node.create", {"type": "vector", "name": name, "parent": ref(parent), "path": d, "x": 0, "y": 0,
                         "select": False, "props": props}, k)
    if absolute:
        step("node.set", {"ids": [ref(k)], "props": {"absolute": True}})
    pts = [tuple(map(float, v.split(","))) for v in d[1:-2].replace(" L", " ").split()]
    step("node.set", {"ids": [ref(k)], "props": {"x": round(min(p[0] for p in pts), 2),
                                                 "y": round(min(p[1] for p in pts), 2)}})
    return k


def icon(parent, name, size):
    k = key()
    step("instance.create", {"component": {"$ref": f"c_{name}", "field": "ids/0"}, "parent": ref(parent)}, k)
    step("transform.scale", {"ids": [ref(k)], "factor": size / 24})
    return k


# the pill, copied from the Pill page before the new page exists
step("page.select", {"index": 3})
step("node.find", {"name": "Pill · Focus · hover", "type": "frame", "limit": 1}, "pill")
step("edit.copy", {"ids": ref("pill", "ids")})
step("page.select", {"index": 0})
step("node.find", {"name": "Icon/Tomato filled", "limit": 1}, "c_tomato")

step("page.add", {"name": "Brand"})

# ---------------------------------------------------------------- banner
rng = random.Random(17)
ban = frame(None, "README banner", x=0, y=0, width=BW, height=BH, fill={"$var": "Bg"}, clip=True, cornerRadius=24)
vector(ban, "Soft shape", brush.dot(1010, 230, 175, rng), "Primary soft", opacity=0.55)
vector(ban, "Sand shape", brush.dot(700, 420, 130, rng), "Surface sand")
vector(ban, "Red shape", brush.dot(1200, 64, 44, rng), "Primary")
for (x, y, w) in ((640, 70, 220), (820, 360, 260), (60, 360, 180)):
    vector(ban, "Stroke", brush.stroke_outline([(x, y), (x + w, y + rng.uniform(-4, 4))], rng, width=6, jitter=0.5),
           "Text inactive", opacity=0.6)

col = frame(ban, "Wordmark", x=80, y=92, width=600, layout="vertical", gap=16, sizingH="fixed", sizingV="hug")
mark = frame(col, "Logo", layout="horizontal", gap=18, crossAlign="center", sizingH="hug", sizingV="hug")
icon(mark, "tomato", 72)
word = text(mark, "Tamatisi", "Display", "Ink", raw=WORD)
# hand-drawn underline under the word, like a quick pen stroke
u = vector(col, "Underline", brush.stroke_outline([(0, 0), (120, 3), (250, -1), (300, 2)], rng, width=5, jitter=0.6),
           "Primary", absolute=True)
step("node.set", {"ids": [ref(u)], "props": {"x": 92, "y": 80}})
text(col, "A hand-drawn Pomodoro timer that floats above your work.", "Body", "Text 2", raw=TAG, width=640)
chips = frame(col, "Chips", layout="horizontal", gap=8, sizingH="hug", sizingV="hug", paddingTop=6)
for label in ("Linux · X11", "Pure Rust", "Offline", "MIT"):
    c = frame(chips, label, "Radius/Full", layout="horizontal", padding=[6, 14, 6, 14], sizingH="hug",
              sizingV="hug", fills=[{"type": "solid", "color": "#D3CCC5", "opacity": 0.55}])
    text(c, label, "Caption", "Text 2")

step("edit.paste", {"parent": ref(ban), "x": 800, "y": 150}, "pp")
step("transform.scale", {"ids": ref("pp", "ids"), "factor": 1.6})
step("node.set", {"ids": ref("pp", "ids"), "props": {"name": "Pill", "x": BW - 80 - 402, "y": BH / 2 - 45}})

# ---------------------------------------------------------------- palette
pal = frame(None, "README palette", x=0, y=PALETTE_Y, width=BW, height=PALETTE_H, fill={"$var": "Bg"},
            cornerRadius=24, layout="horizontal", mainAlign="spaceBetween", crossAlign="center",
            padding=[0, 64, 0, 64], sizingH="fixed", sizingV="fixed")
SWATCHES = [("Tomato", "Primary", "#C7462D"), ("Tomato deep", "Primary deep", "#954436"),
            ("Tomato soft", "Primary soft", "#DA8371"), ("Ink", "Ink", "#2E3B43"), ("Sand", "Surface sand", "#E4D9C5"),
            ("Stone", "Surface", "#D3CCC5"), ("Paper", "Paper", "#FFFFFF")]
for name, var, hexv in SWATCHES:
    sw = frame(pal, name, layout="vertical", gap=6, crossAlign="center", sizingH="hug", sizingV="hug")
    holder = frame(sw, "Swatch", width=64, height=64, sizingH="fixed", sizingV="fixed")
    vector(holder, "Blob", brush.dot(32, 32, 30, rng), var, stroke="Text inactive" if var == "Paper" else None)
    text(sw, name, "Subtitle", "Ink")
    text(sw, hexv, "Micro", "Text 2")

OUT.parent.mkdir(parents=True, exist_ok=True)
json.dump(s, open(OUT, "w"), indent=1)
print(f"{len(s)} steps → {OUT.relative_to(ROOT)}")
