"""Redraw the placeholder mascot as an outline tomato (R1, pass 3).

Pass 2 (2026-12-01-01-placeholder-art) drew a solid Primary body. This pass
replaces only the children of the same layers, keeping each layer where it is:

- `Placeholder mascot · <mood>` and `Placeholder mascot · half` (Screens, 12 frames: 9 moods, 3 halves);
- `Placeholder · <mood> · <n>-<pose>` (Motion, 20 poses).

The body is now a hand-drawn Primary ring (pen stroke 4.5 design units, about
4.5 px at a 260 px frame), with a thinner Primary-soft echo on the right half.
There is no fill, so the window's cream shows through. The leaves, faces, props
and pose transforms are unchanged: this file only overrides `body()` of the
placeholder figure and reuses every other helper from pass 2.

Never imports from design/illustrations or design/private. Drawing uses
design/tools/brush.py through the pass-2 module.

Writes references/edits/2026-12-01-11-mascot-outline.json. Preview, then apply:

    python3 design/tools/figcraft_apply.py --dry-run references/edits/2026-12-01-11-mascot-outline.json
    python3 design/tools/figcraft_apply.py references/edits/2026-12-01-11-mascot-outline.json
"""
import importlib.util
import json
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "design" / "tools"))

# Reuse the pass-2 helpers (Figure, mapping, find, layer_info, run, parse_xy, geometry).
_spec = importlib.util.spec_from_file_location(
    "placeholder_art", ROOT / "design" / "edits" / "2026-12-01-01-placeholder-art.generator.py")
old = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(old)

OUT = ROOT / "references" / "edits" / "2026-12-01-11-mascot-outline.json"

RING_WIDTH = 4.5    # Primary ring, design units (1 unit = 1 px at a 260 px frame)
ECHO_WIDTH = 2.6    # Primary soft echo, thinner than the ring
ECHO_DX = 4.0       # echo offset, down and to the right


class OutlineFigure(old.Figure):
    """The pass-2 figure with an outline body. Leaves, faces, props and poses are inherited."""

    def body(self):
        # Echo first, so the ring draws over it: a soft copy of the right half, offset down-right.
        echo = [(x + ECHO_DX, y + ECHO_DX) for x, y in (old.body_pt(a) for a in range(-90, 92, 6))]
        self.pen("Echo", old.SOFT, echo, ECHO_WIDTH, jitter=0.3)
        # Hand-drawn ring. No fill: the window's cream shows through.
        self.pen("Outline", old.PRIMARY, [old.body_pt(a) for a in range(-100, 262, 6)], RING_WIDTH, jitter=0.25)


def figure_shapes(mood, pose, kind, w, h):
    return OutlineFigure(mood, pose, old.mapping(kind, w, h)).shapes


def collect_jobs():
    """(page, layer info, mood, pose, kind) for every placeholder layer on Screens and Motion."""
    jobs = []
    for page, query in ((1, "Placeholder mascot ·"), (4, "Placeholder ·")):
        ids = old.find(page, query)
        for info in old.layer_info(ids, page):
            name = info["name"]
            if page == 1:
                mood = name.split("·")[-1].strip()
                if mood == "half":
                    jobs.append((page, info, "calm", "rest", "half"))
                else:
                    jobs.append((page, info, mood, "rest", "fit"))
                continue
            m = re.match(r"^Placeholder · (.+?) · \d-(.+)$", name)
            if m:
                # layer names write "tilt-l"; the pose table writes "tilt l"
                jobs.append((page, info, m.group(1), m.group(2).replace("-", " "), "fit"))
    return jobs


def main():
    jobs = collect_jobs()
    screens = [j for j in jobs if j[0] == 1]
    motion = [j for j in jobs if j[0] == 4]
    print(f"Screens: {len(screens)} frames; Motion: {len(motion)} poses")
    if len(screens) != 12 or len(motion) != 20:
        sys.exit(f"expected 12 Screens frames and 20 Motion poses, found {len(screens)} and {len(motion)}")

    s = []
    n = [0]
    current_page = None
    for page, info, mood, pose, kind in jobs:
        if mood not in old.POSES or pose not in old.POSES[mood]:
            sys.exit(f"no pose table entry for {info['name']!r}")
        if page != current_page:
            s.append({"command": "page.select", "params": {"index": page}})
            current_page = page
        # the frame stays; only its children are replaced
        child_ids = [c["id"] for c in info.get("children", [])]
        if child_ids:
            s.append({"command": "edit.delete", "params": {"ids": child_ids}})
        shapes = figure_shapes(mood, pose, kind, info["width"], info["height"])
        if kind == "half":
            right = max(x for sh in shapes for x, _ in old.parse_xy(sh["d"])) + old.HALF_FRAME_X
            if right >= old.HALF_MAX_RIGHT:
                sys.exit(f"half-face right edge {right:.1f} is not left of {old.HALF_MAX_RIGHT:.0f}")
            print(f"half-face right edge (window x): {right:.1f}")
        for shape in shapes:
            n[0] += 1
            k = f"k{n[0]}"
            xy = old.parse_xy(shape["d"])
            props = {"fill": {"$var": shape["colour"]}}
            if shape["opacity"] is not None:
                props["opacity"] = shape["opacity"]
            s.append({"command": "node.create", "as": k, "params": {
                "type": "vector", "name": shape["name"], "parent": info["id"], "path": shape["d"],
                "x": 0, "y": 0, "select": False, "props": props}})
            s.append({"command": "node.set", "params": {"ids": [{"$ref": k}], "props": {"absolute": True}}})
            s.append({"command": "node.set", "params": {"ids": [{"$ref": k}], "props": {
                "x": round(min(x for x, _ in xy), 2), "y": round(min(y for _, y in xy), 2)}}})

    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(json.dumps(s, indent=1))
    print(f"{len(jobs)} frames ({len(screens)} Screens, {len(motion)} Motion), {len(s)} steps -> {OUT.relative_to(ROOT)}")


if __name__ == "__main__":
    main()
