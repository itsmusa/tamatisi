"""Restore the glassmorphism removed by F7b (2026-12-01-09), as in the original design.

The original values are read from design/private/tamatisi-full.figcraft (read only, never written):
- 19 screen windows: fill Bg at 80 % (#EDE8E6CC), background blur 40 and the glass effect.
- 30 grouped panels on the Screens page (task cards, inputs, chips, totals, settings cards):
  fill Surface at 55 % (#D3CCC58C), no effects.
- 12 pill bodies: fill Paper at 50 % (#FFFFFF80), background blur 12, glass effect and the
  drop shadow (the shadow stays on every pill). "Pill · Focus (right-click)" (5990) was drawn
  after the original and takes the same pill material.

Variables (Theme): Window glass = Bg at 80 %, Panel glass = Surface at 55 %, Pill glass =
Paper at 50 %, the same alpha pattern as the Frost variables. Window, panel and pill fills
are bound to them, with the paint at 100 %, so the alpha lives in the variable.

Kept from F7b: captions on panels use Text 2; the focused task input (screen 16, id 3240) stays
solid Paper (docs/decisions.md, 2026-11-30: focused inputs stay solid); the Frost examples,
Radius, Space and label changes. The Pill note "How it behaves" returns to the original copy
that describes the blurred body.

Run from the repo root (dry run first):

    python3 design/edits/2026-12-02-02-restore-glass.generator.py
"""
import json
import pathlib
import subprocess
import tempfile

ROOT = pathlib.Path(__file__).resolve().parents[2]
ORIGINAL = ROOT / "design" / "private" / "tamatisi-full.figcraft"  # read only
OUT = ROOT / "references" / "edits" / (pathlib.Path(__file__).stem.replace(".generator", "") + ".json")

SCREENS_PAGE, PILL_PAGE = 1, 3   # page order in both files: Icons, Screens, Foundations, Pill, …

WINDOWS = [115, 482, 627, 772, 917, 1060, 1203, 1419, 1627, 1943, 2112, 2892, 2953, 3015,
           3077, 3210, 3337, 3470, 3558]          # 19 screens; the Frost copy (6064) keeps its look
PILLS = [3767, 3797, 3815, 3849, 3884, 3915, 3934, 3970, 3989, 4026, 4057, 5990]
PANELS = [386, 392, 592, 737, 882, 1027, 1170, 1323, 1361, 1539, 1577, 1747, 1785, 2058, 2061,
          2227, 2230, 2904, 2965, 3027, 3107, 3113, 3246, 3359, 3397, 3487, 3490, 3692,
          3723, 3738]                              # 30 Surface panels at 55 % in the original
PILL_NOTE = 4074                                  # "How it behaves" copy on the Pill page
PILL_REF = 3767                                   # original pill, for the effect list


def read_original(page, ids, fields):
    """node.get on the original file, one result per id (read only)."""
    steps = [{"command": "page.select", "params": {"index": page}}]
    steps += [{"command": "node.get", "params": {"id": i, "fields": fields}} for i in ids]
    with tempfile.TemporaryDirectory() as d:
        q = pathlib.Path(d) / "read.json"
        q.write_text(json.dumps(steps))
        out = subprocess.run(["figcraft-cli", "run", str(q), "--in", str(ORIGINAL)],
                             capture_output=True, text=True, check=True).stdout
    res = []
    for line in out.splitlines()[1:]:
        r = json.loads(line)
        if not r.get("ok"):
            raise SystemExit(f"read failed: {json.dumps(r)[:300]}")
        res.append(r["result"])
    return res


def paint(res):
    fills = res.get("fills") or []
    assert len(fills) == 1 and fills[0]["type"] == "solid", res.get("name")
    return fills[0]


FIELDS = ["name", "fills", "effects", "characters"]
win = {r["id"]: r for r in read_original(SCREENS_PAGE, WINDOWS + PANELS, FIELDS)}
pills = {r["id"]: r for r in read_original(PILL_PAGE, PILLS[:-1] + [PILL_NOTE], FIELDS)}
pill_ref = pills[PILL_REF]

