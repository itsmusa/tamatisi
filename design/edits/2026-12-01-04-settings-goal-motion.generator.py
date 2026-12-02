"""F7, part 3: Settings gains Daily goal (P2) and Reduce motion (P7) and still fits 640 px.

- Timer group: Focus and Break become 40 px rows, Reset when idle 44 px (it has a
  subtitle), and a new last row "Daily goal" with a stepper reading "4 blocks".
- Window group: Start with Linux and Pill position become 40 px rows, Hide in full
  screen 44 px (subtitle), and a new last row "Reduce motion" with its toggle off.
- Those heights are the rule the Sound group already uses (40 px, 44 px with a
  subtitle). Groups stack at Timer 34, Sound 244, Window 370; Content ends at y 622.

Rows have fixed positions (not auto layout), so every row, child and group is set
by hand.

Run from the repo root:

    python3 design/edits/2026-12-01-04-settings-goal-motion.generator.py
"""
import json
import pathlib

ROOT = pathlib.Path(__file__).resolve().parents[2]
OUT = ROOT / "references" / "edits" / (pathlib.Path(__file__).stem.replace(".generator", "") + ".json")

# Node ids as they stand after edit 03.
CONTENT = 3569                       # Content frame inside 19 · Settings
TIMER_GROUP, TIMER_CARD = 3690, 3692
SOUND_GROUP = 3721
WINDOW_GROUP, WINDOW_CARD = 3736, 3738
ROW_FOCUS, ROW_BREAK, ROW_RESET = 3693, 3702, 3711
ROW_START, ROW_HIDE, ROW_PILL = 3739, 3744, 3750

# row id: (row height, text frame id, control id, text frame height, control height)
ROWS = {
    ROW_FOCUS: (40, 3694, 3696, 18, 24),
    ROW_BREAK: (40, 3703, 3705, 18, 24),
    ROW_RESET: (44, 3712, 3715, 32, 24),
    ROW_START: (40, 3740, 3742, 18, 20),
    ROW_HIDE: (44, 3745, 3748, 32, 20),
    ROW_PILL: (40, 3751, 3753, 18, 28),
}
ROW_Y = {  # y of each row inside its card (card padding 4)
    ROW_FOCUS: 4, ROW_BREAK: 44, ROW_RESET: 84,
    ROW_START: 4, ROW_HIDE: 44, ROW_PILL: 88,
}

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
    """Find descendants of root (a literal id or a ref dict) and return the result key."""
    k = key("f")
    p = {"limit": 1, "root": root}
    if type_:
        p["type"] = type_
    if text:
        p["text"] = text
    step("node.find", p, k)
    return k


def first(k):
    return ref(k, "ids/0")


def place(node_id, **props):
    step("node.set", {"ids": [node_id], "props": props})


step("page.select", {"index": 1})  # Screens

# Existing rows: heights, positions, and their children centred in the row.
for row, (h, text_id, ctl_id, text_h, ctl_h) in ROWS.items():
    place(row, y=ROW_Y[row], height=h)
    place(text_id, y=(h - text_h) // 2)
    place(ctl_id, y=(h - ctl_h) // 2)

# Cards and groups: Timer 4 rows (40+40+44+40) and Window 4 rows (40+44+40+40).
place(TIMER_CARD, height=172)
place(TIMER_GROUP, height=196)
place(WINDOW_CARD, height=172)
place(WINDOW_GROUP, y=370, height=196)
place(SOUND_GROUP, y=244)
place(CONTENT, height=566)

# Daily goal: a copy of the Break row, one row below Reset.
daily = key("daily")
step("edit.duplicate", {"ids": [ROW_BREAK], "dx": 0, "dy": 0}, daily)
place(ref(daily, "ids/0"), name="Setting · Daily goal", y=128, height=40)
lab = find(ref(daily, "ids/0"), type_="text", text="Break")
step("node.set", {"ids": [first(lab)], "props": {"characters": "Daily goal", "name": "Daily goal"}})
val = find(ref(daily, "ids/0"), type_="text", text="5 min")
# The value wraps in its fixed box; let it size to its text so the stepper stays 24 px.
step("node.set", {"ids": [first(val)], "props": {"characters": "4 blocks", "name": "4 blocks", "textAutoResize": "widthAndHeight"}})
step("node.reorder", {"id": ref(daily, "ids/0"), "index": 3})  # after Reset when idle

# Reduce motion: a copy of the Start with Linux row (toggle off), last in the Window card.
motion = key("motion")
step("edit.duplicate", {"ids": [ROW_START], "dx": 0, "dy": 0}, motion)
place(ref(motion, "ids/0"), name="Setting · Reduce motion", y=128, height=40)
lab2 = find(ref(motion, "ids/0"), type_="text", text="Start with Linux")
step("node.set", {"ids": [first(lab2)], "props": {"characters": "Reduce motion", "name": "Reduce motion"}})
step("node.reorder", {"id": ref(motion, "ids/0"), "index": 3})  # after Pill position

OUT.parent.mkdir(parents=True, exist_ok=True)
json.dump(s, open(OUT, "w"), indent=1)
print(f"{len(s)} steps → {OUT.relative_to(ROOT)}")
