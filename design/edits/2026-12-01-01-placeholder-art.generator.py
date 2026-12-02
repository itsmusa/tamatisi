"""Draw the R1 placeholder mascot and its Motion poses with hand-drawn shapes.

R1, pass 2. Pass 1 put placeholder layers in the tracked design file. This pass
replaces only their children and keeps each layer where it is (same frame,
parent, position and size):

- `Placeholder mascot · <mood>` (Screens, 5 moods, 260 x 281) and
  `Placeholder mascot · half` (Home, the calm figure at 1.35x, left third cropped);
- `Placeholder · <mood> · <n>-<pose>` (Motion, 20 poses, 112 x 121). Each pose
  applies the M2 transform (squash around the bottom centre, leaf tilt, blink,
  face offset), so the four poses of a mood look different.

The Plain dial and its Dial value text are not touched.

Never imports from design/illustrations or design/private. Every shape is drawn
with design/tools/brush.py. Figures are built in design units (260 x 281.08) and
mapped to each frame, so the same code draws the mascot, the half and the poses.

Writes references/edits/2026-12-01-01-placeholder-art.json. Preview, then apply:

    python3 design/tools/figcraft_apply.py --dry-run references/edits/2026-12-01-01-placeholder-art.json
    python3 design/tools/figcraft_apply.py references/edits/2026-12-01-01-placeholder-art.json
"""
import json
import math
import pathlib
import random
import re
import subprocess
import sys
import tempfile
import zlib

ROOT = pathlib.Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "design" / "tools"))
import brush  # noqa: E402

DESIGN = ROOT / "design" / "tamatisi.figcraft"
OUT = ROOT / "references" / "edits" / "2026-12-01-01-placeholder-art.json"

# ---------------------------------------------------------------- geometry (design units)

BOX_W, BOX_H = 260.0, 281.08           # the Screens mascot frame
CX, CY = 130.0, 170.0                  # body centre
RX, RY = 96.0, 88.0                    # body radii (about 192 x 176: the body is ~74% of the box)
BOTTOM = CY + RY                       # squash pivot: bottom centre
STEM = (130.0, 86.0)                   # where the calyx leaves join the body
EYE_R = 7.0
EYE_DX = 20.0                          # eyes sit ~10% of the body width from the centre
EYE_Y = 152.0
MOUTH_DX = 29.0                        # mouth ~30% of the body width across
MOUTH_Y = 182.0
# The half frame (563 wide, clipped) sits at x -325 in its Home window on screens 1, 15 and 16.
# Window coordinates are used for the half: the figure's right-most point (outline and echo
# included) must stay left of HALF_MAX_RIGHT, the content column's left edge, and about a third
# of the body must be cut off by the window's left edge.
HALF_FRAME_X = -325.0
HALF_SCALE = 1.35
HALF_CENTRE_WIN_X = 43.0              # body centre, window x
HALF_MAX_RIGHT = 188.0

INK, PRIMARY, SOFT = "Ink", "Primary", "Primary soft"

# M2 pose table (epic-M-mascot.md), one entry per pose on the Motion page.
POSES = {
    "calm": {
        "rest": {},
        "breathe": {"squash": -0.03, "leaves": 4},
        "blink": {"eye_open": 0.1},
        "settle": {"squash": 0.01, "leaves": -2},
    },
    "question": {
        "rest": {},
        "tilt l": {"leaves": -8, "face_dy": -2},
        "tilt r": {"leaves": 8},
        "pop": {"squash": -0.05},
    },
    "worried": {
        "rest": {},
        "cringe": {"squash": 0.06, "eye_open": 0.6},
        "shiver l": {"leaves": -6},
        "shiver r": {"leaves": 6},
    },
    "time-up": {
        "rest": {},
        "crouch": {"squash": 0.08},
        "jump": {"squash": -0.10, "face_dy": -6},
        "land": {"squash": 0.04},
    },
    "rest": {
        "rest": {},
        "inhale": {"squash": -0.04, "face_dy": -3},
        "hum": {"leaves": 5, "eye_open": 1.0},
        "settle": {"squash": 0.01, "leaves": -2},
    },
}


