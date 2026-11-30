<p align="center">
  <img src="assets/icons/source/icon-full.svg" width="112" alt="Tamatisi logo">
</p>

<h1 align="center">Tamatisi</h1>

<p align="center">
  A tiny, always-on-top Pomodoro timer for Linux.<br>
  Focus for 25 minutes. Break for 5. Stay in flow.
</p>

<p align="center">
  <a href="#build-and-run">Build and run</a> ·
  <a href="#how-to-use">How to use</a> ·
  <a href="#settings">Settings</a> ·
  <a href="#troubleshooting">Troubleshooting</a>
</p>

Tamatisi sits above your windows as a frameless pill. At rest it shows only a
dot, the time, and a thin progress line. Hover to reveal pause, stop, and skip.
It asks the window manager not to take keyboard focus and stays out of the
taskbar and Alt-Tab.

The app is Rust only: `eframe`/`egui` draws the pill, `rodio` plays the sounds,
and the tray, hotkey, session, and X11 code are native Rust. Bun is used only to
run the scripts in `package.json`; the app contains no JavaScript.

## What it does

- Runs a 25-minute focus session and a 5-minute break.
- Never starts the next phase by itself. You choose when to continue.
- Floats above other windows without taking focus where the WM honors the hint.
- Stays out of the taskbar and Alt-Tab.
- Pauses, resumes, stops, and skips from the hover controls.
- Starts, pauses, and resumes with the global `Ctrl+Alt+P` hotkey.
- Remembers where you put it.
- Plays a sound when a phase ends.
- Pauses when the screen locks or the machine suspends.

## Requirements

- Linux with X11 or XWayland. Native Wayland is not supported.
- Rust stable with Cargo.
- Bun (optional, only for the scripts).
- A compositor for transparency and a StatusNotifier host for the tray.
- Build packages: `pkg-config` and `libasound2-dev`.

On Ubuntu/Debian:

```bash
sudo apt install pkg-config libasound2-dev
```

## Build and run

```bash
bun run dev
```

Build a release binary:

```bash
bun run build
./target/release/tamatisi
```

The same commands work without Bun:

```bash
cargo run
cargo build --release
```

There are no JavaScript dependencies, so `bun install` is not needed.

The app needs `DISPLAY` to point at an X server or XWayland. If no X11 display
is available it exits instead of falling back to native Wayland.

## How to use

### The cycle

1. Click **Start**. The focus timer begins at `25:00`.
2. At `00:00` the pill flashes and plays a sound. The break is ready, but it
   does not start.
3. Click **Start** to begin the `05:00` break.
4. At `00:00` the pill flashes again. Click **Start** for the next focus
   session.

### Controls

| Action | How |
|---|---|
| Start focus or break | Click **Start**, or press `Ctrl+Alt+P` |
| Pause or resume | Hover the pill and click the pause/resume button, or press `Ctrl+Alt+P` |
| Stop and reset | Hover, click **Stop**, then click **Stop?** to confirm |
| Skip a break | Hover during a break and click **Skip** |
| Move the pill | Drag the pill |
| Quit | Right-click the pill, or use **Quit** in the tray menu |

The hover controls appear when you hover over the pill. During focus the second
button is **Stop**. During a break it is **Skip**.

Right-clicking the pill quits immediately. That fallback exists because a
StatusNotifier host is optional.

### Tray menu

When a StatusNotifier host is available, the tray menu has:

- **Sound** — turn phase-end sounds on or off.
- **Start with Linux** — launch the app when you sign in.
- **Hide in fullscreen** — hide the pill while a fullscreen X11 app overlaps
  its monitor.
- **Reset position** — move the pill back to the top-right of the primary
  monitor.
- **Open settings file** — open `settings.json` in your default editor.
- **Quit** — exit the app.

If no StatusNotifier host ever appears, the app keeps running without a tray.
Right-clicking the pill quits. If the host starts later, the tray registers
then.

