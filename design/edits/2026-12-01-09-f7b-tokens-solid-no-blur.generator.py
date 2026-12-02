"""F7b: the design file matches tokens.json, panels are solid, nothing blurs (criteria 1-5).

1. Radius and spacing variables match tokens.json: Radius/S 6, Radius/M 10, Radius/L 16,
   new Radius/Window 12 (the main window and screen corners). Space/M 12, Space/L 16.
   The 19 window frames and the frost copy move from Radius/M to Radius/Window, so their corners
   stay at 12 when Radius/M drops to 10. Radius labels on the Sizes board follow the variables.
2. Panels are solid. "Panel frost" becomes opaque Surface (#D3CCC5FF). Every Surface panel on
   the Screens page (31 frames at 55 % opacity: task cards, task inputs, totals, settings cards,
   status chips) is set to 100 % opacity, bound to the same opaque Surface. The focused task
   input on screen 16 is a Paper frame at 55 %; it becomes solid Paper (F5: focused inputs are
   never glass).
3. Captions on panels use Text 2. The 33 Text 3 texts on Surface panels fail AA
   (3.5:1 on opaque Surface), so they move to Text 2 (4.7:1). They are the task meta lines,
   the card summaries, the inactive "/" tab separators and the input placeholders. Text 3 on
   Paper (hover and editing rows, 5.6:1) and on the window stays.
4. No blur. Every window frame (20) and pill body (12) loses its background blur and glass
   effect (FigCraft's glass effect is a frost blur too). Pill drop shadows stay. Window fills
   bind to "Window frost" (#EDE8E6FC) and pill bodies to "Glass frost" (#FFFFFFE6), both at
   100 % paint opacity, so the fill alpha lives in the variable.
5. Type board labels match `typography` in tokens.json: Display 32 / 36, Headline 24 / 28,
   Title 16 / 20, Subtitle 14 / 18, Body 13 / 18, Micro 11 / 14. Caption (12 / 16) is unchanged.
   The text styles already had these sizes (edit 07); only the labels were stale.

Ids come from an audit of the file as it was before this edit (2026-12-01).

Run from the repo root:

    python3 design/edits/2026-12-01-09-f7b-tokens-solid-no-blur.generator.py
"""
import json
import pathlib

ROOT = pathlib.Path(__file__).resolve().parents[2]
OUT = ROOT / "references" / "edits" / (pathlib.Path(__file__).stem.replace(".generator", "") + ".json")

# Screens page: 483 × 640 window frames (19 glass windows + "2 · Focus · Frost", already bound)
WINDOWS = [115, 482, 627, 772, 917, 1060, 1203, 1419, 1627, 1943, 2112, 2892, 2953, 3015,
           3077, 3210, 3337, 3470, 3558, 6064]
FROST_WINDOW = 6064
# Pill page: pill bodies with glass and a background blur (each keeps its drop shadow)
PILLS = [3767, 3797, 3815, 3849, 3884, 3915, 3934, 3970, 3989, 4026, 4057, 5990]
# Screens page: panels at 55 % opacity. 30 are Surface; 3240 is the focused Paper task input
PANELS = [386, 392, 592, 737, 882, 1027, 1170, 1323, 1361, 1539, 1577, 1747, 1785, 2058, 2061,
          2227, 2230, 2904, 2965, 3027, 3107, 3113, 3240, 3246, 3359, 3397, 3487, 3490, 3692,
          3723, 3738]
PAPER_INPUT = 3240
# Screens page: Text 3 captions on Surface panels (contrast 4.0:1 now, 3.5:1 once opaque)
CAPTIONS = [391, 397, 404, 430, 436, 1328, 1369, 1398, 1404, 1410, 1544, 1587, 1595, 1616, 1624,
            1752, 1793, 1799, 1805, 1811, 1817, 3112, 3118, 3251, 3258, 3264, 3287, 3293, 3364,
            3405, 3434, 3440, 3446]