# ---------------------------------------------------------------- drawing

def body_pt(a_deg):
    """A point on the body outline, with a small wobble and a dimple at the stem."""
    a = math.radians(a_deg)
    wob = 1 + 0.018 * math.sin(3 * a + 0.7) + 0.012 * math.cos(2 * a)
    x = CX + RX * wob * math.cos(a)
    y = CY + RY * wob * math.sin(a)
    if math.sin(a) < 0:
        y += 7 * math.exp(-((x - CX) / 24) ** 2)
    return x, y


def ellipse_pts(cx, cy, rx, ry, n=16):
    return [(cx + rx * math.cos(2 * math.pi * k / n), cy + ry * math.sin(2 * math.pi * k / n)) for k in range(n)]


def arc_pts(cx, cy, r, a0, a1, step):
    n = max(2, int(abs(a1 - a0) / step))
    return [(cx + r * math.cos(math.radians(a0 + (a1 - a0) * k / n)),
             cy + r * math.sin(math.radians(a0 + (a1 - a0) * k / n))) for k in range(n + 1)]


def heart_pts(cx, cy, s):
    pts = []
    for k in range(24):
        t = 2 * math.pi * k / 24
        x = 16 * math.sin(t) ** 3
        y = 13 * math.cos(t) - 5 * math.cos(2 * t) - 2 * math.cos(3 * t) - math.cos(4 * t)
        pts.append((cx + s * x, cy - s * y))
    return pts


def parse_xy(d):
    return [(float(a), float(b)) for a, b in re.findall(r"(-?[\d.]+),(-?[\d.]+)", d)]


