"""Add the timer-running states of the Home screen: focus, paused, almost done, time up, break.

Each state copies '1 · Home', drops the dial and task list, and lets the mascot
take over: status chip, mascot, countdown (or headline), current task, controls.
Run from the repo root:

    python3 design/edits/2026-11-30-08-home-states.generator.py

It writes the matching .json. The mascot SVGs come from design/illustrations/
(git-ignored); the script stops if they are missing.
"""
raise SystemExit("historical: imports third-party-derived art; do not re-run")
import json
import pathlib
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parents[2]
DESIGN = ROOT / "design" / "tamatisi.figcraft"
OUT = ROOT / "references" / "edits" / (pathlib.Path(__file__).stem.replace(".generator", "") + ".json")
MASCOTS = ROOT / "design" / "illustrations" / "mascot"

HOME, LABEL, META, MASCOT_OLD, CONTENT_OLD = 115, 113, 114, 116, 384
SCREEN_W, STEP_X = 483, 563
MASCOT_W = 260

STATES = [
    # name, meta, mascot, chip, big text, big style, line, main button
    ("2 · Focus", "Timer running", "calm", "Focus · 1 of 4", "24:59", "Display",
     "Design the Tamatisi screens", "Pause"),
    ("3 · Paused", "Timer paused; the mascot wonders where you went", "question", "Paused", "13:14", "Display",
     "Design the Tamatisi screens", "Play"),
    ("4 · Almost done", "Last 3 minutes of a focus block", "worried", "Focus · almost done", "03:00", "Display",
     "Design the Tamatisi screens", "Pause"),
    ("5 · Time up", "Focus block finished; play starts the break", "time-up", "Focus done", "Time up!", "Headline",
     "Take a 5 min break", "Play"),
    ("6 · Break", "Short break running", "rest", "Short break · 5 min", "04:12", "Display",
     "Stretch, drink some water", "Pause"),
]

for _, _, m, *_ in STATES:
    if not (MASCOTS / f"{m}.svg").exists():
        sys.exit(f"missing {MASCOTS / m}.svg (design/illustrations is git-ignored and local only)")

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


def frame(parent, name, **props):
    k = key()
    p = {"type": "frame", "name": name, "parent": ref(parent), "select": False}
    for dim in ("x", "y", "width", "height"):
        if dim in props:
            p[dim] = props.pop(dim)
    props.setdefault("fills", [])
    p["props"] = props
    step("node.create", p, k)
    return k


def text(parent, chars, style, colour, **props):
    k = key()
    step("node.create", {"type": "text", "name": chars, "text": chars, "parent": ref(parent), "select": False,
                         "props": props}, k)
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
        step("node.set", {"ids": ref(f, "ids"), "props": {"fill": {"$var": colour}}})
    return k


def round_button(parent, name, size, filled, glyph, glyph_size, colour=None):
    props = dict(width=size, height=size, layout="horizontal", mainAlign="center", crossAlign="center",
                 sizingH="fixed", sizingV="fixed", cornerRadius=999)
    if filled:
        props["fill"] = {"$var": "Primary"}
    else:
        props.update(stroke={"$var": "Primary"}, strokeWeight=1.5)
    k = frame(parent, name, **props)
    step("variable.bind", {"ids": [ref(k)], "field": "cornerRadius", "variable": "Radius/Full"})
    icon(k, glyph, glyph_size, colour)


step("page.select", {"index": 1})

for i, (name, meta, mascot, chip, big, big_style, line, main) in enumerate(STATES, start=1):
    dx = STEP_X * i
    # screen label and meta
    lab = key("lab")
    step("edit.duplicate", {"ids": [LABEL, META], "dx": dx, "dy": 0}, lab)
    step("node.set", {"ids": [ref(lab, "ids/0")], "props": {"characters": name}})
    step("node.set", {"ids": [ref(lab, "ids/1")], "props": {"characters": f"Desktop app · 483 × 803 · {meta}"}})

    # screen: copy Home, keep window, hill and nav
    scr = key("scr")
    step("edit.duplicate", {"ids": [HOME], "dx": dx, "dy": 0, "map": True}, scr)
    step("node.set", {"ids": [ref(scr, "ids/0")], "props": {"name": name}})
    step("edit.delete", {"ids": [ref(scr, f"map/{MASCOT_OLD}"), ref(scr, f"map/{CONTENT_OLD}")]})

    col = key("col")
    step("node.create", {"type": "frame", "name": "Content", "parent": ref(scr, "ids/0"), "x": 0, "y": 130,
                         "width": SCREEN_W, "select": False,
                         "props": {"fills": [], "layout": "vertical", "gap": 16, "crossAlign": "center",
                                   "sizingH": "fixed", "sizingV": "hug"}}, col)

    # status chip
    c = frame(col, "Status chip", layout="horizontal", padding=[4, 12, 4, 12], crossAlign="center",
              sizingH="hug", sizingV="hug", fill={"$var": "Surface"}, cornerRadius=999)
    step("variable.bind", {"ids": [ref(c)], "field": "cornerRadius", "variable": "Radius/Full"})
    text(c, chip, "Caption", "Text 2")

    # mascot
    m = key("m")
    step("file.import", {"path": f"design/illustrations/mascot/{mascot}.svg", "x": 0, "y": 0}, m)
    step("node.set", {"ids": [ref(m)], "props": {"name": f"Mascot · {mascot}", "fills": []}})
    step("transform.scale", {"ids": [ref(m)], "factor": MASCOT_W / 740})
    step("node.reparent", {"ids": [ref(m)], "parent": ref(col)})

    # countdown or headline, then the current task
    text(col, big, big_style, "Ink", textAlign="center")
    t = frame(col, "Current task", layout="horizontal", gap=8, crossAlign="center", sizingH="hug", sizingV="hug")
    if mascot not in ("time-up", "rest"):
        icon(t, "Task", 16)
    text(t, line, "Body", "Text 2")

    # controls
    ctr = frame(col, "Controls", layout="horizontal", gap=28, crossAlign="center", sizingH="hug", sizingV="hug",
                paddingTop=8)
    round_button(ctr, "Music", 44, False, "Music", 24)
    round_button(ctr, "Pause" if main == "Pause" else "Start", 64, True, main, 28, "On primary")
    round_button(ctr, "Stop", 44, False, "Close", 24)

OUT.parent.mkdir(parents=True, exist_ok=True)
json.dump(s, open(OUT, "w"), indent=1)
print(f"{len(s)} steps → {OUT.relative_to(ROOT)}")
