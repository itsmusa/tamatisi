"""Give every screen the pill's material: frosted glass with a hand-drawn edge.

- Each screen's window body becomes glass (color.bg.window-glass, glass.blur-window, glass.effect).
- Grouped panels (task card, input, chips, totals, settings cards) become lighter
  glass (color.bg.panel-glass); the focused input on screen 16 stays solid Paper.
- A pen outline (Ink, with a Primary-soft echo) runs round each window, like the pill's.
- Each row of screens sits on a desktop wallpaper so the glass has something to show.

Run from the repo root:

    python3 design/edits/2026-11-30-14-screens-glass.generator.py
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

OUT = ROOT / "references" / "edits" / (pathlib.Path(__file__).stem.replace(".generator", "") + ".json")
T = json.loads((ROOT / "design" / "tokens.json").read_text())


def px(v):
    return float(str(v).rstrip("px"))


def paint(hex8):
    return [{"type": "solid", "color": hex8[:7], "opacity": round(int(hex8[7:9], 16) / 255, 2)}]


WINDOW_FILL = paint(T["color"]["bg"]["window-glass"]["$value"])
PANEL_FILL = paint(T["color"]["bg"]["panel-glass"]["$value"])
WINDOW_FX = [
    {"type": "backgroundBlur", "radius": px(T["glass"]["blur-window"]["$value"]), "visible": True},
    dict({"type": "glass", "visible": True}, **T["glass"]["effect"]["$value"]),
]
W, H, R = 483, 803, 12
STEP_X = 563
ROWS = {170: 6, 1170: 5, 2170: 8}  # screen top -> screens in the row
SCREENS = ["1 · Home", "2 · Focus", "3 · Paused", "4 · Almost done", "5 · Time up", "6 · Break", "7 · Tasks",
           "8 · Tasks · Completed", "9 · Tasks · Pick a day", "10 · Stats · Today", "11 · Stats · This week",
           "12 · Break paused", "13 · Stop?", "14 · Sound off", "15 · Home · No tasks", "16 · Home · Adding a task",
           "17 · Tasks · Editing", "18 · Stats · No data", "19 · Settings"]
PANELS = ["Task card", "Task input", "Status chip", "Total · ", "Card"]



def screen_ids():
    """Exact name -> id for the screens (name search matches substrings: '7 · Tasks' finds 17 too)."""
    q = [{"command": "page.select", "params": {"index": 1}},
         {"command": "node.find", "params": {"type": "frame", "name": " · ", "limit": 2000}, "as": "f"}]
    with tempfile.NamedTemporaryFile("w", suffix=".json") as f:
        json.dump(q, f)
        f.flush()
        r = subprocess.run(["figcraft-cli", "run", f.name, "--in", str(ROOT / "design" / "tamatisi.figcraft")],
                           capture_output=True, text=True)
    ids = json.loads(r.stdout.splitlines()[1])["result"]["ids"]
    q = [{"command": "page.select", "params": {"index": 1}}] + [
        {"command": "node.get", "params": {"id": i, "fields": ["name", "width", "height"]}} for i in ids]
    with tempfile.NamedTemporaryFile("w", suffix=".json") as f:
        json.dump(q, f)
        f.flush()
        r = subprocess.run(["figcraft-cli", "run", f.name, "--in", str(ROOT / "design" / "tamatisi.figcraft")],
                           capture_output=True, text=True)
    got = {}
    for line in r.stdout.splitlines()[1:]:
        res = json.loads(line)["result"]
        if res["name"] in SCREENS and res["width"] == W and res["height"] == H:
            got[res["name"]] = res["id"]
    missing = set(SCREENS) - set(got)
    if missing:
        sys.exit(f"screens not found: {missing}")
    return got


IDS = screen_ids()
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


def bbox(d):
    pts = [tuple(map(float, v.split(","))) for v in d[1:-2].replace(" L", " ").split()]
    return min(p[0] for p in pts), min(p[1] for p in pts)


def vector(parent, name, d, colour, opacity=None, absolute=True):
    k = key()
    props = {"fill": {"$var": colour}}
    if opacity is not None:
        props["opacity"] = opacity
    step("node.create", {"type": "vector", "name": name, "parent": parent, "path": d, "x": 0, "y": 0,
                         "select": False, "props": props}, k)
    if absolute:
        step("node.set", {"ids": [ref(k)], "props": {"absolute": True}})
    x, y = bbox(d)
    step("node.set", {"ids": [ref(k)], "props": {"x": round(x, 2), "y": round(y, 2)}})
    return k


def pen_rrect(w, h, r, rng, inset=1.4, overshoot=40, wobble=0.8, start=0.03):
    """Centreline round a rounded rectangle, pen-loop style (overshoots its start)."""
    x0, y0, x1, y1 = inset, inset, w - inset, h - inset
    r -= inset
    sw, sh = x1 - x0 - 2 * r, y1 - y0 - 2 * r
    arc = math.pi * r / 2
    segs = [("line", (x0 + r, y0), (1, 0), sw), ("arc", (x1 - r, y0 + r), -90, arc),
            ("line", (x1, y0 + r), (0, 1), sh), ("arc", (x1 - r, y1 - r), 0, arc),
            ("line", (x1 - r, y1), (-1, 0), sw), ("arc", (x0 + r, y1 - r), 90, arc),
            ("line", (x0, y1 - r), (0, -1), sh), ("arc", (x0 + r, y0 + r), 180, arc)]
    per = sum(sg[3] for sg in segs)

    def at(d):
        d %= per
        for kind, a, b, ln in segs:
            if d <= ln:
                if kind == "line":
                    nx, ny = b[1], -b[0]  # outward normal
                    return a[0] + b[0] * d, a[1] + b[1] * d, nx, ny
                ang = math.radians(b) + d / r
                return a[0] + r * math.cos(ang), a[1] + r * math.sin(ang), math.cos(ang), math.sin(ang)
            d -= ln
        return segs[0][1][0], segs[0][1][1], 0, -1

    phase, f = rng.uniform(0, 6.28), rng.uniform(3, 5)
    pts, steps = [], int((per + overshoot) / 8)
    for i in range(steps + 1):
        t = i / steps
        x, y, nx, ny = at(start * per + t * (per + overshoot))
        o = wobble * math.sin(6.283 * f * t + phase) - (1.4 * (t - 0.95) / 0.05 if t > 0.95 else 0)
        pts.append((x + nx * o, y + ny * o))
    return pts


def line_path(points, rng, width, jitter=0.2):
    return brush.stroke_outline(points, rng, width=width, jitter=jitter)


# ---------------------------------------------------------------- wallpapers behind each row

step("page.select", {"index": 1})
for top, count in ROWS.items():
    rng = random.Random(top)
    x0, y0 = 56, top - 12
    w, h = STEP_X * (count - 1) + W + 48, H + 24
    wall = key("wall")
    step("node.create", {"type": "frame", "name": "Desktop wallpaper", "x": x0, "y": y0, "width": w, "height": h,
                         "select": False, "props": {"fill": {"$var": "Surface sand"}, "clip": True,
                                                    "cornerRadius": 20}}, wall)
    for j in range(count):
        cx = 80 + STEP_X * j - x0
        vector(ref(wall), "Soft shape", brush.dot(cx + rng.uniform(80, 400), rng.uniform(140, 660),
                                                  rng.uniform(80, 120), rng), "Primary soft", opacity=0.7,
               absolute=False)
        vector(ref(wall), "Red shape", brush.dot(cx + rng.choice((rng.uniform(-10, 40), rng.uniform(440, 490))),
                                                 rng.uniform(80, 720), rng.uniform(36, 56), rng), "Primary",
               absolute=False)
        for k in range(2):
            y = rng.uniform(60, 760)
            xa = cx + rng.uniform(0, 200)
            vector(ref(wall), "Stroke", line_path([(xa, y), (xa + rng.uniform(140, 260), y + rng.uniform(-6, 6))],
                                                  rng, 6, 0.5), "Text inactive", absolute=False)
    step("node.reorder", {"id": ref(wall), "index": 0})

# ---------------------------------------------------------------- glass on every screen

for i, name in enumerate(SCREENS):
    scr = IDS[name]
    step("node.set", {"ids": [scr], "props": {"fills": WINDOW_FILL, "effects": WINDOW_FX}})
    rng = random.Random(1000 + i)
    vector(scr, "Window outline", line_path(pen_rrect(W, H, R, rng), rng, 1.9, 0.15), "Ink")
    echo = pen_rrect(W, H, R, rng, inset=3.6, overshoot=0, start=0.27, wobble=1.2)
    echo = echo[: int(len(echo) * 0.3)]  # right side and bottom-right corner
    vector(scr, "Window outline echo", line_path(echo, rng, 1.2, 0.2), "Primary soft", opacity=0.8)

# panels, across the whole Screens page (each name exists on at least one screen)
for p in PANELS:
    f = key("p")
    step("node.find", {"name": p, "type": "frame", "limit": 500}, f)
    step("node.set", {"ids": ref(f, "ids"), "props": {"fills": PANEL_FILL}})

# 16: the focused input stays solid so typing reads clearly
f = key("p")
step("node.find", {"root": IDS["16 · Home · Adding a task"], "name": "Task input", "type": "frame"}, f)
step("node.set", {"ids": ref(f, "ids"), "props": {"fill": {"$var": "Paper"}}})

OUT.parent.mkdir(parents=True, exist_ok=True)
json.dump(s, open(OUT, "w"), indent=1)
print(f"{len(s)} steps → {OUT.relative_to(ROOT)}")
