# Changelog

Notable changes to Tamatisi. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/).

## [Unreleased]

### Changed

- A paused focus block no longer resets after the idle timeout. It keeps its
  remaining time until you resume or press Stop; the idle reset still applies
  to a break that is ready or paused.

## [0.2.0] - 2026-12-04

### Added

- Window mode: a 483 × 640 window with a top bar (Timer and Stats tabs,
  Settings and Mini buttons) and the redesigned Home and running screens. The
  window is ordinary and focusable: the app sets no always-on-top or
  skip-taskbar state for it.
- Tasks: add a task with Enter on Home or the Tasks screen, and click one to
  make it current. The Tasks screen completes, edits in place, deletes and
  reorders rows by their drag grip, and has To-do and Completed tabs. It shows
  today's tasks only.
- Stats: a This week screen with To-do and Completed totals, a summary line, and
  a bar chart of finished focus blocks for the last seven days with a tooltip
  per day.
- A Settings screen for the focus, break and idle-reset lengths, the daily goal,
  sound and volume, Start with Linux, Hide in full screen, pill position and
  Reduce motion. Changes apply at once.
- The pill is redesigned: a light 56 px capsule with a progress ring, the time,
  a short state line, and Play, Pause, Stop, Skip, Start break and Expand
  controls.
- A right-click menu on the pill with Expand, Settings… and Quit. Esc or a click
  outside closes it.
- A tray menu with Open Tamatisi, Settings…, Sound, Start with Linux, Hide in
  fullscreen, Reset pill position, Open settings file and Quit, plus a live
  tooltip such as `Focus · 17:24`.
- A phase-end flash: a soft band just inside the window edge, and a pen ring
  around the pill. Reduce motion shortens the window's band and the pill's
  ring.
- The mascot shows the still pose of the current mood: calm while focus runs,
  question when paused, worried in the last minute, time-up when a block ends
  and rest during a break. The calm half-face appears on Home. The mascot does
  not animate, and painting it requests no repaint.
- Screen-reader labels for icon-only buttons (through `accesskit`), keyboard
  focus rings, and a WCAG AA contrast test for the theme's colour pairs
  (`docs/workflows/contrast.md`).
- Stepper − and + buttons and chip labels are announced to screen readers.
- Settings store the mode (window or pill), a separate window position, the
  daily goal (1–12 blocks) and Reduce motion. Existing `settings.json` files
  load unchanged.
- Every finished focus block is appended to
  `~/.local/share/tamatisi/history.jsonl` for the stats screen.
- A light design system in `design/`: `tokens.json`, the FigCraft file, 24
  hand-drawn icons, the edit log and the render tools. `src/ui/theme.rs` mirrors
  the tokens, with a test that fails when the two drift.
- The redesign's fonts are embedded in the binary: Montserrat ExtraBold for the
  countdown, Nunito Sans in four weights for the UI, and Gaegu Bold for the
  tomato dial.
- Contributor docs and repository setup: `AGENTS.md`, `CONTRIBUTING.md`,
  `CODE_OF_CONDUCT.md`, `SECURITY.md`, `docs/decisions.md`, `docs/workflows/`,
  GitHub issue and pull-request templates, and a pre-commit hook that blocks
  third-party material.

### Changed

- The window and pill draw the flat design fill by default. Glassmorphism is
  paused; `TAMATISI_GLASS=backdrop` (or `blur`) or `TAMATISI_GLASS=frost` turns
  it back on, and `solid` or an unset value draws the flat look.
- Flat panels use the design's 55 % panel tone and the window outline is
  antialiased instead of a hard-edged mesh, so the flat look matches FigCraft
  more closely.
- Start-up is faster and idle CPU lower: while the flat look is drawn the app
  skips the wallpaper read, blur and screen capture that only the glass uses.
- Text inputs meet the 32 px minimum hit target.
- Tamatisi opens in Window mode by default. Mini or closing the window shrinks it
  to the pill; double-click the pill, use Expand, or pick Open Tamatisi in the
  tray to open the window again. The mode is remembered.
- The window and pill keep separate saved positions. The window is clamped onto
  its monitor, and its height follows the work area: full height when it fits,
  otherwise the work area less 32 px, never below 520 px.
- Hide in fullscreen applies to the pill only; Window mode never hides.
- Timer lengths are clamped to focus 1–120 minutes, break 1–60 minutes and idle
  reset 1–120 minutes (previously only a one-minute minimum). A length change
  applies from the next phase while a block is running or paused.
- Settings are saved 300 ms after the last change and are read at start; tray
  toggles save at once.
- `design/tools/compare_screen.py --mode pill` finds the running pill window and
  crops both images around the pill body for side-by-side checks.
- Montserrat ExtraBold, Nunito Sans and Gaegu Bold replace Inter and JetBrains
  Mono, and the countdown no longer uses fixed-width digit slots.
- `docs/DESIGN.md` is now `docs/architecture.md`.

### Removed

- The old pill implementation (`src/pill_legacy.rs`), its colour constants,
  drawing helpers and motion helpers, and the unused Inter and JetBrains Mono
  fonts with their licences. The release binary was 28,291,512 bytes before and
  32,858,832 bytes after (the after build also carried other unreleased work
  from the same checkout).
- Unused assets: `assets/icons/source/` (`icon-full.svg`, `icon-tiny.svg`,
  `icon-1024.png`), `assets/icons/icon.png`, and `design/icons/sprite.svg` with
  `design/tools/build_sprite.py`. The `icons` script no longer builds a sprite.

### Fixed

- A start-up crash on Wayland sessions: enabling `accesskit` also enabled winit's
  Wayland backend, so the app now forces X11 and runs through XWayland.
- Finished focus blocks now count on the selected task: a block adds one
  pomodoro to that task and saves the list, so the Tasks and Home rows and the
  Tasks summary show the count.
- The last task or history change is no longer lost when you quit: the task and
  history writers are flushed before exit, with a 2 s bound.
- Adding a task when the id counter is at its limit now reports "no task ids are
  left" instead of overflowing.
- A truncated last line in `history.jsonl` no longer swallows the next record:
  the writer starts each record on a new line.
- **Start with Linux** no longer overwrites a `tamatisi.desktop` autostart file
  you made yourself; it refuses and the toggle goes back.
- The display names `:0` and `:0.0` now share one single-instance lock, so the
  same X server cannot host two writers.
- The window no longer stays on all desktops after leaving pill mode.
- The status chip is no longer a keyboard stop.

## [0.1.0] - 2026-11-15

### Changed

- Rewrote Tamatisi as a pure-Rust Linux app with `eframe`/`egui` and X11,
  replacing Tauri on Windows.

### Added

- Native tray, global `Ctrl+Alt+P` hotkey, pause on lock and suspend,
  autostart, and single-instance handling.
- Frosted capsule UI with motion and direct drag.
- Bundled fonts and sounds.

[Unreleased]: https://github.com/itsmusa/tamatisi/compare/v0.2.0...HEAD
[0.2.0]: https://github.com/itsmusa/tamatisi/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/itsmusa/tamatisi/commit/5a37b2b
