# Architecture

Tamatisi is a Linux-only desktop timer built in Rust. `eframe`/`egui` draws the
pill; there is no webview or JavaScript. Rust owns the timer, settings,
X11 window behavior, audio, tray, hotkey, and session events.

For installation and day-to-day use, see [`README.md`](../README.md). The visual
design system (tokens, icons, the FigCraft file) is in [`design/`](../design/README.md).

## Overview

| Layer | Technology | Responsibility |
|---|---|---|
| UI | `eframe` / `egui` | Paint the pill, handle hover, clicks, drag, and flash |
| Core | Rust | Timer state, settings, X11 behavior, audio |
| Desktop | X11 / XWayland | Window hints, stacking, position, fullscreen watcher |
| Tray | `ksni` | StatusNotifierItem menu |
| Build | Cargo + Bun scripts | Rust binary; Bun only runs `package.json` scripts |

The app is a 284 x 106 logical-pixel transparent window. The visible pill is
58 px high and uses a fully rounded capsule shape. Fonts and sounds are bundled;
the app makes no network requests.

## Project map

| Path | Role |
|---|---|
| `src/main.rs` | App setup, `eframe::App`, event handling, wiring |
| `src/engine.rs` | Pure timer state machine. No I/O or clock access |
| `src/runtime.rs` | 250 ms tick thread, `RuntimeSignal`, phase-end audio |
| `src/ui.rs` | Pill painting, hover, drag, stop arming, flash |
| `src/settings.rs` | JSON load/save, validation, atomic writes |
| `src/audio.rs` | Dedicated rodio thread and embedded WAV playback |
| `src/tray.rs` | ksni tray menu and icon |
| `src/x11.rs` | Window hints, stacking, monitor clamp, fullscreen watcher |
| `src/session.rs` | logind suspend/lock and ScreenSaver signals |
| `src/hotkey.rs` | Global `Ctrl+Alt+P` |
| `src/autostart.rs` | XDG autostart desktop file |
| `src/single_instance.rs` | Unix socket and second-launch show event |
| `src/fonts.rs` | Bundled Inter and JetBrains Mono faces |
| `src/events.rs` | `AppEvent` shared by tray, hotkey, session, instance |
| `assets/` | Fonts, sounds, icons |
| `design/` | Design system: tokens, icons, FigCraft file, tools |

## Runtime flow

1. `main.rs` loads settings, builds `Engine::new(Config)`, creates the audio
   thread and the event channels, and acquires the single-instance socket.
2. `TamatisiApp::new` installs the bundled fonts and starts the X11, tray,
   hotkey, and session threads. It also starts the tick thread.
3. `runtime.rs` wakes every 250 ms. It drains `RuntimeSignal` values (suspend or
   toggle), calls `engine.tick(now)`, and requests a repaint when the snapshot
   changes.
4. When a phase ends, the tick thread stores a flash phase, sends the finished
   phase to the audio thread, and requests a repaint.
5. `TamatisiApp::logic` drains `AppEvent` values from the tray, fullscreen
   watcher, and second instance, saves the window position after a debounce,
   and requests another repaint. The hotkey and session threads send
   `RuntimeSignal` directly to the tick loop, so suspend and toggle do not wait
   for a UI pass.
6. `TamatisiApp::ui` reads a snapshot, paints the pill, and turns clicks into
   engine actions.
7. A second launch sends `show` over the Unix socket and exits.

The engine mutex is never held across a file write or a channel send. The tick
thread clones the snapshot, drops the lock, then requests a repaint.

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
    FocusPaused --> FocusReady: stop or idle
    BreakReady --> FocusReady: stop or idle
    BreakPaused --> FocusReady: stop or idle
