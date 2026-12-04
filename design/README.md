# Tamatisi design system

Light theme for a small desktop timer window. Not a mobile layout.

## Folder

| Path | What it holds |
|---|---|
| `tamatisi.figcraft` | FigCraft file: Foundations, Screens and Icons pages |
| `tokens.json` | Design tokens, the source of truth for colours, type and sizes |
| `icons/` | Final 24 px icons |
| `traces/` | Original traced icons that `normalise_traces.py` reads |
| `illustrations/` | Mascot moods with animation key poses, and the timer dial (the key poses are design material; the app draws the stills only) |
| `tools/mascot_motion.py` | Makes the calm mascot's key poses and preview GIF (design material; not used by the app) |
| `tools/render_brand.py` | Renders the FigCraft Brand page to `docs/brand/banner.png` and `palette.png` |
| `tools/` | Scripts that build the icons and the FigCraft Icons page |

Reference material (mock-ups, the workflows PDF, the inspiration board) and
backups live in `/references/`, which git ignores. `private/` is a local backup
of the design file and is also ignored. In contrast, `traces/` and
`illustrations/` hold the maintainer's original art and are **committed**: the
2026-12-02 decision in [`docs/decisions.md`](../docs/decisions.md) reversed the
earlier "stay local" rule. Only `references/` and `design/private/` stay out of
git. The architecture of the app itself is described in
[`docs/architecture.md`](../docs/architecture.md).

The tools need Python 3, Pillow, librsvg's Python bindings (PyGObject) and
`figcraft-cli`:

| Script | Does |
|---|---|
| `normalise_traces.py` | `traces/*.svg` to grid-aligned `icons/*.svg` |
| `brush.py` | Draws the newer hand-drawn icons into `icons/` |
| `build_icon_page.py` | Adds the Icons page to a FigCraft file |
| `svgtools.py` | Shared helpers, plus `sheet` (contact sheet) and `thick` (line weight) commands |

The source of truth is [`tokens.json`](tokens.json) (W3C Design Tokens format).
UI code should use the **semantic** tokens (`color.text.primary`,
`color.accent.default`, …), never the `primitive.*` values directly.

## Colour

| Token | Value | Use | Contrast |
|---|---|---|---|
| `bg.window` | `#EDE8E6` | Window fill | — |
| `bg.paper` | `#FFFFFF` | Cards, inputs, popovers | — |
| `bg.sand` | `#E4D9C5` | Bands, selected rows | — |
| `bg.surface` | `#D3CCC5` | Grouped panels | Only primary/secondary text on it |
| `bg.panel-solid` | `#DFD9D4` | Flat panels (Surface 55 % over Bg) | Only primary/secondary text on it |
| `text.primary` | `#2E3B43` | Digits, titles, body | 9.5 on window |
| `text.secondary` | `#4E565A` | Labels | 4.7 on surface |
| `text.tertiary` | `#656869` | Captions, metadata | 4.6 on window |
| `text.disabled` | `#929598` | Disabled only | exempt |
| `text.accent` | `#8C3F32` | Small red text | 6.0 on window |
| `text.on-accent` | `#FFFFFF` | Text on red fills | 4.8 on accent |
| `accent.default` | `#C7462D` | Primary button, active icon, progress | 4.0 on window (icons, large text) |
| `accent.hover` | `#8C3F32` | Pressed / hover | — |
| `accent.soft` | `#DA8371` | Decoration, tracks, focus halo | never text |

Rule: **red is for fills, icons and large text.** Small red text uses
`text.accent`.

The rendered [`docs/brand/palette.png`](../docs/brand/palette.png) still shows
the old Tomato deep `#954436`; regenerate it from the FigCraft Brand page when
the image is next rebuilt.

### Changes from the original 15 swatches

| Original | Now | Why |
|---|---|---|
| Primary `#CF492F` | `#C7462D` | White on it passes AA (4.5 → 4.8). Visually the same |
| On primary `#E1D5BB` | `#FFFFFF` | Cream on red was 3.1:1 |
| Text 2 `#555D62` | `#4E565A` | Failed on Surface (4.2) |
| Text 3 `#7E8283` | `#656869` | Failed on Bg (3.2) |
| Ink strong `#3C474C` | dropped | Lighter than Ink, so the name was backwards; no distinct role |
| Accent `#D0705C` | merged into `accent.soft` | Near-duplicate of Primary soft |
| Chart fill `#8D9194` | merged into `slate-400` | Near-duplicate of Text inactive |

## Type

Montserrat ExtraBold for the countdown and headlines, Nunito Sans for the rest.
Sizes are scaled down from the mobile mock-ups to fit a small window.

