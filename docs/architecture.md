# Architecture

Tamatisi is a Linux-only desktop timer built in Rust. `eframe`/`egui` draws one
native window that opens as a full window or shrinks to a pill; there is no
webview or JavaScript. Rust owns the timer, settings, tasks, history, X11 window
behavior, audio, tray, hotkey and session events.

For installation and day-to-day use, see [`README.md`](../README.md). The visual
design system (tokens, icons, the FigCraft file) is in
[`design/`](../design/README.md).

## Overview

| Layer | Technology | Responsibility |
|---|---|---|
| UI | `eframe` / `egui` | Draw Window mode (`ui/screens/`, `ui/widgets/`) and Pill mode (`ui/pill.rs`); handle hover, clicks, drag and focus |
| Theme | `ui/theme.rs` | Mirror `design/tokens.json`; hold the contrast test |
| Art | `resvg` | Rasterise the embedded icons, mascot and tomato dial into cached textures |
| Core | Rust | Pure timer, settings, task and history types and operations in `domain/`; JSON files and writer threads in `store/` |
| Desktop | X11 / XWayland | Window hints, stacking, position, input shape, fullscreen and work-area watcher |
| Tray | `ksni` | StatusNotifierItem menu and tooltip |
| Glass (paused) | `ui/glass.rs`, `ui/backdrop.rs` | Optional translucent surfaces over a blurred desktop |
| Build | Cargo + Bun scripts | Rust binary; Bun only runs `package.json` scripts |

There is no network access. Fonts, sounds, icons, mascot art and the dial are
embedded at compile time from `assets/`.

## Project map