```

Rules:

- Defaults are 25 minutes of focus, 5 minutes of break, and a 15-minute idle
  reset.
- A phase never starts by itself. At `0:00`, the engine moves to the next phase
  in the Ready state and emits one phase-end event.
- Remaining seconds round up, so `0:00` appears only at the true end.
- The warning state is true only for Focus Running with 60 seconds or less. It
  is false in Break and false while paused.
- Idle time in Paused, Break Ready, or Break Paused resets to Focus Ready after
  the idle timeout. Focus Ready and Running are not reset.
- Lock, logoff, and suspend send a suspend signal. A running timer pauses and
  stays paused on return. A tick gap over 2 seconds is treated as an unseen
  suspend.
- Stop returns to Focus Ready from any state. Skip returns to Focus Ready from
  Break and does nothing in Focus.
- Every time-dependent engine method takes `now: Instant`. The engine never
  calls `Instant::now()` itself.

## UI states and theme

### Visual states

| State | Content | Accent |
|---|---|---|
| Focus Ready | Hollow dot, `25:00`, Start button | Cream |
| Focus Running | Filled dot, time, 3 px progress track | Tomato |
| Focus Warn | Coral time and stronger glow at 60 seconds or less | Coral |
| Focus Paused | Filled dot, dim time, frozen track | Tomato at 50% |
| Break Ready | Leaf dot, “Break Time!”, `05:00 ready`, Start button | Leaf |
| Break Running | Filled leaf dot, time, progress track | Leaf |
| Break Paused | Filled leaf dot, dim time, frozen track | Leaf at 50% |

Geometry and interaction:

- Window: 284 x 106 px, transparent, with the pill at 24 px from the left and
  top edges.
- Pill height: 58 px. Widths: 172 px at rest, 236 px on hover, 210 px in Ready
  states.
- The pill widens on hover with a 300 ms ease-out and a 100 ms leave grace.
  Controls fade in over 160 ms and slide 4 px.
- The Start button is a cream capsule with a subtle top/bottom band, no
  shadow, and `#8F1D18` text. On hover it gains a 1 px `#8F1D18` rim at 30%
  plus a 5% warm overlay.
- Stop is two-step: the first click arms “Stop?” for 2 seconds; the second click
  confirms. A 2 px blush underline drains for the armed duration. During a
  break, the same button is Skip.
- Right-clicking the pill quits immediately. This is the fallback when no tray
  host is available.
- The progress track is 3 px high, inset 22 px from the sides and 7 px from the
  bottom. The fill glides between one-second snapshots over 300 ms.
- The phase-end flash is a one-shot 600 ms glow plus a 1.5% horizontal breath.
  There are no looping animations and no `backdrop-filter`.

### Motion

- Tokens: micro 120 ms, state 180 ms, width 300 ms, reveal 420 ms, flash
  600 ms, armed 2 s.
- Launch: one 420 ms fade/scale reveal. No window slide.
- Start: dot pop, track fade-in, Start fade-out.
- Pause/resume: dot, time, and track dim to 50% over 180 ms; play/pause glyphs
  crossfade.
- Phase end: flash + breath; track fill returns to 0 and fades; Start fades in.
- Break ready: leaf dot pop; title and sub-label rise 6 px and fade in.
- All motion is decorative: every state is readable without it.

### Material

The pill is a frosted capsule, not backdrop blur: a warm smoked body fill at
`rgba(42,26,24,0.90)`, one 1 px cream rim at 18%, and one soft outer shadow.
A single 2 px state-colored underlight sits at the bottom inside edge, inset
24 px: none in Focus Ready, tomato at 20% while running, 10% while paused,
leaf at 20% in break states, and coral at 22% for the warning. There is no
top-edge highlight, no glass band, and no bottom inner lip. X11 gives no
portable desktop blur, so the body stays opaque enough for text contrast on
any wallpaper.

### Palette

| Token | Value | Use |
|---|---|---|
| `--tomato` | `#F0432C` | Focus accent |
| `--coral` | `#FF8A74` | Focus warning accent |
| `--leaf` | `#6CC24A` | Break accent |
| `--cream` | `#FFF4EC` | Text and Start button |
| `--berry` | `#8F1D18` | Text on the cream Start button |
| `--blush` | `#F7B1B1` | Armed Stop text |
| `--bg` | `rgba(42,26,24,0.90)` | Frosted capsule body |
| `--bg-raised` | `rgba(255,244,236,0.07)` | Control wells |
| `--bg-raised-hover` | `rgba(255,244,236,0.14)` | Control hover |
| `--stroke` | `rgba(255,244,236,0.18)` | 1 px rim |
| `--trough` | `rgba(255,244,236,0.10)` | Progress track background |
| `--text` | `#FFF4EC` | Time and primary text |
| `--text-dim` | `rgba(255,244,236,0.60)` | Paused time and secondary text |

Typography:

- Inter for labels and buttons.
- JetBrains Mono for the time, with tabular numbers and a zero slash.
- Time: 22 px, weight 600. Start button: 13 px. “Break Time!”: 15 px. Ready
  sub-label: 10 px.
- Both families are bundled TTF files under `assets/fonts/`. There is no CDN.

