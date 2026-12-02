"""F7, part 1: task rows count pomodoros (P3) and Home gains a See all link (P6).

- Screens 1, 7, 16 and 17: row meta reads "Today · N pomodoros" (2, 1, none).
- Screens 7 and 17: the card summary reads "6 tasks · 9 pomodoros".
- Screens 1, 15 and 16: the task card's tabs row ends with a "See all" link
  (Caption, TEXT_ACCENT) that opens the Tasks screen.

Run from the repo root:

    python3 design/edits/2026-12-01-02-pomodoros-see-all.generator.py
"""
import json
import pathlib

ROOT = pathlib.Path(__file__).resolve().parents[2]
OUT = ROOT / "references" / "edits" / (pathlib.Path(__file__).stem.replace(".generator", "") + ".json")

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


def frame(parent, name, **props):
    k = key()
    p = {"type": "frame", "name": name, "select": False,
         "parent": parent if isinstance(parent, dict) else ref(parent)}
    for dim in ("x", "y", "width", "height", "index"):
        if dim in props:
            p[dim] = props.pop(dim)
    props.setdefault("fills", [])
    props.setdefault("clip", False)
    p["props"] = props
    step("node.create", p, k)
    return k


def text(parent, chars, style, colour, **props):
    k = key()
    p = {"type": "text", "name": chars, "text": chars, "select": False,
         "parent": parent if isinstance(parent, dict) else ref(parent)}
    for dim in ("x", "y", "width", "index"):
        if dim in props:
            p[dim] = props.pop(dim)
    step("node.create", p, k)
    step("style.apply", {"ids": [ref(k)], "style": style})
    props["fill"] = {"$var": colour}
    step("node.set", {"ids": [ref(k)], "props": props})
    return k


def set_text(root, old, new, colour=None):
    f = find(root, type_="text", text=old)
    props = {"characters": new, "name": new}
    if colour:
        props["fill"] = {"$var": colour}
    step("node.set", {"ids": [first(f)], "props": props})


# ---------------------------------------------------------------- p3: pomodoros

step("page.select", {"index": 1})  # Screens

ROWS = {
    "1 · Home": [
        ("Today · 1h 30m", "Today · 2 pomodoros"),
        ("Today · 2h", "Today · 1 pomodoro"),
        ("Today · 1h", "Today · 2 pomodoros"),
        ("Today · 45m", "No pomodoros yet"),
    ],
    "7 · Tasks": [
        ("Today · 1h 30m", "Today · 2 pomodoros"),
        ("Today · 2h", "Today · 1 pomodoro"),
        ("Today · 1h", "Today · 2 pomodoros"),
        ("Today · 45m", "Today · 1 pomodoro"),
        ("Today · 30m", "No pomodoros yet"),
    ],
    "16 · Home · Adding a task": [
        ("Today · 1h 30m", "Today · 2 pomodoros"),
        ("Today · 2h", "Today · 1 pomodoro"),
        ("Today · 1h", "Today · 2 pomodoros"),
        ("Today · 45m", "No pomodoros yet"),
    ],
    "17 · Tasks · Editing": [
        ("Today · 1h 30m", "Today · 2 pomodoros"),
        ("Today · 1h", "Today · 1 pomodoro"),
        ("Today · 45m", "Today · 2 pomodoros"),
        ("Today · 30m", "No pomodoros yet"),
    ],
}

for screen_name, rows in ROWS.items():
    sc = find(None, name=screen_name, type_="frame")
    for old, new in rows:
        set_text(first(sc), old, new)

for screen_name in ("7 · Tasks", "17 · Tasks · Editing"):
    sc = find(None, name=screen_name, type_="frame")
    set_text(first(sc), "6 tasks · about 6h", "6 tasks · 9 pomodoros")

# ------------------------------------------------ p6: See all on the Home card

for screen_name in ("1 · Home", "15 · Home · No tasks", "16 · Home · Adding a task"):
    sc = find(None, name=screen_name, type_="frame")
    card = find(first(sc), name="Task card", type_="frame")
    tabs = find(first(card), name="Tabs", type_="frame")
    todo = find(first(tabs), name="Tab · To-do (active)", type_="frame")
    slash = find(first(tabs), type_="text", text="/")
    done = find(first(tabs), name="Completed", type_="text")
    group = frame(first(tabs), "Tab list", index=0, layout="horizontal", gap=8,
                  crossAlign="center", sizingH="hug", sizingV="hug")
    step("node.reparent", {"ids": ref(todo, "ids"), "parent": ref(group)})
    step("node.reparent", {"ids": ref(slash, "ids"), "parent": ref(group)})
    step("node.reparent", {"ids": ref(done, "ids"), "parent": ref(group)})
    step("node.set", {"ids": ref(tabs, "ids"),
                      "props": {"sizingH": "fill", "mainAlign": "spaceBetween", "crossAlign": "center"}})
    text(first(tabs), "See all", "Caption", "Primary deep")

OUT.parent.mkdir(parents=True, exist_ok=True)
json.dump(s, open(OUT, "w"), indent=1)
print(f"{len(s)} steps → {OUT.relative_to(ROOT)}")