# Check the values the tokens describe before anything is written.
for i in WINDOWS:
    assert abs(paint(win[i])["opacity"] - 0.8) < 0.01, i
    kinds = [e["type"] for e in win[i]["effects"]]
    assert kinds == ["backgroundBlur", "glass"], (i, kinds)
    assert win[i]["effects"][0]["radius"] == 40, i
for i in PANELS:
    assert abs(paint(win[i])["opacity"] - 0.55) < 0.01, i
    assert not win[i].get("effects"), i
for i in PILLS[:-1]:
    assert abs(paint(pills[i])["opacity"] - 0.5) < 0.01, i
    assert [e["type"] for e in pills[i]["effects"]] == ["backgroundBlur", "glass", "dropShadow"], i
assert pill_ref["effects"][0]["radius"] == 12

WINDOW_FX = win[WINDOWS[0]]["effects"]           # backgroundBlur 40 + glass, as the original
PILL_FX = pill_ref["effects"]                    # backgroundBlur 12 + glass + drop shadow
PILL_NOTE_TEXT = pills[PILL_NOTE]["characters"]  # the original copy, restored verbatim
assert "frosted glass" in PILL_NOTE_TEXT, PILL_NOTE_TEXT

s = []


def step(cmd, params):
    s.append({"command": cmd, "params": params})


# ------------------------------------------------------------ 1 · glass variables (alpha over the base)

step("variable.create", {"collection": "Theme", "name": "Window glass", "type": "color",
                         "value": {"alpha": {"variable": "Bg", "opacity": 0.8}},
                         "description": "Tokens color.bg.window-glass (#EDE8E6CC): Bg at 80 %. Frosted window body."})
step("variable.create", {"collection": "Theme", "name": "Panel glass", "type": "color",
                         "value": {"alpha": {"variable": "Surface", "opacity": 0.55}},
                         "description": "Tokens color.bg.panel-glass (#D3CCC58C): Surface at 55 %. Grouped panels on the glass window."})
step("variable.create", {"collection": "Theme", "name": "Pill glass", "type": "color",
                         "value": {"alpha": {"variable": "Paper", "opacity": 0.5}},
                         "description": "Tokens color.bg.glass (#FFFFFF80): Paper at 50 %. The pill's frosted body."})

# ------------------------------------------------------------ 2 · windows: glass fill, blur and glass effect

step("variable.bind", {"ids": WINDOWS, "field": "fill", "variable": "Window glass"})
step("fill.set", {"ids": WINDOWS, "index": 0, "opacity": 1})
step("node.set", {"ids": WINDOWS, "props": {"effects": WINDOW_FX}})

# ------------------------------------------------------------ 3 · panels: glass fill, no effects

step("variable.bind", {"ids": PANELS, "field": "fill", "variable": "Panel glass"})
step("fill.set", {"ids": PANELS, "index": 0, "opacity": 1})

# ------------------------------------------------------------ 4 · pills: glass fill, blur, glass, shadow

step("variable.bind", {"ids": PILLS, "field": "fill", "variable": "Pill glass"})
step("fill.set", {"ids": PILLS, "index": 0, "opacity": 1})
step("node.set", {"ids": PILLS, "props": {"effects": PILL_FX}})

# ------------------------------------------------------------ 5 · the Pill note returns to the original copy

step("node.set", {"ids": [PILL_NOTE], "props": {"characters": PILL_NOTE_TEXT, "name": PILL_NOTE_TEXT}})

OUT.parent.mkdir(parents=True, exist_ok=True)
OUT.write_text(json.dumps(s, indent=1))
print(f"{len(s)} steps -> {OUT.relative_to(ROOT)}  "
      f"({len(WINDOWS)} windows, {len(PANELS)} panels, {len(PILLS)} pills)")
