# Context: what we build and how it fits together

## 1. What changes

| Today (v0.1) | After the redesign |
|---|---|
| One 284 × 106 transparent window that is always a dark glass pill | One app with **two modes** in one native window: **Window mode** (483 × 640, 17 screens in this release) and **Pill mode** (56 px high, 10 states) |
| Timer only | Timer, **tasks** (today's to-do and completed), **stats** (last 7 days), **settings** screen |
| Dark smoked glass; Inter and JetBrains Mono | Light, warm, **hand-drawn**, **frosted** look; Montserrat ExtraBold and Nunito Sans |
| Geometric shapes | Wobbly pen-stroke outlines, rings and buttons (Rust port of `design/tools/brush.py`) |
| No mascot | A tomato mascot with five moods, each shown as a still pose |
| Settings through the tray and `settings.json` only | Settings screen, tray kept |

**The timer engine does not change.** Two phases (Focus, Break), three
statuses (Ready, Running, Paused), the 60 s warning in the last minute of a
running focus block, idle reset, suspend handling, two-step stop and break
skip all behave exactly as today (`docs/architecture.md`, "Timer state machine").

## 2. Design-to-state map

The FigCraft **Screens** page holds the window screens (numbered labels above
each); the **Pill** page holds the pill states. Pick what to draw from this table.

| Engine phase · status | Extra condition | Window screen | Pill state |
|---|---|---|---|
| Focus · Ready | today has open tasks | 1 · Home | Ready |
| Focus · Ready | no open tasks today | 15 · Home · No tasks | Ready |
| Focus · Ready | task input has keyboard focus | 16 · Home · Adding a task | Ready |
| Focus · Running | `warn == false` | 2 · Focus | Focus (Focus · hover on hover) |
| Focus · Running | `warn == true` (last 60 s) | 4 · Almost done | Almost done |
| Focus · Running or Paused | stop armed (first click, 2 s) | 13 · Stop? | Stop? |
| Focus · Paused | — | 3 · Paused | Paused |
| Break · Ready | (a focus block just ended) | 5 · Time up | Time up |
| Break · Running | — | 6 · Break | Break (Break · hover on hover) |
| Break · Paused | — | 12 · Break paused | Break paused |
| any | `settings.sound == false` | music button shows `music-muted` (14 · Sound off) | — |
| — | Tasks screen | 7 · Tasks, 8 · Tasks · Completed, 17 · Tasks · Editing | — |
| — | Stats screen | 11 · Stats · This week, 18 · Stats · No data | — |
| — | Settings screen | 19 · Settings | — |

Screens 9 (calendar) and 10 (stats by hour) are **not** in this release
([later.md](later.md)).

**Stop and skip rules (from today's code, unchanged):**
- In **Focus** (Running or Paused) the third control is **Stop** (×). The first click arms it for 2 s; a second click within 2 s calls `engine.stop()`. A phase change clears the armed state.
- In **Break** (Ready, Running or Paused) the third control is **Skip**. One click calls `engine.skip()`; there is no arming.
- In **Focus · Ready** the third control shows Stop as a normal Outline button (design screen 15) and does nothing.

## 3. Technical decisions (adopted)

All are recorded in `docs/decisions.md`. If building proves one wrong, stop and
propose a replacement; do not drift.

| # | Decision | Why |
|---|---|---|
| D1 | **One native window that morphs** between Window mode and Pill mode | `x11.rs` finds the window by PID and owns hints, input shape, drag and full-screen checks for exactly one window. Two egui viewports would double all of that |
| D2 | **SVG to texture with `resvg`** (default features off, so no text rendering), cached by (asset, physical px size, tint) | The icons are SVG; crisp at any scale; recolour by replacing `currentColor` before parsing |
| D3 | **Hand-drawn shapes as meshes** from a Rust port of the brush: stroke outlines become triangle strips, blobs become triangle fans | egui fills only convex paths; strips and fans need no triangulation crate. Seeded randomness keeps shapes stable between frames |
| D4 | **Mascot motion by transforms** on the placeholder now (squash, leaf rotation, blink); sprite sheets only when original art exists (M1, deferred) | The placeholder is drawn in code, so transforms are cheap and need no assets |
| D5 | **Glass adapts to the desktop**: Frost (compositor present; more opaque fills because nothing blurs) or Solid (no compositor). KDE blur is later | Only KWin offers blur; GNOME, the maintainer's desktop, never blurs |
| D6 | **User data** in `$XDG_DATA_HOME/tamatisi/` (`dirs::data_dir()`): `tasks.json` (atomic rewrite) and `history.jsonl` (append-only) | Settings stay in `~/.config`; user data belongs in the data dir; appends cannot corrupt earlier lines |
| D7 | **Window mode is a normal, focusable window** (taskbar, Alt-Tab, not on top). **Pill mode** adds the states *above*, *sticky*, *skip taskbar*, *skip pager* and sets the WM input hint to "no focus". The X11 window type is **Normal in both modes** | Window managers do not reliably accept a window-type change after the window is mapped, so the pill's behaviour comes from `_NET_WM_STATE` and `WM_HINTS`, which can change at any time |
| D8 | **`src/ui/theme.rs` written by hand**, guarded by a test that compares it with `design/tokens.json` | Readable constants, no build script, no drift |
| D9 | **`chrono`** 0.4.45 (features `clock`, `serde`) for local dates | "Today" and per-day stats need the local time zone |

Approved new crates: `resvg` (and the `tiny-skia` it re-exports) and `chrono`.
Pick the newest versions that build with the current toolchain and `eframe 0.37`.

## 4. Product decisions

| # | Decision |
|---|---|
| P1 | Mascot, Home half-face and dial art follow third-party mock-ups and **never ship** (not in the repo, not in the binary). The app draws a **placeholder mascot** and a **plain dial** with our own brush |
| P2 | **Daily goal** setting `daily_goal` (default 4, range 1–12). The Focus chip reads `Focus · N of G` where N = focus blocks finished today + 1; when N > G it reads `Focus · N today` |
| P3 | Task rows show **pomodoros spent**: `Today · 2 pomodoros`, `Today · 1 pomodoro`, `Today · No pomodoros yet`. Card summary: `6 tasks · 9 pomodoros` (`1 task`, `1 pomodoro` in the singular) |
| P4 | Only the pill stays on top (D7) |
| P5 | Right-click on the pill opens a menu: **Expand**, **Settings…**, **Quit** |
| P6 | **See all** on the Home task card opens the Tasks screen |
| P7 | **Reduce motion** setting: fades and flashes shorten to 120 ms; the mascot stays still with or without it since 2026-12-04 |
| P8 | **Tasks are for today only.** Unfinished tasks from earlier days roll over to today. No week strip, no calendar |
| P9 | **Stats show the last 7 days only** |
| P10 | **Gaegu is dropped**; the dial label uses `typography.dial` = Montserrat ExtraBold 24 |
| P11 | **Two glass looks** now (Frost, Solid); KDE blur later |
| P12 | The design file is committed **only at milestone ends**, with no third-party-derived art |
| P13 | Generated edit JSON is **not committed** when a generator exists |
| P14 | **Closing the window** (Alt+F4, or the WM's close) in Window mode **shrinks it to the pill** instead of quitting. Quit is in the tray menu and the pill's right-click menu |
| P15 | If the screen's work area is shorter than the window, the window height shrinks to fit (never below 520 logical px) and the task list and settings scroll |

## 5. Desktop support and testing

Tamatisi must run on any Linux desktop with X11 or XWayland. What differs per
desktop is look and behaviour: whether a compositor runs, how strictly the
window manager honours *above*, *skip taskbar*, input shapes and moves of
undecorated windows, and XWayland versus a real X server.

| Tier | Who | Setup | When |
|---|---|---|---|
| 1 | Maintainer, by hand | Ubuntu 26.04, GNOME on Wayland (the app runs through **XWayland**; Mutter is the compositor; **nothing blurs**), one 1920 × 1080 screen at **100 %** and at **150 %** | End of each milestone, with `docs/workflows/manual-qa.md` |
| 2 | CI (Q4) | GitHub Actions `ubuntu-latest`, Xvfb, openbox, **no compositor** | Every push and pull request |
| 3 | Anyone | Their own desktop, the same checklist, reports through the bug form | Any time |

Not covered by hand: two monitors (unit tests cover monitor clamping). Not
supported: native Wayland windows (unchanged).

## 6. Facts about the current code that matter

Read the code itself too; these are the traps.

| Fact | Where | Why it matters |
|---|---|---|
| The window is created as X11 type **Utility**, 284 × 106, transparent, undecorated, always on top, hidden until positioned | `main.rs`, `ViewportBuilder` | W1 changes the type to Normal (D7) and the size per mode |
| `apply_hints` runs **at start and every 2 s** and forces *above*, *sticky*, all desktops, WM input hint **0** (no focus) and restacks the window on top | `x11.rs::apply_hints`, called from `x11::run` | In Window mode this must **not** run, or the window floats and cannot take keyboard input. W1 makes it mode-aware |
| The input shape is a fixed rectangle at (24, 24), height 58, width from `input_width` | `x11.rs::set_input_region`, `main.rs` stores `ui.width()` clamped to 284 | Window mode needs the whole window; Pill mode needs the pill rectangle |
| Positions use fixed `WINDOW_WIDTH = 284`, `WINDOW_HEIGHT = 106` for clamping | `x11.rs` | Becomes per-mode geometry |
| Dragging uses `_NET_WM_MOVERESIZE` through `drag_tx` → `x11::initiate_move` because egui-winit skips `StartDrag` on no-focus windows | `x11.rs`, `ui::Action::Drag` | Reuse for the top bar and the pill |
| Settings changes go through `TamatisiApp::update_settings`: reload from disk, change, atomic save (temp file + rename), then update the shared copy | `main.rs`, `settings::save` | Reuse; extract the atomic write into a shared helper for tasks (K1) |
| `AppEvent` is `Copy` and carries tray, hotkey, instance and full-screen events | `events.rs` | New events must stay `Copy` (use ids and small enums, not strings) |
| Phase ends: the tick thread stores the phase in the `flash` slot and sends it to the audio thread | `runtime.rs` | H1 adds a channel here; never touch files in the tick loop |
| Skip is a single click; stop arms for 2 s; armed state clears on phase change | `ui.rs` (`armed_until`, `ARMED_SECS`) and its tests | Keep these semantics and port the tests |
| Background threads that cannot start (audio device, tray host, session bus) log and continue | `audio.rs`, `tray.rs`, `session.rs` | CI has none of these; the app must still start |
| UI tests drive egui with `RawInput` through a `frame` helper | `ui.rs` `mod tests` | The pattern for all interaction tests ([conventions.md](conventions.md#ui-interaction)) |

## 7. Target architecture

### Modules

| Module | New or changed | Responsibility |
|---|---|---|
| `engine.rs` | small change (S2) | Pure timer. Adds `set_config(cfg)` |
| `runtime.rs` | change (H1) | Tick loop; on `PhaseEnded(Focus)` sends a `BlockFinished` message (no I/O) |
| `theme.rs` | new (F1) | All design values as constants |
| `fonts.rs` | change (F2, Z2) | Registers Montserrat and Nunito Sans families |
| `fsutil.rs` | new (K1) | `write_atomic(path, bytes)`, `data_dir()`; used by settings, tasks, history |
| `brush.rs` | new, pure (F3) | Seeded random, curves, outlines, blobs, meshes, shape cache |
| `art.rs` | new (F4) | SVG → texture with `resvg`; LRU texture cache |
| `icons.rs` | new (F4) | `enum Icon`, embedded SVG bytes, `paint` helper |
| `glass.rs` | new (F5, W4) | Window, panel and pill surfaces; `Look` (Frost, Solid) |
| `widgets/` | new (F6) | `mod.rs` plus one file per widget |
| `screens/` | new (W3, T*, K*, H3, S3) | `top_bar.rs`, `timer.rs`, `tasks.rs`, `stats.rs`, `settings.rs` |
| `pill.rs` | new (PL*) | Pill layout, states and interaction (replaces the drawing in `ui.rs`) |
| `mascot.rs` | new (M0; M2 dropped 2026-12-04) | Mascot art, moods, still drawing and cache |
| `ui.rs` | change | `Mode`, `Screen`, `UiState`, `Action`, routing; shared `format()` |
| `tasks.rs` | new (K1) | Task model, pure operations, load/save, writer thread |
| `history.rs` | new (H1, H2) | Block records, load, writer thread, aggregation |
| `settings.rs` | change (S1) | New fields and sanitising |
| `x11.rs` | change (W1, W2, W4, W5) | Mode-aware hints, geometry, input shape, compositor check |
| `tray.rs` | change (S4) | New items |
| `events.rs` | change | New `AppEvent` variants (below) |
| `main.rs` | change | Wiring |

### UI state

```rust
// settings.rs (persisted; ui.rs re-uses it)
pub enum Mode { Window, Pill }

// ui.rs

pub enum Screen { Timer, Tasks { tab: TaskTab, editing: Option<u64> }, Stats, Settings }
pub enum TaskTab { ToDo, Completed }

pub enum Action {
    // engine
    Start, Pause, Resume, Stop, Skip,
    // window and mode
    Drag, Quit, ShrinkToPill, Expand, Go(Screen), OpenPillMenu,
    // tasks, settings: added by their stories
}
```

The timer layout (Home or running) is derived from the engine snapshot each
frame (section 2), never stored.

### Threads and messages

```text
tick thread (runtime.rs, 250 ms)
  Engine::tick(now) → snapshot changed → request_repaint
  PhaseEnded(phase) → flash slot, audio_tx
  PhaseEnded(Focus) → block_tx: BlockFinished { ended_at, minutes, task_id }   (H1)

history writer thread   block_rx → append line to history.jsonl (log on failure) → AppEvent::BlockFinished(record) to the UI
tasks writer thread     tasks_rx (whole TaskList snapshots) → write_atomic(tasks.json), coalescing bursts
x11 thread              hints and input shape per Mode; full-screen check; compositor check → AppEvent::Look(Look)
UI thread               reads snapshot, draws, turns input into Actions; owns TaskList and History in memory
```

The UI thread is the **only** owner of the in-memory `TaskList` and `History`.
Other threads send messages; they never lock those.

### New `AppEvent` variants

```rust
pub enum AppEvent {
    // existing: Show, Quit, SetSound(bool), SetAutostart(bool), SetHideFullscreen(bool),
    //           ResetPosition, OpenSettings, Fullscreen(bool)
    OpenWindow,                 // tray "Open Tamatisi" (S4)
    OpenSettingsScreen,         // tray "Settings…" (S4)
    Look(glass::Look),          // x11 compositor check (W4)
    WorkArea(u16),              // usable height of the current monitor, logical px (W1, P15)
    BlockFinished(history::BlockRecord), // history writer, after appending (H1, K5)
}
```

### Files on disk

| File | Owner | Format |
|---|---|---|
| `~/.config/tamatisi/settings.json` | `settings.rs` | JSON object; new fields default when missing (S1) |
| `~/.local/share/tamatisi/tasks.json` | `tasks.rs` | `{"version":1,"next_id":7,"tasks":[…]}`, written atomically |
| `~/.local/share/tamatisi/history.jsonl` | `history.rs` | one JSON object per line, append only |

```rust
// tasks.rs
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Task {
    pub id: u64,
    pub title: String,                            // trimmed, 1–120 chars
    pub day: chrono::NaiveDate,                   // day it belongs to (always today after rollover)
    pub order: u32,                               // position among open tasks of its day
    pub pomodoros: u32,                           // focus blocks finished while it was current
    pub done_at: Option<chrono::DateTime<chrono::Local>>,
}

// history.rs (Copy, so it fits in AppEvent)
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BlockRecord {
    pub ended_at: chrono::DateTime<chrono::Local>,
    pub minutes: u32,          // configured focus length of that block
    pub task_id: Option<u64>,
}
```
