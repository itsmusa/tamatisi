# Epic S: Settings (milestones M-B, M-E)

S1 comes early (W1 needs it). S2–S4 make every setting editable in the app.

---

## S1 · Settings model additions · S

**Depends on:** F0. **Milestone:** M-B (before W1).

**Story:** As a developer, I want the new settings stored safely and old files
still read, so that upgrading never loses anyone's settings.

**Read first:** `src/domain/settings.rs` (types and validation), `src/store/settings.rs` (JSON I/O) and their tests.

**Acceptance criteria**
1. `Settings` gains, all covered by the existing `#[serde(default)]` on the struct:
   - `mode: Mode` (`"window"` | `"pill"`, default `"window"`), with `Mode` defined in `settings.rs` and re-used by `ui.rs`;
   - `window_pos: Option<Position>` (default `None`);
   - `daily_goal: u32` (default 4);
   - `reduce_motion: bool` (default false).
   `pos` keeps its meaning: the **pill** position.
2. `sanitize` clamps `daily_goal` to 1–12, `focus_min` to 1–120, `break_min` to 1–60, `idle_reset_min` to 1–120 (today it only enforces ≥ 1; the upper limits are new and match the S3 steppers).
3. An existing `settings.json` without the new fields loads with the defaults and is **not** rewritten until something changes.
4. README → Settings: the JSON example and field table list the new fields.

**Tests:** load a fixture of today's default file (copy the README example) → defaults for new fields; round trip with all fields; sanitize clamps each range at both ends.

**Verify:** `cargo test settings`; run the app with an old settings file: it starts and the file is unchanged (`sha256sum` before and after).

---

## S2 · Live config in the engine · S

**Depends on:** S1. **Milestone:** M-E.

**Story:** As a user, I want changes to focus and break length to apply without
restarting.

**Read first:** `src/domain/engine.rs` (whole) and its tests.

**Acceptance criteria**
1. `Engine::set_config(&mut self, cfg: Config)`: stores the config. If the engine is **Ready**, `remaining` becomes the new length of the current phase at once. If **Running** or **Paused**, the current phase keeps its length; the new lengths apply from the next phase. `idle_reset` applies immediately. No clock access.
2. `main.rs` calls it (lock, set, unlock) whenever settings change in the app.
3. README → Settings: "Changes made in the app apply at once. Edits to the file are read at start."

**Tests:** set while Focus · Ready (remaining changes), while Running (remaining unchanged; after the phase ends the next uses the new length), while Paused (same), idle reset uses the new value.

**Verify:** change Focus to 30 in the Settings screen (after S3) while Ready → the dial reads "30 min" at once.

---

## S3 · Settings screen · M

**Depends on:** S1, S2, F6, W3, F7. **Milestone:** M-E.

**Story:** As a user, I want to change my timer, sound and window options in
the app.

**Read first:** FigCraft screen 19 (after F7), `TamatisiApp::update_settings`, `handle_event` in `main.rs`.

**Acceptance criteria**
1. Layout below the top bar: the title `Settings` (Title, Ink), then three groups, each a Caption `TEXT_2` label and a panel card with rows (label in Body Ink, optional hint in Micro `TEXT_2`, control on the right). The screen scrolls when the window is shorter than its content (P15).
   - **Timer:** Focus (stepper, `N min`, 1–120), Break (stepper, `N min`, 1–60), Reset when idle (stepper, `N min`, 1–120, hint "Paused or waiting this long goes back to focus"), Daily goal (stepper, `N blocks`, 1–12).
   - **Sound:** Sound at the end of a block (toggle), Volume (slider 0–1; on release, play the focus-end sound once at the new volume through the existing audio channel).
   - **Window:** Start with Linux (toggle), Hide in full screen (toggle, hint "The pill hides while a full-screen app is in front"), Reduce motion (toggle), Pill position (text button **Reset**, Outline).
2. Each change goes through `update_settings` (reload, change, atomic save, update the shared copy), then: `tray::refresh()` for sound/autostart/full-screen; `autostart::sync` for Start with Linux (revert the toggle on error, as the tray does); `engine.set_config` for the three durations; `x11::reset_position` for Reset (pill position).
3. Steppers: click ±1, Shift+click ±5, clamped; holding the mouse button does not auto-repeat.
4. Saving happens at most once per 300 ms during a burst of changes (debounce in the UI; the last value always wins and is saved).

**Tests:** each control changes the right field; stepper limits; volume clamps; debounce produces one save for five quick clicks (inject a fake saver); autostart failure reverts the toggle.

**Verify:** compare with screen 19; change every setting, restart, confirm each persisted; compare tray checkmarks.

---

## S4 · Tray update · S

**Depends on:** S3, W2. **Milestone:** M-E.

**Story:** As a user, I want the tray menu to match the new app.

**Read first:** `src/platform/tray.rs`.

**Acceptance criteria**
1. Items in this order: **Open Tamatisi** (`AppEvent::OpenWindow` → switch to Window mode, show, focus), **Settings…** (`AppEvent::OpenSettingsScreen` → Window mode on Settings), separator, **Sound** ✓, **Start with Linux** ✓, **Hide in fullscreen** ✓, **Reset pill position**, **Open settings file**, separator, **Quit**.
2. The tray tooltip shows the current state and time (e.g. "Focus · 17:24") if `ksni` allows updating it cheaply; otherwise unchanged.

**Tests:** a pure `fn menu_model(settings) -> Vec<MenuEntry>` with labels and order; the two new events are handled in `handle_event` (UI harness or unit test of the handler).

**Verify:** on GNOME with the AppIndicator extension, open the tray menu and use each item.