class Figure:
    """One mood at one pose, as vector shapes in frame coordinates.

    Each shape is a dict: name, d (SVG path), colour (a variable name), opacity.
    """

    def __init__(self, mood, pose, mapping):
        self.mood = mood
        self.k, self.ox, self.oy = mapping
        self.p = {"squash": 0.0, "leaves": 0.0, "eye_open": 1.0, "face_dy": 0.0}
        self.p.update(POSES[mood][pose])
        self.shapes = []
        self._seq = {}
        self.body()
        self.leaves()
        {"calm": self.calm_face, "question": self.question_face, "worried": self.worried_face,
         "time-up": self.time_up_face, "rest": self.rest_face}[mood]()
        self.extras()

    # -- helpers --------------------------------------------------------

    def rng(self, part):
        """Same jitter in every pose, so only the transform changes between poses."""
        n = self._seq.get(part, 0)
        self._seq[part] = n + 1
        return random.Random(zlib.crc32(f"{self.mood}/{part}/{n}".encode()))

    def place(self, x, y):
        """Design point -> frame point: squash/stretch about the bottom centre, then the frame mapping."""
        sq = self.p["squash"]
        X = CX + (x - CX) * (1 + 0.5 * sq)
        Y = BOTTOM + (y - BOTTOM) * (1 - sq)
        return self.ox + self.k * X, self.oy + self.k * Y

    def add(self, name, colour, d, opacity=None):
        self.shapes.append({"name": name, "d": d, "colour": colour, "opacity": opacity})

    def blob(self, name, colour, pts, jitter=0.15, opacity=None):
        fp = [self.place(x, y) for x, y in pts]
        self.add(name, colour, brush.blob(fp, self.rng(name), jitter=jitter * self.k), opacity)

    def pen(self, name, colour, pts, width, jitter=0.25, opacity=None):
        fp = [self.place(x, y) for x, y in pts]
        self.add(name, colour, brush.stroke_outline(fp, self.rng(name), width=width * self.k,
                                                    jitter=jitter * self.k), opacity)

    def dot(self, name, colour, cx, cy, r, opacity=None):
        self.blob(name, colour, ellipse_pts(cx, cy, r, r), jitter=0.1, opacity=opacity)

    def eye(self, ex, ey):
        """Dot eye, scaled vertically by eye_open (0.1 = a blink)."""
        self.blob("Eye", INK, ellipse_pts(ex, ey, EYE_R, EYE_R * self.p["eye_open"]), jitter=0.1)

    def face_dy(self):
        return self.p["face_dy"]

    # -- parts ----------------------------------------------------------

    def body(self):
        self.blob("Body", PRIMARY, [body_pt(360 * k / 40) for k in range(40)], jitter=0.2)
        # echo: a soft offset copy of the right half of the outline
        echo = [(x + 4, y + 4) for x, y in (body_pt(a) for a in range(-90, 92, 6))]
        self.pen("Echo", SOFT, echo, 2.6, jitter=0.3)
        self.pen("Outline", INK, [body_pt(a) for a in range(-100, 262, 6)], 4.0, jitter=0.25)

    def leaves(self):
        for base_angle in (200, -20):
            ang = math.radians(base_angle + self.p["leaves"])
            L, half = 46.0, 10.5
            top, bottom = [], []
            for i in range(11):
                t = i / 10
                w = half * math.sin(math.pi * t) ** 0.8
                top.append((t * L, -w))
                bottom.append((t * L, w))
            pts = []
            for x, y in top + bottom[::-1]:
                pts.append((STEM[0] + x * math.cos(ang) - y * math.sin(ang),
                            STEM[1] + x * math.sin(ang) + y * math.cos(ang)))
            self.blob("Leaf", INK, pts, jitter=0.15)

    def calm_face(self):
        dy = self.face_dy()
        for ex in (CX - EYE_DX, CX + EYE_DX):
            self.eye(ex, EYE_Y + dy)
        self.pen("Mouth", INK, [(CX - MOUTH_DX, MOUTH_Y + dy - 1), (CX - 15, MOUTH_Y + dy + 4),
                                (CX, MOUTH_Y + dy - 1), (CX + 15, MOUTH_Y + dy + 4),
                                (CX + MOUTH_DX, MOUTH_Y + dy - 1)], 4.0)

    def question_face(self):
        dy = self.face_dy()
        hook = arc_pts(CX, 144 + dy, 24, 190, 388, 22)
        stem = [(150, 158), (144, 167), (136, 173), (CX, 178)]
        self.pen("Question", INK, hook + [(x, y + dy) for x, y in stem], 7.5, jitter=0.35)
        self.dot("Question dot", INK, CX, 196 + dy, 6.8)

    def worried_face(self):
        dy = self.face_dy()
        self.pen("Brow", INK, [(96, 142 + dy), (107, 137 + dy), (118, 131 + dy)], 4.2, jitter=0.2)
        self.pen("Brow", INK, [(142, 131 + dy), (153, 137 + dy), (164, 142 + dy)], 4.2, jitter=0.2)
        for ex in (CX - EYE_DX, CX + EYE_DX):
            self.eye(ex, EYE_Y + dy)
        # small round mouth: an open ring
        self.pen("Mouth", INK, arc_pts(CX, 184 + dy, 6.2, -90, 250, 25), 3.4, jitter=0.15)
        # three short sweat strokes beside the head, upper right
        for a in (-60, -38, -16):
            r0, r1 = 112, 124
            p0 = (CX + r0 * math.cos(math.radians(a)), CY + 0.92 * r0 * math.sin(math.radians(a)))
            p1 = (CX + r1 * math.cos(math.radians(a)), CY + 0.92 * r1 * math.sin(math.radians(a)))
            self.pen("Sweat", INK, [p0, p1], 3.2, jitter=0.15)

    def time_up_face(self):
        dy = self.face_dy()
        for ex in (CX - EYE_DX, CX + EYE_DX):
            # arched, happy eyes: an upward arc
            self.pen("Eye", INK, arc_pts(ex, 158 + dy, 9, 210, 330, 15), 4.0, jitter=0.15)
        top = [(102, 178 + dy), (116, 181 + dy), (CX, 182 + dy), (144, 181 + dy), (158, 178 + dy)]
        bottom = [(CX + 28 * math.cos(math.radians(a)), 178 + dy + 21 * math.sin(math.radians(a)))
                  for a in range(0, 181, 15)]
        self.blob("Smile", INK, top + bottom[1:-1], jitter=0.12)

    def rest_face(self):
        dy = self.face_dy()
        for ex in (CX - EYE_DX, CX + EYE_DX):
            # closed eyes: downward arcs
            self.pen("Eye", INK, arc_pts(ex, 144 + dy, 10, 25, 155, 13), 4.0, jitter=0.15)
        self.pen("Mouth", INK, [(124, 180 + dy), (130, 183 + dy), (138, 179 + dy)], 3.4, jitter=0.12)

    def extras(self):
        """Props beside the head, drawn in Primary soft."""
        if self.mood == "time-up":
            self.blob("Heart", SOFT, heart_pts(40, 116, 0.7), jitter=0.05)
            self.blob("Heart", SOFT, heart_pts(238, 136, 0.7), jitter=0.05)
        if self.mood == "rest":
            for x, y in ((44, 112), (222, 92)):
                self.dot("Note head", SOFT, x, y, 6.2)
                self.pen("Note stem", SOFT, [(x + 5.5, y - 1), (x + 5.5, y - 24)], 2.8, jitter=0.1)
                self.blob("Note flag", SOFT, [(x + 5.5, y - 24), (x + 13, y - 20.5), (x + 15, y - 13),
                                              (x + 10, y - 16), (x + 5.5, y - 17)], jitter=0.1)


