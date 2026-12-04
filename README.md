<p align="center">
  <img src="docs/brand/banner.png" width="100%" alt="Tamatisi: a hand-drawn Pomodoro timer for the Linux desktop, with a tomato mascot and a small timer pill.">
</p>

<p align="center">
  <b>Focus for 25 minutes. Break for 5. Stay in flow.</b><br>
  A tiny Pomodoro timer for Linux, written in Rust.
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

Tamatisi is a small Pomodoro timer for Linux. In Window mode it is a 483 × 640
window with Timer, Tasks, Stats and Settings screens. Mini shrinks it to a 56 px
pill that floats above your windows, stays out of the taskbar and Alt-Tab, and
does not take keyboard focus. Double-click the pill, or use Expand, to bring the
window back.

The app is Rust only: `eframe`/`egui` draws the window and the pill, `rodio`
plays the sounds, and the tray, hotkey, session and X11 code are native Rust.
Bun is used only to run the scripts in `package.json`; the app contains no
JavaScript.

## What it does

- Runs a 25-minute focus session and a 5-minute break.
- Never starts the next phase by itself. You choose when to continue.
- Gives you a full window for tasks, this week's stats and settings, and a pill
  that floats above other windows without taking focus.
- Keeps Window mode an ordinary window: it has a taskbar entry and appears in
  Alt-Tab. Only the pill stays on top.
- Adds, completes, edits, deletes and reorders today's tasks.
- Shows this week's finished focus blocks in a bar chart.
- Starts, pauses and resumes with the global `Ctrl+Alt+P` hotkey.
- Remembers the window and pill positions separately.
- Flashes and plays a sound when a phase ends, and shows the mascot's still pose
  for the current mood while the Timer shows it.
- Pauses when the screen locks or the machine suspends.

## Requirements

- Linux with X11 or XWayland. Native Wayland is not supported.
- Rust stable with Cargo.
- Bun (optional, only for the scripts).
- A compositor if you turn the glass look on, and a StatusNotifier host for the
  tray.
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

The app needs `DISPLAY` to point at an X server or XWayland. It forces the X11
backend and exits instead of falling back to native Wayland. A default first
launch draws the flat look and shows at once. Only when `TAMATISI_GLASS`
enables `frost` or `backdrop` (or `blur`) may it wait up to three seconds for a
screen capture and ask the desktop for permission; `TAMATISI_BACKDROP=wallpaper`
skips the capture.

## Install

For a per-user install, build the binary and copy it with the launcher, the
icons and the AppStream data:

```bash
cargo build --release
install -Dm755 target/release/tamatisi ~/.local/bin/tamatisi
install -Dm644 packaging/tamatisi.desktop ~/.local/share/applications/tamatisi.desktop
install -Dm644 packaging/io.github.itsmusa.Tamatisi.metainfo.xml ~/.local/share/metainfo/io.github.itsmusa.Tamatisi.metainfo.xml
install -Dm644 packaging/icons/hicolor/scalable/apps/tamatisi.svg ~/.local/share/icons/hicolor/scalable/apps/tamatisi.svg
for size in 48 128 256; do
  install -Dm644 packaging/icons/hicolor/${size}x${size}/apps/tamatisi.png ~/.local/share/icons/hicolor/${size}x${size}/apps/tamatisi.png
done
update-desktop-database ~/.local/share/applications
gtk-update-icon-cache -f -t ~/.local/share/icons/hicolor
```

`Exec=tamatisi` expects the binary on your `PATH`; `~/.local/bin` is usually
there. Run the copy commands again after an upgrade, then refresh the two
caches.

## How to use

### Modes and screens

Tamatisi has two modes:

- **Window** — a 483 × 640 window with a top bar. The Timer and Stats tabs are
  on the left; Settings and Mini are on the right. **Tasks** opens from "See
  all" on the Home task card.
- **Pill** — a 56 px capsule with a progress ring, the time, a short state line
  and the controls for the current state.

Mini, or closing the window, shrinks the window to the pill. Double-click the
pill, click Expand, or pick **Open Tamatisi** in the tray to open the window
again. Each mode keeps its own position. The mode is remembered between runs.

The top bar also moves the window: press and drag empty space in it. In Pill
mode, drag the pill itself.

### The cycle

1. Click **Start**. The focus timer begins at `25:00`.
2. At `00:00` the timer flashes and plays a sound. In Window mode the mascot
   shows its time-up mood. The break is ready at `05:00`, but it does not start.
3. Click **Start** to begin the break.
4. At `00:00` the timer flashes again. Click **Start** for the next focus
   session.

### Controls

