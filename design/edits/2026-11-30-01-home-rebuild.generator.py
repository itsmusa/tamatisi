"""Rebuild the right-hand column of the '1 · Home' screen with auto layout and icon components."""
import json, subprocess, sys

SRC, OUT = sys.argv[1], sys.argv[2]
SCREEN = 115
OLD = list(range(133, 167)) + [181, 182, 186, 187, 188, 189, 193, 201, 202]

# component ids by name
open("/tmp/fc/cl.json","w").write('[{"command":"component.list","params":{}}]')
r = subprocess.run(["figcraft-cli", "run", "/tmp/fc/cl.json", "--in", SRC],
                   capture_output=True, text=True)
COMP = {c["name"]: c["id"] for c in json.loads(r.stdout.splitlines()[0])["result"]}

s = []
n = [0]
def step(cmd, params, as_=None):
    e = {"command": cmd, "params": params}
    if as_: e["as"] = as_
    s.append(e)
ref = lambda k: {"$ref": k}
def key():
    n[0] += 1
    return f"k{n[0]}"

def frame(parent, name, as_=None, **props):
    k = as_ or key()
    p = {"type": "frame", "name": name, "parent": parent if isinstance(parent, (int, dict)) else ref(parent), "select": False}
    for dim in ("x", "y", "width", "height"):
        if dim in props: p[dim] = props.pop(dim)
    props.setdefault("fills", [])
    p["props"] = props
    step("node.create", p, k)
    return k

def text(parent, chars, style, colour, as_=None, **props):
    k = as_ or key()
    step("node.create", {"type": "text", "name": chars, "text": chars, "parent": ref(parent), "select": False, "props": props}, k)
    step("style.apply", {"ids": [ref(k)], "style": style})
    step("node.set", {"ids": [ref(k)], "props": {"fill": {"$var": colour}}})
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
        step("node.set", {"ids": {"$ref": f, "field": "ids"}, "props": {"fill": {"$var": colour}}})
    return k

def bind_radius(k, var):
    step("variable.bind", {"ids": [ref(k)], "field": "cornerRadius", "variable": var})

# 1. contrast fixes from design/tokens.json
for var, val in (("Primary", "#C7462D"), ("Text 2", "#4E565A"), ("Text 3", "#656869"), ("On primary", "#FFFFFF")):
    step("variable.set", {"variable": var, "value": val})

# 2. clear the old column, nudge the mascot left to free width
step("page.select", {"index": 1})
step("edit.delete", {"ids": OLD})
step("node.set", {"ids": [116], "props": {"x": -325}})

# 3. content column
col = frame(SCREEN, "Content", "col", x=200, y=28, width=259, layout="vertical", gap=20, crossAlign="center",
            sizingH="fixed", sizingV="hug")

# timer dial: keep the art and its labels together
timer = frame("col", "Timer dial", "timer", width=174, height=162)
step("node.reparent", {"ids": [167, 178, 179], "parent": ref("timer")})
step("node.set", {"ids": [167], "props": {"x": 0, "y": 0}})
step("node.set", {"ids": [178], "props": {"x": 12, "y": 42}})
step("node.set", {"ids": [179], "props": {"x": 12, "y": 58}})

# task input
inp = frame("col", "Task input", "inp", height=40, layout="horizontal", gap=8, padding=[0, 16, 0, 16],
            crossAlign="center", sizingH="fill", sizingV="fixed", fill={"$var": "Surface"}, cornerRadius=999)
bind_radius("inp", "Radius/Full")
icon("inp", "Edit", 16, "Text 2")
text("inp", "What do you want to do?", "Body", "Text 3", sizingH="fill")

# task card
card = frame("col", "Task card", "card", layout="vertical", gap=4, padding=12, sizingH="fill", sizingV="hug",
             fill={"$var": "Surface"}, cornerRadius=24, clip=True)
bind_radius("card", "Radius/L")
tabs = frame("card", "Tabs", "tabs", layout="horizontal", gap=8, padding=[4, 8, 8, 8], crossAlign="min",
             sizingH="hug", sizingV="hug")
