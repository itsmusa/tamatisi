"""Add the Tasks and Stats screens (7-11) on a second row of the Screens page.

7 Tasks · To-do, 8 Tasks · Completed, 9 Tasks · Pick a day (calendar open),
10 Stats · Today, 11 Stats · This week (with a hovered bar).

Each screen copies '1 · Home' for the window, hill and nav, then drops the
mascot and the content column. Run from the repo root:

    python3 design/edits/2026-11-30-09-tasks-stats-screens.generator.py
"""
import json
import pathlib
import subprocess
import tempfile

ROOT = pathlib.Path(__file__).resolve().parents[2]
DESIGN = ROOT / "design" / "tamatisi.figcraft"
OUT = ROOT / "references" / "edits" / (pathlib.Path(__file__).stem.replace(".generator", "") + ".json")

HOME, LABEL, META, MASCOT_OLD, CONTENT_OLD = 115, 113, 114, 116, 384
NAV_TOMATO, NAV_CHART = 454, 458
STEP_X, ROW_DY = 563, 1000
W, PAD = 483, 40
CW = W - 2 * PAD  # content width

with tempfile.NamedTemporaryFile("w", suffix=".json") as q:
    q.write('[{"command":"component.list","params":{}}]')
    q.flush()
    r = subprocess.run(["figcraft-cli", "run", q.name, "--in", str(DESIGN)], capture_output=True, text=True)
COMP = {c["name"]: c["id"] for c in json.loads(r.stdout.splitlines()[0])["result"]}

s = []
n = [0]
SHADOW = [{"type": "dropShadow", "color": "#2E3B4326", "offset": [0, 8], "radius": 24, "spread": 0,
           "visible": True}]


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


def bind_radius(k, var):
    step("variable.bind", {"ids": [ref(k)], "field": "cornerRadius", "variable": var})


def frame(parent, name, radius_var=None, **props):
    k = key()
    p = {"type": "frame", "name": name, "parent": parent if isinstance(parent, dict) else ref(parent),
         "select": False}
    for dim in ("x", "y", "width", "height"):
        if dim in props:
            p[dim] = props.pop(dim)
    props.setdefault("fills", [])
    p["props"] = props
    step("node.create", p, k)
    if radius_var:
        bind_radius(k, radius_var)
    return k


def text(parent, chars, style, colour, **props):
    k = key()
    p = {"type": "text", "name": chars, "text": chars, "parent": ref(parent), "select": False}
    for dim in ("x", "y", "width"):
        if dim in props:
            p[dim] = props.pop(dim)
    step("node.create", p, k)
    step("style.apply", {"ids": [ref(k)], "style": style})
    props["fill"] = {"$var": colour}
    step("node.set", {"ids": [ref(k)], "props": props})
    return k


def rect(parent, name, x, y, w, h, colour, radius=0):
    k = key()
    step("node.create", {"type": "rectangle", "name": name, "parent": ref(parent), "x": x, "y": y, "width": w,
                         "height": h, "select": False,
                         "props": {"fill": {"$var": colour}, "cornerRadius": radius}}, k)
    return k


def icon(parent, name, size=24, colour=None):
    k = key()
    step("instance.create", {"component": COMP[f"Icon/{name}"], "parent": ref(parent)}, k)
    step("node.set", {"ids": [ref(k)], "props": {"name": name}})
    if size != 24:
        step("transform.scale", {"ids": [ref(k)], "factor": size / 24})
    if colour:
        f = key()
        step("node.find", {"root": ref(k), "type": "vector"}, f)
        step("node.set", {"ids": ref(f, "ids"), "props": {"fill": {"$var": colour}}})
    return k


def icon_button(parent, name, glyph, colour="Text 2"):
    b = frame(parent, name, "Radius/S", width=32, height=32, layout="horizontal", mainAlign="center",
              crossAlign="center", sizingH="fixed", sizingV="fixed")
    icon(b, glyph, 20, colour)
    return b


# ---------------------------------------------------------------- screen shell

