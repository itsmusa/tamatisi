# Manual QA

A checklist for a person on a real desktop. It covers the things the automated
tests cannot see: window manager behaviour, the tray, sound, screen readers,
scaling and the glass overrides.

Run it before a release and after a change to the window, the pill, the tray,
the settings or the sound. Record the desktop, session type and display scale
with the result. The checklist has not been run for the current tree yet.

## Before you start

```bash
bun run check
bun run dev
```

- Use a test config so the run does not touch your own data:
  `XDG_CONFIG_HOME=$(mktemp -d) XDG_DATA_HOME=$(mktemp -d) cargo run`.
- A normal launch draws the flat look and shows at once. With
  `TAMATISI_GLASS=frost` or `backdrop` (or `blur`) the window may wait up to 3
  seconds for its first screen capture and may ask the desktop for permission;
  `TAMATISI_BACKDROP=wallpaper` skips the capture.
- Quit between checks with **Quit** in the tray or the pill's right-click menu.
- Reset a setting from `settings.json` (read at start) or the Settings screen.

Write the result as `pass`, `fail` or `not run`, with a note.

## The checks

1. **Launch in Window mode.** With `"mode": "window"` in `settings.json`, start
   the app.
   Expected: a 483 × 640 frameless window near the top-right of the primary
   monitor, on the Timer screen. The window has a taskbar entry and appears in
   Alt-Tab. It is not always on top.

2. **Launch in Pill mode.** Set `"mode": "pill"` and start the app again.
   Expected: only the capsule pill (56 px high) near the top-right, with a
   progress ring, the time and a short state line. The mode is remembered after
   a quit and relaunch.

3. **Pill stacking and clicks.** Put another window over the pill, then click
   the desktop beside it.
   Expected: the pill stays above the other window, has no taskbar entry and is
   not in Alt-Tab. Clicks beside the pill reach the window underneath; clicks on
   the pill do not.

4. **Mini, Expand and double-click.** In Window mode click **Mini**; then
   double-click the pill, then use the pill's **Expand** button, then the
   right-click **Expand** row.
   Expected: each way fades the window to the pill or back, with no slide. The
   screen that was open before Mini is the screen shown again after Expand.

5. **Drag in both modes.** In Window mode press and drag empty space in the top
   bar; in Pill mode drag the pill body.
   Expected: the window follows the pointer and stays on its monitor. After
   about a second without moving, the position is saved; quit and relaunch and
   the same mode returns to the same place. The window and pill keep separate
   positions.

6. **Close the window.** In Window mode close the window with Alt+F4 or the
   window manager's close action (the window is frameless, so it has no titlebar
   close button).
   Expected: the window shrinks to the pill and the timer keeps running. The
   process does not exit. **Quit** (tray or right-click menu) does exit.

7. **Right-click menu.** Right-click the pill.
   Expected: a menu beside it with **Expand**, **Settings…** and **Quit**.
   **Settings…** opens the window on the Settings screen. **Expand** opens the
   window on the screen it last showed. Esc or a click outside closes the menu;
   right-click never quits the app by itself.

8. **Timer cycle.** In Window mode click **Start**. Let the focus block reach
   `00:00`, then start the break and let it reach `00:00`.
   Expected: `25:00` counts down; at zero the window flashes and, with
   **Sound** on, the sound plays; the break is ready at `05:00` but does not
   start by itself; the break ends the same way and the next focus block waits
   for **Start**.

9. **Stop and skip.** During focus, click **Stop** once and then again within
   two seconds; during a break, click **Skip**.
   Expected: the first Stop shows "Click stop again to end this block" (or
   "Click again to stop" in the pill) for two seconds; the second returns to
   `25:00` Focus · Ready. Skip on a break returns to Focus · Ready.

10. **Phase-end flash.** Watch a focus block and a break end.
    Expected: in Window mode a soft Primary-soft band glows once just inside the
    window edge; in Pill mode a pen ring swells out from the capsule and fades.
    Both last about 600 ms and happen at the end of focus and of a break.

11. **Mascot.** Open Home, then start and pause a focus block, let it reach
    its last minute, let it end, and start a break.
    Expected: the Home half-face and the full mascot on the Timer screen's
    running layouts show the still pose of the current mood: calm while focus
    runs, question when paused, worried in the last minute, time-up when the
    block ends and rest during a break. The mascot never moves, and idle CPU
    stays low. Nothing appears on Stats, Settings or Tasks, and the pill shows
    no mascot.