# Sizes board: radius and space labels that quote a value
LABELS = {
    85: "S · 6",     # Radius/S
    88: "M · 10",    # Radius/M
    91: "L · 16",    # Radius/L
    104: "M · 12",   # Space/M
    107: "L · 16",   # Space/L
}
# Type board labels: the sample text keeps its style; the label quotes tokens.json
TYPE_LABELS = {
    58: "Display · Montserrat ExtraBold 32 / 36",
    61: "Headline · Montserrat ExtraBold 24 / 28",
    64: "Title · Nunito Sans Bold 16 / 20",
    67: "Subtitle · Nunito Sans SemiBold 14 / 18",
    70: "Body · Nunito Sans Regular 13 / 18",
    76: "Micro · Nunito Sans Regular 11 / 14",
}

s = []


def step(cmd, params, as_=None):
    e = {"command": cmd, "params": params}
    if as_:
        e["as"] = as_
    s.append(e)


# ------------------------------------------------------------ 1 · tokens: radius and space

step("variable.set", {"variable": "Radius/S", "value": 6})
step("variable.set", {"variable": "Radius/M", "value": 10})
step("variable.set", {"variable": "Radius/L", "value": 16})
step("variable.create", {"collection": "Sizes", "name": "Radius/Window", "type": "number", "value": 12,
                         "description": "Tokens radius.window (12px). Main window and screen corners."})
step("variable.bind", {"ids": WINDOWS, "field": "cornerRadius", "variable": "Radius/Window"})

step("variable.set", {"variable": "Space/M", "value": 12})
step("variable.set", {"variable": "Space/L", "value": 16})

# ------------------------------------------------------------ 2 · solid panels

# Panel frost = opaque Surface, as in tokens.json (#D3CCC5FF). Panels keep the Surface binding.
step("variable.set", {"variable": "Panel frost", "value": {"alpha": {"variable": "Surface", "opacity": 1}}})
for pid in PANELS:
    step("fill.set", {"ids": [pid], "index": 0, "opacity": 1})

# ------------------------------------------------------------ 3 · captions on panels use Text 2

step("variable.bind", {"ids": CAPTIONS, "field": "fill", "variable": "Text 2"})

# ------------------------------------------------------------ 4 · no blur; frost variables

for wid in WINDOWS:
    if wid != FROST_WINDOW:  # the frost copy already has no effects
        # Remove the glass effect (index 1) before the background blur (index 0)
        step("effect.remove", {"ids": [wid], "index": 1})
        step("effect.remove", {"ids": [wid], "index": 0})
    step("variable.bind", {"ids": [wid], "field": "fill", "variable": "Window frost"})
    step("fill.set", {"ids": [wid], "index": 0, "opacity": 1})

for pid in PILLS:
    step("effect.remove", {"ids": [pid], "index": 1})  # glass
    step("effect.remove", {"ids": [pid], "index": 0})  # background blur (the drop shadow stays)
    step("variable.bind", {"ids": [pid], "field": "fill", "variable": "Glass frost"})
    step("fill.set", {"ids": [pid], "index": 0, "opacity": 1})

# ------------------------------------------------------------ 5 · labels that quote tokens

for nid, text in {**LABELS, **TYPE_LABELS}.items():
    step("node.set", {"ids": [nid], "props": {"characters": text, "name": text}})

# Pill page, "How it behaves": the copy described a blurred body, which this release does not draw.
PILL_BLUR_NOTE = 4074
BLUR_NOTE = ("•  The body is Paper at 90 %, so the desktop shows faintly through. "
             "No blur in this release.")
step("node.set", {"ids": [PILL_BLUR_NOTE], "props": {"characters": BLUR_NOTE, "name": BLUR_NOTE}})

OUT.parent.mkdir(parents=True, exist_ok=True)
json.dump(s, open(OUT, "w"), indent=1)
print(f"{len(s)} steps → {OUT.relative_to(ROOT)}")