def screen(i, name, meta, stats=False):
    dx, dy = STEP_X * (i - 7), ROW_DY
    lab = key("lab")
    step("edit.duplicate", {"ids": [LABEL, META], "dx": dx, "dy": dy}, lab)
    step("node.set", {"ids": [ref(lab, "ids/0")], "props": {"characters": name}})
    step("node.set", {"ids": [ref(lab, "ids/1")], "props": {"characters": f"Desktop app · 483 × 803 · {meta}"}})
    scr = key("scr")
    step("edit.duplicate", {"ids": [HOME], "dx": dx, "dy": dy, "map": True}, scr)
    step("node.set", {"ids": [ref(scr, "ids/0")], "props": {"name": name}})
    step("edit.delete", {"ids": [ref(scr, f"map/{MASCOT_OLD}"), ref(scr, f"map/{CONTENT_OLD}")]})
    if stats:  # the chart tab is the current one
        step("instance.swap", {"ids": [ref(scr, f"map/{NAV_TOMATO}")], "component": COMP["Icon/Tomato"]})
        step("instance.swap", {"ids": [ref(scr, f"map/{NAV_CHART}")], "component": COMP["Icon/Chart active"]})
    col = frame(ref(scr, "ids/0"), "Content", x=PAD, y=28, width=CW, layout="vertical", gap=20,
                crossAlign="min", sizingH="fixed", sizingV="hug")
    back = frame(col, "Back to timer", layout="horizontal", gap=4, crossAlign="center", sizingH="hug",
                 sizingV="hug")
    icon(back, "Chevron left", 16, "Primary deep")
    text(back, "Timer", "Subtitle", "Primary deep")
    return scr, col


def tabs(parent, left, right, active, style="Title"):
    t = frame(parent, "Tabs", layout="horizontal", gap=8, crossAlign="min", sizingH="hug", sizingV="hug")
    for j, label in enumerate((left, right)):
        if j:
            text(t, "/", style, "Text 3")
        if j == active:
            on = frame(t, f"Tab · {label} (active)", layout="vertical", gap=4, sizingH="hug", sizingV="hug")
            text(on, label, style, "Ink")
            k = key()
            step("node.create", {"type": "rectangle", "name": "Underline", "parent": ref(on), "height": 2,
                                 "select": False,
                                 "props": {"fill": {"$var": "Primary"}, "cornerRadius": 1, "sizingH": "fill"}}, k)
        else:
            text(t, label, style, "Text 3")
    return t


# ---------------------------------------------------------------- tasks parts

def task_input(col):
    inp = frame(col, "Task input", "Radius/Full", height=40, layout="horizontal", gap=8, padding=[0, 16, 0, 16],
                crossAlign="center", sizingH="fill", sizingV="fixed", fill={"$var": "Surface"})
    icon(inp, "Edit", 16, "Text 2")
    text(inp, "What do you want to do?", "Body", "Text 3", sizingH="fill")


WEEK = [("Mon", "30"), ("Tue", "1"), ("Wed", "2"), ("Thu", "3"), ("Fri", "4"), ("Sat", "5"), ("Sun", "6")]


def week_strip(col, selected=0):
    row = frame(col, "Week", layout="horizontal", mainAlign="spaceBetween", crossAlign="center", sizingH="fill",
                sizingV="hug")
    for j, (wd, d) in enumerate(WEEK):
        on = j == selected
        cell = frame(row, f"Day · {wd} {d}" + (" (selected)" if on else ""), "Radius/M", width=40,
                     layout="vertical", gap=2, padding=[6, 0, 6, 0], crossAlign="center", sizingH="fixed",
                     sizingV="hug", **({"fill": {"$var": "Primary"}} if on else {}))
        text(cell, wd, "Micro", "On primary" if on else "Text 3")
        text(cell, d, "Subtitle", "On primary" if on else "Ink")
    icon_button(row, "Pick a day", "Calendar")
    return row


TODO = [
    ("Slice the timer layout", "Today · 1h 30m"),
    ("Design the Tamatisi screens", "Today · 2h"),
    ("Write the settings page", "Today · 1h"),
    ("Evening run", "Today · 45m"),
    ("Read for 30 minutes", "Today · 30m"),
    ("Plan tomorrow", "Today · 15m"),
]
DONE = [
    ("Sketch the mascot faces", "Done 09:40 · 2 pomodoros"),
    ("Pick the type scale", "Done 10:35 · 1 pomodoro"),
    ("Trace the icon set", "Done 13:20 · 3 pomodoros"),
    ("Check colour contrast", "Done 14:05 · 1 pomodoro"),
    ("Reply to design feedback", "Done 15:10 · 1 pomodoro"),
]