## Settings

The settings file is created on first launch:

```text
~/.config/tamatisi/settings.json
```

The default file looks like this:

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

| Field | Default | What it does |
|---|---:|---|
| `focus_min` | 25 | Focus length in minutes |
| `break_min` | 5 | Break length in minutes |
| `idle_reset_min` | 15 | Reset an idle paused or finished session |
| `sound` | true | Play a sound when a phase ends |
| `volume` | 0.6 | Sound volume from `0.0` to `1.0` |
| `autostart` | false | Start Tamatisi with your desktop session |
| `hide_in_fullscreen` | false | Hide the pill in fullscreen X11 apps |
| `pos` | null | Last window position; managed by the app |

Durations must be at least 1 minute. The volume is clamped to `0.0`–`1.0`.

The settings file is read when the app starts. **Restart Tamatisi after editing
it.** Tray toggles save immediately and do not need a restart.

## Good to know

- Locking the screen, suspending, or hibernating pauses a running timer. It
  stays paused when you return.
- A paused timer or a finished phase resets to `25:00` after 15 idle minutes.
- Only one copy runs. Launching the app again shows the existing pill.
- Phase-end notifications are sound only. There are no desktop notifications.
- Native Wayland windows are not supported. The app runs through XWayland on a
  Wayland desktop.
- The global hotkey is an X11 grab. It may not fire while a native Wayland app
  has focus.
- Fullscreen detection reads the X11 active window, so it can miss native
  Wayland fullscreen apps.
- Some window managers may still focus the pill on click. The app sets the
  ICCCM input hint and the `Utility` window type, but this is ultimately the
  compositor's choice.
- This is a small v1 on purpose: no stats, task lists, themes, long breaks, or
  auto-update.

## Troubleshooting

**The pill does not appear**

Run it from a terminal and check the log. Confirm `echo $DISPLAY` is set. Tamatisi
does not start without X11 or XWayland.

**I cannot find the tray icon**

The desktop needs a StatusNotifier host. Ubuntu's GNOME session ships the
AppIndicator extension; stock GNOME may not. The app still runs without a tray,
and right-clicking the pill quits.

**Ctrl+Alt+P does nothing**

Another app may already use that shortcut. Under Wayland the grab only works
while an X11/XWayland window has focus. Use the hover controls instead.

**There is no sound**

Check **Sound** in the tray menu and the system output device. The volume
setting accepts values from `0.0` to `1.0`. The build needs `libasound2-dev`;
runtime needs a working ALSA or PipeWire sink.

**My settings edits are ignored**

The file is read at startup. Save the file and restart Tamatisi. Tray toggles
do not need a restart.

**The timer will not quit**

Right-click the pill to quit immediately. You can also use **Quit** in the tray
menu, or `pkill -x tamatisi`.

**How do I uninstall it?**

Remove the binary and, if you enabled autostart, delete
`~/.config/autostart/tamatisi.desktop`. Settings live in
`~/.config/tamatisi/`.

## Checks

```bash
bun run check
```

or:

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

The tests cover the timer state machine, settings sanitizing, embedded sounds,
autostart quoting, and the Start/Stop interaction.

## Contributing

Bug reports, ideas and pull requests are welcome. Read
[CONTRIBUTING.md](CONTRIBUTING.md) first, and follow the
[Code of Conduct](CODE_OF_CONDUCT.md). Report security problems privately as
described in [SECURITY.md](SECURITY.md). Coding agents start with
[AGENTS.md](AGENTS.md).

| Doc | What |
|---|---|
| [docs/architecture.md](docs/architecture.md) | How the app is put together |
| [docs/decisions.md](docs/decisions.md) | Product and design decisions, with reasons |
| [design/README.md](design/README.md) | Design system: tokens, icons, FigCraft file |
| [CHANGELOG.md](CHANGELOG.md) | What changed in each version |

## License

MIT. See [LICENSE](LICENSE).
