"""F7, part 7: the Sizes board shows the new spacing (criterion 7 follow-up).

Edit 06 set Space/XL to 24 and added Space/XXL = 32. The bars already follow the variables;
this edit fixes the labels and adds the XXL row:
- "XL · 40" becomes "XL · 24";
- a new "XXL · 32" row (a copy of the XL row) whose bar is bound to Space/XXL;
- the Space group and the Sizes card grow by one row (28 px).

Run from the repo root:

    python3 design/edits/2026-12-01-08-sizes-board.generator.py
"""
import json
import pathlib

ROOT = pathlib.Path(__file__).resolve().parents[2]
OUT = ROOT / "references" / "edits" / (pathlib.Path(__file__).stem.replace(".generator", "") + ".json")

SIZES_CARD = 78          # "Sizes" frame on Foundations
SPACE_GROUP = 95         # "Space" rows inside it
XL_ROW = 108             # "Space/XL" row
XL_LABEL = 110           # "XL · 40" text inside the XL row
ROW_STEP = 28            # row pitch inside the Space group
XL_Y = 112               # y of the XL row inside the Space group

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
    p = {"limit": 3, "root": root}
    if type_:
        p["type"] = type_
    if text:
        p["text"] = text
    step("node.find", p, k)
    return k


step("node.set", {"ids": [XL_LABEL], "props": {"characters": "XL · 24", "name": "XL · 24"}})

copy = key("xxl")
step("edit.duplicate", {"ids": [XL_ROW], "dx": 0, "dy": 0}, copy)
step("node.set", {"ids": [ref(copy, "ids/0")], "props": {"name": "Space/XXL", "y": XL_Y + ROW_STEP}})
step("node.reorder", {"id": ref(copy, "ids/0"), "index": 5})   # after XL, last in the group

bar = find(ref(copy, "ids/0"), type_="rectangle")
step("variable.bind", {"ids": ref(bar, "ids"), "field": "width", "variable": "Space/XXL"})

lab = find(ref(copy, "ids/0"), type_="text", text="XL · 24")
step("node.set", {"ids": [ref(lab, "ids/0")], "props": {"characters": "XXL · 32", "name": "XXL · 32"}})

step("node.set", {"ids": [SPACE_GROUP], "props": {"height": 128 + ROW_STEP}})
step("node.set", {"ids": [SIZES_CARD], "props": {"height": 400}})

OUT.parent.mkdir(parents=True, exist_ok=True)
json.dump(s, open(OUT, "w"), indent=1)
print(f"{len(s)} steps → {OUT.relative_to(ROOT)}")
