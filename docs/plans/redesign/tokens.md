# Tokens and their Rust names

`design/tokens.json` is the source of truth. `src/ui/theme.rs` mirrors it (F1),
and a unit test fails when they differ. Use these names in code. Design docs
and FigCraft use the short names in the last column.

## Colour

| Token | Rust (`theme::color::…`) | Value | Design name |
|---|---|---|---|
| `color.bg.window` | `BG_WINDOW` | `#EDE8E6` | Bg |
| `color.bg.paper` | `PAPER` | `#FFFFFF` | Paper |
| `color.bg.sand` | `SAND` | `#E4D9C5` | Surface sand |
| `color.bg.surface` | `SURFACE` | `#D3CCC5` | Surface |
| `color.text.primary` | `INK` | `#2E3B43` | Ink |
| `color.text.secondary` | `TEXT_2` | `#4E565A` | Text 2 |
| `color.text.tertiary` | `TEXT_3` | `#656869` | Text 3 |
| `color.text.disabled` | `TEXT_DISABLED` | `#929598` | Text inactive |
| `color.text.accent` | `TEXT_ACCENT` | `#8C3F32` | Primary deep (links, stat numbers, warning time) |
| `color.text.on-accent` | `ON_ACCENT` | `#FFFFFF` | On primary |
| `color.accent.default` | `ACCENT` | `#C7462D` | Primary (filled buttons, active tab line, progress ring) |
| `color.accent.hover` | `ACCENT_HOVER` | `#8C3F32` | Primary deep |
| `color.accent.soft` | `ACCENT_SOFT` | `#DA8371` | Primary soft (break ring, echo lines, focus ring) |
| `color.icon.default` / `muted` / `accent` | `ICON` / `ICON_MUTED` / `ICON_ACCENT` | Ink / Text 3 / Primary | |
| `color.border.default` / `strong` | `BORDER` / `BORDER_STRONG` | Surface / Text inactive | |
| `color.data.neutral` / `highlight` | `DATA_NEUTRAL` / `DATA_HIGHLIGHT` | **Text 3** (F1 fixes it from slate-400) / Primary | Chart bars |
| `color.bg.window-frost` | `WINDOW_FROST` | `#EDE8E6FC` (window at 98.8 %) | Frost look |
| `color.bg.panel-frost` | `PANEL_FROST` | `#D3CCC5FF` (solid: captions must pass AA) | Frost look |
| `color.bg.panel-solid` | `PANEL_SOLID` | `#DFD9D4` (panel glass: Surface 55 % over Bg) | Solid look, flat panels |
| `color.bg.glass-frost` | `PILL_FROST` | `#FFFFFFE6` (paper at 90 %) | Frost look |
| `color.bg.glass`, `window-glass`, `panel-glass` | `PILL_BLUR`, `WINDOW_BLUR`, `PANEL_BLUR` | 50 %, 80 %, 55 % | Not used until the KDE blur look ([later.md](later.md)) |

**Text on Surface panels** (task card, settings cards, stat cards, the unfocused input, tabs on a card) uses `INK` or `TEXT_2`, never `TEXT_3` or `TEXT_DISABLED`: Text 3 on Surface is 3.5:1 and fails AA. Text 3 is fine on the window, on Paper and on the pill.

Hex with alpha (`#RRGGBBAA`) becomes `Color32::from_rgba_unmultiplied(r, g, b, a)`.

## Type

egui has no line-height or weight per `FontId`; weight is chosen by font family
(F2) and line height is applied when building `LayoutJob`s.

