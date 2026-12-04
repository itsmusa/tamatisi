# Epic T: Timer screens in Window mode (milestone M-B)

The timer screen has two layouts, chosen from the engine snapshot every frame
(context.md §2): **Home** when Focus · Ready, **Running** otherwise.

---

## T1 · Home (Focus · Ready) · L

**Depends on:** W3, F6, M0. (K1/K2 fill the task card later; build it empty first.)

**Story:** As a user starting my day, I want to see the timer, a place to add a
task and my list, so that I can pick what to focus on and start.

**Read first:** FigCraft screens 1, 14, 15, 16; `src/ui/mod.rs` `format()`.

**Acceptance criteria**
1. Layout (screen 1), in logical px inside the 483-wide window, content starting below the 56 px top bar: a left area showing the placeholder mascot's half-face (M0 `paint_half`, clipped by the window's left edge, vertically centred); a content column at x 200, width 259, gap 12, holding from top to bottom:
   - **Timer dial** 174 × 132: the maintainer's original tomato timer from the design (see the open question on restoring the original art);
   - **task input** (F6 `text_input`, placeholder "What do you want to do?");
   - **task card** (`glass::panel`): tabs "To-do / Completed", a **See all** link (Caption, `TEXT_ACCENT`) at the right of the tabs row, then up to 4 task rows; more rows scroll inside the card. With no tasks, the empty state (screen 15): `Tomato` icon 32, "No tasks yet" (Subtitle, Ink), "Type one above and press Enter. You can also start the timer without one." (Caption, `TEXT_2`, centred);
   - **controls** row, gap 28, centred: Music (Outline 44), Start (Filled 64, `Play`), Stop (Outline 44, `Close`, disabled colour).
2. Start button, and Space when no text field has focus, emit `Action::Start`. Ctrl+Alt+P keeps working (global hotkey, unchanged).
3. Music toggles `settings.sound` through `update_settings` and calls `tray::refresh()`; with sound off the icon is `MusicMuted` (screen 14).
4. Stop looks like a normal Outline button (design screen 15) and ignores clicks in this state.
5. At heights below 640 (P15) the task card shrinks first (fewer visible rows, scrolls); nothing overlaps.

**Steps**
1. `screens/timer.rs`: `pub fn show(ui, ctx: &TimerCtx, state: &mut TimerUiState) -> Option<Action>` with `TimerCtx { snapshot, settings view, tasks view, look, now }`.
2. Pure `fn home_layout(rect: Rect) -> HomeLayout` returning every rectangle; draw from it.
3. Draw the dial with `brush` (pen circle via `pen_rrect` with radius = half size, or `arc_points` 0–370°) and ticks via `brush::stroke`.
4. Wire actions to the engine in `main.rs` as today (`Action::Start` → `engine.start(now)`).

**Tests:** layout rectangles at heights 640 and 520 do not overlap and stay inside the window; Start via click and via Space; Space ignored while the text input has focus; Music toggles the setting; Stop click in Ready does nothing.

**Verify:** compare with screens 1, 14, 15, 16 side by side.

---

## T2 · Running layouts · L

**Depends on:** T1, M0.

**Story:** As a user in a focus block or a break, I want only the mascot, the
time, my current task and the controls, so that nothing distracts me.

**Read first:** FigCraft screens 2, 3, 4, 5, 6, 12.

**Acceptance criteria**
1. A centred column (gap 12), vertically centred in the area below the top bar: status chip, placeholder mascot 260 wide (M0, mood per state), the time (`widgets::countdown`, `type_::DISPLAY`) or "Time up!" (`type_::HEADLINE`), a line of text, controls (Music 44, main 64, third 44, gap 28).
2. Per state (exact strings):

   | State | Chip | Mascot mood | Time colour | Line | Main | Third |
   |---|---|---|---|---|---|---|
   | Focus · Running | `Focus · N of G` or `Focus · N today` (P2) | calm | `INK` | current task (Task dot + title) | Pause | Stop |
   | Focus · Running, warn | `Focus · last minute` | worried | `INK` | current task | Pause | Stop |
   | Focus · Paused | `Paused` | question | `TEXT_3` | current task | Play | Stop |
   | Break · Ready | `Focus done` | time-up | — ("Time up!") | `Take a {break_min} min break` | Play | Skip |
   | Break · Running | `Short break · {break_min} min` | rest | `INK` | `Stretch, drink some water` | Pause | Skip |
   | Break · Paused | `Break paused` | rest | `TEXT_3` | `Stretch, drink some water` | Play | Skip |

3. N (P2) = number of `BlockRecord`s with today's local date + 1; G = `settings.daily_goal`. Until H1 exists, N = 1. When N > G, the chip reads `Focus · N today`.
4. With no current task in Focus states, the line is hidden and the column re-centres.
5. Main button: Pause → `Action::Pause`; Play → `Action::Resume` when Paused, `Action::Start` when Break · Ready. Third: Stop (two-step, T3) in Focus; Skip → `Action::Skip` (one click) in Break.
6. Time format `MM:SS` via the existing `format()`.

**Tests:** a table test from `(phase, status, warn, has_task, goal, done_today)` to `(chip, mood, time colour, line, main action, third action)` covering every row; the column fits at heights 520 and 640.

**Verify:** start a 1-minute focus (set `focus_min` to 1 in settings.json for testing) and watch Focus → last minute → Time up → Break; compare each with screens 2, 4, 5, 6; pause both phases (3, 12).

---

## T3 · Two-step stop · S

*Note: T1 already built the arming, expiry and phase-change clearing in `screens/timer.rs`. T3 adds the caption and the Armed button look.*

**Depends on:** T2.

**Acceptance criteria**
1. In Focus (Running or Paused), the first click on Stop arms it for `motion::ARMED` (2 s): the button becomes `Armed` (filled Primary, white ×) and the caption "Click stop again to end this block" (Caption, `TEXT_ACCENT`) appears under the controls (screen 13).
2. A second click within 2 s emits `Action::Stop`; after 2 s the button and caption return to normal.
3. A phase change clears the armed state.
4. The same rules apply in Pill mode (PL2's "Stop?" state uses the same `armed_until` in `UiState`).

**Tests:** port `stop_button_arms_then_stops` and `phase_change_clears_armed_stop` from `ui.rs` to the new screen; add "expires after 2 s".

**Verify:** compare with screen 13.

---

## T4 · Phase-end flash · S

**Depends on:** T2.

**Acceptance criteria**
1. When the UI receives a flash (the existing `flash` slot), the window body glows once: an `ACCENT_SOFT` outer glow following `motion::flash_envelope` over `motion::FLASH` (600 ms; 120 ms with Reduce motion).
2. The flash does not drive the mascot: its still pose follows the snapshot's mood (M2 dropped 2026-12-04).
3. Sound is unchanged (the audio thread already plays it).

**Tests:** existing `motion.rs` tests still pass; a flash sets `flash_until` and is cleared after the duration.

**Verify:** let a 1-minute block end.
