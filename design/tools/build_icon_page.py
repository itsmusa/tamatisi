#!/usr/bin/env python3
"""Add an "Icons" page to the Tamatisi FigCraft file, laid out like FigCraft's
"Icon set starter" template: Anatomy (24 px grid with keylines), Icons
(one component per glyph) and Sizes (instances at 16, 24, 32 and 48 px).

Usage:
  python3 design/tools/build_icon_page.py IN.figcraft OUT.figcraft

Needs figcraft-cli. Reads glyphs from design/icons/*.svg.
"""
import json
import pathlib
import re
import subprocess
import sys
import tempfile

DESIGN = pathlib.Path(__file__).resolve().parent.parent
ICONS = DESIGN / "icons"
INK = "#2E3B43"

# (file stem, label) in display order
GLYPHS = [
    ("play", "Play"),
    ("pause", "Pause"),
    ("close", "Close"),
    ("music", "Music"),
    ("music-muted", "Music muted"),
    ("chart", "Chart"),
    ("chart-active", "Chart active"),
    ("tomato", "Tomato"),
    ("tomato-filled", "Tomato filled"),
    ("task", "Task"),
    ("task-done", "Task done"),
    ("edit", "Edit"),
    ("delete", "Delete"),
    ("chevron-up", "Chevron up"),
    ("chevron-down", "Chevron down"),
    ("chevron-left", "Chevron left"),
    ("chevron-right", "Chevron right"),
    ("caret-down", "Caret down"),
    ("grip", "Grip"),
    ("calendar", "Calendar"),
    ("expand", "Expand"),
    ("mini", "Mini"),
    ("skip", "Skip"),
    ("settings", "Settings"),
]
ANATOMY_GLYPH = "tomato"
SIZES_GLYPH = "tomato"
SCALE = 20  # anatomy: 1 grid unit = 20 px, so 24 units = 480


def prepare_svgs(tmp: pathlib.Path) -> None:
    """FigCraft has no currentColor: bake the ink colour in and drop <title>."""
    for stem, _ in GLYPHS:
        src = (ICONS / f"{stem}.svg").read_text(encoding="utf-8")
        src = src.replace("currentColor", INK)
        src = re.sub(r"<title>.*?</title>\s*", "", src)
        (tmp / f"{stem}.svg").write_text(src, encoding="utf-8")
    big = (tmp / f"{ANATOMY_GLYPH}.svg").read_text(encoding="utf-8")
    big = big.replace('width="24" height="24"', f'width="{24 * SCALE}" height="{24 * SCALE}"', 1)
    (tmp / "anatomy.svg").write_text(big, encoding="utf-8")


def card(name, x=None, y=None, width=None):
    props = {
        "fill": {"$var": "Paper"},
        "cornerRadius": 24,
        "layout": "vertical",
        "gap": 24,
        "padding": 32,
        "sizingH": "fixed",
        "sizingV": "hug",
        "clip": True,
    }
    node = {"type": "frame", "name": name, "width": width, "props": props}
    if x is not None:
        node.update(x=x, y=y)
    return node