| Style | Font | Size / line | Mobile was |
|---|---|---|---|
| display | Montserrat 800 | 32 / 36 | 56 / 56 |
| headline | Montserrat 800 | 24 / 28 | 48 / 52 |
| title | Nunito Sans 700 | 16 / 20 | 24 / 30 |
| subtitle | Nunito Sans 600 | 14 / 18 | 16 / 22 |
| body | Nunito Sans 400 | 13 / 18 | 14 / 20 |
| caption | Nunito Sans 500 | 12 / 16 | 12 / 16 |
| micro | Nunito Sans 400 | 11 / 14 | 10 / 14 |
| dial | Montserrat ExtraBold | 24 / 28 | — (new) |

**Countdown digits must not shift.** Montserrat's default digits are
proportional, and egui cannot switch on the `tnum` OpenType feature. Lay out
each digit in a fixed-width slot (the widest digit's advance) instead.

All three families are SIL OFL and live in `assets/fonts/` with their
licenses: Montserrat ExtraBold, and Nunito Sans Regular, Medium,
SemiBold and Bold.

## Space and radius

4 px base. Space: 4, 8, 12, 16, 24, 32. Radius: 6 (chips), 10 (buttons,
inputs), 16 (cards), full (pill, round buttons). The mobile values (radius
8/12/24, space up to 40) were too large for a small window.

## Motion

A `motion` group in `tokens.json` (`$type: duration`, values in ms) holds the
app's timings: micro 120, controls 160, state 180, dot-pulse 180, width 300,
breath 400, reveal 420, flash 600, armed 2000, hover-hold 100, double-click 400.
`theme.rs` exposes them as seconds (`theme::motion::*`).

## Window

483 × 640 (`size.window`). A top bar holds the timer and stats tabs on the
left and Settings and Mini on the right; content starts 56 px down.

## Elevation and pill

One shadow, `shadow.raised`: Ink at 15 %, 0 / 8 offset, 24 blur. Use it only for
things that float: the mini pill, popovers and tooltips.

The mini pill is 56 px high (`size.pill.height`) with a hand-drawn Ink outline
and a frosted-glass body (`color.bg.glass`, `glass.blur`, `glass.effect`). Its
progress ring is 40 px (`size.pill.ring`), drawn as a 3 px pen stroke. See the
Pill page in the FigCraft file.

The main window shares the material: `color.bg.window-glass` (window at 80 %)
with a 40 px blur (`glass.blur-window`), panels in `color.bg.panel-glass`, and
the same hand-drawn outline. Inputs being typed in, hovered rows, popovers
and tooltips stay solid Paper. Without a compositor everything falls back to
the solid colours.

Settings controls: switch 36 × 20 (`size.control.toggle-*`), round − / +
buttons 24 px (`size.control.stepper`).

## Icons

Hand-drawn style, kept from the original traces.

- 24 × 24 canvas, glyph centred, 2 px safe padding.
- Line weight about 2 px at 24. Solid glyphs (play, pause, filled tomato) are
  exempt.
- Optical sizes: wide glyphs (chart, tomato) 20 px; play, pause 14 px;
  music 16 px; close 12 px.
- Ink parts use `currentColor`, so they follow the surrounding text colour.
  Red parts use `#C7462D` with `class="tm-accent"`, so CSS can override them.
- No embedded metadata.
- Render at 16, 20 or 24 px.

| File | Use |
|---|---|
| `play`, `pause` | Start / resume, pause |
| `close` | Stop, close |
| `music`, `music-muted` | Sound on / off |
| `chart`, `chart-active` | Stats, inactive / active |
| `tomato`, `tomato-filled` | Timer, inactive / active |
| `task`, `task-done` | To-do row: pending dot / done (dot with a white check) |
| `edit` | Edit a task, task input |
| `delete` | Remove a task (thin ×, not the `close` control) |
| `chevron-up`, `chevron-down` | Reorder tasks |
| `chevron-left`, `chevron-right` | Back link; previous / next month |
| `caret-down` | Month picker |
| `calendar` | Open the date picker |
| `expand` | Open the full window from the mini pill |
| `mini` | Shrink the window to the mini pill |
| `skip` | End a break early |
| `settings` | Open the settings screen |

`close` through `tomato-filled` are normalised from the original traces. The
rest are drawn by `tools/brush.py` to match them (filled outlines, ~2 px
line, slight wobble). Edit the centrelines in `brush.py` and re-run it rather
than editing those SVGs by hand.

The **Icons** page in `tamatisi.figcraft` follows FigCraft's
"Icon set starter" layout. It has an Anatomy card (24 px grid with keylines),
one `Icon/<Name>` component per glyph, and a Sizes card with instances at
16, 24, 32 and 48 px. It is generated from `icons/*.svg`:

```bash
python3 design/tools/build_icon_page.py IN.figcraft OUT.figcraft
```

The script adds a new page each run. Run it against a copy of the file that
has no Icons page yet.

The traced originals are kept in `traces/`. Rebuild the normalised icons from
them with `python3 design/tools/normalise_traces.py`. The mascots and timer dial
in `illustrations/` have not been normalised yet.