| Token | Rust (`theme::type_::…`) | Family (F2 name) | Size / line |
|---|---|---|---|
| `typography.display` | `DISPLAY` | `display` (Montserrat ExtraBold) | 32 / 36 — countdown |
| `typography.headline` | `HEADLINE` | `display` | 24 / 28 — "Time up!", pill time |
| `typography.title` | `TITLE` | `ui-bold` | 16 / 20 |
| `typography.subtitle` | `SUBTITLE` | `ui-semibold` | 14 / 18 |
| `typography.body` | `BODY` | `ui` | 13 / 18 |
| `typography.caption` | `CAPTION` | `ui-medium` | 12 / 16 |
| `typography.micro` | `MICRO` | `ui` | 11 / 14, letter spacing 0.01 em |
| `typography.dial` | `DIAL` | `hand` (Gaegu Bold) | 24 / 28 — "25 min" on the tomato dial, white. Back to Gaegu after R5 had moved it to Montserrat |

Each is a `TextStyleSpec { family: &'static str, size: f32, line_height: f32 }`
with a `font_id()` helper.

## Space, radius, sizes

| Token | Rust | Value |
|---|---|---|
| `space.xs … xxl` | `theme::space::XS, S, M, L, XL, XXL` | 4, 8, 12, 16, 24, 32 |
| `radius.s / m / l / window / full` | `theme::radius::S, M, L, WINDOW, FULL` | 6, 10, 16, 12, 999 |
| `icon.size.s / m / l / xl` | `theme::icon::S, M, L, XL` | 16, 20, 24, 28 — xl is the 64 px button's Play/Pause (screens 1, 2, 5, 15) |
| `size.window.width / height` | `theme::size::WINDOW_W, WINDOW_H` | 483, 640 |
| (P15) | `theme::size::WINDOW_MIN_H` | 520 — add as `size.window.min-height` |
| `size.pill.height / ring` | `theme::size::PILL_H, PILL_RING` | 56, 40 |
| `size.control.toggle-width / toggle-height` | `theme::size::TOGGLE_W, TOGGLE_H` | 36, 20 |
| `size.control.stepper` | `theme::size::STEPPER` | 24 |
| `size.control.round` | `theme::size::ROUND` | 32 — top bar and pill buttons |
| `size.top-bar.height` | `theme::size::TOP_BAR_H` | 56 |
| `size.settings.body-ink-drop` | `theme::size::SETTINGS_BODY_INK_DROP` | 1 — measured on screen 19 · Settings |
| `size.stats.tick-gap` | `theme::size::STATS_TICK_GAP` | 6 — measured on screen 11 · Stats · This week |
| `shadow.raised` | `theme::shadow::RAISED` (`epaint::Shadow`) | Ink 15 %, offset 0/8, blur 24 |

## Opacity

| Token | Rust (`theme::opacity::…`) | Value |
|---|---|---|
| `opacity.strike` | `STRIKE` | 0.5 — done-task title strike in Text 2 (screen 8) |

## Motion (new group, added in F1)

Add a `motion` group to `tokens.json` (type `duration`, values in ms) with
these values, which are today's constants in `ui.rs` plus the new ones:

| Token | Rust (`theme::motion::…`, `f32` seconds) | ms | Use |
|---|---|---|---|
| `motion.micro` | `MICRO` | 120 | Press and hover feedback; every fade when Reduce motion is on |
| `motion.controls` | `CONTROLS` | 160 | Pill controls fade and slide |
| `motion.state` | `STATE` | 180 | State fades (pause dim, mode switch) |
| `motion.dot-pulse` | `DOT_PULSE` | 180 | Small pop on start |
| `motion.width` | `WIDTH` | 300 | Pill width and ring progress glide |
| `motion.breath` | `BREATH` | 400 | Phase-end breath |
| `motion.reveal` | `REVEAL` | 420 | Launch reveal |
| `motion.flash` | `FLASH` | 600 | Phase-end flash |
| `motion.armed` | `ARMED` | 2000 | Stop armed window |
| `motion.hover-hold` | `HOVER_HOLD` | 100 | Keep pill controls after the pointer leaves |
| `motion.double-click` | `DOUBLE_CLICK` | 400 | Double-click on the pill |

## Not used in the app

`brand.*` (README images), `primitive.*` (private inside `theme.rs`),
`glass.blur`, `glass.blur-window`, `glass.effect` (KDE blur, later).
