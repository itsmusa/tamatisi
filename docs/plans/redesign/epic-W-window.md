# Epic W: Window shell and modes (milestones M-B, M-F)

One native window, two modes (D1). Read context.md §6 first: the current
`x11.rs` forces pill behaviour every 2 s, which must become mode-aware.

---

## W1 · Window mode shell · L

**Depends on:** F6, S1.

**Story:** As a user, I want Tamatisi to open as a small desktop window, so that
I can see my timer, tasks and stats together.

**Read first:** `src/main.rs` (whole), `src/platform/x11.rs` (`run`, `apply_hints`, `set_input_region`, `position_for`, `clamp`, tests), `src/ui/mod.rs` (`UiState`, `show`), screens 1 and 19 in FigCraft.

**Acceptance criteria**
1. With `settings.mode == Window` (the default), the app opens as a 483 × 640 logical px window: undecorated, transparent, X11 type **Normal** (D7), in the taskbar and Alt-Tab, **not** on top, and it accepts keyboard focus.
2. The window body is drawn by `glass::window` (Frost look until W4 adds detection).
3. A 56 px top bar (`screens/top_bar.rs`): left, the Timer tab (`TomatoFilled` when the timer screen is shown, else `Tomato`) and the Stats tab (`ChartActive` / `Chart`), 24 px icons 12 px apart, starting at (16, 16); right, Ghost round buttons 32 px for Settings and Mini, 4 px apart, 12 px from the right and top edges. The buttons emit `Action::Go(Screen::Settings)` and `Action::ShrinkToPill` (Mini only switches modes once W2 is done; until then it does nothing).
4. Pressing and dragging empty space in the top bar moves the window through the existing `drag_tx` → `x11::initiate_move` path.
5. The window position is saved (debounced, as today) to `settings.window_pos` and restored on launch, clamped to a monitor's work area.
6. If the work area is shorter than 640 + 32, the window height becomes `work_area_height − 32`, but never below 520 (P15). Screens must lay out at any height from 520 to 640.
7. Closing the window (Alt+F4 or the WM close) emits `Action::ShrinkToPill` instead of quitting (P14): handle `ctx.input(|i| i.viewport().close_requested())` and send `ViewportCommand::CancelClose`. Until W2 lands, it keeps today's behaviour (quit).
8. A second launch (`AppEvent::Show`) shows and focuses the window (`ViewportCommand::Visible(true)` then `Focus`).
9. `x11.rs` is mode-aware:
   - Window mode: `apply_hints_window` sets `WM_HINTS` input = 1, removes `_NET_WM_STATE_ABOVE`, `_STICKY`, `_SKIP_TASKBAR`, `_SKIP_PAGER` (client message with action 0), and does **not** restack. The 2 s loop does not re-apply pill hints in this mode.
   - The input shape covers the whole window (or is removed with `shape_mask` none).
   - Geometry constants `WINDOW_WIDTH/HEIGHT` are replaced by a `Geometry { width, height }` read from a shared `Arc<Mutex<Geometry>>` (or atomics) that the UI updates.
10. The pill drawing from today is no longer reachable in Window mode; Pill mode keeps today's pill until PL1 replaces it.

**Steps**
1. Add `Mode` and `Screen` to `ui.rs` (context.md §7). Keep the existing `show` as `pill_legacy::show` for Pill mode for now.
2. `main.rs`: viewport builder from `theme::size::WINDOW_W/H`, `.with_window_type(X11WindowType::Normal)`, keep `.with_transparent(true)`, `.with_decorations(false)`, `.with_visible(false)`; remove `.with_always_on_top()` (Pill mode adds it through hints in W2).
3. Share the mode with the x11 thread: `Arc<AtomicU8>` (0 Window, 1 Pill) plus the geometry. In `x11::run`, branch on the mode each loop: Window → `apply_hints_window` once per mode change; Pill → existing `apply_hints` every 2 s.
4. Write `screens/top_bar.rs` with a pure `fn layout(rect) -> TopBarLayout` and a `show` that draws and returns `Option<Action>`.
5. Route in `TamatisiApp::ui`: in Window mode, draw `glass::window`, the top bar, then the current screen (an empty placeholder per screen is fine; T1, K3, H3, S3 fill them).
6. Position: `x11::position_for(settings, scale, mode)` uses `settings.window_pos` in Window mode and `settings.pos` in Pill mode, each clamped with that mode's geometry. Saving writes to the matching field.
7. Work-area height: read `_NET_WORKAREA` on the root in the x11 thread (fall back to the monitor height); send it to the UI with a new `AppEvent::WorkArea(u16)` or store it in an atomic; the UI applies P15 with `ViewportCommand::InnerSize`.

**Tests**
- `top_bar::layout` positions for 483 wide; Settings and Mini hit-tests.
- `position_for` for both modes with the existing multi-monitor fixtures.
- Height rule: `fn window_height(work_area) -> f32` returns 640, `work − 32`, and 520 at the edges.
- Close request in Window mode produces `ShrinkToPill` (harness: send `ViewportInfo { close_requested: true }` through `RawInput.viewports` if available in egui 0.37; otherwise unit-test the decision function `fn on_close_request(mode) -> CloseOutcome`).

**Verify**
- `bun run dev`: the window opens at 483 × 640, appears in the GNOME dash and Alt-Tab, is not on top of other windows, can be moved by the top bar, can be focused (click into it, then press Tab: a focus ring appears in the gallery widgets once screens exist).
- `xprop` on the window (click it after running `xprop`) shows `_NET_WM_WINDOW_TYPE_NORMAL` and no `_NET_WM_STATE_ABOVE`.
- Compare with screen 1's top bar in FigCraft.

