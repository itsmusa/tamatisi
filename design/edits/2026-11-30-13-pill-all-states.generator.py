"""Rebuild the Pill page with every timer scenario (edit 11 plus Break paused,
Break hover with Skip, Stop armed, and the 60 s warning).

Originally: a hand-drawn, glass pill with no task title.

- Outline, progress ring and round buttons are pen strokes from design/tools/brush.py
  (same wobble as the icons), with a faint Primary-soft echo line like the mascot's.
- Body is frosted glass (tokens: color.bg.glass, glass.*) over the desktop, so each
  state is shown on a small busy backdrop.
- The task name is gone from the pill; the second line only names the state.

Two passes: the first builds the pills on a scratch copy to measure their widths,
the second draws outlines to fit. Run from the repo root:

    python3 design/edits/2026-11-30-13-pill-all-states.generator.py
"""
import json
import math
import pathlib
import random
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "design" / "tools"))
import brush  # noqa: E402

DESIGN = ROOT / "design" / "tamatisi.figcraft"
OUT = ROOT / "references" / "edits" / (pathlib.Path(__file__).stem.replace(".generator", "") + ".json")
T = json.loads((ROOT / "design" / "tokens.json").read_text())


def px(v):
    return float(str(v).rstrip("px"))


PILL_H = px(T["size"]["pill"]["height"]["$value"])
RING = px(T["size"]["pill"]["ring"]["$value"])
SH = T["shadow"]["raised"]["$value"]
G = T["glass"]
GLASS_FILL = T["color"]["bg"]["glass"]["$value"]  # #RRGGBBAA
SHADOW = {"type": "dropShadow", "color": SH["color"], "offset": [px(SH["offsetX"]), px(SH["offsetY"])],
          "radius": px(SH["blur"]), "spread": px(SH["spread"]), "visible": True}
GLASS_FX = [
    {"type": "backgroundBlur", "radius": px(G["blur"]["$value"]), "visible": True},
    dict({"type": "glass", "visible": True}, **G["effect"]["$value"]),
    SHADOW,
]
GLASS_FILLS = [{"type": "solid", "color": GLASS_FILL[:7], "opacity": round(int(GLASS_FILL[7:9], 16) / 255, 2)}]


def run(steps, out=None):
    with tempfile.NamedTemporaryFile("w", suffix=".json") as q:
        json.dump(steps, q)
        q.flush()
        cmd = ["figcraft-cli", "run", q.name, "--in", str(DESIGN)] + (["--out", out] if out else [])
        r = subprocess.run(cmd, capture_output=True, text=True, cwd=ROOT)
    lines = [json.loads(line) for line in r.stdout.splitlines() if line.startswith("{")]
    bad = [line for line in lines if not line.get("ok", True)]
    if bad:
        sys.exit(json.dumps(bad[0])[:800])
    return lines


COMP = {c["name"]: c["id"] for c in run([{"command": "component.list", "params": {}}])[0]["result"]}


# ---------------------------------------------------------------- hand-drawn paths

def pen_capsule(w, h, rng, inset=1.6, overshoot=26, wobble=0.7, start=0.08):
    """Centreline round a capsule, starting top-left and overshooting the start like a pen loop."""
    r = h / 2 - inset
    x0, x1, cy = h / 2, w - h / 2, h / 2
    straight = x1 - x0
    per = 2 * straight + 2 * math.pi * r
    phase, f = rng.uniform(0, 6.28), rng.uniform(1.5, 2.5)
    pts = []
    steps = int((per + overshoot) / 6)
    for i in range(steps + 1):
        d = (start * per + i * (per + overshoot) / steps) % per
        if d < straight:
            x, y, nx, ny = x0 + d, cy - r, 0, -1
        elif d < straight + math.pi * r:
            a = -math.pi / 2 + (d - straight) / r
            x, y, nx, ny = x1 + r * math.cos(a), cy + r * math.sin(a), math.cos(a), math.sin(a)
        elif d < 2 * straight + math.pi * r:
            x, y, nx, ny = x1 - (d - straight - math.pi * r), cy + r, 0, 1
        else:
            a = math.pi / 2 + (d - 2 * straight - math.pi * r) / r
            x, y, nx, ny = x0 + r * math.cos(a), cy + r * math.sin(a), math.cos(a), math.sin(a)
        # drift outwards near the end so the overlap reads as a second pass of the pen
        t = i / steps
        o = wobble * math.sin(6.283 * f * t + phase) + (1.2 * (t - 0.9) / 0.1 if t > 0.9 else 0)
        pts.append((x + nx * o, y + ny * o))
    return pts


