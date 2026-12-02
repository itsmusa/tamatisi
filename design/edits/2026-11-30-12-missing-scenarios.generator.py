"""Fill the scenario gaps on the Screens page (audit of engine, settings and tray).

Fixes
- 4 · Almost done: the engine warns in the last 60 s, not 3 min.
- 6 · Break: the stop button is Skip during a break (new Icon/Skip).
- Every screen: a Settings button (new Icon/Settings) next to Mini.

New screens, third row
12 Break paused · 13 Stop? (armed) · 14 Sound off · 15 Home · No tasks ·
16 Home · Adding a task · 17 Tasks · Editing · 18 Stats · No data · 19 Settings

Run from the repo root:

    python3 design/edits/2026-11-30-12-missing-scenarios.generator.py
"""
import base64
import json
import pathlib
import re
import subprocess
import tempfile

ROOT = pathlib.Path(__file__).resolve().parents[2]
DESIGN = ROOT / "design" / "tamatisi.figcraft"
ICONS = ROOT / "design" / "icons"
OUT = ROOT / "references" / "edits" / (pathlib.Path(__file__).stem.replace(".generator", "") + ".json")
T = json.loads((ROOT / "design" / "tokens.json").read_text())
INK = "#2E3B43"
TOGGLE_W = int(T["size"]["control"]["toggle-width"]["$value"][:-2])
TOGGLE_H = int(T["size"]["control"]["toggle-height"]["$value"][:-2])
STEPPER = int(T["size"]["control"]["stepper"]["$value"][:-2])

with tempfile.NamedTemporaryFile("w", suffix=".json") as q:
    q.write('[{"command":"component.list","params":{}}]')
    q.flush()
    r = subprocess.run(["figcraft-cli", "run", q.name, "--in", str(DESIGN)], capture_output=True, text=True)
COMP = {c["name"]: c["id"] for c in json.loads(r.stdout.splitlines()[0])["result"]}

s = []
n = [0]
LABEL, META = 113, 114
STEP_X = 563
ROW_Y = {1: 170, 2: 1170, 3: 2170}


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


def frame(parent, name, radius_var=None, **props):
    k = key()
    p = {"type": "frame", "name": name, "select": False}
    if parent is not None:
        p["parent"] = parent if isinstance(parent, dict) else ref(parent)
    for dim in ("x", "y", "width", "height"):
        if dim in props:
            p[dim] = props.pop(dim)
    props.setdefault("fills", [])
    props.setdefault("clip", False)
    p["props"] = props
    step("node.create", p, k)
    if radius_var:
        step("variable.bind", {"ids": [ref(k)], "field": "cornerRadius", "variable": radius_var})
    return k


def text(parent, chars, style, colour, **props):
    k = key()
    p = {"type": "text", "name": chars, "text": chars, "select": False,
         "parent": parent if isinstance(parent, dict) else ref(parent)}
    for dim in ("x", "y", "width"):
        if dim in props:
            p[dim] = props.pop(dim)
    step("node.create", p, k)
    step("style.apply", {"ids": [ref(k)], "style": style})
    props["fill"] = {"$var": colour}
    step("node.set", {"ids": [ref(k)], "props": props})
    return k


def icon(parent, name, size=24, colour=None):
    k = key()
    comp = ref(NEW[name]) if name in NEW else COMP[f"Icon/{name}"]
    step("instance.create", {"component": comp, "parent": parent if isinstance(parent, dict) else ref(parent)}, k)
    step("node.set", {"ids": [ref(k)], "props": {"name": name}})
    if size != 24:
        step("transform.scale", {"ids": [ref(k)], "factor": size / 24})
    if colour:
        f = key()
        step("node.find", {"root": ref(k), "type": "vector"}, f)
        step("node.set", {"ids": ref(f, "ids"), "props": {"fill": {"$var": colour}}})
    return k


def swap(container, to):
    """Swap the icon instance inside `container` (a find key) for another component."""
    f = find(container, type_="instance")
    comp = ref(NEW[to]) if to in NEW else COMP[f"Icon/{to}"]
    step("instance.swap", {"ids": [first(f)], "component": comp})
    step("node.set", {"ids": [first(f)], "props": {"name": to}})


def set_text(root, old, new, colour=None):
    f = find(root, type_="text", text=old)
    props = {"characters": new, "name": new}
    if colour:
        props["fill"] = {"$var": colour}
    step("node.set", {"ids": [first(f)], "props": props})