def task_card(col, rows, done, hover=1, summary=""):
    card = frame(col, "Task card", "Radius/L", layout="vertical", gap=4, padding=12, sizingH="fill",
                 sizingV="hug", fill={"$var": "Surface"}, clip=True)
    head = frame(card, "Summary", layout="horizontal", padding=[4, 8, 4, 8], sizingH="fill", sizingV="hug")
    text(head, summary, "Caption", "Text 2")
    for j, (title, meta) in enumerate(rows):
        on = j == hover
        row = frame(card, f"Task {j + 1}" + (" (hover)" if on else ""), "Radius/M", layout="horizontal", gap=8,
                    padding=8, crossAlign="center", sizingH="fill", sizingV="hug",
                    **({"fill": {"$var": "Paper"}} if on else {}))
        icon(row, "Task done" if done else "Task", 16)
        tc = frame(row, "Text", layout="vertical", gap=2, sizingH="fill", sizingV="hug")
        if done:
            text(tc, title, "Caption", "Text 2", sizingH="fill", textDecoration="strikethrough")
        else:
            text(tc, title, "Caption", "Ink", sizingH="fill")
        text(tc, meta, "Micro", "Text 3", sizingH="fill")
        if on:
            acts = frame(row, "Actions", layout="horizontal", gap=6, crossAlign="center", sizingH="hug",
                         sizingV="hug")
            if not done:
                icon(acts, "Edit", 16, "Text 2")
            icon(acts, "Delete", 16, "Text 2")
            if not done:
                icon(acts, "Grip", 16, "Text 2")


def calendar_popover(scr, x, y):
    pop = frame(ref(scr, "ids/0"), "Calendar popover", "Radius/L", x=x, y=y, width=288, layout="vertical", gap=8,
                padding=16, sizingH="fixed", sizingV="hug", fill={"$var": "Paper"}, effects=SHADOW)
    head = frame(pop, "Month", layout="horizontal", gap=4, crossAlign="center", sizingH="fill", sizingV="hug")
    text(head, "November 2026", "Subtitle", "Ink")
    icon(head, "Caret down", 16, "Text 2")
    frame(head, "Spacer", height=1, sizingH="fill", sizingV="fixed")
    icon_button(head, "Previous month", "Chevron left")
    icon_button(head, "Next month", "Chevron right")
    grid = [["M", "T", "W", "T", "F", "S", "S"]]
    days = [str(d) for d in range(26, 32)] + [str(d) for d in range(1, 31)] + [str(d) for d in range(1, 7)]
    grid += [days[r * 7:(r + 1) * 7] for r in range(6)]
    for r, week in enumerate(grid):
        row = frame(pop, "Weekdays" if r == 0 else f"Week {r}", layout="horizontal", mainAlign="spaceBetween",
                    sizingH="fill", sizingV="hug")
        for c, d in enumerate(week):
            idx = (r - 1) * 7 + c
            outside = r > 0 and (idx < 6 or idx >= 36)
            sel = r > 0 and idx == 35  # 30 November
            cell = frame(row, f"{d}" + (" (selected)" if sel else ""), "Radius/Full" if sel else None, width=32,
                         height=32, layout="horizontal", mainAlign="center", crossAlign="center",
                         sizingH="fixed", sizingV="fixed", **({"fill": {"$var": "Ink"}} if sel else {}))
            if r == 0:
                text(cell, d, "Micro", "Text 3")
            else:
                text(cell, d, "Caption", "Paper" if sel else ("Text inactive" if outside else "Ink"))
    return pop


# ---------------------------------------------------------------- stats parts

def stat_cards(col, todo, done):
    row = frame(col, "Totals", layout="horizontal", gap=16, sizingH="fill", sizingV="hug")
    for label, value in (("To-do", todo), ("Completed", done)):
        c = frame(row, f"Total · {label}", "Radius/L", layout="vertical", gap=4, padding=[16, 20, 16, 20],
                  sizingH="fill", sizingV="hug", fill={"$var": "Surface"})
        text(c, label, "Subtitle", "Text 2")
        text(c, value, "Display", "Primary deep")