active = frame("tabs", "Tab · To-do (active)", "tab_on", layout="vertical", gap=4, sizingH="hug", sizingV="hug")
text("tab_on", "To-do", "Caption", "Primary deep")
step("node.create", {"type": "rectangle", "name": "Underline", "parent": ref("tab_on"), "height": 2, "select": False,
                     "props": {"fill": {"$var": "Primary deep"}, "cornerRadius": 1, "sizingH": "fill"}})
text("tabs", "/", "Caption", "Text 3")
text("tabs", "Completed", "Caption", "Text 2")

TASKS = [
    ("Slice the timer layout", "Today · 1h 30m"),
    ("Design the Tamatisi screens", "Today · 2h"),
    ("Write the settings page", "Today · 1h"),
    ("Evening run", "Today · 45m"),
    ("Read for 30 minutes", "Today · 30m"),
]
HOVER = 1
for i, (title, meta) in enumerate(TASKS):
    hover = i == HOVER
    row = frame("card", f"Task {i + 1}" + (" (hover)" if hover else ""), f"row{i}", layout="horizontal", gap=8,
                padding=8, crossAlign="center", sizingH="fill", sizingV="hug", cornerRadius=12,
                **({"fill": {"$var": "Paper"}} if hover else {}))
    bind_radius(f"row{i}", "Radius/M")
    icon(f"row{i}", "Task", 16)
    tc = frame(f"row{i}", "Text", f"tc{i}", layout="vertical", gap=2, sizingH="fill", sizingV="hug")
    text(f"tc{i}", title, "Caption", "Ink", sizingH="fill")
    text(f"tc{i}", meta, "Micro", "Text 3", sizingH="fill")
    if hover:
        acts = frame(f"row{i}", "Actions", f"acts{i}", layout="horizontal", gap=6, crossAlign="center",
                     sizingH="hug", sizingV="hug")
        icon(f"acts{i}", "Edit", 16, "Text 2")
        icon(f"acts{i}", "Delete", 16, "Text 2")
        ro = frame(f"acts{i}", "Reorder", f"ro{i}", layout="vertical", gap=0, sizingH="hug", sizingV="hug")
        icon(f"ro{i}", "Chevron up", 16, "Text 2")
        icon(f"ro{i}", "Chevron down", 16, "Text 2")

# controls
ctr = frame("col", "Controls", "ctr", layout="horizontal", gap=28, crossAlign="center", sizingH="hug", sizingV="hug")
def round_button(name, size, filled, glyph, glyph_size, colour=None):
    props = dict(width=size, height=size, layout="horizontal", mainAlign="center", crossAlign="center",
                 sizingH="fixed", sizingV="fixed", cornerRadius=999)
    if filled:
        props["fill"] = {"$var": "Primary"}
    else:
        props.update(stroke={"$var": "Primary"}, strokeWeight=1.5)
    k = frame("ctr", name, None, **props)
    bind_radius(k, "Radius/Full")
    icon(k, glyph, glyph_size, colour)
round_button("Music", 44, False, "Music", 24)
round_button("Start", 64, True, "Play", 28, "On primary")
round_button("Stop", 44, False, "Close", 24)

# nav, centred in the window over the hill
nav = frame(SCREEN, "Nav", "nav", x=182, y=762, layout="horizontal", gap=56, crossAlign="center",
            sizingH="hug", sizingV="hug")
icon("nav", "Tomato filled", 32)
icon("nav", "Chart", 32)

json.dump(s, open("/tmp/fc/home.json", "w"))
res = subprocess.run(["figcraft-cli", "run", "/tmp/fc/home.json", "--in", SRC, "--out", OUT], capture_output=True, text=True)
bad = [l for l in res.stdout.splitlines() if '"ok":false' in l]
print("\n".join(bad)[:3000] or f"{len(s)} steps ok", res.stderr[-1500:])
