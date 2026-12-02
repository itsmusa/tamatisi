"""Add the mini pill: a small always-on-top capsule that shows the time while
the main window is closed (picture-in-picture).

- Icons page: new `Icon/Expand` and `Icon/Mini` components (from design/icons/).
- Screens page: a Mini button in the top-right corner of every screen.
- New "Pill" page: the pill in each state, the pill on a desktop, and how it behaves.

Run from the repo root:

    python3 design/edits/2026-11-30-10-pill.generator.py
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
TOKENS = json.loads((ROOT / "design" / "tokens.json").read_text())

INK = "#2E3B43"
PILL_H = int(TOKENS["size"]["pill"]["height"]["$value"].rstrip("px"))
RING = int(TOKENS["size"]["pill"]["ring"]["$value"].rstrip("px"))
SH = TOKENS["shadow"]["raised"]["$value"]
SHADOW = [{"type": "dropShadow", "color": SH["color"], "offset": [int(SH["offsetX"][:-2]), int(SH["offsetY"][:-2])],
           "radius": int(SH["blur"][:-2]), "spread": int(SH["spread"][:-2]), "visible": True}]
RING_INNER = (RING - 6) / RING  # 3 px ring

with tempfile.NamedTemporaryFile("w", suffix=".json") as q:
    q.write('[{"command":"component.list","params":{}}]')
    q.flush()
    r = subprocess.run(["figcraft-cli", "run", q.name, "--in", str(DESIGN)], capture_output=True, text=True)
COMP = {c["name"]: c["id"] for c in json.loads(r.stdout.splitlines()[0])["result"]}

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


def frame(parent, name, radius_var=None, **props):
    k = key()
    p = {"type": "frame", "name": name, "select": False}
    if parent is not None:
        p["parent"] = parent if isinstance(parent, (dict, int)) else ref(parent)
    for dim in ("x", "y", "width", "height"):
        if dim in props:
            p[dim] = props.pop(dim)
    props.setdefault("fills", [])
    props.setdefault("clip", False)  # let shadows show
    p["props"] = props
    step("node.create", p, k)
    if radius_var:
        step("variable.bind", {"ids": [ref(k)], "field": "cornerRadius", "variable": radius_var})
    return k


def text(parent, chars, style, colour, **props):
    k = key()
    p = {"type": "text", "name": chars, "text": chars, "select": False}
    if parent is not None:
        p["parent"] = ref(parent)
    for dim in ("x", "y", "width"):
        if dim in props:
            p[dim] = props.pop(dim)
    step("node.create", p, k)
    step("style.apply", {"ids": [ref(k)], "style": style})
    props["fill"] = colour if colour.startswith("#") else {"$var": colour}
    step("node.set", {"ids": [ref(k)], "props": props})
    return k


def icon(parent, name, size=24, colour=None, x=None, y=None):
    k = key()
    comp = ref(NEW[name]) if name in NEW else COMP[f"Icon/{name}"]
    step("instance.create", {"component": comp, "parent": ref(parent) if isinstance(parent, str) else parent}, k)
    props = {"name": name}
    if x is not None:
        props.update(x=x, y=y)
    step("node.set", {"ids": [ref(k)], "props": props})
    if size != 24:
        step("transform.scale", {"ids": [ref(k)], "factor": size / 24})
    if colour:
        f = key()
        step("node.find", {"root": ref(k), "type": "vector"}, f)
        step("node.set", {"ids": ref(f, "ids"), "props": {"fill": {"$var": colour}}})
    return k


# ---------------------------------------------------------------- 1. icon components

NEW = {}
step("page.select", {"index": 0})  # Icons
step("node.find", {"name": "Set", "type": "frame"}, "set")
for stem, label in (("expand", "Expand"), ("mini", "Mini")):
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


def button(parent, name, kind, glyph, size=32):
    """kind: filled (Primary), outline (Primary ring) or ghost (no fill)."""
    props = dict(width=size, height=size, layout="horizontal", mainAlign="center", crossAlign="center",
                 sizingH="fixed", sizingV="fixed", cornerRadius=999)
    if kind == "filled":
        props["fill"] = {"$var": "Primary"}
    elif kind == "outline":
        props.update(stroke={"$var": "Primary"}, strokeWeight=1.5)
    b = frame(parent, name, "Radius/Full", **props)
    icon(b, glyph, 18 if kind != "ghost" else 20,
         "On primary" if kind == "filled" else ("Text 2" if kind == "ghost" else None))
    return b


# ---------------------------------------------------------------- 2. Mini button on every screen

step("page.select", {"index": 1})
SCREENS = ["1 · Home", "2 · Focus", "3 · Paused", "4 · Almost done", "5 · Time up", "6 · Break", "7 · Tasks",
           "8 · Tasks · Completed", "9 · Tasks · Pick a day", "10 · Stats · Today", "11 · Stats · This week"]
for name in SCREENS:
    f = key("scr")
    step("node.find", {"name": name, "type": "frame", "limit": 1}, f)
    b = frame(ref(f, "ids/0"), "Mini (shrink to pill)", "Radius/S", x=483 - 12 - 32, y=12, width=32, height=32,
              layout="horizontal", mainAlign="center", crossAlign="center", sizingH="fixed", sizingV="fixed")
    icon(b, "Mini", 20)  # keep its red capsule

# ---------------------------------------------------------------- 3. Pill page

step("page.add", {"name": "Pill"})


def ring(parent, progress, colour, glyph, glyph_colour=None):
    rg = frame(parent, "Progress ring", width=RING, height=RING, sizingH="fixed", sizingV="fixed")
    for name, sweep, fill in (("Track", 360, "Surface"), ("Progress", 360 * progress, colour)):
        if sweep <= 0:
            continue
        k = key()
        step("node.create", {"type": "ellipse", "name": name, "parent": ref(rg), "x": 0, "y": 0, "width": RING,
                             "height": RING, "select": False,
                             "props": {"fill": {"$var": fill}, "arcStart": -90, "arcSweep": sweep,
                                       "arcInner": RING_INNER}}, k)
    g = (RING - 20) / 2
    icon(rg, glyph, 20, glyph_colour, x=g, y=g)


def pill(parent, st):
    p = frame(parent, f"Pill · {st['name']}", "Radius/Full", height=PILL_H, layout="horizontal", gap=10,
              padding=[0, 12, 0, 8], crossAlign="center", sizingH="hug", sizingV="fixed", fill={"$var": "Paper"},
              stroke={"$var": "Surface"}, strokeWeight=1, strokeAlign="inside", effects=SHADOW)
    ring(p, st["progress"], st["ring"], st.get("glyph", "Tomato filled"))
    col = frame(p, "Text", layout="vertical", gap=0, sizingH="hug", sizingV="hug")
    text(col, st["big"], "Headline", st.get("big_colour", "Ink"))
    text(col, st["small"], "Micro", "Text 3")
    if st.get("buttons"):
        ctr = frame(p, "Controls", layout="horizontal", gap=4, crossAlign="center", sizingH="hug", sizingV="hug",
                    paddingLeft=4)
        for b in st["buttons"]:
            if b == "Start break":
                tb = frame(ctr, "Start break", "Radius/Full", height=32, layout="horizontal", crossAlign="center",
                           padding=[0, 14, 0, 14], sizingH="hug", sizingV="fixed", fill={"$var": "Primary"})
                text(tb, "Start break", "Caption", "On primary")
            else:
                kind, glyph = b
                button(ctr, glyph, kind, glyph)
    return p


STATES = [
    dict(name="Ready", note="Before a block. Play starts it", progress=0, ring="Primary", big="25:00",
         small="Ready to focus", buttons=[("filled", "Play"), ("ghost", "Expand")]),
    dict(name="Focus", note="Running. Only the time and the task", progress=0.3, ring="Primary", big="17:24",
         small="Design the screens"),
    dict(name="Focus · hover", note="Pointer over the pill: controls slide in", progress=0.3, ring="Primary",
         big="17:24", small="Design the screens",
         buttons=[("filled", "Pause"), ("outline", "Close"), ("ghost", "Expand")]),
    dict(name="Paused", note="Stays open so you can resume in one click", progress=0.47, ring="Text inactive",
         big="13:14", big_colour="Text 3", small="Paused", buttons=[("filled", "Play"), ("ghost", "Expand")]),
    dict(name="Almost done", note="Last 3 minutes: the time turns red", progress=0.88, ring="Primary",
         big="03:00", big_colour="Primary deep", small="Almost done"),
    dict(name="Time up", note="The pill flashes once and waits", progress=1, ring="Primary", big="Time up!",
         small="25 min of focus", buttons=["Start break", ("ghost", "Expand")]),
    dict(name="Break", note="Softer ring, outline tomato", progress=0.16, ring="Primary soft", glyph="Tomato",
         big="04:12", small="Short break"),
]

text(None, "Pill", "Title", "#FFFFFF", x=80, y=56)
text(None, "Mini window that floats above other apps while Tamatisi is shrunk. Height "
     f"{PILL_H}, fully rounded, Paper with a Surface edge and the raised shadow.", "Micro", "#D3CCC5", x=80, y=86)

board = frame(None, "States", "Radius/L", x=80, y=130, width=760, layout="vertical", gap=28, padding=40,
              sizingH="fixed", sizingV="hug", fill={"$var": "Bg"})
for st in STATES:
    row = frame(board, f"Row · {st['name']}", layout="horizontal", gap=24, crossAlign="center", sizingH="fill",
                sizingV="hug")
    lab = frame(row, "Label", width=220, layout="vertical", gap=2, sizingH="fixed", sizingV="hug")
    text(lab, st["name"], "Subtitle", "Ink")
    text(lab, st["note"], "Micro", "Text 3", sizingH="fill")
    pill(row, st)

# the pill on a desktop
desk = frame(None, "On the desktop", "Radius/L", x=920, y=130, width=720, height=440, clip=True,
             fill={"$var": "Surface sand"})
win = frame(desk, "Another app", "Radius/M", x=40, y=112, width=420, height=290, fill={"$var": "Paper"},
            effects=SHADOW, layout="vertical", gap=12, padding=24, sizingH="fixed", sizingV="fixed")
for w in (160, 372, 330, 350, 220):
    k = key()
    step("node.create", {"type": "rectangle", "name": "Line", "parent": ref(win), "width": w, "height": 10,
                         "select": False, "props": {"fill": {"$var": "Bg"}, "cornerRadius": 5}}, k)
p = pill(desk, STATES[1])
step("node.set", {"ids": [ref(p)], "props": {"x": 720 - 24 - 200, "y": 24}})
text(desk, "Drag it anywhere; it remembers the spot", "Micro", "Text 2", x=720 - 24 - 220, y=24 + PILL_H + 12,
     width=220, textAlign="right")

# behaviour
notes = frame(None, "Behaviour", "Radius/L", x=920, y=610, width=720, layout="vertical", gap=10, padding=32,
              sizingH="fixed", sizingV="hug", fill={"$var": "Paper"})
text(notes, "How it behaves", "Subtitle", "Ink")
for line in (
    "Mini (top-right of every screen) shrinks Tamatisi to the pill. Expand, or a double-click, opens the window again.",
    "The pill stays above other windows and hides while a full-screen app covers it.",
    "Hover shows the controls; they slide away shortly after the pointer leaves.",
    "The ring fills as the block runs. Breaks use a softer ring and the outline tomato.",
    "Drag to move. The position is saved and kept on screen when monitors change.",
):
    text(notes, "•  " + line, "Body", "Text 2", sizingH="fill")

OUT.parent.mkdir(parents=True, exist_ok=True)
json.dump(s, open(OUT, "w"), indent=1)
print(f"{len(s)} steps → {OUT.relative_to(ROOT)}")
