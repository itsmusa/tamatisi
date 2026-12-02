<p align="center">
  <img src="docs/brand/banner.png" width="100%" alt="Tamatisi: a hand-drawn Pomodoro timer that floats above your work. A glass pill shows 17:24 with pause, stop and expand buttons.">
</p>

<p align="center">
  <b>Focus for 25 minutes. Break for 5. Stay in flow.</b><br>
  A tiny, always-on-top Pomodoro timer for Linux, written in Rust.
</p>

<p align="center">
  <sub>
    <a href="#requirements">Linux · X11 or XWayland</a> &nbsp;·&nbsp;
    <a href="docs/architecture.md">Pure Rust, no webview</a> &nbsp;·&nbsp;
    <a href="#good-to-know">Works offline</a> &nbsp;·&nbsp;
    <a href="LICENSE">MIT licence</a>
  </sub>
</p>

<p align="center">
  <a href="#build-and-run">Build and run</a> ·
  <a href="#how-to-use">How to use</a> ·
  <a href="#settings">Settings</a> ·
  <a href="#the-look">The look</a> ·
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
| Expand to the full window | Double-click the pill, or right-click it and choose **Expand** |
| Open settings | Right-click the pill and choose **Settings…** |
| Quit | Right-click the pill and choose **Quit**, or use **Quit** in the tray menu |

The hover controls appear when you hover over the pill. During focus the second
button is **Stop**. During a break it is **Skip**.

Right-clicking the pill opens a small menu beside it with **Expand**,
**Settings…** and **Quit**. Press `Esc` or click outside the menu to close it.
The menu is there because a StatusNotifier host is optional, so the tray may not
be available.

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
Right-click the pill and choose **Quit**. If the host starts later, the tray
registers then.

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
  "pos": null,
  "mode": "window",
  "window_pos": null,
  "daily_goal": 4,
  "reduce_motion": false
}
```

| Field | Default | What it does |
|---|---:|---|
| `focus_min` | 25 | Focus length in minutes (1–120) |
| `break_min` | 5 | Break length in minutes (1–60) |
| `idle_reset_min` | 15 | Reset an idle paused or finished session (1–120) |
| `sound` | true | Play a sound when a phase ends |
| `volume` | 0.6 | Sound volume from `0.0` to `1.0` |
| `autostart` | false | Start Tamatisi with your desktop session |
| `hide_in_fullscreen` | false | Hide the pill in fullscreen X11 apps |
| `pos` | null | Last pill position; managed by the app |
| `mode` | `"window"` | Start in Window mode (`"window"`) or Pill mode (`"pill"`) |
| `window_pos` | null | Last Window mode position; managed by the app |
| `daily_goal` | 4 | Focus blocks you aim for each day, 1–12 |
| `reduce_motion` | false | Keep the mascot still and shorten fades and flashes |

Durations and the daily goal are clamped to the ranges above when the file is
read. The volume is clamped to `0.0`–`1.0`. Old files without the newer fields
still load, using the defaults shown.

Changes made in the app apply at once. Edits to the file are read at start.
Restart Tamatisi after you edit the file by hand. The Settings screen saves a
moment after your last change, and the tray toggles save at once.

## Good to know

- Locking the screen, suspending, or hibernating pauses a running timer. It
  stays paused when you return.
- A paused timer or a finished phase resets to `25:00` after 15 idle minutes.
- Only one copy runs. Launching the app again shows the existing pill.
- It works offline. Fonts and sounds are built into the binary, and the app
  makes no network requests.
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
  auto-update. The redesign adds tasks and stats (see [The look](#the-look)).

## The look

Tamatisi is named after the tomato, *utamatisi* in isiZulu, and the tomato
timers the Pomodoro method started with.

A redesign is under way, made in FigCraft and kept in [`design/`](design/README.md):

- **Hand-drawn.** Icons, outlines and the progress ring are pen strokes with a
  slight wobble, never perfect geometry.
- **Glass.** The window and the mini pill are frosted glass, so your desktop
  shows through, softly blurred.
- **Light and warm.** Cream, stone and sand, with tomato red for what matters
  and ink for text.
- **Small.** A 483 × 640 window that shrinks to a 56 px pill and floats above
  your work.
- **A mascot with moods.** A tomato that is calm while you focus, curious when
  you pause, worried in the last minute and happy when time is up.

<p align="center">
  <img src="docs/brand/palette.png" width="100%" alt="The Tamatisi palette: Tomato #C7462D, Tomato deep #954436, Tomato soft #DA8371, Ink #2E3B43, Sand #E4D9C5, Stone #D3CCC5, Paper #FFFFFF">
</p>

Type is Montserrat ExtraBold for the time and Nunito Sans for everything else.
Every colour, size and font is a token in
[`design/tokens.json`](design/tokens.json), and the reasons behind each choice
are in [`docs/decisions.md`](docs/decisions.md).

The current release still ships the dark glass pill described above; the new
screens are designed but not built yet.

## Troubleshooting

**The pill does not appear**

Run it from a terminal and check the log. Confirm `echo $DISPLAY` is set. Tamatisi
does not start without X11 or XWayland.

**I cannot find the tray icon**

The desktop needs a StatusNotifier host. Ubuntu's GNOME session ships the
AppIndicator extension; stock GNOME may not. The app still runs without a tray.
Right-click the pill and choose **Quit**.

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

**The glass shows the wallpaper, not the windows behind it**

On GNOME and other desktops with the screenshot portal, Tamatisi blurs what is
behind the window. It asks the desktop for one screenshot of your own screen
through `xdg-desktop-portal`, blurs it, and shows the blur behind the glass. The
picture is read and deleted at once, is never saved or sent, and nothing leaves
your machine. The portal may ask you to allow it. Denying the prompt (or a
desktop without the portal) keeps the blurred wallpaper behind the glass. Set
`TAMATISI_BACKDROP=wallpaper` to skip the screenshot altogether, or leave it
unset to use the screenshot.

**The timer will not quit**

Right-click the pill and choose **Quit**. You can also use **Quit** in the tray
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
| [docs/brand/](docs/brand) | README banner and palette, rendered from the FigCraft Brand page |
| [CHANGELOG.md](CHANGELOG.md) | What changed in each version |

## License

MIT. See [LICENSE](LICENSE).