def pos(i):
    row = 1 if i <= 6 else 2 if i <= 11 else 3
    col = (i - 1) if row == 1 else (i - 7) if row == 2 else (i - 12)
    return 80 + STEP_X * col, ROW_Y[row]


SRC = {}  # screen number -> find key, collected before any copies exist


def copy_screen(src, i, name, meta):
    sx, sy = pos(src)
    tx, ty = pos(i)
    lab = key("lab")
    step("edit.duplicate", {"ids": [LABEL, META], "dx": tx - 80, "dy": ty - 170}, lab)
    step("node.set", {"ids": [ref(lab, "ids/0")], "props": {"characters": name}})
    step("node.set", {"ids": [ref(lab, "ids/1")], "props": {"characters": f"Desktop app · 483 × 803 · {meta}"}})
    k = key("scr")
    step("edit.duplicate", {"ids": [first(SRC[src])], "dx": tx - sx, "dy": ty - sy}, k)
    step("node.set", {"ids": [ref(k, "ids/0")], "props": {"name": name}})
    return k  # a key whose ids/0 is the new screen, like a find key


# ---------------------------------------------------------------- 1. icon components

NEW = {}
step("page.select", {"index": 0})  # Icons
find(None, name="Set", type_="frame", as_="set")
for stem, label in (("skip", "Skip"), ("settings", "Settings")):
    svg = (ICONS / f"{stem}.svg").read_text().replace("currentColor", INK)
    svg = re.sub(r"<title>.*?</title>\s*", "", svg)
    g, c = key("svg"), key("comp")
    step("file.import", {"data": base64.b64encode(svg.encode()).decode(), "name": f"{stem}.svg", "x": 0, "y": 0}, g)
    step("node.set", {"ids": [ref(g)], "props": {"name": f"Icon/{label}", "fills": []}})
    step("component.create", {"ids": [ref(g)]}, c)
    cell = frame(ref("set", "ids/0"), label, width=88, layout="vertical", gap=10, crossAlign="center",
                 sizingH="fixed", sizingV="hug")
    text(cell, label, "Caption", "Text 2")
    step("node.reparent", {"ids": [ref(c)], "parent": ref(cell), "index": 0})
    NEW[label] = c

# ---------------------------------------------------------------- 2. fixes on existing screens

step("page.select", {"index": 1})  # Screens
NAMES = {1: "1 · Home", 2: "2 · Focus", 4: "4 · Almost done", 5: "5 · Time up", 6: "6 · Break", 7: "7 · Tasks",
         11: "11 · Stats · This week"}
for i, nm in NAMES.items():
    SRC[i] = find(None, name=nm, type_="frame")
ALL = ["1 · Home", "2 · Focus", "3 · Paused", "4 · Almost done", "5 · Time up", "6 · Break", "7 · Tasks",
       "8 · Tasks · Completed", "9 · Tasks · Pick a day", "10 · Stats · Today", "11 · Stats · This week"]

# 4: last minute
set_text(SRC[4], "03:00", "00:48")
set_text(SRC[4], "Focus · almost done", "Focus · last minute")
f = find(None, type_="text", text="Last 3 minutes of a focus block")
step("node.set", {"ids": [first(f)], "props": {"characters": "Desktop app · 483 × 803 · Last minute of a focus block"}})

# 5 and 6: Stop is Skip once the break is ready or running
for i in (5, 6):
    stop = find(SRC[i], name="Stop", type_="frame")
    step("node.set", {"ids": [first(stop)], "props": {"name": "Skip"}})
    swap(stop, "Skip")

# Settings button on every screen, left of Mini
for nm in ALL:
    sc = find(None, name=nm, type_="frame")
    b = frame(first(sc), "Settings", "Radius/S", x=483 - 12 - 32 - 4 - 32, y=12, width=32, height=32,
              layout="horizontal", mainAlign="center", crossAlign="center", sizingH="fixed", sizingV="fixed")
    icon(b, "Settings", 20)

# ---------------------------------------------------------------- 3. new screens (third row)

# 12 Break paused
sc = copy_screen(6, 12, "12 · Break paused", "break paused; idle for 15 min resets to focus")
set_text(sc, "Short break · 5 min", "Break paused")
set_text(sc, "04:12", "03:27", "Text 3")
pz = find(sc, name="Pause", type_="frame")
step("node.set", {"ids": [first(pz)], "props": {"name": "Start"}})
swap(pz, "Play")
f = find(first(pz), type_="vector", limit=10)
step("node.set", {"ids": ref(f, "ids"), "props": {"fill": {"$var": "On primary"}}})