def mapping(kind, w, h):
    """(scale, x offset, y offset) from design units to a frame of w x h."""
    if kind == "half":
        k = HALF_SCALE
        centre_local = HALF_CENTRE_WIN_X - HALF_FRAME_X
        return k, centre_local - CX * k, h / 2 - CY * k
    k = min(w / BOX_W, h / BOX_H)
    return k, (w - BOX_W * k) / 2, (h - BOX_H * k) / 2


def figure_shapes(mood, pose, kind, w, h):
    return Figure(mood, pose, mapping(kind, w, h)).shapes


# ---------------------------------------------------------------- FigCraft steps

def run(steps):
    with tempfile.NamedTemporaryFile("w", suffix=".json") as q:
        json.dump(steps, q)
        q.flush()
        r = subprocess.run(["figcraft-cli", "run", q.name, "--in", str(DESIGN)], capture_output=True, text=True,
                           cwd=ROOT)
    lines = [json.loads(line) for line in r.stdout.splitlines() if line.startswith("{")]
    bad = [line for line in lines if not line.get("ok", True)]
    if bad or r.returncode:
        sys.exit(json.dumps(bad[0] if bad else r.stderr)[:1200])
    return lines


def find(page, name, limit=100):
    """Frame ids whose name contains `name` (node.find is a substring match)."""
    out = run([{"command": "page.select", "params": {"index": page}},
               {"command": "node.find", "params": {"name": name, "type": "frame", "limit": limit}}])
    return out[-1]["result"]["ids"]


def layer_info(ids, page):
    """name, size, children (with ids) and id of each layer."""
    steps = [{"command": "page.select", "params": {"index": page}}]
    steps += [{"command": "node.get", "params": {"id": i, "fields": ["name", "width", "height"]}} for i in ids]
    out = []
    for i, line in zip(ids, run(steps)[1:]):
        out.append(dict(line["result"], id=i))
    return out


def main():
    # (page index, frame id, name, width, height, children, mood, pose, kind)
    jobs = []
    for page, query in ((1, "Placeholder mascot ·"), (4, "Placeholder ·")):
        ids = find(page, query)
        for info in layer_info(ids, page):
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

    s = []
    n = [0]
    current_page = None
    for page, info, mood, pose, kind in jobs:
        if mood not in POSES or pose not in POSES[mood]:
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
            right = max(x for sh in shapes for x, _ in parse_xy(sh["d"])) + HALF_FRAME_X
            if right >= HALF_MAX_RIGHT:
                sys.exit(f"half-face right edge {right:.1f} is not left of {HALF_MAX_RIGHT:.0f}")
            print(f"half-face right edge (window x): {right:.1f}")
        for shape in shapes:
            n[0] += 1
            k = f"k{n[0]}"
            xy = parse_xy(shape["d"])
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
    print(f"{len(jobs)} frames, {len(s)} steps -> {OUT.relative_to(ROOT)}")


if __name__ == "__main__":
    main()
