# Epic F: Foundations (milestone M-A)

Building blocks only. After this epic the app still looks like today, but every
part the screens need exists and is tested.

---

## F0 · Kick-off and baseline · S

**Depends on:** R1, R3, R4, R5, R6 (R2 only if approved).

**Story:** As the maintainer, I want the agent to start from a clean, passing
baseline, so that later failures are clearly caused by new work.

**Acceptance criteria**
1. `bun run check` passes on the tree as it is. If it fails, stop and report the failure; do not fix unrelated code.
2. The agent confirms with the maintainer that they can run the Tier 1 checks (context.md §5) at the end of each milestone.
3. The progress tracker shows R stories as `done` (or R2 `deferred`) and F0 as `review`.

**Steps:** run `bun run check`; note the Rust toolchain (`rustc --version`) and the result in the PR description; ask the Tier 1 question.

---

## F1 · Theme from tokens · M

**Depends on:** F0.

**Story:** As a developer, I want every design value available as a Rust
constant, so that UI code never invents values and cannot drift from the design.

**Read first:** [tokens.md](tokens.md), `design/tokens.json`, `src/ui/mod.rs` (the constants at the top).

**Acceptance criteria**
1. `src/ui/theme.rs` exists with modules `color`, `type_`, `space`, `radius`, `icon`, `size`, `shadow`, `motion`, holding every name in [tokens.md](tokens.md) except the "not used" ones.
2. `design/tokens.json` gains the `motion` group and `size.window.min-height` (520px), and `color.data.neutral` now points to `{primitive.color.slate-500}`.
3. `design/README.md` describes the motion group in one short section.
4. A test fails, naming the token, when any mirrored value in `theme.rs` differs from `tokens.json`.
5. Nothing outside `theme.rs` uses the new constants yet except a smoke use in tests (screens come later).

**Steps**
1. Edit `tokens.json`: add `"motion": {"$type": "duration", "micro": {"$value": "120ms"}, …}` with the 12 entries from tokens.md; add `size.window.min-height`; fix `color.data.neutral`. Keep the file's 2-space JSON formatting.
2. Write `src/ui/theme.rs`:
   ```rust
   use eframe::egui::{Color32, epaint::Shadow};

   pub mod color {
       use super::*;
       pub const BG_WINDOW: Color32 = Color32::from_rgb(0xED, 0xE8, 0xE6);
       // … one const per row of tokens.md "Colour"
   }
   pub struct TextStyleSpec { pub family: &'static str, pub size: f32, pub line_height: f32 }
   impl TextStyleSpec {
       pub fn font_id(&self) -> eframe::egui::FontId {
           eframe::egui::FontId::new(self.size, eframe::egui::FontFamily::Name(self.family.into()))
       }
   }
   pub mod type_ { use super::TextStyleSpec;
       pub const DISPLAY: TextStyleSpec = TextStyleSpec { family: "display", size: 32.0, line_height: 36.0 };
       // …
   }
   pub mod motion { pub const MICRO: f32 = 0.12; /* … seconds */ }
   ```
   `FontFamily::Name` needs an `Arc<str>`, so `font_id()` builds it at call time; that is fine.
3. Add `mod theme;` to `main.rs` with `#[allow(dead_code)]` on the module until screens use it.
4. Tests in `theme.rs`:
   - `tokens_match_theme`: `let json: serde_json::Value = serde_json::from_str(include_str!("../design/tokens.json")).unwrap();` resolve `{primitive.color.x}` references recursively; for each (token path, Rust value) pair in a table in the test, compare. Colours compare as RGBA bytes; dimensions compare `"24px"` with `24.0`; durations compare `"120ms"` with `0.12`.
   - `hex_parsing` (`#RRGGBB` and `#RRGGBBAA`), `reference_resolution` (a nested reference resolves).

**Verify:** `cargo test theme` passes; change one constant by one unit locally → the test fails with the token's name; revert.

**Pitfalls:** `include_str!` of a file outside `src/` is fine in tests; do not use it in shipping code (design files are not assets).

---

## F2 · Brand fonts and fixed-width countdown · S

**Depends on:** F1.

**Story:** As a user, I want the time in Montserrat ExtraBold and the rest in
Nunito Sans, with digits that never jump, so that the app looks like the design.

**Read first:** `src/ui/fonts.rs`, `assets/fonts/`.

