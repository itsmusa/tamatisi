#!/usr/bin/env python3
"""Bundle design/icons/*.svg into design/icons/sprite.svg as <symbol id="tm-NAME">.

Usage: python3 design/tools/build_sprite.py
"""
import pathlib
import re

ICONS = pathlib.Path(__file__).resolve().parent.parent / "icons"


def main() -> None:
    symbols = []
    for path in sorted(ICONS.glob("*.svg")):
        if path.name == "sprite.svg":
            continue
        src = path.read_text(encoding="utf-8")
        view_box = re.search(r'viewBox="([^"]+)"', src).group(1)
        inner = re.search(r"<svg[^>]*>(.*)</svg>", src, re.S).group(1).strip()
        symbols.append(f'<symbol id="tm-{path.stem}" viewBox="{view_box}">\n{inner}\n</symbol>')
    out = (
        '<svg xmlns="http://www.w3.org/2000/svg" style="display:none">\n'
        + "\n".join(symbols)
        + "\n</svg>\n"
    )
    (ICONS / "sprite.svg").write_text(out, encoding="utf-8")
    print(f"sprite.svg: {len(symbols)} symbols")


if __name__ == "__main__":
    main()