# 13 Stop? armed
sc = copy_screen(2, 13, "13 · Stop?", "first click on stop arms it for 2 s")
st = find(sc, name="Stop", type_="frame")
step("node.set", {"ids": [first(st)], "props": {"name": "Stop (armed)", "fill": {"$var": "Primary"}, "stroke": None}})
f = find(first(st), type_="vector", limit=10)
step("node.set", {"ids": ref(f, "ids"), "props": {"fill": {"$var": "On primary"}}})
col = find(sc, name="Content", type_="frame")
hint = text(first(col), "Click stop again to end this block", "Caption", "Primary deep")

# 14 Sound off
sc = copy_screen(2, 14, "14 · Sound off", "music button toggles the end-of-block sound")
mu = find(sc, name="Music", type_="frame")
step("node.set", {"ids": [first(mu)], "props": {"name": "Music (off)"}})
swap(mu, "Music muted")

# 15 Home · No tasks
sc = copy_screen(1, 15, "15 · Home · No tasks", "first run, or every task done")
card = find(sc, name="Task card", type_="frame")
rows = find(first(card), name="Task ", type_="frame", limit=20)
step("edit.delete", {"ids": ref(rows, "ids")})
empty = frame(first(card), "Empty", layout="vertical", gap=6, padding=[32, 16, 40, 16], crossAlign="center",
              sizingH="fill", sizingV="hug")
icon(empty, "Tomato", 32)
text(empty, "No tasks yet", "Subtitle", "Ink")
text(empty, "Type one above and press Enter. You can also start the timer without one.", "Caption", "Text 2",
     sizingH="fill", textAlign="center")

# 16 Home · Adding a task
sc = copy_screen(1, 16, "16 · Home · Adding a task", "task input focused")
inp = find(sc, name="Task input", type_="frame")
step("node.set", {"ids": [first(inp)], "props": {"fill": {"$var": "Paper"}, "stroke": {"$var": "Primary"},
                                                   "strokeWeight": 1.5, "strokeAlign": "inside"}})
set_text(sc, "What do you want to do?", "Review the pill design|", "Ink")
text(first(inp), "Enter", "Micro", "Text 3")
hov = find(sc, name="Task 2 (hover)", type_="frame")
step("node.set", {"ids": [first(hov)], "props": {"name": "Task 2", "fills": []}})
acts = find(first(hov), name="Actions", type_="frame")
step("edit.delete", {"ids": [first(acts)]})

# 17 Tasks · Editing
sc = copy_screen(7, 17, "17 · Tasks · Editing", "edit icon turns the row into a field")
row = find(sc, name="Task 2 (hover)", type_="frame")
step("node.set", {"ids": [first(row)], "props": {"name": "Task 2 (editing)", "stroke": {"$var": "Primary"},
                                                   "strokeWeight": 1.5, "strokeAlign": "inside"}})
acts = find(first(row), name="Actions", type_="frame")
step("edit.delete", {"ids": [first(acts)]})
set_text(sc, "Design the Tamatisi screens", "Design the Tamatisi screens and pill|")
set_text(sc, "Today · 2h", "Enter to save · Esc to cancel", "Text 3")

# 18 Stats · No data
sc = copy_screen(11, 18, "18 · Stats · No data", "nothing finished in this range yet")
ch = find(sc, name="Chart · Pomodoros by day", type_="frame")
bars = find(first(ch), name="Bar ·", limit=20)
tip = find(first(ch), name="Tooltip", type_="frame")
val = find(first(ch), type_="text", name="10")
step("edit.delete", {"ids": ref(bars, "ids")})
step("edit.delete", {"ids": [first(tip), first(val)]})
set_text(sc, "41 pomodoros · 17h 5m of focus", "No pomodoros yet")
done = find(sc, name="Total · Completed", type_="frame")
set_text(done, "41", "0")
text(first(ch), "Finish a focus block and it shows up here", "Body", "Text 3", x=24, y=150, width=379,
     textAlign="center")

# 19 Settings
sc = copy_screen(7, 19, "19 · Settings", "from the settings button or the tray menu")
col = find(sc, name="Content", type_="frame")
for nm in ("Tabs", "Task input", "Week", "Task card"):
    f = find(first(col), name=nm, type_="frame")
    step("edit.delete", {"ids": [first(f)]})
