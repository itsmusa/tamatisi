#!/usr/bin/env python3
"""Compare a FigCraft screen with the running app, side by side.

  python3 design/tools/compare_screen.py "15 · Home · No tasks" [--mode window|pill] [--settings key=value ...]

1. Exports the named frame from design/tamatisi.figcraft (Screens or Pill page)
   at 1x to references/compare/<slug>-design.png.
2. Builds and runs the app with isolated XDG folders (your real settings and
   data are never touched), captures its window, saves <slug>-app.png.
3. Writes <slug>-side.png (design | app) and <slug>-diff.png (bright = different).

The app is captured in its starting state. Use --settings to pick a state that
the settings file controls (for example mode=pill, sound=false). States that
need the timer running are reached with a debug build flag, e.g.
--app-args "--debug-state focus-running" (see T2).

Needs figcraft-cli, Pillow, xwininfo, and an X11/XWayland display. It only
reads the design file, so FigCraft may be open (unsaved changes are not seen).
"""
import argparse
import ctypes
import ctypes.util
import json
import os
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile
import time

from PIL import Image, ImageChops, ImageOps

ROOT = pathlib.Path(__file__).resolve().parents[2]
DESIGN = ROOT / "design" / "tamatisi.figcraft"
OUT = ROOT / "references" / "compare"


def figcraft(steps):
    with tempfile.NamedTemporaryFile("w", suffix=".json") as f:
        json.dump(steps, f)
        f.flush()
        r = subprocess.run(["figcraft-cli", "run", f.name, "--in", str(DESIGN)], capture_output=True, text=True)
    return [json.loads(line) for line in r.stdout.splitlines() if line.startswith("{")]


def export_frame(name, path):
    pages = figcraft([{"command": "page.list", "params": {}}])[0]["result"]
    for index, page in enumerate(pages):
        if page["name"] not in ("Screens", "Pill"):
            continue
        found = figcraft([{"command": "page.select", "params": {"index": index}},
                          {"command": "node.find", "params": {"name": name, "type": "frame", "limit": 50}}])
        ids = found[1]["result"]["ids"]
        details = figcraft([{"command": "page.select", "params": {"index": index}}] +
                           [{"command": "node.get", "params": {"id": i, "fields": ["name"]}} for i in ids])[1:]
        exact = [d["result"]["id"] for d in details if d["result"]["name"] == name]
        if exact:
            res = figcraft([{"command": "page.select", "params": {"index": index}},
                            {"command": "file.export",
                             "params": {"ids": [exact[0]], "format": "png", "scale": 1, "path": str(path)}}])
            if res[-1].get("ok"):
                return
    sys.exit(f"frame {name!r} not found on the Screens or Pill page")


class XImage(ctypes.Structure):
    _fields_ = [("width", ctypes.c_int), ("height", ctypes.c_int), ("xoffset", ctypes.c_int),
                ("format", ctypes.c_int), ("data", ctypes.POINTER(ctypes.c_char)),
                ("byte_order", ctypes.c_int), ("bitmap_unit", ctypes.c_int), ("bitmap_bit_order", ctypes.c_int),
                ("bitmap_pad", ctypes.c_int), ("depth", ctypes.c_int), ("bytes_per_line", ctypes.c_int),
                ("bits_per_pixel", ctypes.c_int), ("red_mask", ctypes.c_ulong), ("green_mask", ctypes.c_ulong),
                ("blue_mask", ctypes.c_ulong)]


def grab(window_id, path):
    x = ctypes.cdll.LoadLibrary(ctypes.util.find_library("X11"))
    x.XOpenDisplay.restype = ctypes.c_void_p
    x.XGetImage.restype = ctypes.POINTER(XImage)
    x.XGetImage.argtypes = [ctypes.c_void_p, ctypes.c_ulong, ctypes.c_int, ctypes.c_int, ctypes.c_uint,
                            ctypes.c_uint, ctypes.c_ulong, ctypes.c_int]
    dpy = x.XOpenDisplay(None)
    info = subprocess.run(["xwininfo", "-id", hex(window_id)], capture_output=True, text=True).stdout
    w = int(re.search(r"Width: (\d+)", info).group(1))
    h = int(re.search(r"Height: (\d+)", info).group(1))
    img = x.XGetImage(dpy, window_id, 0, 0, w, h, 0xFFFFFFFF, 2).contents
    raw = ctypes.string_at(img.data, img.bytes_per_line * h)
    Image.frombuffer("RGBA", (w, h), raw, "raw", "BGRA", img.bytes_per_line, 1).save(path)