def chart(col, title, summary, labels, values, ymax, ticks, current=None, hover=None, hover_text=None):
    head = frame(col, "Chart heading", layout="vertical", gap=2, sizingH="fill", sizingV="hug")
    text(head, title, "Caption", "Text 2")
    text(head, summary, "Body", "Ink")
    H, LEFT, TOP, BOTTOM = 300, 24, 56, 22
    ch = frame(col, f"Chart · {title}", width=CW, height=H, sizingH="fixed", sizingV="fixed", clip=False)
    ph, pw = H - TOP - BOTTOM, CW - LEFT
    for t in ticks:
        y = TOP + ph - ph * t / ymax
        rect(ch, f"Grid {t}", LEFT, round(y), pw, 1, "Surface")
        text(ch, str(t), "Micro", "Text 3", x=0, y=round(y - 7), width=18, textAlign="right")
    slot = pw / len(values)
    bw = min(24, slot * 0.5)
    for j, (lab, v) in enumerate(zip(labels, values)):
        x = LEFT + slot * j + (slot - bw) / 2
        h = ph * v / ymax
        colour = "Primary" if j == current else ("Text 2" if j == hover else "Text 3")
        if v:
            rect(ch, f"Bar · {lab} · {v}", round(x, 1), round(TOP + ph - h, 1), round(bw, 1), round(h, 1), colour,
                 [4, 4, 0, 0])
        text(ch, lab, "Micro", "Ink" if j == current else "Text 3", x=round(LEFT + slot * j, 1), y=TOP + ph + 6,
             width=round(slot, 1), textAlign="center")
        if j == current:
            text(ch, str(v), "Caption", "Ink", x=round(LEFT + slot * j, 1), y=round(TOP + ph - h - 20, 1),
                 width=round(slot, 1), textAlign="center")
        if j == hover:
            tip = frame(ch, "Tooltip", "Radius/S", x=round(x + bw / 2 - 60, 1), y=round(TOP + ph - h - 58, 1),
                        width=120, layout="vertical", gap=2, padding=[8, 12, 8, 12], crossAlign="center",
                        sizingH="fixed", sizingV="hug", fill={"$var": "Paper"}, effects=SHADOW)
            text(tip, hover_text[0], "Micro", "Text 3")
            text(tip, hover_text[1], "Caption", "Ink")


def stats_filter(col, active):
    row = frame(col, "Range", layout="horizontal", gap=12, crossAlign="center", sizingH="fill", sizingV="hug")
    tabs(row, "Today", "This week", active, style="Subtitle")
    frame(row, "Spacer", height=1, sizingH="fill", sizingV="fixed")
    icon_button(row, "Pick a day", "Calendar")


# ---------------------------------------------------------------- build

step("page.select", {"index": 1})

_, col = screen(7, "7 · Tasks", "full to-do list for the selected day")
tabs(col, "To-do", "Completed", 0)
task_input(col)
week_strip(col)
task_card(col, TODO, False, summary="6 tasks · about 6h")

_, col = screen(8, "8 · Tasks · Completed", "done today; delete on hover")
tabs(col, "To-do", "Completed", 1)
task_input(col)
week_strip(col)
task_card(col, DONE, True, hover=2, summary="5 done · 8 pomodoros")

scr, col = screen(9, "9 · Tasks · Pick a day", "calendar opened from the week strip")
tabs(col, "To-do", "Completed", 0)
task_input(col)
week_strip(col)
task_card(col, TODO, False, hover=None, summary="6 tasks · about 6h")
calendar_popover(scr, PAD + CW - 288, 248)

_, col = screen(10, "10 · Stats · Today", "pomodoros per hour", stats=True)
stat_cards(col, "6", "5")
stats_filter(col, 0)
chart(col, "Pomodoros by hour", "10 pomodoros · 4h 10m of focus",
      ["9", "10", "11", "12", "1", "2", "3", "4", "5"], [1, 2, 2, 0, 1, 2, 1, 1, 0], 3, [0, 1, 2, 3])

_, col = screen(11, "11 · Stats · This week", "last 7 days; hovered bar shows its total", stats=True)
stat_cards(col, "11", "41")
stats_filter(col, 1)
chart(col, "Pomodoros by day", "41 pomodoros · 17h 5m of focus",
      ["Tue", "Wed", "Thu", "Fri", "Sat", "Sun", "Today"], [6, 8, 5, 9, 3, 0, 10], 12, [0, 4, 8, 12],
      current=6, hover=3, hover_text=("Fri 27 Nov", "9 pomodoros"))

OUT.parent.mkdir(parents=True, exist_ok=True)
json.dump(s, open(OUT, "w"), indent=1)
print(f"{len(s)} steps → {OUT.relative_to(ROOT)}")
