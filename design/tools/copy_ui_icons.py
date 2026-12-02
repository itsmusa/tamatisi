#!/usr/bin/env python3
"""Copy design/icons/*.svg into assets/icons/ui/, removing stale files there."""
import pathlib
import shutil

ROOT = pathlib.Path(__file__).resolve().parent.parent.parent
SRC = ROOT / "design" / "icons"
DST = ROOT / "assets" / "icons" / "ui"
DST.mkdir(parents=True, exist_ok=True)

names = {p.name for p in SRC.glob("*.svg")}
for p in DST.glob("*.svg"):
    if p.name not in names:
        p.unlink()
for p in SRC.glob("*.svg"):
    shutil.copy2(p, DST / p.name)
print(f"copied {len(names)} icons to {DST}")