| Path | Role |
|---|---|
| `src/main.rs` | Thin entry point: calls `tamatisi::run()` |
| `src/lib.rs` | Crate root: module list, the public core re-exports, and `run()` (arg handling, single instance, settings, `eframe::run_native`) |
| `src/app.rs` | `TamatisiApp`, `eframe::App`, mode switching, close/quit, position saving, event wiring |
| `src/runtime.rs` | 250 ms tick thread, `RuntimeSignal`, phase-end flash/audio/history |
| `src/events.rs` | `AppEvent` shared by the tray, X11, history writer and instance code |
| `src/domain/` | Pure core: no `egui`, no filesystem and no clock access |
| `src/domain/engine.rs` | Pure timer state machine. No I/O or clock access |
| `src/domain/settings.rs` | Settings types, defaults and validation |
| `src/domain/tasks.rs` | Today's task model and pure operations |
| `src/domain/history.rs` | Finished block record and the pure seven-day aggregations |
| `src/store/` | Persistence adapters around the domain types |
| `src/store/fsutil.rs` | XDG data directory and atomic file replace |
| `src/store/settings.rs` | `settings.json` load/save and atomic writes |
| `src/store/tasks.rs` | `tasks.json` load, quarantine and the coalescing writer |
| `src/store/history.rs` | `history.jsonl` load and the append-only writer |
| `src/ui/` | `egui` UI layer for both modes |
| `src/ui/mod.rs` | Window mode: screen routing, top bar, flash, Esc, close-to-pill |
| `src/ui/pill.rs` | Pill view state and frame entry (`PillView`, `show`, input); children hold the rest |
| `src/ui/pill/model.rs` | Pill states, copy and style, pure layout and width/fade motion |
| `src/ui/pill/draw.rs` | Pill painting: measured text, controls, right-click menu |
| `src/ui/pill/tests.rs` | Pill unit tests, beside the code |
| `src/ui/screens/` | One module per Window-mode screen: `mod`, `timer`, `tasks`, `stats`, `settings` and `top_bar` |
| `src/ui/screens/timer.rs` | Timer screen drawing: Home and running layouts, controls, task card |
| `src/ui/screens/timer/model.rs` | Timer state, the copy of each running state, and the Home card rows |
| `src/ui/screens/timer/layout.rs` | Pure Timer layout geometry for Home and running states |
| `src/ui/screens/timer/tests.rs` | Timer screen unit tests, beside the code |
| `src/ui/widgets/` | Shared kit, one module per widget: `mod`, `chip`, `countdown`, `gallery`, `popover`, `ring`, `round_button`, `slider`, `stepper`, `tabs`, `task_row`, `text_button`, `text_input`, `toggle` and `tooltip` |
| `src/ui/theme.rs` | Colour, type, space, radius, icon, size, shadow and motion constants; token-match and contrast tests |
| `src/ui/fonts.rs` | Embedded Montserrat ExtraBold, Nunito Sans and Gaegu Bold families |
| `src/ui/icons.rs` | Embedded UI icons, rasterised through `art.rs` |
| `src/ui/art.rs` | SVG texture cache and the tomato dial art |
| `src/ui/brush.rs` | Hand-drawn pen strokes and meshes |
| `src/ui/mascot.rs` | Mascot art, moods, the still drawing and cache, and the Home half-face |
| `src/ui/motion.rs` | The phase-end flash envelope |
| `src/ui/glass.rs` | Glass surfaces, look resolution and the `GLASS_PAUSED` switch |
| `src/ui/backdrop.rs` | Backdrop public frame/preference API, service and worker start |
| `src/ui/backdrop/wallpaper.rs` | Wallpaper discovery and parsing for GNOME, Cinnamon, MATE, KDE, Xfce, feh and nitrogen |
| `src/ui/backdrop/render.rs` | Image decode, placement, blur, composition and the textured glass mesh |
| `src/ui/backdrop/capture.rs` | Screen-capture timing, reply parsing and the Screenshot portal call |
| `src/ui/backdrop/worker.rs` | Backdrop worker: source, capture clock, layers and job loop |
| `src/ui/backdrop/tests.rs` | Backdrop unit tests, beside the code |
| `src/ui/window_icon.rs` | Decodes the embedded tomato PNG for the taskbar and Alt-Tab icon |
| `src/ui/a11y_tests.rs` | Accessibility tests: Tab order, labels, focus rings and hit targets |
| `src/ui/debug_state.rs` | Debug builds only: frozen states for FigCraft comparison |
| `src/platform/` | OS and process adapters that do I/O or make OS calls |
| `src/platform/audio.rs` | Dedicated rodio thread and embedded WAV playback |
| `src/platform/tray.rs` | ksni tray menu, icon and live tooltip |
| `src/platform/x11.rs` | Window hints, stacking, input shape, monitor clamp, fullscreen and work area |
| `src/platform/session.rs` | logind suspend/lock and ScreenSaver signals |
| `src/platform/hotkey.rs` | Global `Ctrl+Alt+P` |
| `src/platform/autostart.rs` | XDG autostart desktop file |
| `src/platform/single_instance.rs` | Unix socket and second-launch show event |
| `tests/` | Integration tests against the public API: engine sequences, settings JSON, history aggregation and the pure task operations |
| `assets/` | Fonts, sounds, icons, mascot art and the dial |
| `design/` | Design system: tokens, icons, FigCraft file, tools |
| `packaging/` | Desktop entry, AppStream metainfo, hicolor icons and their render script |

## Runtime flow

1. `lib.rs::run` acquires the single-instance socket, loads and creates
   `settings.json`, syncs autostart, builds the engine from the saved lengths,
   starts the audio thread and creates the event channels.
2. The window opens hidden. The history file is loaded and its writer started
   before the app object is built. `TamatisiApp::new` installs the fonts, starts
   the X11, tray, hotkey and session threads, and starts the backdrop worker
   only when `TAMATISI_GLASS` enables Frost or Backdrop (a default flat launch
   skips it). Tasks are loaded, unfinished ones are rolled over to today, and
   their writer starts.
3. `src/runtime.rs` wakes every 250 ms, drains `RuntimeSignal` values (suspend or
   toggle), calls `engine.tick(now)`, and requests a repaint when the snapshot
   changes.
4. When a phase ends, the tick thread stores the phase for the flash, sends it
   to the audio thread and requests a repaint. A finished focus block is also
   sent to the history writer with its configured minutes and the current task
   id, after the engine lock is released.
5. `TamatisiApp::logic` positions the window once, shows it after the first
   backdrop capture when the glass asks for one (and at once otherwise,
   including a default flat launch), turns a window close into a switch to the
   pill, drains `AppEvent` values, advances the mode fade, and saves the
   position 800 ms after a move stops.