| Action | How |
|---|---|
| Start focus or break | Click **Start**, or press `Ctrl+Alt+P` |
| Pause or resume | Click the main button, or press `Ctrl+Alt+P` |
| Stop and reset | Click **Stop**, then **Stop** again within two seconds |
| Skip a break | Click **Skip** during a break |
| Move | Drag empty space in the top bar (Window) or the pill (Pill) |
| Shrink to the pill | Click **Mini**, or close the window |
| Open the window | Double-click the pill, click Expand, or use the tray |
| Switch tabs | Click **Timer** or **Stats** in the top bar |
| Open settings | Click **Settings**, right-click the pill, or use the tray |
| Quit | Use **Quit** in the tray or the pill's right-click menu |

In Focus · Ready the main button is **Start** and the third button is a
disabled Stop. While a focus block runs the third button is **Stop**; during a
break it is **Skip**.

Keyboard: Tab and Shift+Tab move focus with a visible ring, and Space or Enter
activates the focused control. On the Home screen, Space starts the timer when
no field or button has focus. Esc clears a focused text field, closes the pill
menu, and otherwise returns from Tasks, Stats or Settings to the Timer; on the
Timer it does nothing. Keyboard access is verified in Window mode and in the
in-process tests only: the pill asks the window manager not to give it keyboard
focus (`WM_HINTS` input = 0), so Tab, Space and Esc on the pill depend on the
window manager.

### Right-click menu

Right-clicking the pill opens a small menu beside it with **Expand**,
**Settings…** and **Quit**. Press Esc or click outside the menu to close it.
**Settings…** opens the window on the Settings screen. The menu is there because
a StatusNotifier host is optional, so the tray may not be available.

### Tray menu

When a StatusNotifier host is available, the tray menu has:

- **Open Tamatisi** — bring the window back on the screen it last showed.
- **Settings…** — open the window on the Settings screen.
- **Sound** — turn phase-end sounds on or off.
- **Start with Linux** — launch the app when you sign in.
- **Hide in fullscreen** — hide the pill while a fullscreen X11 app overlaps
  its monitor.
- **Reset pill position** — move the pill back to the top-right of the primary
  monitor.
- **Open settings file** — open `settings.json` in your default editor.
- **Quit** — exit the app.

The tray tooltip shows the phase and the time left, for example
`Focus · 17:24`, or `Focus · Ready` before a block starts. If no StatusNotifier
host ever appears, the app keeps running without a tray; right-click the pill
and choose **Quit**. If the host starts later, the tray registers then.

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
| `idle_reset_min` | 15 | Reset an idle break, ready or paused (1–120) |
| `sound` | true | Play a sound when a phase ends |
| `volume` | 0.6 | Sound volume from `0.0` to `1.0` |
| `autostart` | false | Start Tamatisi with your desktop session |
| `hide_in_fullscreen` | false | Hide the pill in fullscreen X11 apps |
| `pos` | null | Last pill position; managed by the app |
| `mode` | `"window"` | Start in Window mode (`"window"`) or Pill mode (`"pill"`) |
| `window_pos` | null | Last Window mode position; managed by the app |
| `daily_goal` | 4 | Focus blocks you aim for each day, 1–12 |
| `reduce_motion` | false | Shorten fades and the window and pill flashes |

Durations and the daily goal are clamped to the ranges above when the file is
read. The volume is clamped to `0.0`–`1.0`. Old files without the newer fields
still load, using the defaults shown.

Changes made in the app apply at once. Edits to the file are read at start.
Restart Tamatisi after you edit the file by hand. The Settings screen saves a
moment after your last change, and the tray toggles save at once. Changing a
length while a block runs keeps the current block as it is; the new length
applies from the next phase.

## Data files

| File | What |
|---|---|
| `~/.config/tamatisi/settings.json` | Settings |
| `~/.local/share/tamatisi/tasks.json` | Today's tasks; unfinished ones carry over to the next day |
| `~/.local/share/tamatisi/history.jsonl` | Finished focus blocks, used by Stats |

## Good to know

- Locking the screen, suspending, or hibernating pauses a running timer. It
  stays paused when you return, and a paused focus block keeps its remaining
  time.
- A finished focus phase (Break Ready) or a paused break resets to the focus
  length after 15 idle minutes. A paused focus block never resets by itself; it
  keeps its remaining time until you resume or press Stop. A focus block that is
  ready or running is not reset.
- Only one copy runs. Launching the app again shows the existing window or
  pill.
- It works offline. Fonts, icons, mascot art and sounds are built into the
  binary, and the app makes no network requests.
- Phase-end feedback is a sound and a flash; in Window mode the mascot also
  changes its still pose to match the state. There are no desktop
  notifications.
- Tasks are today's only. Stats cover the last seven days.
- Native Wayland windows are not supported. The app runs through XWayland on a
  Wayland desktop.
- The global hotkey is an X11 grab. It may not fire while a native Wayland app
  has focus.
- Fullscreen detection reads the X11 active window, so it can miss native
  Wayland fullscreen apps.
- Some window managers may still focus the pill on click. The app sets the
  ICCCM input hint, but this is ultimately the compositor's choice.
- This is a small v1 on purpose: no themes, long breaks or auto-update.

## The look

