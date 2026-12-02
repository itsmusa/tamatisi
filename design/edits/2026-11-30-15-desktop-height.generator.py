"""Make the window a desktop size: 483 × 640 instead of the phone-like 483 × 803.

- Nav (timer / stats) moves from the bottom hill into the top bar, left; the
  hill goes. The "‹ Timer" back links go too: the timer tab does that job.
- Content moves up and tightens; task lists show one row fewer.
- Window outlines are redrawn for the new height; wallpapers shrink to match.

Run from the repo root:

    python3 design/edits/2026-11-30-15-desktop-height.generator.py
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
W = int(T["size"]["window"]["width"]["$value"][:-2])
H = int(T["size"]["window"]["height"]["$value"][:-2])
OLD_H, R = 803, 12
TOP = 56  # content starts below the top bar

HOME = ["1 · Home", "15 · Home · No tasks", "16 · Home · Adding a task"]
MASCOT = ["2 · Focus", "3 · Paused", "4 · Almost done", "5 · Time up", "6 · Break", "12 · Break paused",
          "13 · Stop?", "14 · Sound off"]
TASKS = ["7 · Tasks", "8 · Tasks · Completed", "9 · Tasks · Pick a day", "17 · Tasks · Editing"]
STATS = ["10 · Stats · Today", "11 · Stats · This week", "18 · Stats · No data"]
SETTINGS = ["19 · Settings"]
SCREENS = HOME + MASCOT + TASKS + STATS + SETTINGS


def run(q):
    with tempfile.NamedTemporaryFile("w", suffix=".json") as f:
        json.dump(q, f)
        f.flush()
        r = subprocess.run(["figcraft-cli", "run", f.name, "--in", str(DESIGN)], capture_output=True, text=True)
    return [json.loads(line) for line in r.stdout.splitlines() if line.startswith("{")]


def screen_ids():
    found = run([{"command": "page.select", "params": {"index": 1}},
                 {"command": "node.find", "params": {"type": "frame", "name": " · ", "limit": 2000}}])
    ids = found[1]["result"]["ids"]
    got = run([{"command": "page.select", "params": {"index": 1}}] +
              [{"command": "node.get", "params": {"id": i, "fields": ["name", "width", "height"]}} for i in ids])
    out = {r["result"]["name"]: r["result"]["id"] for r in got[1:]
           if r["result"]["name"] in SCREENS and r["result"]["width"] == W and r["result"]["height"] == OLD_H}
    if set(out) != set(SCREENS):
        sys.exit(f"missing: {set(SCREENS) - set(out)}")
    return out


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


def find(root, name, type_="frame", limit=1):
    k = key("f")
    p = {"root": root, "name": name, "limit": limit}
    if type_:
        p["type"] = type_
    step("node.find", p, k)
    return k


def setp(k, props, all_=False):
    step("node.set", {"ids": ref(k, "ids") if all_ else [ref(k, "ids/0")], "props": props})


# ---------------------------------------------------------------- pen outline (as in edit 14)

def pen_rrect(w, h, r, rng, inset=1.4, overshoot=40, wobble=0.8, start=0.03):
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
                    return a[0] + b[0] * d, a[1] + b[1] * d, b[1], -b[0]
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


def vector(parent, name, d, colour, opacity=None):
    k = key()
    props = {"fill": {"$var": colour}}
    if opacity is not None:
        props["opacity"] = opacity
    step("node.create", {"type": "vector", "name": name, "parent": parent, "path": d, "x": 0, "y": 0,
                         "select": False, "props": props}, k)
    step("node.set", {"ids": [ref(k)], "props": {"absolute": True}})
    pts = [tuple(map(float, v.split(","))) for v in d[1:-2].replace(" L", " ").split()]
    step("node.set", {"ids": [ref(k)], "props": {"x": round(min(p[0] for p in pts), 2),
                                                 "y": round(min(p[1] for p in pts), 2)}})


# ---------------------------------------------------------------- every screen

step("page.select", {"index": 1})
for i, name in enumerate(SCREENS):
    sc = IDS[name]
    step("node.set", {"ids": [sc], "props": {"height": H}})
    # nav into the top bar
    nav = find(sc, "Nav")
    setp(nav, {"x": 16, "y": 16, "gap": 12})
    icons = key("f")
    step("node.find", {"root": ref(nav, "ids/0"), "type": "instance", "limit": 5}, icons)
    step("transform.scale", {"ids": ref(icons, "ids"), "factor": 0.75})
    hill = find(sc, "Bottom hill", type_=None)
    step("edit.delete", {"ids": [ref(hill, "ids/0")]})
    # outline for the new height
    old = find(sc, "Window outline", type_="vector", limit=4)
    step("edit.delete", {"ids": ref(old, "ids")})
    rng = random.Random(1000 + i)
    vector(sc, "Window outline", brush.stroke_outline(pen_rrect(W, H, R, rng), rng, width=1.9, jitter=0.15), "Ink")
    echo = pen_rrect(W, H, R, rng, inset=3.6, overshoot=0, start=0.27, wobble=1.2)
    vector(sc, "Window outline echo", brush.stroke_outline(echo[: int(len(echo) * 0.3)], rng, width=1.2, jitter=0.2),
           "Primary soft", opacity=0.8)

# ---------------------------------------------------------------- per layout

for name in HOME:
    sc = IDS[name]
    col = find(sc, "Content")
    setp(col, {"y": TOP, "gap": 12})
    m = find(sc, "Home mascot")
    setp(m, {"y": 24})
for name in ("1 · Home", "16 · Home · Adding a task"):
    last = find(IDS[name], "Task 5")
    step("edit.delete", {"ids": [ref(last, "ids/0")]})

for name in MASCOT:
    col = find(IDS[name], "Content")
    setp(col, {"y": 76, "gap": 12})

for name in TASKS + STATS + SETTINGS:
    sc = IDS[name]
    back = find(sc, "Back to timer")
    step("edit.delete", {"ids": [ref(back, "ids/0")]})
    col = find(sc, "Content")
    setp(col, {"y": TOP, "gap": 14})
for name in ("7 · Tasks", "9 · Tasks · Pick a day", "17 · Tasks · Editing"):
    last = find(IDS[name], "Task 6")
    step("edit.delete", {"ids": [ref(last, "ids/0")]})
pop = find(IDS["9 · Tasks · Pick a day"], "Calendar popover")
setp(pop, {"y": 222})

# ---------------------------------------------------------------- wallpapers and labels

walls = key("w")
step("node.find", {"name": "Desktop wallpaper", "type": "frame", "limit": 10}, walls)
step("node.set", {"ids": ref(walls, "ids"), "props": {"height": H + 24}})
step("edit.findReplace", {"find": "483 × 803", "replace": f"{W} × {H}", "select": False})

OUT.parent.mkdir(parents=True, exist_ok=True)
json.dump(s, open(OUT, "w"), indent=1)
print(f"{len(s)} steps → {OUT.relative_to(ROOT)}")
