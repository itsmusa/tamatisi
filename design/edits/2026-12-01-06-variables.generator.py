"""F7, part 5: FigCraft variables match the decisions (criterion 7) and gain the Frost look (criterion 6, step 1).

Variables
- Rebind the three layers that use "Ink strong" (Ink), "Accent" (Primary) and "Chart fill" (Text 3),
  then delete those three variables. Their swatches on the Foundations page are removed too,
  and the grid is reflowed.
- Space/XL = 24 (was 40) and a new Space/XXL = 32. The Sizes bars follow the values.
- Frost variables in Theme, as alpha over their base colour:
    Window frost = Bg at 98.8 % (#EDE8E6FC)   Panel frost = Surface at 85 % (#D3CCC5D9)
    Glass frost  = Paper at 90 % (#FFFFFFE6)
  The window and glass values are the ones measured for criterion 6 (see the report).
  The panel value is the start value: no opacity passes Text 3 on Surface (see the report).
  Three swatches show them on the Colours board, so the board stays 3 × 5 (15 cells).

Run from the repo root:

    python3 design/edits/2026-12-01-06-variables.generator.py
"""
import json
import pathlib

ROOT = pathlib.Path(__file__).resolve().parents[2]
OUT = ROOT / "references" / "edits" / (pathlib.Path(__file__).stem.replace(".generator", "") + ".json")

# Foundations · Colours swatches (frame ids; rectangle "Colour" inside each swatch is bound to its variable)
SWATCH_INK_STRONG = 35
SWATCH_ACCENT = 26
SWATCH_CHART_FILL = 47
RECT_INK_STRONG = 36
RECT_ACCENT = 27
RECT_CHART_FILL = 48
SWATCHES_FRAME = 7
PAPER_SWATCH = 17            # copied for the three Frost swatches
# Remaining swatches in grid order (3 columns, 118 px apart, 108 px rows)
GRID = [8, 11, 14, 17, 20, 23, 29, 32, 38, 41, 44, 50]

FROST = [
    # (variable, label, colour value)
    ("Window frost", {"alpha": {"variable": "Bg", "opacity": 252 / 255}}),
    ("Panel frost", {"alpha": {"variable": "Surface", "opacity": 217 / 255}}),
    ("Glass frost", {"alpha": {"variable": "Paper", "opacity": 230 / 255}}),
]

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


def find(root, type_=None, text=None):
    k = key("f")
    p = {"limit": 5, "root": root}
    if type_:
        p["type"] = type_
    if text:
        p["text"] = text
    step("node.find", p, k)
    return k


# ------------------------------------------------------------ 1 · rebind, then delete

for rect, var in ((RECT_INK_STRONG, "Ink"), (RECT_ACCENT, "Primary"), (RECT_CHART_FILL, "Text 3")):
    step("variable.bind", {"ids": [rect], "field": "fill", "variable": var})

step("edit.delete", {"ids": [SWATCH_INK_STRONG, SWATCH_ACCENT, SWATCH_CHART_FILL]})
step("variable.delete", {"variable": "Ink strong"})
step("variable.delete", {"variable": "Accent"})
step("variable.delete", {"variable": "Chart fill"})

# ------------------------------------------------------------ 2 · Space

step("variable.set", {"variable": "Space/XL", "value": 24})
step("variable.create", {"collection": "Sizes", "name": "Space/XXL", "type": "number", "value": 32,
                         "description": "Tokens space.xxl (32px)."})

# ------------------------------------------------------------ 3 · Frost variables

for name, value in FROST:
    step("variable.create", {"collection": "Theme", "name": name, "type": "color", "value": value,
                             "description": "Frost look (W4): base colour at a set opacity. Not blurred."})

# ------------------------------------------------------------ 4 · Colours board: 3 × 5 grid
# Swatches is an auto-layout grid: the order of its children sets the cells. Each Frost
# copy is made after Paper, so it is moved to the end (cells 12, 13, 14) in turn.

for i, (name, _) in enumerate(FROST):
    k = key("frost")
    step("edit.duplicate", {"ids": [PAPER_SWATCH], "dx": 0, "dy": 0}, k)
    copy = ref(k, "ids/0")
    step("node.set", {"ids": [copy], "props": {"name": name}})
    lab = find(copy, text="Paper")
    step("node.set", {"ids": [ref(lab, "ids/0")], "props": {"characters": name, "name": name}})
    rect = find(copy, type_="rectangle")
    step("variable.bind", {"ids": ref(rect, "ids"), "field": "fill", "variable": name})
    step("node.reorder", {"id": copy, "index": len(GRID) + i})

OUT.parent.mkdir(parents=True, exist_ok=True)
json.dump(s, open(OUT, "w"), indent=1)
print(f"{len(s)} steps → {OUT.relative_to(ROOT)}")
