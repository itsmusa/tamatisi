"""F7, part 2: bring the screens in line with the scope decisions (P8, P9).

- Screens 7, 8 and 17: drop the week strip and its calendar button; they only
  ever planned other days.
- Screens 11 and 18: drop the Today/This week tabs and the calendar button; the
  title becomes "This week" (Title, Ink).
- Screens 9 and 10 move to a fourth row labelled "Later" (week planning and
  hourly stats are not in this release); 11 closes the gap they leave.

Run from the repo root:

    python3 design/edits/2026-12-01-03-scope-later-row.generator.py
"""
import json
import pathlib

ROOT = pathlib.Path(__file__).resolve().parents[2]
OUT = ROOT / "references" / "edits" / (pathlib.Path(__file__).stem.replace(".generator", "") + ".json")
WALLPAPER = "4144"  # the third row's desktop wallpaper, reused for the Later row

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


def find(root, name=None, type_=None, text=None, as_=None, limit=1):
    k = as_ or key("f")
    p = {"limit": limit}
    if root is not None:
        p["root"] = root if isinstance(root, dict) else ref(root, "ids/0")
    if name:
        p["name"] = name
    if type_:
        p["type"] = type_
    if text:
        p["text"] = text
    step("node.find", p, k)
    return k


def first(k):
    return ref(k, "ids/0")


def text(parent, chars, style, colour, **props):
    k = key()
    p = {"type": "text", "name": chars, "text": chars, "select": False, "parent": parent}
    for dim in ("x", "y", "width", "index"):
        if dim in props:
            p[dim] = props.pop(dim)
    step("node.create", p, k)
    step("style.apply", {"ids": [ref(k)], "style": style})
    props["fill"] = {"$var": colour}
    step("node.set", {"ids": [ref(k)], "props": props})
    return k


def screen(name):
    return find(None, name=name, type_="frame")


def content(sc):
    return find(first(sc), name="Content", type_="frame")


def drop_week(name):
    sc = screen(name)
    col = content(sc)
    week = find(first(col), name="Week", type_="frame")
    step("edit.delete", {"ids": ref(week, "ids")})
    step("node.set", {"ids": [first(col)], "props": {"sizingV": "hug"}})


def title_this_week(name):
    sc = screen(name)
    col = content(sc)
    rng = find(first(col), name="Range", type_="frame")
    step("edit.delete", {"ids": ref(rng, "ids")})
    text(first(col), "This week", "Title", "Ink", index=0)
    step("node.set", {"ids": [first(col)], "props": {"sizingV": "hug"}})


step("page.select", {"index": 1})  # Screens

for nm in ("7 · Tasks", "8 · Tasks · Completed", "17 · Tasks · Editing"):
    drop_week(nm)

for nm in ("11 · Stats · This week", "18 · Stats · No data"):
    title_this_week(nm)

# ------------------------------------------- the Later row (week strip, hourly)
# 9 and 10 keep the features that are out of this release; 11 closes the gap.

MOVES = [
    ("9 · Tasks · Pick a day", 80, 3108, 80, 3170),
    ("10 · Stats · Today", 643, 3108, 643, 3170),
    ("11 · Stats · This week", 1206, 1108, 1206, 1170),
]
for nm, lx, ly, fx, fy in MOVES:
    lab = find(None, text=nm, type_="text")
    step("node.set", {"ids": [first(lab)], "props": {"x": lx, "y": ly}})
    fr = find(None, name=nm, type_="frame")
    step("node.set", {"ids": [first(fr)], "props": {"x": fx, "y": fy}})

later = key("row")
step("node.create", {"type": "text", "name": "Later", "text": "Later", "x": 80, "y": 3056, "select": False}, later)
step("style.apply", {"ids": [ref(later)], "style": "Title"})
step("node.set", {"ids": [ref(later)], "props": {"fill": {"$var": "On primary"}}})

wall = key("w")
step("edit.duplicate", {"ids": [WALLPAPER], "dx": 0, "dy": 1000}, wall)
# Screen 10 ends at x = 643 + 483 = 1126; the band must reach past it.
step("node.set", {"ids": [ref(wall, "ids/0")], "props": {"width": 1300}})
step("node.reorder", {"id": ref(wall, "ids/0"), "index": 0})
# Row 2 now holds three screens (7, 8, 11), so its wallpaper stops after slot 3.
step("node.set", {"ids": ["4123"], "props": {"width": 1800}})

OUT.parent.mkdir(parents=True, exist_ok=True)
json.dump(s, open(OUT, "w"), indent=1)
print(f"{len(s)} steps → {OUT.relative_to(ROOT)}")
