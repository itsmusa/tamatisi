"""Add a Motion page: every mascot mood's four key poses, where it plays and what triggers it.

Pose SVGs come from design/illustrations/mascot/animations/ (git-ignored; the calm
set is made by design/tools/mascot_motion.py). The script stops if they are missing.

Run from the repo root:

    python3 design/edits/2026-11-30-16-motion-page.generator.py
"""
raise SystemExit("historical: imports third-party-derived art; do not re-run")
import json
import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
ANIM = ROOT / "design" / "illustrations" / "mascot" / "animations"
OUT = ROOT / "references" / "edits" / (pathlib.Path(__file__).stem.replace(".generator", "") + ".json")
POSE_W = 112

MOODS = [
    ("Calm", "calm", "2 · Focus, 13 · Stop?, 14 · Sound off",
     "Plays once when a focus block starts or resumes: breathe in, blink, settle."),
    ("Question", "question", "3 · Paused",
     "Plays once when the timer is paused: tilts left and right, then pops back."),
    ("Worried", "worried", "4 · Almost done",
     "Plays once as the last minute begins: cringes, shivers, then holds still."),
    ("Time up", "time-up", "5 · Time up",
     "Plays once at the end of a focus block, with the pill's flash: crouch, jump, land."),
    ("Rest", "rest", "6 · Break, 12 · Break paused",
     "Plays once when a break starts: breathes in, hums a note, settles."),
]

for _, folder, *_ in MOODS:
    if len(sorted((ANIM / folder).glob("[1-4]-*.svg"))) != 4:
        sys.exit(f"missing poses in {ANIM / folder} (design/illustrations is git-ignored and local only; "
                 "run design/tools/mascot_motion.py for the calm set)")

s = []
n = [0]


def step(cmd, params, as_=None):
    e = {"command": cmd, "params": params}
    if as_:
        e["as"] = as_
    s.append(e)


def ref(k):
    return {"$ref": k}


def key(p="k"):
    n[0] += 1
    return f"{p}{n[0]}"


def frame(parent, name, radius_var=None, **props):
    k = key()
    p = {"type": "frame", "name": name, "select": False}
    if parent is not None:
        p["parent"] = ref(parent)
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


step("page.add", {"name": "Motion"})
text(None, "Motion", "Title", "#FFFFFF", x=80, y=56)
text(None, "Each mood has four key poses, tweened over 2 s (50 ms frames, smoothstep). Every animation plays "
     "once on its trigger and then holds pose 1; nothing loops. With reduced motion, show pose 1 only.",
     "Micro", "#D3CCC5", x=80, y=86, width=980)

board = frame(None, "Moods", "Radius/L", x=80, y=130, width=1000, layout="vertical", gap=24, padding=40,
              sizingH="fixed", sizingV="hug", fill={"$var": "Bg"})
for title, folder, screens, trigger in MOODS:
    row = frame(board, f"Mood · {title}", layout="horizontal", gap=24, crossAlign="center", sizingH="fill",
                sizingV="hug")
    lab = frame(row, "Label", width=320, layout="vertical", gap=4, sizingH="fixed", sizingV="hug")
    text(lab, title, "Subtitle", "Ink")
    text(lab, trigger, "Caption", "Text 2", sizingH="fill")
    text(lab, f"Screens: {screens}", "Micro", "Text 3", sizingH="fill")
    poses = frame(row, "Poses", "Radius/M", layout="horizontal", gap=8, padding=12, sizingH="hug",
                  sizingV="hug", fill={"$var": "Paper"})
    for svg in sorted((ANIM / folder).glob("[1-4]-*.svg")):
        cell = frame(poses, svg.stem, width=POSE_W, layout="vertical", gap=4, crossAlign="center",
                     sizingH="fixed", sizingV="hug")
        m = key("m")
        step("file.import", {"path": str(svg.relative_to(ROOT)), "x": 0, "y": 0}, m)
        step("node.set", {"ids": [ref(m)], "props": {"name": f"{folder} · {svg.stem}", "fills": []}})
        step("transform.scale", {"ids": [ref(m)], "factor": POSE_W / 740})
        step("node.reparent", {"ids": [ref(m)], "parent": ref(cell), "index": 0})
        num, label = svg.stem.split("-", 1)
        text(cell, f"{num} · {label.replace('-', ' ')}", "Micro", "Text 2")

OUT.parent.mkdir(parents=True, exist_ok=True)
json.dump(s, open(OUT, "w"), indent=1)
print(f"{len(s)} steps → {OUT.relative_to(ROOT)}")