6. `TamatisiApp::ui` reads one snapshot, updates the tray tooltip when its text
   changes, copies the settings, and draws either Pill mode (`src/ui/pill.rs`) or
   Window mode (`src/ui/mod.rs`). Clicks become `Action` values, which `app.rs` applies
   to the engine, the mode, the screen or the settings.
7. The tray reads its own engine snapshot for the tooltip. A second launch sends
   `show` over the Unix socket and exits.

The engine mutex is never held across a file write or a channel send. The tick
thread clones the snapshot, drops the lock, then requests a repaint. The UI
thread copies the settings before drawing.

## Timer state machine

The engine has two phases and three statuses:

- Phase: `Focus` or `Break`
- Status: `Ready`, `Running`, or `Paused`

```mermaid
stateDiagram-v2
    state "Focus Ready" as FocusReady
    state "Focus Running" as FocusRunning
    state "Focus Paused" as FocusPaused
    state "Break Ready" as BreakReady
    state "Break Running" as BreakRunning
    state "Break Paused" as BreakPaused

    [*] --> FocusReady
    FocusReady --> FocusRunning: start
    FocusRunning --> FocusPaused: pause
    FocusPaused --> FocusRunning: resume
    FocusRunning --> BreakReady: 0:00
    BreakReady --> BreakRunning: start
    BreakRunning --> BreakPaused: pause
    BreakPaused --> BreakRunning: resume
    BreakRunning --> FocusReady: 0:00 or skip
    FocusRunning --> FocusReady: stop
    FocusPaused --> FocusReady: stop
    BreakReady --> FocusReady: stop or idle
    BreakPaused --> FocusReady: stop or idle
```

Rules:

- Defaults are 25 minutes of focus, 5 minutes of break, and a 15-minute idle
  reset. Settings clamp them to 1–120, 1–60 and 1–120 minutes.
- A phase never starts by itself. At `0:00`, the engine moves to the next phase
  in the Ready state and emits one phase-end event.
- Remaining seconds round up, so `0:00` appears only at the true end.
- The warning state is true only for Focus Running with 60 seconds or less. It
  is false in Break and false while paused.
- Idle time in Break Ready or Break Paused resets to Focus Ready after the idle
  timeout. A paused focus block keeps its remaining time until the user resumes
  or stops it. Focus Ready and Running are not reset.
- Lock, logoff, and suspend send a suspend signal. A running timer pauses and
  stays paused on return; a paused focus block keeps its remaining time. A tick
  gap over 2 seconds is treated as an unseen suspend.
- Stop returns to Focus Ready from any state. Skip returns to Focus Ready from
  Break and does nothing in Focus.
- A length change applies at once to a Ready phase and from the next phase while
  one is running or paused.
- Every time-dependent engine method takes `now: Instant`. The engine never
  calls `Instant::now()` itself.

## The two modes

One X11 window changes size, place and hints. Both modes use the `Normal`
window type; behavior comes from `_NET_WM_STATE`, `WM_HINTS` and the input
shape.

### Window mode

- 483 × 640 logical px, frameless, non-resizable, transparent, focusable.
- The app removes `_NET_WM_STATE_ABOVE`, `_STICKY`, `_SKIP_TASKBAR` and
  `_SKIP_PAGER` and sets `WM_HINTS.input = 1`, so the window is an ordinary
  window in the taskbar and Alt-Tab.
- It has no always-on-top state and is never restacked by the app.
- Drag by empty space in the top bar; the UI sends `_NET_WM_MOVERESIZE`.
- Its height follows the work area: full when it fits with 32 px to spare,
  otherwise work area − 32, never below 520 px.
- Closing the window shrinks it to the pill. The app's own Quit close goes
  through.
- The saved position is `window_pos`.

### Pill mode

- The window is the widest pill state plus 48 px wide and 56 + 48 px high. The
  capsule is 56 px high and sits at 24, 24.
- The app sets `_NET_WM_STATE_ABOVE`, `_STICKY`, `_SKIP_TASKBAR` and
  `_SKIP_PAGER`, puts the window on all desktops, sets `WM_HINTS.input = 0`, and
  restacks it above. The hints are re-applied every 2 seconds.
- The X11 input shape is the pill's rectangle, so clicks in the transparent
  margin reach the window below. While the right-click menu is open, the menu's
  rectangle is added to the shape and the window grows right and down to hold
  it.