def arc_pts(cx, cy, r, start, sweep, n=None):
    n = n or max(6, int(abs(sweep) / 12))
    return [(cx + r * math.cos(math.radians(start + sweep * i / n)),
             cy + r * math.sin(math.radians(start + sweep * i / n))) for i in range(n + 1)]


def line_path(points, rng, width, jitter=0.25):
    return brush.stroke_outline(points, rng, width=width, jitter=jitter)


# ---------------------------------------------------------------- script helpers

s = []
n = [0]


def step(cmd, params, as_=None):
    e = {"command": cmd, "params": params}
    if as_:
        e["as"] = as_
    s.append(e)
    return e


def ref(k, field=None):
    return {"$ref": k, "field": field} if field else {"$ref": k}


def key(prefix="k"):
    n[0] += 1
    return f"{prefix}{n[0]}"


def frame(parent, name, radius_var=None, **props):
    k = key()
    p = {"type": "frame", "name": name, "select": False}
    if parent is not None:
        p["parent"] = parent if isinstance(parent, dict) else ref(parent)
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


def text(parent, chars, style, colour, **props):
    k = key()
    p = {"type": "text", "name": chars, "text": chars, "select": False}
    if parent is not None:
        p["parent"] = ref(parent)
    for dim in ("x", "y", "width"):
        if dim in props:
            p[dim] = props.pop(dim)
    step("node.create", p, k)
    step("style.apply", {"ids": [ref(k)], "style": style})
    props["fill"] = colour if colour.startswith("#") else {"$var": colour}
    step("node.set", {"ids": [ref(k)], "props": props})
    return k


def vector(parent, name, d, colour, opacity=None):
    """A filled path in the parent's coordinates, outside its auto layout."""
    k = key()
    props = {"fill": {"$var": colour}}
    if opacity is not None:
        props["opacity"] = opacity
    step("node.create", {"type": "vector", "name": name, "parent": ref(parent), "path": d, "x": 0, "y": 0,
                         "select": False, "props": props}, k)
    step("node.set", {"ids": [ref(k)], "props": {"absolute": True}})
    # re-place after leaving the layout: path coordinates are relative to the parent
    xs = [float(v.split(",")[0]) for v in d[1:-2].replace(" L", " ").split()]
    ys = [float(v.split(",")[1]) for v in d[1:-2].replace(" L", " ").split()]
    step("node.set", {"ids": [ref(k)], "props": {"x": round(min(xs), 2), "y": round(min(ys), 2)}})
    return k


def icon(parent, name, size=24, colour=None, x=None, y=None):
    k = key()
    step("instance.create", {"component": COMP[f"Icon/{name}"], "parent": ref(parent)}, k)
    props = {"name": name}
    if x is not None:
        props.update(x=x, y=y)
    step("node.set", {"ids": [ref(k)], "props": props})
    if size != 24:
        step("transform.scale", {"ids": [ref(k)], "factor": size / 24})
    if colour:
        f = key()
        step("node.find", {"root": ref(k), "type": "vector"}, f)
        step("node.set", {"ids": ref(f, "ids"), "props": {"fill": {"$var": colour}}})
    return k


# ---------------------------------------------------------------- pill parts

def ring(parent, progress, colour, glyph, rng):
    rg = frame(parent, "Progress ring", width=RING, height=RING, sizingH="fixed", sizingV="fixed")
    c, r = RING / 2, RING / 2 - 2.5
    vector(rg, "Track", line_path(arc_pts(c, c, r, -100, 372), rng, 3.0, 0.2), "Surface")
    if progress > 0:
        vector(rg, "Progress", line_path(arc_pts(c, c, r, -90, 360 * progress), rng, 3.2, 0.2), colour)
    g = (RING - 20) / 2
    icon(rg, glyph, 20, None, x=g, y=g)


def round_button(parent, name, kind, glyph, rng, size=32):
    b = frame(parent, name, width=size, height=size, sizingH="fixed", sizingV="fixed")
    c = size / 2
    if kind in ("filled", "armed"):
        vector(b, "Blob", brush.dot(c, c, c - 1, rng), "Primary")
    elif kind == "outline":
        vector(b, "Pen circle", line_path(arc_pts(c, c, c - 1.6, -110, 380), rng, 1.7, 0.25), "Primary")
    gs = 18 if kind != "ghost" else 20
    icon(b, glyph, gs, "On primary" if kind in ("filled", "armed") else ("Text 2" if kind == "ghost" else None),
         x=(size - gs) / 2, y=(size - gs) / 2)


def text_button(parent, label, rng, w=96, h=32):
    b = frame(parent, label, width=w, height=h, layout="horizontal", mainAlign="center", crossAlign="center",
              sizingH="fixed", sizingV="fixed")
    vector(b, "Blob", brush.blob(brush.capsule(1, 1, w - 1, h - 1, n=8), rng, jitter=0.5), "Primary")
    t = text(b, label, "Caption", "On primary")
    return b


