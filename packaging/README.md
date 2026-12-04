# Packaging

- `tamatisi.desktop` — menu entry (`Exec=tamatisi`, `Icon=tamatisi`).
- `io.github.itsmusa.Tamatisi.metainfo.xml` — AppStream data. The component and
  developer IDs are provisional; the maintainer must confirm the
  `itsmusa.github.io` domain. The desktop file keeps its name, linked by
  `<launchable>`.
- `icons/hicolor/` — app icon in the Icon Theme layout:
  `scalable/apps/tamatisi.svg` plus PNGs at 48, 128 and 256 px.
- `render-icons.py` — rebuilds the PNGs from the scalable SVG.

The icon copies `design/icons/tomato-filled.svg` (the Brand page tomato) with
`currentColor` resolved to Ink `#2E3B43`; nothing is redrawn. Rebuild with
`python3 packaging/render-icons.py`; validate the desktop entry and metainfo
with `desktop-file-validate` and `appstreamcli validate --no-net`.