12. **Tray menu and tooltip.** Open the tray menu while the timer runs, then
    hover the tray icon.
    Expected, in order: **Open Tamatisi**, **Settings…**, a separator,
    **Sound**, **Start with Linux**, **Hide in fullscreen**, **Reset pill
    position**, **Open settings file**, a separator, **Quit**. Each checkmark
    matches the setting. The tooltip reads the phase and time, for example
    `Focus · 17:24`, or `Focus · Ready` before a block starts. Without a
    StatusNotifier host the app still runs and the right-click menu is the
    fallback.

13. **Full-screen hide.** Turn on **Hide in fullscreen**, then open a full-screen
    X11 app (a video or game) on the pill's monitor.
    Expected: the pill hides while that window is full screen and comes back
    when it leaves full screen. Window mode never hides. A native Wayland
    full-screen app may not be detected.

14. **Global hotkey.** With another window focused, press `Ctrl+Alt+P`; press it
    again, then again.
    Expected: the timer starts, pauses and resumes without focusing Tamatisi. It
    may not fire while a native Wayland app has focus; the hover controls and
    the window buttons still work.

15. **Lock and suspend.** Start a focus block, lock the screen, wait, and unlock.
    Repeat by suspending and resuming the machine.
    Expected: the running timer is paused on return and stays paused until you
    resume it. A timer that was already paused or ready does not change.

16. **Reduce motion.** Turn on **Reduce motion** in Settings and repeat checks
    4, 10 and 11.
    Expected: the mode change and both phase-end flashes (the window's band and
    the pill's ring) are short (about 120 ms). The mascot shows the same still
    pose as without Reduce motion and never moves.

17. **Screen reader.** With Orca running on GNOME, Tab through the window and
    the pill.
    Expected: icon-only buttons are read by name: Timer, Stats, Settings, Shrink
    to pill, Start, Pause, Resume, Stop, Skip break, Sound on/off, Open window,
    Edit task, Delete task and Complete task. Reordering is pointer-only, so
    there is no "Reorder task" node: the drag grip is not a Tab stop and Orca
    does not announce it. Tab is not expected to reach the grip.

18. **Keyboard only.** Navigate with Tab, Space, Enter and Esc, without a
    pointer.
    Expected: Tab reaches the top bar and then the screen's controls in visual
    order with a visible focus ring; Space and Enter activate the focused
    control. Esc clears a focused text field, closes the pill menu, and
    otherwise leaves Tasks, Stats or Settings for the Timer. Esc on the Timer
    does nothing. The pill asks the window manager not to give it keyboard
    focus (`WM_HINTS.input = 0`), so Tab, Space and Esc on the pill depend on
    the window manager; run the keyboard check in Window mode and treat pill
    keys as a window-manager-specific observation.

19. **100 % and 150 % display scaling.** Run checks 1, 2, 5 and 17 at 100 % and
    at 150 %.
    Expected: the window and pill keep their logical size and stay on screen;
    text, icons, the dial and the mascot stay crisp; the pill's clickable area
    matches the drawn capsule, so clicks in its transparent margin pass through.

20. **Short work area.** Set the desktop to a work area shorter than 640 logical
    pixels (a large top and bottom panel, or 150 % scaling on a 1080p screen).
    Expected: the window shrinks to the work area less 32 px, never below
    520 px; the Home card gives up height first and long task lists scroll
    inside it; the controls stay visible and nothing is clipped.

21. **Glass overrides.** Start with `TAMATISI_GLASS` unset, then `solid`, then
    `frost`, then `backdrop` (or `blur`). Check the window, the pill and the
    Settings screen each time.
    Expected: unset, `solid` and an unknown value draw the flat opaque look;
    `frost` draws the translucent Frost look with the hand-drawn edge; `backdrop`
    draws the blurred desktop when a capture or wallpaper is ready, and falls
    back to Frost otherwise. Text stays readable in every look. The capture may
    ask for permission; refusing keeps the wallpaper, and
    `TAMATISI_BACKDROP=wallpaper` skips the prompt.

22. **Files and single instance.** Add a task, finish a focus block, change a
    setting, then launch the app a second time.
    Expected: `settings.json`, `tasks.json` and `history.jsonl` exist under the
    config and data directories; the second launch does not start another copy
    but shows the running one. Unfinished tasks carry over to the next day.

## Reporting

For a failure, open a bug report with the distribution and version, desktop,
session type (X11 or Wayland/XWayland), compositor if known, and display
scaling. Include the check number and what happened instead.