def run_app(settings, size, path, app_args=()):
    subprocess.run(["cargo", "build", "--quiet"], cwd=ROOT, check=True)
    home = pathlib.Path(tempfile.mkdtemp(prefix="tamatisi-compare-"))
    cfg, data, run = home / "cfg", home / "data", home / "run"
    (cfg / "tamatisi").mkdir(parents=True)
    data.mkdir()
    run.mkdir(mode=0o700)
    (cfg / "tamatisi" / "settings.json").write_text(json.dumps(settings))
    env = dict(os.environ, XDG_CONFIG_HOME=str(cfg), XDG_DATA_HOME=str(data), XDG_RUNTIME_DIR=str(run))
    before = set(windows())
    proc = subprocess.Popen([str(ROOT / "target" / "debug" / "tamatisi"), *app_args], env=env,
                            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    try:
        for _ in range(40):
            time.sleep(0.25)
            new = [(wid, s) for wid, s in windows() if (wid, s) not in before and s == size]
            if new:
                time.sleep(4.0)  # let fades, layout and the glass backdrop settle
                grab(new[0][0], path)
                return
        sys.exit(f"no new {size[0]}x{size[1]} Tamatisi window appeared")
    finally:
        proc.terminate()
        proc.wait(timeout=5)
        shutil.rmtree(home, ignore_errors=True)


def windows():
    tree = subprocess.run(["xwininfo", "-root", "-tree"], capture_output=True, text=True).stdout
    out = []
    for line in tree.splitlines():
        if '"Tamatisi"' in line:
            wid = int(line.split()[0], 16)
            m = re.search(r"(\d+)x(\d+)\+", line)
            if m:
                out.append((wid, (int(m.group(1)), int(m.group(2)))))
    return out


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("frame")
    ap.add_argument("--mode", default="window")
    ap.add_argument("--settings", nargs="*", default=[])
    ap.add_argument("--app-args", default="", help='extra app arguments, e.g. "--debug-state focus-running"')
    args = ap.parse_args()
    if subprocess.run(["pgrep", "-x", "figcraft"], capture_output=True).returncode == 0:
        # Exporting only reads the saved file, so this is safe; unsaved changes
        # in the open app are simply not in the comparison.
        print("note: FigCraft is open; comparing against the last saved design file", file=sys.stderr)
    OUT.mkdir(parents=True, exist_ok=True)
    slug = re.sub(r"[^a-z0-9]+", "-", args.frame.lower()).strip("-")
    design_png, app_png = OUT / f"{slug}-design.png", OUT / f"{slug}-app.png"
    export_frame(args.frame, design_png)
    settings = {"mode": args.mode}
    for kv in args.settings:
        k, v = kv.split("=", 1)
        settings[k] = json.loads(v) if v in ("true", "false") or v.replace(".", "").isdigit() else v
    design = Image.open(design_png).convert("RGB")
    run_app(settings, design.size, app_png, args.app_args.split())
    app = Image.open(app_png).convert("RGB")
    side = Image.new("RGB", (design.width + app.width + 20, max(design.height, app.height)), "white")
    side.paste(design, (0, 0))
    side.paste(app, (design.width + 20, 0))
    side.save(OUT / f"{slug}-side.png")
    diff = ImageOps.autocontrast(ImageChops.difference(design, app.resize(design.size)).convert("L"))
    diff.save(OUT / f"{slug}-diff.png")
    print(f"{OUT.relative_to(ROOT)}/{slug}-side.png  (design | app)")
    print(f"{OUT.relative_to(ROOT)}/{slug}-diff.png  (bright = different)")


if __name__ == "__main__":
    main()
