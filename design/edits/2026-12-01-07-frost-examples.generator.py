"""F7, part 6: the Frost look over a busy wallpaper, without blur (W4, criterion 6).

A new row on the Screens page, under the Later row:
- a busy wallpaper made of palette shapes (Ink and Paper both sit under the glass, so the
  darkest and lightest colours beneath are the real extremes);
- a copy of screen 2 (Focus) with its background blur and glass effects removed, its window
  filled with "Window frost", its status chip with "Panel frost";
- a copy of the desktop Focus pill (from the Pill page) with its blur and glass effects
  removed, a body in "Glass frost", and the raised shadow (tokens shadow.raised).

Nothing here blurs. The opacities come from the variables added in 06.

Run from the repo root:

    python3 design/edits/2026-12-01-07-frost-examples.generator.py
"""
import json
import pathlib
import random

ROOT = pathlib.Path(__file__).resolve().parents[2]
OUT = ROOT / "references" / "edits" / (pathlib.Path(__file__).stem.replace(".generator", "") + ".json")

SCREENS, PILL_PAGE = 1, 3
SCREEN_2 = 482                  # "2 · Focus" (top-level frame on Screens)
PILL_FOCUS = 4057               # "Pill · Focus (desktop)" on the Pill page
STATUS_CHIP = "Status chip"     # the one Surface panel on screen 2
SHADOW = "#2E3B4326"            # tokens.json shadow.raised colour

ROW_Y = 3930                    # wallpaper top; the Later row ends near 3810
WALL = (80, ROW_Y, 1100, 700)
WIN = (120, ROW_Y + 40, 483, 640)
PILL = (700, ROW_Y + 80)

# Palette used for the wallpaper, with weights: Ink and Paper must appear.
PALETTE = [("Primary", 5), ("Primary soft", 5), ("Primary deep", 3), ("Surface sand", 4),
           ("Surface", 3), ("Paper", 4), ("Ink", 4), ("Text 2", 2), ("On primary", 1)]

s = []
n = [0]


def step(cmd, params, as_=None):
    e = {"command": cmd, "params": params}
    if as_:
        e["as"] = as_
    s.append(e)


def ref(k, field=None):
    return {"$ref": k, "field": field} if field else {"$ref": k}


def key(prefix="k"):
    n[0] += 1
    return f"{prefix}{n[0]}"


def find(root, type_=None, name=None, text=None):
    k = key("f")
    p = {"limit": 5, "root": root}
    if type_:
        p["type"] = type_
    if name:
        p["name"] = name
    if text:
        p["text"] = text
    step("node.find", p, k)
    return k


def shadow():
    return {"type": "dropShadow", "color": SHADOW, "offset": [0, 8], "radius": 24,
            "spread": 0, "blend": "normal", "showBehind": False, "visible": True}


# ------------------------------------------------------------ 0 · label and wallpaper

step("page.select", {"index": SCREENS})

label = key("label")
step("node.create", {"type": "text", "name": "Frost look · no blur", "text": "Frost look · no blur",
                     "x": 80, "y": ROW_Y - 50, "select": False}, label)
step("style.apply", {"ids": [ref(label)], "style": "Title"})
step("node.set", {"ids": [ref(label)], "props": {"fill": {"$var": "On primary"}}})

wall = key("wall")
x, y, w, h = WALL
step("node.create", {"type": "frame", "name": "Busy wallpaper", "x": x, "y": y, "width": w, "height": h,
                     "select": False, "props": {"fills": [], "clip": True}}, wall)
# A sand base, first child (bottom), so the wallpaper reads as a desktop, not a grey void.
step("node.create", {"type": "rectangle", "name": "Base", "x": 0, "y": 0, "width": w, "height": h,
                     "parent": ref(wall), "select": False, "props": {"fill": {"$var": "Surface sand"}}})
rng = random.Random(20261201)
names = [p for p, _ in PALETTE]
weights = [wt for _, wt in PALETTE]
for i in range(46):
    colour = rng.choices(names, weights)[0]
    kind = rng.random()
    if kind < 0.55:  # blob
        d = rng.randint(70, 240)
        left, top = rng.randint(-40, w - 60), rng.randint(-40, h - 60)
        step("node.create", {"type": "ellipse", "name": "Blob", "x": left, "y": top,
                             "width": d, "height": d, "parent": ref(wall), "select": False,
                             "props": {"fill": {"$var": colour}}})
    else:  # pen stroke as a thin rounded bar
        length = rng.randint(120, 380)
        left, top = rng.randint(0, w - length), rng.randint(0, h - 10)
        step("node.create", {"type": "rectangle", "name": "Stroke", "x": left, "y": top,
                             "width": length, "height": rng.choice([6, 8, 10]), "parent": ref(wall),
                             "select": False,
                             "props": {"fill": {"$var": colour}, "cornerRadius": 5}})
step("node.reorder", {"id": ref(wall), "index": 0})  # bottom of the stack

# ------------------------------------------------------------ 1 · copy of screen 2, no blur

win = key("win")
step("edit.duplicate", {"ids": [SCREEN_2], "dx": 0, "dy": 0}, win)
step("node.set", {"ids": [ref(win, "ids/0")], "props": {
    "name": "2 · Focus · Frost", "x": WIN[0], "y": WIN[1], "effects": []}})
# fill.set, not node.set: the glass paint keeps its own opacity (0.8) unless it is reset to 1.
step("variable.bind", {"ids": [ref(win, "ids/0")], "field": "fill", "variable": "Window frost"})
step("fill.set", {"ids": [ref(win, "ids/0")], "index": 0, "opacity": 1})
chip = find(ref(win, "ids/0"), name=STATUS_CHIP)
step("variable.bind", {"ids": [ref(chip, "ids/0")], "field": "fill", "variable": "Panel frost"})
step("fill.set", {"ids": [ref(chip, "ids/0")], "index": 0, "opacity": 1})

# ------------------------------------------------------------ 2 · Focus pill, no blur

step("page.select", {"index": PILL_PAGE})
step("edit.copy", {"ids": [PILL_FOCUS]})
step("page.select", {"index": SCREENS})
pill = key("pill")
step("edit.paste", {"x": PILL[0], "y": PILL[1]}, pill)
step("node.set", {"ids": [ref(pill, "ids/0")], "props": {"name": "Pill · Focus (Frost)", "effects": [shadow()]}})
step("variable.bind", {"ids": [ref(pill, "ids/0")], "field": "fill", "variable": "Glass frost"})
step("fill.set", {"ids": [ref(pill, "ids/0")], "index": 0, "opacity": 1})

OUT.parent.mkdir(parents=True, exist_ok=True)
json.dump(s, open(OUT, "w"), indent=1)
print(f"{len(s)} steps → {OUT.relative_to(ROOT)}")