**Pitfalls**
- The 2 s hint loop is the biggest trap: if pill hints run in Window mode, the window floats and keyboard input fails.
- Do not call `Instant::now()` in pure layout functions; pass `now` in.

---

## W2 · Mini ↔ pill switching · M

**Depends on:** W1.

**Story:** As a user, I want to shrink Tamatisi to a pill that floats above my
work and bring it back, so that the timer stays visible without taking space.

**Acceptance criteria**
1. `Action::ShrinkToPill` (Mini button, window close): the content fades out over `motion::STATE`, then the window resizes to the **pill window size**, moves to `settings.pos` (or the default top-right position), and the x11 thread applies the pill hints (`_NET_WM_STATE` add *above*, *sticky*, *skip taskbar*, *skip pager*; `WM_HINTS` input = 0; restack above) and the pill input shape; then the pill fades in.
2. **Pill window size** = `(widest pill state + 2 × 24) × (56 + 2 × 24)` logical px. The pill is drawn at (24, 24) inside it, as today; the margin holds the shadow. Compute the widest state with PL1's layout function; until PL1 exists use 380 × 104.
3. `Action::Expand` (pill Expand button, double-click on the pill body, tray "Open Tamatisi"): the reverse, returning to the last `Screen` and to `settings.window_pos`; Window hints are applied (W1 §9).
4. `settings.mode` is saved on every switch and restored at launch (the app starts in the saved mode).
5. No slide animation; only fades. With Reduce motion on (S1), fades use `motion::MICRO`.
6. The input shape in Pill mode is the pill's rectangle (`set_input_region` with the real x, y, width, height), so clicks around the pill reach the desktop.

**Steps**
1. Add a `mode_tx` channel (or reuse the atomic plus a "changed" flag) so the x11 thread re-applies hints and shape immediately on a switch, not only on its 2 s tick.
2. Implement `fn switch_mode(&mut self, ctx, to: Mode, now)` in `main.rs`: start fade-out; when the fade finishes, send `InnerSize`, `OuterPosition`, update geometry, notify x11, start fade-in.
3. Make `set_input_region` take a `Rectangle` instead of a width.
4. Replace `input_width` (today `AtomicU16` clamped to 284) with the pill rect from the pill layout.

**Tests:** round trip keeps `Screen`; `settings.mode` serialises; `fn pill_window_size(widest) -> Vec2`; the double-click detector (`fn is_double_click(prev: Option<f64>, now: f64) -> bool` with `motion::DOUBLE_CLICK`).

**Verify**
- `bun run dev`: Mini → the pill appears top-right, stays above other windows, is not in Alt-Tab or the dash, clicks beside it reach the window underneath; double-click → the window returns where it was.
- Repeat at 150 % scaling (Settings → Displays).
- Restart the app in each mode: it comes back in that mode.

**Pitfalls**
- Some window managers ignore resizing undecorated windows while mapped. If that happens on GNOME, hide (`Visible(false)`), resize, move, show. Record the workaround in `docs/decisions.md`.
- Keep `_NET_WM_DESKTOP = 0xFFFFFFFF` (all desktops) only in Pill mode.

---

## W3 · Screen routing and top bar · S

**Depends on:** W1, F7.

**Story:** As a user, I want the top bar and links to take me to the timer,
tasks, stats and settings.

**Acceptance criteria**
1. Timer tab → `Screen::Timer`; Stats tab → `Screen::Stats`; Settings button → `Screen::Settings`, shown "pressed" (panel fill behind the icon) while on Settings (screen 19).
2. "See all" on the Home task card → `Screen::Tasks { tab: ToDo, editing: None }` (the link itself is built in K2; W3 adds the route and `Action::Go`).
3. Esc on Tasks, Stats or Settings → `Screen::Timer`, unless a text field or popover has focus (Esc then closes or cancels that first).
4. The screen is remembered across mode switches but not across restarts (always starts on Timer).

**Tests:** routing table `fn route(screen, action) -> Screen`; Esc with and without a focused field.

**Verify:** click through all tabs; Esc from each screen.

---

## W4 · Glass looks: Frost and Solid · M

**Depends on:** W2, F5, F7. **Milestone:** M-F.

**Story:** As a user on any Linux desktop, I want the glass to stay readable
whether or not my desktop can make windows see-through.

**Acceptance criteria**
1. The x11 thread checks for a compositor at start and on its 2 s loop: `get_selection_owner(_NET_WM_CM_S<screen number>)` ≠ 0 → Frost, else Solid. It sends `AppEvent::Look(look)` only when the result changes.
2. `TAMATISI_GLASS=frost` or `solid` (read once at start) overrides detection; any other value is ignored with one `eprintln!`.
3. The UI stores the look and passes it to every `glass::*` call. In Solid, the pill window has no transparent margin effect: the shadow is not drawn.
4. README → Troubleshooting gains "The window looks solid / see-through" explaining the two looks and the variable.

**Tests:** `fn decide_look(compositor: bool, env: Option<&str>) -> Look` table; a `Look` event triggers a repaint (UI harness: state changes after handling the event).

**Verify:** run with `TAMATISI_GLASS=solid bun run dev` and `=frost`; both readable. On GNOME the default is Frost.

---

## W5 · Full-screen hide per mode · S

**Depends on:** W2.

**Acceptance criteria**
1. In Pill mode the existing behaviour is unchanged: with `hide_in_fullscreen` on, the pill hides while a full-screen X11 window overlaps its monitor (`active_fullscreen_overlaps_pill`).
2. In Window mode the window is never hidden by this rule.
3. Switching to Window mode while the pill is hidden shows the window.

**Tests:** existing `x11.rs` tests pass; `fn should_hide(mode, setting, fullscreen) -> bool` table.

**Verify:** play a video full screen (X11 player) with the pill showing; it hides and returns.