- Drag the pill body. Double-click, the Expand button or the menu opens Window
  mode.
- Hiding for fullscreen windows applies to Pill mode only.
- The saved position is `pos`.

### Switching and position

A switch fades the content out over `motion::STATE` (180 ms, or 120 ms with
Reduce motion), changes the size, place and hints, then fades in. There is no
slide. The screen in use is kept.

Both modes default to the top-right of the primary monitor with a 16 px margin.
Saved positions are egui points, clamped onto a monitor using the current scale
factor. A move is saved 800 ms after it stops.

## Screens and visual states

### Window mode

| Screen | What it shows |
|---|---|
| Timer · Home | Tomato dial with the focus length, task input, a task card with To-do/Completed tabs and "See all", Music/Start/Stop controls, and the half-face mascot |
| Timer · running | A status chip, the mascot, the countdown or "Time up!", the current task, and Music, main and Stop/Skip controls. Stop's caption appears while armed |
| Tasks | Today's To-do or Completed tasks, an input, a summary card, and rows with complete, edit, delete and drag-to-reorder |
| Stats | This week: To-do and Completed totals, a summary line, and a bar chart of the last seven days with a per-day tooltip |
| Settings | Timer, Sound and Window groups: lengths, daily goal, sound and volume, Start with Linux, Hide in full screen, Pill position, Reduce motion |
| Top bar | Timer and Stats tabs on the left; Settings and Mini on the right; drag from empty space |

The top bar's Settings button shows a pressed square while Settings is open.
Tasks opens from "See all". Esc returns to the Timer from Tasks, Stats or
Settings unless a text field had focus; it does nothing on the Timer.

### Pill mode

| State | Content | Controls |
|---|---|---|
| Focus · Ready | Empty ring, `25:00`, "Ready to focus" | Start, Expand |
| Focus · Running | Ring fills with progress, time; no line | None until hovered |
| Focus · Running, hovered | As running | Pause, Stop, Expand |
| Focus · Stop armed | "Click again to stop" | Pause, armed Stop, Expand |
| Focus · Paused | Dim time, "Paused" | Resume, Expand |
| Focus · last minute | Red time, "Almost done" | None until hovered, then Pause, Stop, Expand |
| Break · Ready | Full ring, "Time up!", "N min of focus" | Start break, Skip break, Expand |
| Break · Running | Soft-red ring, outline tomato, "Short break" | None until hovered |
| Break · Running, hovered | As running | Pause, Skip break, Expand |
| Break · Paused | "Break paused" | Resume, Expand |

The right-click menu has Expand, Settings… and Quit. Esc or a click outside
closes it. The pill never shows a task name.

### Flash and mascot

At a phase end, Window mode draws a soft `ACCENT_SOFT` band just inside the
window edge; Pill mode draws a pen ring that swells out from the capsule and
fades. Both use `motion::FLASH` (600 ms); Reduce motion shortens both the
window's band and the pill's ring to `motion::MICRO` (120 ms).

The mascot has five moods: calm, question, worried, time-up and rest. Each is
one still SVG in `assets/art/mascot/`, drawn as it is with no animation: the
full mascot on the Timer screen's running layouts and the calm half-face on
Home. A mood change swaps the still. The four key poses per mood stay under
`assets/art/mascot/animations/` as design material; the app does not embed or
draw them. The normal tick cadence is 250 ms, and painting the mascot requests
no repaint of its own.

Motion tokens are in `theme::motion`: micro 120 ms, controls 160 ms, state
180 ms, dot pulse 180 ms, width 300 ms, breath 400 ms, reveal 420 ms, flash
600 ms, armed 2 s, hover hold 100 ms and double-click 400 ms.

## Look and theme

`src/ui/theme.rs` mirrors `design/tokens.json` by hand, and a test fails when the two
drift. It holds:

- colours: window, Paper, Sand, Surface, Ink, Text 2/3, text accent, Primary and
  its hover/soft variants, icon colours, borders and data colours;
- type: display, headline, title, subtitle, body, caption, micro and dial;
- space, radius, icon size, component sizes, the raised shadow and motion.

