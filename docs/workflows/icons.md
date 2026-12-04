# Making icons

All icons live in `design/icons/` as 24 × 24 SVGs and are generated. Don't
edit them by hand.

## Rules

- 24 px canvas, glyph centred, 2 px safe padding.
- Line weight about 2 px (solid glyphs exempt).
- Ink parts use `currentColor` (class `tm-ink`); red parts use `#C7462D`
  (class `tm-accent`); white on red uses class `tm-on-accent`.
- Hand-drawn look: slight wobble in width and position, rounded blobby ends.

## Add or change an icon

1. Add or edit its entry in `ICONS` in `design/tools/brush.py`. Each part is a
   centreline on the 24 grid: `line` (open stroke), `loop` (pen circle), `dot`,
   or `fill` (solid shape), coloured `ink`, `accent` or `paper`.
2. Rebuild:
   ```bash
   bun run icons
   ```
   This runs `normalise_traces.py` (skipped if `design/traces/` is missing),
   `brush.py`.
3. Review at 96 px and 24 px:
   ```bash
   python3 design/tools/svgtools.py sheet references/previews/icons.png 96 EDE8E6 design/icons/*.svg
   python3 design/tools/svgtools.py thick design/icons/<name>.svg
   ```
   `thick` reads about 1.6 for a true 2 px line.
4. Add it to the FigCraft Icons page with an edit script (see
   [figcraft-edit.md](figcraft-edit.md)): import the SVG with `currentColor`
   replaced by `#2E3B43`, `component.create`, then put it in the `Set` frame
   with a label. Also add it to `GLYPHS` in `design/tools/build_icon_page.py`.
5. Add a row for it to the icon table in `design/README.md`.

## Traced icons

Nine icons (play, pause, close, music, music muted, chart, chart active,
tomato, tomato filled) are cleaned up from hand traces in `design/traces/`,
which is committed (the maintainer's original art). `normalise_traces.py` fits
each one to the grid and evens out its line weight.
