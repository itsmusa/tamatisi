# Changelog

Notable changes to Tamatisi. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- Design system for the redesign: `design/tokens.json`, a FigCraft file with
  Foundations, Screens and Icons pages, and a guide in `design/README.md`.
- Hand-drawn icon set: 20 icons on a 24 px grid, plus `sprite.svg`.
- Gaegu Bold font (SIL OFL) in `assets/fonts/`, for the timer dial.
- Design tools in `design/tools/` and a FigCraft edit log in `design/edits/`.
- Contributor docs: `AGENTS.md`, `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`,
  `SECURITY.md`, `docs/decisions.md`, `docs/workflows/`, and GitHub issue and
  pull request templates.
- A pre-commit hook in `.githooks/` that blocks third-party material.

### Changed

- `docs/DESIGN.md` is now `docs/architecture.md`.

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