def build_script(tmp: pathlib.Path) -> list:
    s = []

    def step(command, params, as_=None):
        entry = {"command": command, "params": params}
        if as_:
            entry["as"] = as_
        s.append(entry)

    ref = lambda name: {"$ref": name}

    def heading(parent, key, title, subtitle):
        step("node.create", {"type": "frame", "name": "Heading", "parent": ref(parent), "select": False,
                             "props": {"layout": "vertical", "gap": 2, "sizingH": "fill", "sizingV": "hug",
                                       "fills": []}}, f"{key}-head")
        step("node.create", {"type": "text", "name": title, "text": title, "parent": ref(f"{key}-head"),
                             "select": False, "props": {"sizingH": "fill"}}, f"{key}-title")
        step("style.apply", {"ids": [ref(f"{key}-title")], "style": "Title"})
        step("node.set", {"ids": [ref(f"{key}-title")], "props": {"fill": {"$var": "Ink"}}})
        step("node.create", {"type": "text", "name": subtitle, "text": subtitle, "parent": ref(f"{key}-head"),
                             "select": False, "props": {"sizingH": "fill"}}, f"{key}-sub")
        step("style.apply", {"ids": [ref(f"{key}-sub")], "style": "Body"})
        step("node.set", {"ids": [ref(f"{key}-sub")], "props": {"fill": {"$var": "Text 2"}}})

    def label(parent, key, text):
        step("node.create", {"type": "text", "name": text, "text": text, "parent": ref(parent),
                             "select": False}, key)
        step("style.apply", {"ids": [ref(key)], "style": "Caption"})
        step("node.set", {"ids": [ref(key)], "props": {"fill": {"$var": "Text 2"}}})

    # Page
    step("page.add", {"name": "Icons"}, "page")
    step("page.select", {"id": ref("page")})

    # ---- Anatomy card --------------------------------------------------
    step("node.create", {**card("Anatomy", 40, 40, 544), "select": False}, "anatomy")
    heading("anatomy", "an", "Anatomy",
            "24 px grid · 2 px margin · circle and square keylines · ~2 px hand-drawn line")
    g = 24 * SCALE
    units = " ".join([f"M0 {i * SCALE} H{g}" for i in range(1, 24)] +
                     [f"M{i * SCALE} 0 V{g}" for i in range(1, 24)])
    step("node.create", {"type": "frame", "name": "Grid", "parent": ref("anatomy"), "width": g, "height": g,
                         "select": False, "props": {"fill": {"$var": "Bg"}, "clip": True},
                         "children": [
                             {"type": "vector", "name": "Units", "path": units, "x": 0, "y": 0,
                              "props": {"fill": "none", "stroke": {"$var": "Surface"}, "strokeWeight": 1}},
                             {"type": "rectangle", "name": "Margin", "x": 2 * SCALE, "y": 2 * SCALE,
                              "width": 20 * SCALE, "height": 20 * SCALE,
                              "props": {"fill": "none", "stroke": {"$var": "Primary"}, "strokeWeight": 1,
                                        "dashes": [6, 4]}},
                             {"type": "ellipse", "name": "Circle keyline", "x": 2 * SCALE, "y": 2 * SCALE,
                              "width": 20 * SCALE, "height": 20 * SCALE,
                              "props": {"fill": "none", "stroke": {"$var": "Primary"}, "strokeWeight": 1,
                                        "dashes": [6, 4]}},
                             {"type": "rectangle", "name": "Square keyline", "x": 3 * SCALE, "y": 3 * SCALE,
                              "width": 18 * SCALE, "height": 18 * SCALE,
                              "props": {"fill": "none", "stroke": {"$var": "Primary"}, "strokeWeight": 1,
                                        "dashes": [6, 4], "cornerRadius": 2 * SCALE}},
                         ]}, "grid")
    step("file.import", {"path": str(tmp / "anatomy.svg"), "x": 0, "y": 0}, "big")
    step("node.set", {"ids": [ref("big")], "props": {"name": ANATOMY_GLYPH.capitalize(), "fills": []}})
    step("node.reparent", {"ids": [ref("big")], "parent": ref("grid")})
    step("node.set", {"ids": [ref("big")], "props": {"x": 0, "y": 0}})

    # ---- Library column ------------------------------------------------
    step("node.create", {"type": "frame", "name": "Library", "x": 624, "y": 40, "select": False,
                         "props": {"layout": "vertical", "gap": 32, "sizingH": "hug", "sizingV": "hug",
                                   "fills": []}}, "library")

    # Icons card
    step("node.create", {**card("Icons", width=680), "parent": ref("library"), "select": False}, "icons")
    heading("icons", "ic", "Icons",
            "Components on a 24 px grid. Ink follows the text colour; red is the accent")
    step("node.create", {"type": "frame", "name": "Set", "parent": ref("icons"), "select": False,
                         "props": {"layout": "horizontal", "wrap": True, "gap": 16, "crossGap": 24,
                                   "sizingH": "fill", "sizingV": "hug", "fills": []}}, "set")
    for stem, text in GLYPHS:
        key = stem.replace("-", "_")
        step("node.create", {"type": "frame", "name": text, "parent": ref("set"), "width": 88, "select": False,
                             "props": {"layout": "vertical", "gap": 10, "crossAlign": "center",
                                       "sizingH": "fixed", "sizingV": "hug", "fills": []}}, f"cell_{key}")
        label(f"cell_{key}", f"lbl_{key}", text)
        step("file.import", {"path": str(tmp / f"{stem}.svg"), "x": 0, "y": 0}, f"imp_{key}")
        step("node.set", {"ids": [ref(f"imp_{key}")], "props": {"name": f"Icon/{text}", "fills": []}})
        step("component.create", {"ids": [ref(f"imp_{key}")]}, f"cmp_{key}")
        step("node.reparent", {"ids": [ref(f"cmp_{key}")], "parent": ref(f"cell_{key}"), "index": 0})

    # Sizes card
    step("node.create", {**card("Sizes", width=680), "parent": ref("library"), "select": False}, "sizes")
    heading("sizes", "sz", "Sizes", "Instances at 16, 24, 32 and 48 px")
    step("node.create", {"type": "frame", "name": "Row", "parent": ref("sizes"), "select": False,
                         "props": {"layout": "horizontal", "gap": 40, "crossAlign": "max",
                                   "sizingH": "hug", "sizingV": "hug", "fills": []}}, "row")
    sizes_key = SIZES_GLYPH.replace("-", "_")
    for px in (16, 24, 32, 48):
        step("node.create", {"type": "frame", "name": f"{px} px", "parent": ref("row"), "select": False,
                             "props": {"layout": "vertical", "gap": 10, "crossAlign": "center",
                                       "sizingH": "hug", "sizingV": "hug", "fills": []}}, f"szc{px}")
        label(f"szc{px}", f"szl{px}", str(px))
        step("instance.create", {"component": ref(f"cmp_{sizes_key}"), "parent": ref(f"szc{px}")}, f"inst{px}")
        if px != 24:
            step("transform.scale", {"ids": [ref(f"inst{px}")], "factor": px / 24})
        step("node.reparent", {"ids": [ref(f"inst{px}")], "parent": ref(f"szc{px}"), "index": 0})

    return s


def main() -> None:
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    src, out = sys.argv[1], sys.argv[2]
    with tempfile.TemporaryDirectory() as d:
        tmp = pathlib.Path(d)
        prepare_svgs(tmp)
        script = tmp / "script.json"
        script.write_text(json.dumps(build_script(tmp)), encoding="utf-8")
        res = subprocess.run(["figcraft-cli", "run", str(script), "--in", src, "--out", out],
                             capture_output=True, text=True)
        failed = [l for l in res.stdout.splitlines() if '"ok":false' in l]
        print("\n".join(failed) or f"{len(res.stdout.splitlines()) - 1} steps ok")
        if res.returncode:
            sys.exit(res.stderr or res.stdout[-2000:])
        print(res.stderr.strip() or res.stdout.splitlines()[-1])


if __name__ == "__main__":
    main()