The fonts are Montserrat ExtraBold for the countdown and headlines, Nunito Sans
in four weights for the UI, and Gaegu Bold for the duration on the tomato dial.
The countdown uses natural digit spacing.

### Solid, Frost and Backdrop

With `GLASS_PAUSED = true` in `src/ui/glass.rs`, every surface draws the flat Solid
look unless `TAMATISI_GLASS` overrides it:

- **Solid** (the default): window `#EDE8E6`, panels `PANEL_SOLID` `#DFD9D4`,
  pill Paper `#FFFFFF`; fully opaque.
- **Frost** (`TAMATISI_GLASS=frost`): the window is 98.8 % opaque, the pill
  about 90 %, panels stay opaque Surface, and the surfaces keep the hand-drawn
  Ink outline and Primary-soft echo. The pill gains its raised shadow.
- **Backdrop** (`TAMATISI_GLASS=backdrop` or `blur`): window 80 %, panels 55 %
  and pill 50 % over a blurred crop of the desktop, plus the same outline and
  echo.

`src/ui/backdrop.rs` builds the crop off the UI thread, but only when
`TAMATISI_GLASS` enables Frost or Backdrop; a default flat launch skips all of
this and shows immediately. It reads the wallpaper (GNOME, Cinnamon, MATE, KDE,
Xfce, feh or nitrogen), decodes it, lays it on the window's monitor and blurs
it at a quarter of the screen resolution. It can also take a screen capture
through `xdg-desktop-portal`'s Screenshot interface. When a capture is wanted,
the default is the capture, with the wallpaper until it works and after a
refusal or failure, and the window waits up to 3 seconds for the first capture
before it shows. `TAMATISI_BACKDROP=wallpaper` skips the portal. The capture
file is read and deleted at once.

