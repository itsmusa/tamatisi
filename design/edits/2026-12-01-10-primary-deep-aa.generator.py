"""Darken the "Primary deep" variable to #8C3F32 so small accent text passes AA on Surface panels.

Run from the repo root:  python3 design/edits/2026-12-01-10-primary-deep-aa.generator.py
then apply references/edits/2026-12-01-10-primary-deep-aa.json with design/tools/figcraft_apply.py.
"""
import json
import pathlib

ROOT = pathlib.Path(__file__).resolve().parents[2]
OUT = ROOT / "references" / "edits" / (pathlib.Path(__file__).stem.replace(".generator", "") + ".json")
OUT.parent.mkdir(parents=True, exist_ok=True)
json.dump([{"command": "variable.set", "params": {"variable": "Primary deep", "value": "#8C3F32"}}], open(OUT, "w"), indent=1)
print(OUT.relative_to(ROOT))