PILLS = {}  # pill key -> state, for the outline pass


def pill(parent, st, seed):
    rng = random.Random(seed)
    p = frame(parent, f"Pill · {st['name']}", "Radius/Full", height=PILL_H, layout="horizontal", gap=10,
              padding=[0, 14, 0, 8], crossAlign="center", sizingH="hug", sizingV="fixed", fills=GLASS_FILLS,
              effects=GLASS_FX)
    ring(p, st["progress"], st["ring"], st.get("glyph", "Tomato filled"), rng)
    col = frame(p, "Text", layout="vertical", gap=0, sizingH="hug", sizingV="hug")
    text(col, st["big"], "Headline", st.get("big_colour", "Ink"))
    if st.get("small"):
        text(col, st["small"], "Micro", st.get("small_colour", "Text 2"))
    if st.get("buttons"):
        ctr = frame(p, "Controls", layout="horizontal", gap=4, crossAlign="center", sizingH="hug", sizingV="hug",
                    paddingLeft=2)
        for b in st["buttons"]:
            if b == "Start break":
                text_button(ctr, "Start break", rng)
            else:
                round_button(ctr, b[1], b[0], b[1], rng)
    PILLS[p] = (st, seed)
    return p


def outlines(widths):
    """Second pass: the pen outline and its echo, sized to each measured pill."""
    for p, (st, seed) in PILLS.items():
        rng = random.Random(seed * 7 + 1)
        w = widths[f"Pill · {st['name']}"]
        vector(p, "Outline", line_path(pen_capsule(w, PILL_H, rng), rng, 1.9, 0.15), "Ink")
        echo = pen_capsule(w, PILL_H, rng, inset=-0.6, overshoot=0, start=0.42, wobble=1.0)
        echo = echo[: int(len(echo) * 0.45)]  # bottom-right arc only, like a second quick pass
        vector(p, "Echo", line_path(echo, rng, 1.2, 0.2), "Primary soft", opacity=0.8)


def backdrop(parent, name, seed, w=460, h=88):
    """A slice of a busy desktop so the glass has something to blur."""
    rng = random.Random(seed)
    b = frame(parent, name, "Radius/M", width=w, height=h, sizingH="fixed", sizingV="fixed",
              fill={"$var": "Surface sand"}, clip=True)
    vector(b, "Red shape", brush.dot(rng.uniform(90, 140), rng.uniform(30, 60), rng.uniform(26, 32), rng),
           "Primary soft")
    for j in range(2):
        y = 30 + j * 26 + rng.uniform(-3, 3)
        x0 = rng.uniform(170, 210)
        vector(b, "Text line", line_path([(x0, y), (x0 + rng.uniform(150, 230), y + rng.uniform(-1, 1))], rng,
                                         4, 0.3), "Text inactive")
    return b


# ---------------------------------------------------------------- page

STATES = [
    dict(name="Ready", note="Focus ready. Play starts the block", progress=0, ring="Primary", big="25:00",
         small="Ready to focus", buttons=[("filled", "Play"), ("ghost", "Expand")]),
    dict(name="Focus", note="Running. Just the time", progress=0.3, ring="Primary", big="17:24"),
    dict(name="Focus · hover", note="Pointer over the pill: controls slide in", progress=0.3, ring="Primary",
         big="17:24", buttons=[("filled", "Pause"), ("outline", "Close"), ("ghost", "Expand")]),
    dict(name="Stop?", note="First click arms stop for 2 s; a second click ends the block", progress=0.3,
         ring="Primary", big="17:24", small="Click again to stop", small_colour="Primary deep",
         buttons=[("filled", "Pause"), ("armed", "Close"), ("ghost", "Expand")]),
    dict(name="Paused", note="Stays open so you can resume in one click", progress=0.47, ring="Text inactive",
         big="13:14", big_colour="Text 3", small="Paused", buttons=[("filled", "Play"), ("ghost", "Expand")]),
    dict(name="Almost done", note="Last minute: the time turns red", progress=0.97, ring="Primary",
         big="00:48", big_colour="Primary deep", small="Almost done"),
    dict(name="Time up", note="Break ready. The pill flashes once and waits", progress=1, ring="Primary",
         big="Time up!", small="25 min of focus", buttons=["Start break", ("outline", "Skip"), ("ghost", "Expand")]),
    dict(name="Break", note="Softer ring, outline tomato", progress=0.16, ring="Primary soft", glyph="Tomato",
         big="04:12", small="Short break"),
    dict(name="Break · hover", note="Skip ends the break and readies the next focus", progress=0.16,
         ring="Primary soft", glyph="Tomato", big="04:12", small="Short break",
         buttons=[("filled", "Pause"), ("outline", "Skip"), ("ghost", "Expand")]),
    dict(name="Break paused", note="Idle for 15 min goes back to focus ready", progress=0.31, ring="Text inactive",
         glyph="Tomato", big="03:27", big_colour="Text 3", small="Break paused",
         buttons=[("filled", "Play"), ("ghost", "Expand")]),
]