Tamatisi is named after the tomato, *utamatisi* in isiZulu, and the tomato
timers the Pomodoro method started with.

The redesign is light and warm, made in FigCraft and kept in
[`design/`](design/README.md):

- **Hand-drawn.** Icons, outlines and the progress ring are pen strokes with a
  slight wobble, never perfect geometry.
- **Light.** Cream, stone and sand, with tomato red for what matters and ink for
  text.
- **Small.** A 483 × 640 window that shrinks to a 56 px pill and floats above
  your work.
- **A mascot with moods.** A tomato that is calm while you focus, curious when
  you pause, worried in the last minute, happy when a block ends and resting
  during a break. Each mood is a still pose; the mascot does not animate.

The window and pill draw the flat design fill by default. Glassmorphism is
paused: the glass code is still there, and `TAMATISI_GLASS=backdrop` (or
`blur`) or `TAMATISI_GLASS=frost` turns it back on.

<p align="center">
  <img src="docs/brand/palette.png" width="100%" alt="The Tamatisi palette: Tomato #C7462D, Tomato deep #8C3F32, Tomato soft #DA8371, Ink #2E3B43, Sand #E4D9C5, Stone #D3CCC5, Paper #FFFFFF">
</p>

The rendered palette image still shows the old Tomato deep `#954436`; the token
and the app use `#8C3F32`.

Type is Montserrat ExtraBold for the countdown and headlines, Nunito Sans for
everything else, and Gaegu Bold for the duration on the tomato dial. Colours,
type and the shared sizes are tokens in
[`design/tokens.json`](design/tokens.json); screen-specific measurements are
constants in their own files. The reasons behind each choice are in
[`docs/decisions.md`](docs/decisions.md).

## Troubleshooting

**The window or pill does not appear**

Run it from a terminal and check the log. Confirm `echo $DISPLAY` is set.
Tamatisi does not start without X11 or XWayland. A default first launch shows
at once; only with `TAMATISI_GLASS=frost`, `backdrop` or `blur` may it wait up
to three seconds for a screen capture, and `TAMATISI_BACKDROP=wallpaper` skips
it.

**I cannot find the tray icon**

The desktop needs a StatusNotifier host. Ubuntu's GNOME session ships the
AppIndicator extension; stock GNOME may not. The app still runs without a tray.
Right-click the pill and choose **Quit**.

**Ctrl+Alt+P does nothing**

Another app may already use that shortcut. Under Wayland the grab only works
while an X11/XWayland window has focus. Use the buttons instead.

**There is no sound**

Check **Sound** in the tray menu, the Settings screen and the system output
device. The volume setting accepts values from `0.0` to `1.0`. The build needs
`libasound2-dev`; runtime needs a working ALSA or PipeWire sink.

**My settings edits are ignored**

The file is read at startup. Save the file and restart Tamatisi. Tray toggles
do not need a restart.

**TAMATISI_GLASS does nothing**

The flat look is the default because glassmorphism is paused. Set
`TAMATISI_GLASS=frost` or `TAMATISI_GLASS=backdrop` (or `blur`) to turn it on.
`backdrop` needs a blurred desktop (a screen capture or a wallpaper); without
one it uses Frost, or Solid when no compositor is running. The first capture
may ask for permission. Denying it, or a desktop without the screenshot portal,
keeps the blurred wallpaper. Set
`TAMATISI_BACKDROP=wallpaper` to skip the screenshot altogether. The picture is
read and deleted at once, is never saved or sent, and nothing leaves your
machine.

**The window is too tall or cut off**

The height follows the monitor's work area: full height when it fits, otherwise
the work area less 32 px, never below 520 px. At high display scaling a 640 px
window may not fit. Reduce the scale, or use Mini and the pill.

**The timer will not quit**

Right-click the pill and choose **Quit**. You can also use **Quit** in the tray
menu, or `pkill -x tamatisi`.

**How do I uninstall it?**

Remove the binary (`~/.local/bin/tamatisi`) and the files installed with it:
`~/.local/share/applications/tamatisi.desktop`,
`~/.local/share/metainfo/io.github.itsmusa.Tamatisi.metainfo.xml` and
`~/.local/share/icons/hicolor/*/apps/tamatisi.*`. If you enabled autostart,
delete `~/.config/autostart/tamatisi.desktop`. Settings live in
`~/.config/tamatisi/`; tasks and history live in `~/.local/share/tamatisi/`.

## Contributing

Bug reports, ideas and pull requests are welcome. Read
[CONTRIBUTING.md](CONTRIBUTING.md) first, and follow the
[Code of Conduct](CODE_OF_CONDUCT.md). Report security problems privately as
described in [SECURITY.md](SECURITY.md). Coding agents start with
[AGENTS.md](AGENTS.md).

The [docs index](docs/README.md) lists every document by purpose. The design
system is in [design/README.md](design/README.md), and
[CHANGELOG.md](CHANGELOG.md) records what changed in each version.

## License

MIT. See [LICENSE](LICENSE).