**Acceptance criteria**
1. `fonts.rs` embeds `Montserrat-ExtraBold.ttf` and `NunitoSans-{Regular,Medium,SemiBold,Bold}.ttf` with `include_bytes!` and registers families `display`, `ui`, `ui-medium`, `ui-semibold`, `ui-bold` (each with egui's default fonts appended as fallback for missing glyphs). Inter and JetBrains Mono stay registered as they are until Z2.
2. `widgets::countdown(ui, text, spec, color, center)` (create `src/ui/widgets/mod.rs` and `src/ui/widgets/countdown.rs`) draws `MM:SS` (or `M:SS`) with each digit in a slot as wide as the widest digit `0–9` at that size, and the colon in its own slot as wide as a colon. Changing `11:11` to `10:59` moves no slot.
3. Font files are not added, replaced or renamed.

**Steps**
1. In `fonts::install`, after the existing setup: `fonts.font_data.insert("montserrat-extrabold".into(), Arc::new(FontData::from_static(MONTSERRAT_EXTRABOLD)))` and so on; `fonts.families.insert(FontFamily::Name("display".into()), vec!["montserrat-extrabold".into(), /* then egui defaults: */ "Ubuntu-Light".into(), "NotoEmoji-Regular".into(), "emoji-icon-font".into()])`. Check the default font names in `FontDefinitions::default()` at runtime instead of hard-coding them: copy `fonts.families[&FontFamily::Proportional]` and append it.
2. `countdown`: measure each digit with `ui.fonts(|f| f.glyph_width(&font_id, c))`, take the max; lay out characters left to right in slots; centre the total width on `center`; paint each glyph centred in its slot with `painter.text`.

**Tests:** `countdown_slots_are_fixed_width` — compute slot rectangles for `"11:11"` and `"08:08"` with a pure `fn slots(widths: DigitWidths, text: &str) -> Vec<Rect>`; positions are equal. `fonts_install_without_panic` — create an `egui::Context`, call `install`, run one frame.

**Verify:** `bun run check`. The app still starts and looks as before.

---

## F3 · Hand-drawn brush in Rust · M

**Depends on:** F1.

**Story:** As a user, I want outlines, rings and buttons to look drawn by hand,
so that the app matches the icons and the mascot.

**Read first:** `design/tools/brush.py`; `pen_capsule` in `design/edits/2026-11-30-11-pill-glass-handdrawn.generator.py`; `pen_rrect` in `design/edits/2026-11-30-14-screens-glass.generator.py`.

**Acceptance criteria**
1. `src/ui/brush.rs` is pure (no egui painting, no I/O) except for building `epaint::Mesh` values.
2. It provides: `Rng` (xorshift64*, `new(seed: u64)`, `range(lo, hi) -> f32`); `catmull_rom(points, step) -> Vec<Pos2>`; `corner(points, r)`; `stroke(points, rng, StrokeOpts { width, jitter, sharp }) -> Outline { left: Vec<Pos2>, right: Vec<Pos2> }`; `blob(points, rng, jitter) -> Vec<Pos2>`; `dot(center, r, rng) -> Vec<Pos2>`; `capsule_points(rect, n)`; `pen_capsule(size, rng, PenOpts)`; `pen_rrect(size, radius, rng, PenOpts)`; `arc_points(center, r, start_deg, sweep_deg)`.
3. Mesh builders: `strip_mesh(&Outline, color) -> Mesh` (two triangles per segment plus a round cap fan at each end) and `fan_mesh(&[Pos2], center, color) -> Mesh`.
4. `ShapeCache` keyed by `(kind, seed, size rounded to 0.5 px, pixels_per_point bucket)` returns cached meshes so a still frame rebuilds nothing.
5. Constants match `brush.py`: default width 2.0, jitter 0.12, 0.9→1.0 taper over the first and last 12 %, 7 % sinusoidal width wobble with random phase and frequency 1.2–2.2, caps 8 % larger than the half-width. Exact numbers need not match Python's output; the look must.

**Steps**
1. Port `catmull_rom`, `corner`, `stroke_outline` (split into left/right lists instead of one SVG path), `blob`, `dot` from `brush.py`, function by function, keeping names and comments.
2. Port `pen_capsule` (edit 11) and `pen_rrect` (edit 14) from the generators.
3. Write the mesh builders. For `strip_mesh`, vertices are `left[i]`, `right[i]`; indices `(2i, 2i+1, 2i+2)` and `(2i+1, 2i+3, 2i+2)`.
4. Write `ShapeCache` (a `HashMap` cleared when it exceeds 256 entries).

**Tests:** same seed → identical points; different seed → different points; `strip_mesh` of n points has `2n + caps` vertices and `6(n−1) + caps` indices; `pen_capsule` points stay within `wobble + width` of the true capsule; zero-length input produces no NaN; cache returns the same mesh twice and a new one when size changes by ≥ 0.5 px.

**Verify:** `cargo test brush`. Optional debug: a `#[test] #[ignore]` that writes an SVG of a pen capsule to `/tmp` for a visual check.

---

## F4 · Icons as textures · M

**Depends on:** F1.

**Story:** As a user, I want the hand-drawn icons crisp at any display scale, so
that buttons read clearly.

**Read first:** `design/icons/*.svg` (24 files after R5), `design/tools/brush.py` (how `currentColor` and the accent red are used).

**Acceptance criteria**
1. `Cargo.toml` adds `resvg` with `default-features = false` (no text). Record the version in `docs/decisions.md` (D2 row already exists; add the version).
2. `assets/icons/ui/` holds copies of the 24 SVGs; `design/tools/copy_ui_icons.py` copies them and is called at the end of `bun run icons`.
3. `src/ui/icons.rs`: `pub enum Icon { Calendar, CaretDown, Chart, ChartActive, ChevronDown, ChevronLeft, ChevronRight, ChevronUp, Close, Delete, Edit, Expand, Grip, Mini, Music, MusicMuted, Pause, Play, Settings, Skip, Task, TaskDone, Tomato, TomatoFilled }` with `fn svg(self) -> &'static [u8]` using `include_bytes!`.
4. `src/ui/art.rs`: `fn rasterise(svg: &[u8], px: u32, tint: Color32) -> ColorImage` replaces the text `currentColor` with the tint's hex before parsing; accent red parts keep their own colour. `TextureCache` (LRU, 128 entries) keyed by `(Icon, px, tint)` returns `TextureHandle`s via `ctx.load_texture`.
5. `icons::paint(ui, icon, size_pt, tint, rect)` rasterises at `size_pt × pixels_per_point` and paints the texture filling `rect`.

**Steps**
1. Add the dependency; `cargo build`.
2. Write `copy_ui_icons.py` (copy, and delete files in `assets/icons/ui/` that are no longer in `design/icons/`).
3. `rasterise`: `usvg::Tree::from_data(&bytes, &usvg::Options::default())`, `tiny_skia::Pixmap::new(px, px)`, `resvg::render(&tree, Transform::from_scale(px as f32 / 24.0, …), &mut pixmap.as_mut())`, then `ColorImage::from_rgba_premultiplied([px, px], pixmap.data())`.

**Tests:** every `Icon` parses and rasterises at 16 and 48 px without error; `tint_replaces_current_color` (a pixel known to be ink takes the tint); the accent red stays red; the cache evicts the least recently used entry beyond 128; `assets_match_design_icons` (test-only: compare `include_bytes!` of each asset with `std::fs::read("design/icons/<name>.svg")`).

**Verify:** `bun run icons` leaves `git status` clean apart from intended changes; `cargo test -- icons:: art::`.

---

## F5 · Glass surfaces · M

**Depends on:** F1, F3.

**Story:** As a user, I want the window and pill to look like frosted glass with
a hand-drawn edge.

**Read first:** FigCraft edit 14 generator (window outline), edit 11 generator (pill outline), [tokens.md](tokens.md).

**Acceptance criteria**
1. `src/ui/glass.rs` has `pub enum Look { Frost, Solid }` and:
   - `window(painter, rect, seed, look)`: fill (`WINDOW_FROST` or `BG_WINDOW`) with radius 12, then an Ink pen rounded-rect outline (width 1.9) and a Primary-soft echo along the right side and bottom-right corner (width 1.2, 80 % opacity), as in edit 14;
   - `panel(painter, rect, look)`: `PANEL_FROST` or `SURFACE`, radius `radius::L`;
   - `pill(painter, rect, seed, look)`: `PILL_FROST` or `PAPER`, capsule, Ink pen capsule outline (1.9) and a bottom-right echo, raised shadow (Frost only; Solid has no shadow because there is no transparent margin to draw it in);
   - `edge_light(painter, rect)`: a 1 px Paper line at 40 % along the top inner edge (Frost only). Add a `docs/decisions.md` row: "Edge light approximates FigCraft's glass effect".
2. Until F7 sets the Frost values, use the start values from tokens.md (window 94 %, panels 85 %, pill 90 %).
3. Focused inputs, hovered rows, popovers and tooltips never use glass: they are solid `PAPER` (documented in the module comment; widgets follow it in F6).

**Tests:** Solid colours are fully opaque; outline meshes come from the `ShapeCache` on the second call (count cache hits); pill shadow rectangle stays inside the rect expanded by 24 px.

**Verify:** a `#[test] #[ignore]` paints into a headless `egui::Context` and checks no panic; full visual check happens in W1.

---

## F6 · Widget kit · L

**Depends on:** F2, F3, F4, F5.

**Story:** As a developer, I want the design's controls as reusable widgets, so
that every screen is built from the same parts.

**Read first:** FigCraft Pill page and Screens 1, 13, 17, 19; [conventions.md test patterns](conventions.md#ui-interaction).

**Acceptance criteria** (one file per widget in `src/ui/widgets/`, each returning `egui::Response`)
1. `round_button(ui, kind, icon, size) -> Response`, `kind ∈ {Filled, Outline, Ghost, Armed}`: Filled/Armed = Primary blob (`brush::dot`) with an `ON_ACCENT` icon; Outline = Primary pen circle with an Ink icon; Ghost = no shape, `TEXT_2` icon. Hover adds a 6 % Ink overlay; press scales to 0.96 for `motion::MICRO`; pointer cursor. Interaction rect is at least 32 × 32 even when drawn smaller. Sizes used: 64 (main), 44 (side), 32 (pill and top bar).
2. `text_button(ui, label, kind)`, `kind ∈ {Filled, Outline}`: Filled = Primary blob capsule with `ON_ACCENT` Caption text ("Start break"); Outline = `TEXT_ACCENT` 1.5 px capsule with `TEXT_ACCENT` text ("Reset").
3. `chip(ui, label)`: panel surface, radius full, padding 4/12, Caption `TEXT_2`.
4. `tabs(ui, labels: [&str; 2], active, spec) -> Option<usize>`: inactive `TEXT_2`, active `TEXT_ACCENT` with a 2 px `TEXT_ACCENT` underline (as the design draws it); separated by "/".
5. `toggle(ui, on) -> Response` (36 × 20, knob 16), `stepper(ui, value, min, max, unit) -> Option<u32>` (24 px round −/+ in Paper, value in Subtitle, Shift+click steps 5), `slider(ui, value: &mut f32)` (track Paper 4 px, fill Primary, knob 16 Paper with Primary 2 px ring).
6. `task_row(ui, task_view, state) -> TaskRowResponse`, `state ∈ {Normal, Hover, Editing, Done}`: dot (`Task`) or `TaskDone` icon 16, title Caption (`INK`, or `TEXT_2` with strikethrough when done), meta Micro `TEXT_3`; hover background Paper radius `M` with actions Edit, Delete, Grip (Done rows: Delete only); Editing = Paper with a 1.5 px Primary stroke and a single-line text edit.
7. `ring(ui, rect, progress, color, glyph)`: hand-drawn 3 px track (`SURFACE`) and progress arc from 12 o'clock clockwise; glyph 20 px centred.
8. `text_input(ui, text, placeholder, hint, focused)`: pill shape, panel surface with Edit icon and Body text; focused = Paper with a 1.5 px Primary stroke and the hint ("Enter") at the right in Micro `TEXT_3`.
9. `tooltip(painter, anchor, lines)` and `popover(ui, anchor, add_contents)`: solid Paper, raised shadow, radius `S` / `L`.
10. Keyboard: every widget is focusable (`Sense::click()` plus `ui.memory` focus), Tab moves focus, Space and Enter activate, the focus ring is a 2 px `ACCENT_SOFT` outline 2 px outside the shape.
11. A debug-only gallery: `cargo run -- --widget-gallery` (behind `#[cfg(debug_assertions)]`) shows every widget in every state on one screen, for visual review.

**Tests** (UI harness): each button kind emits `clicked()` on click and on Space/Enter when focused; Tab order follows layout order; toggle flips; stepper returns `max` at the top and does not exceed it, Shift steps by 5; slider clamps to 0..1; task row emits Edit/Delete/Complete; text input emits submit on Enter and cancel on Esc.

**Verify:** `bun run check`; open the gallery and compare with FigCraft (Pill page buttons, Screen 19 controls, Screen 17 editing row).

---

## F7 · Design file catches up with the decisions · M

**Depends on:** F0 (R1 already replaced the art). Can run in parallel with F1–F6.

**Story:** As a developer, I want the FigCraft screens to show every settled
decision, so that I build from the design and not from prose.

**Read first:** [conventions.md design edits](conventions.md#design-edits-figcraft), context.md §4.

**Acceptance criteria** (one or more generators; FigCraft closed)
1. Task rows on screens 1, 7, 16, 17 read `Today · N pomodoros` (vary N: 2, 1, No pomodoros yet); card summaries read `6 tasks · 9 pomodoros` (P3).
2. Screen 19 gains **Daily goal** (stepper, "4 blocks") as the last row of the Timer group and **Reduce motion** (toggle off) in the Window group, and still fits 640 px (P2, P7).
3. The Home task card (screens 1, 15, 16) gains a **See all** link (Caption, `TEXT_ACCENT`) at the right end of its tabs row (P6).
4. The Pill page gains a **Right-click menu** example: a solid Paper popover with "Expand", "Settings…", "Quit" next to a Focus pill (P5).
5. Scope (P8, P9): the week strip and calendar button are removed from screens 7, 8, 17; the Today/This week tabs and calendar button are removed from screens 11 and 18, which get the title "This week" (Title, Ink); screens 9 and 10 move to a new row labelled "Later" below the third row.
6. Frost look (W4): tokens `color.bg.window-frost`, `color.bg.panel-frost`, `color.bg.glass-frost` exist in `tokens.json` and as FigCraft variables. A copy of screen 2 and a Focus pill are shown over a busy wallpaper **without** background blur. Start at window 94 %, panels 85 %, pill 90 %; raise each until Caption text in `TEXT_3` over its surface passes 4.5:1 against the darkest and the lightest wallpaper colour under it. Record final values and the measured ratios in `docs/decisions.md`; update [tokens.md](tokens.md).
7. FigCraft variables match `tokens.json`: rebind any layer using "Ink strong", "Accent" or "Chart fill" to the matching current variable, then delete those three; set "Space/XL" to 24 and add "Space/XXL" = 32.
8. Every edit is logged in `design/edits/README.md`; every changed page is rendered and checked.

**Verify:** renders of Screens and Pill pages; `figcraft-cli info design/tamatisi.figcraft` lists the expected variables.

---

## F7b · Design sync: tokens, solid panels, no blur · S

**Depends on:** F7. **Milestone:** M-A. Added 2026-12-01 after F7 found the design file still on mobile values.

**Story:** As a developer, I want the FigCraft file to draw exactly what the app will draw.

**Acceptance criteria** (generators per [conventions.md](conventions.md#design-edits-figcraft); FigCraft closed)
1. FigCraft variables match `tokens.json`: Radius/S 6, Radius/M 10, Radius/L 16 (add Radius/Window 12 if missing), Space/M 12, Space/L 16 (XL 24, XXL 32 already done). Layers bound to them update automatically; check that nothing overlaps or clips after the change.
2. Panels are solid: the "Panel frost" variable and every panel fill on the Screens page use opaque Surface (`#D3CCC5`).
3. Every caption on a Surface panel that used Text 3 (task meta lines, card summaries, inactive tabs on cards, input placeholders, settings hints) uses Text 2.
4. No background blur remains on the Screens or Pill pages (the app has no blur look in this release): window fills use the "Window frost" variable (`#EDE8E6FC`), the pill uses "Glass frost" (`#FFFFFFE6`).
5. The Foundations "Type" board labels match `typography` in `tokens.json` (e.g. Display 32 / 36).
6. Logged in `design/edits/README.md`; every page rendered and looked at.

---

## F8 · Polish: antialiasing, Play glyph, tomato icon · S

**Depends on:** T1. Found by the T1 side-by-side check (2026-12-01).

**Acceptance criteria**
1. Hand-drawn meshes (dial ring and ticks, input outline, pill outline, window outline) are antialiased like egui's own shapes (for example by adding a 1 px feathered edge to `strip_mesh`), so they no longer look jagged next to the round buttons.
2. The Play glyph on the 64 px Start button matches the design's size (~13 px wide triangle): add an icon-size token for large buttons (for example `icon.size.xl`) rather than a literal.
3. The `tomato` icon's crown matches the design's taller leaves (regenerate the icon through its source; never hand-edit `design/icons`).
4. `compare_screen.py` for screens 15 and the pill shows no visible difference in these elements.

---

## A1 · Restore the original art (decision 2026-12-02) · L

**Depends on:** T1, M0.

The maintainer decided their original art stays and may be published. Restoring is not a redesign: match the original FigCraft frames exactly.

**Acceptance criteria**
1. Design file: the original mascot frames, Home half-face, tomato timer and Motion poses are back (agent 2026-12-02), later edits kept.
2. App: `mascot::paint` and the Home half-face draw the original art (SVG through `resvg`, or pre-rendered frames as M1 describes), checked side by side with screens 2–6, 12–14 and 1/15/16; the Motion triggers (M2) use the original animation frames (M2 was dropped on 2026-12-04, so the app draws the stills only).
3. The Home tomato timer is drawn from the original dial art with "25 min" in Gaegu Bold 24 white, as screen 1 shows.
4. Gaegu Bold is back in `assets/fonts/` with its licence (done 2026-12-02); `tokens.json` gets `font.family.hand` and `typography.dial` back on Gaegu; tokens.md and the drift test follow.
5. Policy: `AGENTS.md`, `design/AGENTS.md`, `CONTRIBUTING.md`, `.gitignore` and `.githooks/pre-commit` no longer block `design/illustrations/`, `design/traces/` and the art-name check; `design/private/` stays ignored as a backup. The art files the app embeds are committed.
6. The placeholder mascot code stays only if still needed (otherwise removed in Z2).

---

## G1 · Glassmorphism (decision 2026-12-02) · L

**Depends on:** A1 (design file restored first, same FigCraft-closed session).

The glass is part of the original design; F7b removed it by mistake. Restore it, do not reinterpret it.

**Acceptance criteria**
1. **Design file:** the window, panel and pill glass of edits 11 and 14 are back: window fill `#EDE8E6` at 80 % with a 40 px background blur and the glass effect; panels `#D3CCC5` at 55 %; pill Paper at 50 % with a 12 px blur and the glass effect; the busy wallpaper rows behind them stay. Keep the later wording, spacing and Text 2 captions. Variables `Window glass`, `Panel glass`, `Pill glass` hold the values (tokens already exist as `color.bg.window-glass` etc.). Check the contrast of captions over dark and light wallpapers and report it.
2. **App, real glassmorphism on every desktop** (`glass::Look`): the glass must be a real blurred backdrop, including on GNOME. The app builds it itself instead of asking the compositor:
   - **Wallpaper backdrop (pure Rust, no permissions):** read the desktop wallpaper (GNOME `org.gnome.desktop.background` via `gsettings`, plus the usual KDE/Xfce/Cinnamon settings and `feh`/`nitrogen` files; solid-colour backgrounds too), decode it, scale it to the monitor, blur it (separable Gaussian, cached as a texture) and draw the matching crop behind the window and the pill, so the glass shows a true blurred wallpaper that moves with the window.
   - **Live backdrop (windows behind the glass):** research and, if it works, build capture of what is behind the window: xdg-desktop-portal Screenshot/ScreenCast (PipeWire) on Wayland sessions, `XGetImage`/XComposite on X11, excluding Tamatisi's own window; blur and draw it behind the glass. Needs the maintainer's approval for any new crate (for example `ashpd`, `pipewire`) — stop and ask before adding one. First deliver the wallpaper backdrop; report findings on the live backdrop with a working prototype or a clear reason.
   - **KWin blur hint** (`_KDE_NET_WM_BLUR_BEHIND_REGION`) where available, which needs no capture.
   - **Frost / Solid fallbacks** as before when nothing above is possible.
   Detection and `TAMATISI_GLASS=backdrop|blur|frost|solid` override.
3. Be creative in the code to make Frost look like glass on GNOME (no real blur is possible there): layered meshes, gradients, procedural grain textures cached per size; nothing may change the design's layout, colours or shapes.
4. Side-by-side with the design frames (`compare_screen.py`) for screens 1–6 and the pill states over the same wallpaper where capturable; report remaining differences.
5. Contrast: report the measured caption contrast per look; do not change the design to pass it; list any failure for the maintainer.