def build():
    s.clear()
    PILLS.clear()
    n[0] = 0
    step("page.select", {"index": 3})
    step("page.delete", {})
    step("page.add", {"name": "Pill"})
    text(None, "Pill", "Title", "#FFFFFF", x=80, y=56)
    text(None, "Mini window that floats above other apps while Tamatisi is shrunk. Hand-drawn outline, frosted "
         f"glass body, {int(PILL_H)} px high. No task name: just the time and the state.", "Micro", "#D3CCC5",
         x=80, y=86)
    board = frame(None, "States", "Radius/L", x=80, y=130, width=800, layout="vertical", gap=20, padding=40,
                  sizingH="fixed", sizingV="hug", fill={"$var": "Bg"})
    for i, st in enumerate(STATES):
        row = frame(board, f"Row · {st['name']}", layout="horizontal", gap=24, crossAlign="center",
                    sizingH="fill", sizingV="hug")
        lab = frame(row, "Label", width=220, layout="vertical", gap=2, sizingH="fixed", sizingV="hug")
        text(lab, st["name"], "Subtitle", "Ink")
        text(lab, st["note"], "Micro", "Text 3", sizingH="fill")
        bd = backdrop(row, "Desktop behind", seed=100 + i)
        p = pill(bd, st, seed=i + 1)
        step("node.set", {"ids": [ref(p)], "props": {"x": 16, "y": 16}})

    desk = frame(None, "On the desktop", "Radius/L", x=960, y=130, width=720, height=440, clip=True,
                 fill={"$var": "Surface sand"})
    rng = random.Random(7)
    vector(desk, "Wallpaper shape", brush.dot(600, 360, 140, rng), "Primary soft", opacity=0.6)
    win = frame(desk, "Another app", "Radius/M", x=40, y=72, width=440, height=320, fill={"$var": "Paper"},
                effects=[SHADOW], layout="vertical", gap=12, padding=24, sizingH="fixed", sizingV="fixed")
    for w in (160, 392, 330, 370, 220):
        k = key()
        step("node.create", {"type": "rectangle", "name": "Line", "parent": ref(win), "width": w, "height": 10,
                             "select": False, "props": {"fill": {"$var": "Bg"}, "cornerRadius": 5}}, k)
    p = pill(desk, dict(STATES[1], name="Focus (desktop)"), seed=2)
    step("node.set", {"ids": [ref(p)], "props": {"x": 400, "y": 44}})
    text(desk, "The pill over the corner of another window: the glass lets it show through", "Micro", "Text 2",
         x=40, y=404, width=440)

    notes = frame(None, "Behaviour", "Radius/L", x=960, y=610, width=720, layout="vertical", gap=10, padding=32,
                  sizingH="fixed", sizingV="hug", fill={"$var": "Paper"})
    text(notes, "How it behaves", "Subtitle", "Ink")
    for line in (
        "Mini (top-right of every screen) shrinks Tamatisi to the pill. Expand, or a double-click, opens the "
        "window again.",
        "The pill stays above other windows and hides while a full-screen app covers it.",
        "Hover shows the controls; they slide away shortly after the pointer leaves.",
        "The ring fills as the block runs. Breaks use a softer ring and the outline tomato.",
        "The body is frosted glass: the desktop shows through, blurred. Without a compositor it falls back to "
        "solid Paper.",
        "Drag to move. The position is saved and kept on screen when monitors change.",
    ):
        text(notes, "•  " + line, "Body", "Text 2", sizingH="fill")


# pass 1: build on a scratch copy and measure each pill by its own reference
build()
keys = list(PILLS)
measure = s + [{"command": "node.get", "params": {"id": ref(k), "fields": ["width"]}} for k in keys]
with tempfile.TemporaryDirectory() as tmp:
    res = run(measure, str(pathlib.Path(tmp) / "a.figcraft"))
got = [line["result"]["width"] for line in res[-len(keys):]]
widths = {f"Pill · {PILLS[k][0]['name']}": w for k, w in zip(keys, got)}

# pass 2: same steps, plus the outlines
build()
outlines(widths)
OUT.parent.mkdir(parents=True, exist_ok=True)
json.dump(s, open(OUT, "w"), indent=1)
print(f"{len(s)} steps → {OUT.relative_to(ROOT)}; widths {widths}")
