"""F7, part 4: the Pill page shows the right-click menu (P5, criterion 4).

A new block sits under Behaviour, the same width and card as it:
- "Right-click menu" title (Title) and one Caption line that says Quit is also in the tray;
- a copy of the desktop Focus pill ("Pill · Focus (desktop)");
- a solid Paper popover beside it with three rows: "Expand", "Settings…", "Quit".
  The popover uses the raised shadow from tokens (Ink 15 %, 0/8, blur 24) and Radius/S.

Run from the repo root:

    python3 design/edits/2026-12-01-05-right-click-menu.generator.py
"""
import json
import pathlib

ROOT = pathlib.Path(__file__).resolve().parents[2]
OUT = ROOT / "references" / "edits" / (pathlib.Path(__file__).stem.replace(".generator", "") + ".json")

PILL_PAGE = 3                   # page.list order: 0 Icons, 1 Screens, 2 Foundations, 3 Pill
BEHAVIOUR = 4068                # "Behaviour" card on the Pill page (x 960, y 610, 720 × 268)
DESKTOP_FOCUS_PILL = 4057       # "Pill · Focus (desktop)" inside "On the desktop"
BEHAVIOUR_H = 268               # height of Behaviour
GAP_Y = 34                      # space between Behaviour and the new block
SHADOW = "#2E3B4326"            # tokens.json shadow.raised colour

s = []
n = [0]


def step(cmd, params, as_=None):
    e = {"command": cmd, "params": params}
    if as_:
        e["as"] = as_
    s.append(e)


def ref(k, field=None):
    return {"$ref": k, "field": field} if field else {"$ref": k}


def first(k):
    return ref(k, "ids/0")


def key(prefix="k"):
    n[0] += 1
    return f"{prefix}{n[0]}"


def find(root, type_=None, text=None, name=None, limit=1):
    k = key("f")
    p = {"limit": limit, "root": root}
    if type_:
        p["type"] = type_
    if text:
        p["text"] = text
    if name:
        p["name"] = name
    step("node.find", p, k)
    return k


def text(parent, chars, style, colour, x, y, name=None):
    k = key("t")
    p = {"type": "text", "name": name or chars, "text": chars, "x": x, "y": y,
         "select": False, "parent": parent}
    step("node.create", p, k)
    step("style.apply", {"ids": [ref(k)], "style": style})
    step("node.set", {"ids": [ref(k)], "props": {"fill": {"$var": colour}}})
    return k


step("page.select", {"index": PILL_PAGE})

# 1 · Card: a copy of Behaviour one block lower, with its bullets removed.
card = key("card")
step("edit.duplicate", {"ids": [BEHAVIOUR], "dx": 0, "dy": BEHAVIOUR_H + GAP_Y}, card)
card_id = ref(card, "ids/0")
step("node.set", {"ids": [card_id], "props": {"name": "Right-click menu"}})

title = find(card_id, text="How it behaves")
step("node.set", {"ids": [first(title)], "props": {"characters": "Right-click menu", "name": "Right-click menu"}})

bullets = find(card_id, text="•", limit=10)
step("edit.delete", {"ids": ref(bullets, "ids")})

caption = text(card_id, "Right-click the pill for these three. Quit is also in the tray menu.",
               "Caption", "Text 3", 32, 60)

# 2 · Pill: a copy of the desktop Focus pill, moved into the card.
# Behaviour is auto layout (vertical), so the pill and the menu share a horizontal row:
# the menu sits to the right of the pill, top-aligned.
wrap = key("wrap")
step("node.create", {"type": "frame", "name": "Pill and menu", "parent": card_id, "select": False,
                     "props": {"layout": "horizontal", "gap": 16, "crossAlign": "min",
                               "sizingH": "hug", "sizingV": "hug", "fills": [], "clip": False}}, wrap)

pill = key("pill")
step("edit.duplicate", {"ids": [DESKTOP_FOCUS_PILL], "dx": 0, "dy": 0}, pill)
step("node.reparent", {"ids": [first(pill)], "parent": ref(wrap)})
step("node.set", {"ids": [first(pill)], "props": {"name": "Pill · Focus (right-click)"}})

# 3 · Popover: solid Paper, raised shadow, Radius/S, three rows.
pop = key("pop")
step("node.create", {"type": "frame", "name": "Right-click menu popover", "parent": ref(wrap),
                     "width": 160, "height": 124, "select": False}, pop)
step("node.set", {"ids": [ref(pop)], "props": {
    "fill": {"$var": "Paper"},
    "effects": [{"type": "dropShadow", "color": SHADOW, "offset": [0, 8], "radius": 24,
                 "spread": 0, "blend": "normal", "showBehind": False, "visible": True}],
    "clip": False,
}})
step("variable.bind", {"ids": [ref(pop)], "field": "cornerRadius", "variable": "Radius/S"})

for i, label in enumerate(("Expand", "Settings…", "Quit")):
    text(ref(pop), label, "Body", "Ink", 16, 8 + 36 * i + 9, name=label)

OUT.parent.mkdir(parents=True, exist_ok=True)
json.dump(s, open(OUT, "w"), indent=1)
print(f"{len(s)} steps → {OUT.relative_to(ROOT)}")
