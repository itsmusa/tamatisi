# Changelog

Notable changes to Tamatisi. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- Every focus block that reaches 0:00 is recorded in
  `~/.local/share/tamatisi/history.jsonl` (for the coming stats screen).
- CI: a GitHub Actions workflow runs `cargo fmt --check`, clippy and the tests
  on every push and pull request to `main`.
- Settings store the app mode (`window` or `pill`), a separate window position,
  a daily goal (1–12 blocks) and a Reduce motion flag. Existing
  `settings.json` files load unchanged.
- `src/theme.rs` mirrors `design/tokens.json` (colours, type, sizes, motion), with
  a test that fails when the two drift. `tokens.json` gains a `motion` group.
- Montserrat ExtraBold and Nunito Sans are registered as app fonts, with a
  countdown whose digits never shift. Not visible until the new screens land.
- Design system for the redesign: `design/tokens.json`, a FigCraft file with
  Foundations, Screens and Icons pages, and a guide in `design/README.md`.
- Hand-drawn icon set: 20 icons on a 24 px grid.
- Montserrat ExtraBold and Nunito Sans (Regular, Medium, SemiBold, Bold) fonts
  (SIL OFL) in `assets/fonts/`, for the redesign.
- Design tools in `design/tools/` and a FigCraft edit log in `design/edits/`.
- Contributor docs: `AGENTS.md`, `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`,
  `SECURITY.md`, `docs/decisions.md`, `docs/workflows/`, and GitHub issue and
  pull request templates.
- A pre-commit hook in `.githooks/` that blocks third-party material.

### Changed

- Tamatisi opens as a 483 × 640 window with a top bar (Timer and Stats tabs,
  Settings and Mini buttons); drag it by the empty top bar. The screens are
  still being built. Set `"mode": "pill"` in settings.json for the old pill.
- The window position is saved separately for the window and the pill.
- Mini (top bar) or closing the window shrinks Tamatisi to the pill;
  double-click the pill to open the window again. The mode is remembered.
- The window's Timer screen shows the new Home layout: dial, task input, task
  card (tasks arrive in a later step), Start and a Music button that turns the
  end-of-block sound on and off.
- While the timer runs, the window shows the mascot, the time, the current task
  and the controls; the mascot's mood follows the state (focus, paused, last
  minute, time up, break). A first click on Stop asks for a second.
- The pill is redesigned: a light glass capsule with a progress ring, the time,
  a short state line and its controls (Play, Pause, Stop, Skip, Expand).
- Right-click on the pill opens a menu (Expand, Settings…, Quit) instead of
  quitting at once; double-click the pill to open the window.
- Tasks: type a task on the Home card and press Enter to add it; click a task
  to make it the current one; hover a row for edit and delete; the Completed
  tab lists finished tasks. Tasks are saved in `~/.local/share/tamatisi/` and
  unfinished ones carry over to the next day.
- The window and pill are frosted glass over a blurred copy of your desktop
  wallpaper (set `TAMATISI_GLASS=frost` or `solid` to change it).
- The Home screen shows the tomato timer again, with the focus length in
  Montserrat ExtraBold.
- The Stats screen shows this week: tasks to do and completed, and a bar chart
  of finished focus blocks for the last seven days, with a tooltip per day.
- The Settings screen changes focus, break and idle-reset length, the daily goal,
  sound and volume, start with Linux, hide in full screen, Reduce motion and the
  pill position. Changes apply at once; lengths take effect on the next phase
  while a block is running.
- The Tasks screen lists today's tasks and completed tasks; edit a title in
  place (Enter saves, Esc cancels), drag the grip to reorder, click the dot to
  complete, and click a done task's tick to bring it back.
- `docs/DESIGN.md` is now `docs/architecture.md`.
- Timer lengths are clamped to supported ranges: focus 1–120 min, break
  1–60 min, idle reset 1–120 min (previously only a 1-minute minimum).

### Removed

- Unused assets: `assets/icons/source/` (`icon-full.svg`, `icon-tiny.svg`,
  `icon-1024.png`), `assets/icons/icon.png`, `assets/fonts/Gaegu-Bold.ttf`
  and `assets/fonts/LICENSE-Gaegu.txt`.
- `design/icons/sprite.svg` and `design/tools/build_sprite.py`; the `icons`
  script no longer builds the sprite.
- `font.family.hand` from `design/tokens.json`; `typography.dial` now uses
  Montserrat ExtraBold 24 (P10).

## [0.1.0] - 2026-11-15

### Changed

- Rewrote Tamatisi as a pure-Rust Linux app with `eframe`/`egui` and X11,
  replacing Tauri on Windows.

### Added

- Native tray, global `Ctrl+Alt+P` hotkey, pause on lock and suspend,
  autostart, and single-instance handling.
- Frosted capsule UI with motion and direct drag.
- Bundled fonts and sounds.

[Unreleased]: https://github.com/itsmusa/tamatisi/compare/5a37b2b...HEAD
[0.1.0]: https://github.com/itsmusa/tamatisi/commit/5a37b2b