## Linux behavior

- **Display:** built with the eframe `x11` feature only. The app requires
  `DISPLAY` and runs through XWayland on a Wayland desktop. Native Wayland is
  not supported.
- **Window type:** a frameless `Utility` window with skip-taskbar hints, sticky
  across desktops, and `_NET_WM_DESKTOP` set to all desktops.
- **No focus:** the app sets `WM_HINTS.input = false` and the `Utility` window
  type. Some window managers still focus the window on click; that is the
  compositor's choice.
- **Click-through margins:** the X11 input shape matches the current pill width,
  so the transparent 24 px margins pass clicks to the window below.
- **Dragging:** the UI sends a drag request to the X11 thread, which sends
  `_NET_WM_MOVERESIZE` with the root pointer position. This bypasses egui's
  `StartDrag`, which is a no-op when the window has no focus.
- **Always on top:** `_NET_WM_STATE_ABOVE` plus a `raise` every 2 seconds. The
  periodic raise is a fallback for window managers that drop the state.
- **Position:** saved positions are egui points. RandR monitors are converted to
  points with the current scale factor before clamping, so HiDPI placements
  stay on screen. The default is the top-right of the primary monitor with a
  16 px margin. Moves are saved 800 ms after they stop.
- **Fullscreen:** every 2 seconds, the app reads `_NET_ACTIVE_WINDOW` and its
  `_NET_WM_STATE`. If “Hide in fullscreen” is on and the fullscreen window
  overlaps the pill's monitor, the pill hides. Native Wayland fullscreen apps
  may not be visible in `_NET_ACTIVE_WINDOW`.
- **Tray:** `ksni` StatusNotifierItem. If the watcher appears after startup, the
  tray registers then; if no watcher ever appears, the app continues without a
  tray. The menu has Sound, Start with Linux, Hide in fullscreen, Reset
  position, Open settings file, and Quit.
- **Hotkey:** `global-hotkey` grabs `Ctrl+Alt+P`. It is an X11 grab, so it may
  not fire while a native Wayland app has focus.
- **Lock and suspend:** blocking `zbus` subscriptions to logind
  `PrepareForSleep` and the session `Lock` signal, plus the GNOME and
  freedesktop ScreenSaver `ActiveChanged` interfaces. Missing services are
  logged and ignored.
- **Autostart:** writes or removes its own marked
  `~/.config/autostart/tamatisi.desktop` atomically. A desktop file without the
  marker is left alone.
- **Single instance:** a Unix socket in `XDG_RUNTIME_DIR` (or the temp
  directory). A second launch sends `show` and exits.
- **Audio:** a dedicated `rodio` thread plays embedded WAV files. A missing
  audio device is logged and the app continues.

## Settings

The settings file is:

```text
~/.config/tamatisi/settings.json
```

It is created on first launch. A missing or corrupt file falls back to
defaults. Writes are atomic: a temporary file is written, then renamed over the
original.

```json
{
  "focus_min": 25,
  "break_min": 5,
  "idle_reset_min": 15,
  "sound": true,
  "volume": 0.6,
  "autostart": false,
  "hide_in_fullscreen": false,
  "pos": null
}
```

| Field | Default | Meaning |
|---|---:|---|
| `focus_min` | 25 | Focus length in minutes |
| `break_min` | 5 | Break length in minutes |
| `idle_reset_min` | 15 | Idle reset threshold in minutes |
| `sound` | true | Play a sound when a phase ends |
| `volume` | 0.6 | Playback volume from 0.0 to 1.0 |
| `autostart` | false | Start the app with the desktop session |
| `hide_in_fullscreen` | false | Hide the pill in fullscreen X11 apps |
| `pos` | null | Last window position; managed by the app |

Durations are clamped to at least 1 minute. Volume is clamped to 0.0–1.0.
Changes to the file apply after restart. Tray toggles save immediately.

## Build and test

Prerequisites:

- Linux with X11 or XWayland
- Rust stable
- `pkg-config` and `libasound2-dev`
- Bun, optional, for the script aliases

Run the app:

```bash
bun run dev
```

Run the checks:

```bash
bun run check
```

or directly:

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

Build a release binary:

```bash
bun run build
```

The tests cover pause and resume accuracy, deadline transitions, late ticks,
idle reset, suspend behavior, warn thresholds, rounding, stop, skip, toggle,
invalid calls, settings sanitizing, embedded sounds, autostart quoting, and the
Start/Stop interactions.