Panel text stays readable in every look. The contrast table and its two known
failures (the break ring's soft-red arc and the soft-red focus ring) are in
[`docs/workflows/contrast.md`](workflows/contrast.md).

## Accessibility

`accesskit` is enabled in `Cargo.toml`. Enabling it also turns on winit's
Wayland backend, so `lib.rs` forces the X11 backend with
`EventLoopBuilderExtX11::with_x11()`.

- Every icon-only button carries a label: Start, Pause, Resume, Stop, Skip
  break, Sound on/off, Shrink to pill, Open window, Settings, Timer, Stats, Edit
  task, Delete task and Complete task.
- Reordering tasks is pointer-only: the grip is `Sense::DRAG` with no role,
  label or focus ring, so it is not a keyboard stop and has no accessible
  action. There are no keyboard Move up/down controls. The grip is also drawn
  only while the row shows its actions.
- Buttons are focusable and draw a focus ring; Space and Enter activate them.
  Esc is handled at the window level.
- Small controls draw a hit area of at least 32 × 32 logical px where the shape
  itself is smaller (round buttons, the toggle, the stepper). Task-row Edit and
  Delete are the exception: `action_hit` keeps the 22 px action column and
  subtracts 1 px so neighbouring columns do not overlap, so their hit area is
  21 × 32 logical px, not 32 × 32. That is below the project's 32 px rule and is
  recorded here rather than hidden.
- The contrast test in `src/ui/theme.rs` checks every text and icon pair against WCAG
  AA, including translucent fills composited over Paper and Ink.

The pill asks the window manager not to give it keyboard focus
(`WM_HINTS.input = 0` in `src/platform/x11.rs`), so Tab, Space and Esc on the pill
depend on the window manager. Keyboard access is verified in Window mode and
in the in-process tests only.

The full Tab order, the focus rings on every screen, the hit targets in every
screen and Orca output have not been verified on a real desktop yet; the
[manual QA checklist](workflows/manual-qa.md) covers them.

## Files

### Settings

`~/.config/tamatisi/settings.json` is created on first launch. The fields,
defaults and ranges are in [README's Settings section](../README.md#settings).
Writes are atomic. A missing file uses defaults; a corrupt file is reported and
defaults are used in memory, while an update refuses to overwrite it. The
Settings screen changes the shared copy at once (and the engine for a length
change), then saves 300 ms after the last change. Tray toggles save at once.
The file is read at start.

### Tasks and history

Both live under `$XDG_DATA_HOME/tamatisi` (default `~/.local/share/tamatisi`);
the file paths are in [README's Data files](../README.md#data-files).

- `tasks.json`: versioned, holds all tasks with their day, order, pomodoro count
  and completion time. A writer thread coalesces bursts of saves over 300 ms.
  Unfinished tasks roll over to the local day. A corrupt or newer file is moved
  aside as `tasks.json.bad-<unix time>`.
- `history.jsonl`: one JSON object per line, append only, for every finished
  focus block. Each record has `ended_at` (local time), `minutes` (the block's
  configured length) and the current `task_id`, if any. The stats screen
  aggregates the last seven local days.

## Linux behavior

- **Display:** built with the eframe `x11` feature and forced to the X11 winit
  backend. The app requires `DISPLAY` and runs through XWayland on a Wayland
  desktop. Native Wayland is not supported.
- **Window type:** frameless `Normal` in both modes.
- **Pill hints:** above, sticky, skip-taskbar, skip-pager, all desktops, no
  keyboard focus, restacked above, every 2 seconds.
- **Window hints:** the four states removed, `WM_HINTS.input = 1`.
- **Input shape:** the whole window in Window mode; the pill and open menu in
  Pill mode.
- **Dragging:** `_NET_WM_MOVERESIZE` with the root pointer position, because
  egui's `StartDrag` is a no-op when the window has no focus.
- **Position:** saved positions are egui points. RandR monitors are converted to
  points with the current scale factor before clamping. Moves are saved 800 ms
  after they stop.
- **Fullscreen:** every 2 seconds the app reads `_NET_ACTIVE_WINDOW` and its
  `_NET_WM_STATE`. If Hide in fullscreen is on and the fullscreen window
  overlaps the pill's monitor, the pill hides. Window mode never hides.
- **Work area:** `_NET_WORKAREA` of the current desktop, converted to logical
  px, sets the Window mode height.
- **Tray:** `ksni` StatusNotifierItem. If the watcher appears after startup, the
  tray registers then; without a watcher the app continues. The tooltip follows
  the engine state.
- **Hotkey:** `global-hotkey` grabs `Ctrl+Alt+P`. It is an X11 grab, so it may
  not fire while a native Wayland app has focus.
- **Lock and suspend:** blocking `zbus` subscriptions to logind
  `PrepareForSleep` and the session `Lock` signal, plus the GNOME and
  freedesktop ScreenSaver `ActiveChanged` interfaces. Missing services are
  logged and ignored.
- **Autostart:** writes or removes its own marked
  `~/.config/autostart/tamatisi.desktop` atomically. A desktop file without the
  marker belongs to the user: enabling refuses to overwrite it (the toggle goes
  back) and disabling leaves it alone.
- **Single instance:** a Unix socket in `XDG_RUNTIME_DIR` when it is set and the
  path fits; otherwise in `~/.cache/tamatisi` (created mode 0700), and only
  when there is no cache directory in `$TMPDIR/tamatisi-<uid>`. A second launch
  sends `show` and exits. The cache fallback means a cache cleaner can remove
  the socket while the app runs, which is one reason a stale socket is retried.
- **Audio:** a dedicated `rodio` thread plays embedded WAV files. A missing
  audio device is logged and the app continues.

## Tests

Prerequisites and the build and run commands are in
[README's Build and run](../README.md#build-and-run); the check command is in
[CONTRIBUTING](../CONTRIBUTING.md#making-a-change).

The tests cover pause and resume accuracy, deadline transitions, late ticks,
idle reset, suspend behavior, warning thresholds, rounding, stop, skip, toggle,
invalid calls, config changes, settings sanitizing, embedded sounds, autostart
quoting, task operations and roll-over, history aggregation, the theme-to-token
match, contrast, window and pill layout, mode switching, Esc routing, the
mascot stills and their cache, and the Start, Stop and accessibility
interactions.

Unit tests live beside the code. The top-level `tests/` suite links the library
and drives only its public API, without a window, a network call or the real
home directory: the engine through explicit instants, settings JSON round trips
and clamping, history aggregation with fixed dates, and the pure task
operations.

What tests cannot cover is in the [manual QA checklist](workflows/manual-qa.md):
the window manager, tray host, sound device, Orca, display scaling and the glass
overrides.
