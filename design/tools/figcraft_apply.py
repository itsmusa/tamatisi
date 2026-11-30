#!/usr/bin/env python3
"""Apply a FigCraft edit script to design/tamatisi.figcraft safely.

An edit script is a JSON array of figcraft-cli commands
({"command": ..., "params": ..., "as"?: ...}), run as one undo step.

  python3 design/tools/figcraft_apply.py design/edits/<file>.json   apply it
  python3 design/tools/figcraft_apply.py --dry-run <file>.json      apply to a copy, render, don't swap
  python3 design/tools/figcraft_apply.py --render                   only render every page

Steps: refuse if the FigCraft app is running (it may hold unsaved changes),
apply the script to a temporary copy, render every page to
references/previews/, back the current file up to references/backups/, then
swap the new file in. The design file is never written while FigCraft is open.

Needs figcraft-cli on PATH. Run from anywhere; paths resolve from the repo root.
"""
import datetime
import hashlib
import json
import pathlib
import shutil
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parents[2]
DESIGN_FILE = ROOT / "design" / "tamatisi.figcraft"
PREVIEWS = ROOT / "references" / "previews"
BACKUPS = ROOT / "references" / "backups"


def figcraft_running() -> bool:
    return subprocess.run(["pgrep", "-x", "figcraft"], capture_output=True).returncode == 0


def digest(path: pathlib.Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def pages(path: pathlib.Path) -> list[str]:
    out = subprocess.run(["figcraft-cli", "info", str(path)], capture_output=True, text=True, check=True).stdout
    return [line.split('"')[1] for line in out.splitlines() if line.startswith("page ")]


def render_all(path: pathlib.Path, label: str) -> list[pathlib.Path]:
    PREVIEWS.mkdir(parents=True, exist_ok=True)
    written = []
    for page in pages(path):
        out = PREVIEWS / f"{label}-{page.lower().replace(' ', '-')}.png"
        subprocess.run(["figcraft-cli", "render", str(path), "--page", page, "-o", str(out)],
                       capture_output=True, check=True)
        written.append(out)
    return written


def main(argv: list[str]) -> int:
    dry = "--dry-run" in argv
    args = [a for a in argv if not a.startswith("--")]

    if "--render" in argv:
        for p in render_all(DESIGN_FILE, "current"):
            print(p.relative_to(ROOT))
        return 0
    if len(args) != 1:
        print(__doc__)
        return 2

    script = pathlib.Path(args[0]).resolve()
    json.loads(script.read_text(encoding="utf-8"))  # fail early on bad JSON

    if not dry and figcraft_running():
        print("FigCraft is running. Close it (or save and close) and run this again.", file=sys.stderr)
        return 3

    before = digest(DESIGN_FILE)
    with tempfile.TemporaryDirectory() as tmp:
        out = pathlib.Path(tmp) / "result.figcraft"
        res = subprocess.run(["figcraft-cli", "run", str(script), "--in", str(DESIGN_FILE), "--out", str(out)],
                             capture_output=True, text=True, cwd=ROOT)
        failed = [line for line in res.stdout.splitlines() if '"ok":false' in line]
        if res.returncode or failed:
            print("\n".join(failed) or res.stderr, file=sys.stderr)
            print("Nothing was changed.", file=sys.stderr)
            return 1

        for p in render_all(out, script.stem):
            print("preview", p.relative_to(ROOT))
        if dry:
            print("Dry run: design file not changed.")
            return 0

        if figcraft_running() or digest(DESIGN_FILE) != before:
            print("The design file changed or FigCraft opened while applying. Nothing was swapped in.",
                  file=sys.stderr)
            return 3

        BACKUPS.mkdir(parents=True, exist_ok=True)
        stamp = datetime.datetime.now().strftime("%Y%m%d-%H%M%S")
        backup = BACKUPS / f"tamatisi.{stamp}.before-{script.stem}.figcraft"
        shutil.copy2(DESIGN_FILE, backup)
        shutil.copy2(out, DESIGN_FILE)
        print("backup ", backup.relative_to(ROOT))
        print("applied", script.relative_to(ROOT) if script.is_relative_to(ROOT) else script)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