text(first(col), "Settings", "Title", "Ink")
here = find(sc, name="Settings", type_="frame")
step("node.set", {"ids": [first(here)], "props": {"name": "Settings (current)", "fill": {"$var": "Surface"}}})


def group(title):
    g = frame(first(col), f"Group · {title}", layout="vertical", gap=8, sizingH="fill", sizingV="hug")
    text(g, title, "Caption", "Text 2")
    c = frame(g, "Card", "Radius/L", layout="vertical", gap=0, padding=[4, 16, 4, 16], sizingH="fill",
              sizingV="hug", fill={"$var": "Surface"})
    return c


def setting(card, label, hint=None):
    r = frame(card, f"Setting · {label}", layout="horizontal", gap=12, padding=[10, 0, 10, 0], crossAlign="center",
              sizingH="fill", sizingV="hug")
    t = frame(r, "Text", layout="vertical", gap=0, sizingH="fill", sizingV="hug")
    text(t, label, "Body", "Ink")
    if hint:
        text(t, hint, "Micro", "Text 2", sizingH="fill")
    return r


def stepper(r, value):
    st = frame(r, "Stepper", layout="horizontal", gap=8, crossAlign="center", sizingH="hug", sizingV="hug")
    for j, glyph in enumerate(("−", value, "+")):
        if j == 1:
            text(st, value, "Subtitle", "Ink", width=52, textAlign="center")
            continue
        b = frame(st, "Less" if j == 0 else "More", "Radius/Full", width=STEPPER, height=STEPPER, layout="horizontal",
                  mainAlign="center", crossAlign="center", sizingH="fixed", sizingV="fixed", fill={"$var": "Paper"})
        text(b, glyph, "Subtitle", "Text 2")


def toggle(r, on):
    t = frame(r, "Toggle (on)" if on else "Toggle (off)", "Radius/Full", width=TOGGLE_W, height=TOGGLE_H,
              sizingH="fixed", sizingV="fixed", fill={"$var": "Primary" if on else "Text inactive"})
    k = key()
    d = TOGGLE_H - 4
    step("node.create", {"type": "ellipse", "name": "Knob", "parent": ref(t), "x": TOGGLE_W - d - 2 if on else 2,
                         "y": 2, "width": d, "height": d, "select": False, "props": {"fill": {"$var": "Paper"}}}, k)


def slider(r, value):
    w = 140
    sl = frame(r, "Volume", width=w, height=TOGGLE_H, sizingH="fixed", sizingV="fixed")
    for nm, ww, colour in (("Track", w, "Paper"), ("Fill", w * value, "Primary")):
        k = key()
        step("node.create", {"type": "rectangle", "name": nm, "parent": ref(sl), "x": 0, "y": TOGGLE_H / 2 - 2,
                             "width": ww, "height": 4, "select": False,
                             "props": {"fill": {"$var": colour}, "cornerRadius": 2}}, k)
    k = key()
    step("node.create", {"type": "ellipse", "name": "Knob", "parent": ref(sl), "x": w * value - 8, "y": TOGGLE_H / 2 - 8,
                         "width": 16, "height": 16, "select": False,
                         "props": {"fill": {"$var": "Paper"}, "stroke": {"$var": "Primary"}, "strokeWeight": 2}}, k)


timer = group("Timer")
stepper(setting(timer, "Focus"), "25 min")
stepper(setting(timer, "Break"), "5 min")
stepper(setting(timer, "Reset when idle", "Paused or waiting this long goes back to focus"), "15 min")
sound = group("Sound")
toggle(setting(sound, "Sound at the end of a block"), True)
slider(setting(sound, "Volume"), 0.7)
win = group("Window")
toggle(setting(win, "Start with Linux"), False)
toggle(setting(win, "Hide in full screen", "The pill hides while a full-screen app is in front"), True)
rp = setting(win, "Pill position")
b = frame(rp, "Reset", "Radius/Full", height=28, layout="horizontal", crossAlign="center", padding=[0, 12, 0, 12],
          sizingH="hug", sizingV="fixed", stroke={"$var": "Primary deep"}, strokeWeight=1.5)
text(b, "Reset", "Caption", "Primary deep")

OUT.parent.mkdir(parents=True, exist_ok=True)
json.dump(s, open(OUT, "w"), indent=1)
print(f"{len(s)} steps → {OUT.relative_to(ROOT)}")
