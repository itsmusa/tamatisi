# AGENTS.md

Guide for coding agents (and people) working in this repo. Read this first.
For contribution rules see [CONTRIBUTING.md](CONTRIBUTING.md).

## What this is

Tamatisi is a small always-on-top Pomodoro timer for Linux, written only in
Rust (`eframe`/`egui`, X11). A redesign is under way: a light theme for a small
desktop window with hand-drawn icons, designed in FigCraft.

## Map

| Path | What | Read more |
|---|---|---|
| `src/` | The app. 15 modules; `engine.rs` is the pure timer state machine | [docs/architecture.md](docs/architecture.md) |
| `assets/` | Fonts, sounds and icons the binary embeds with `include_bytes!` | |
| `design/` | Design system: tokens, icons, FigCraft file, tools, edit log | [design/README.md](design/README.md), [design/AGENTS.md](design/AGENTS.md) |
| `docs/decisions.md` | Product and design decisions, with reasons | |
| `docs/workflows/` | Step-by-step guides: editing the FigCraft file, making icons | |
| `references/` | Third-party mock-ups, backups and previews. **Git-ignored. Local only** | |

## Commands

```bash
bun run setup        # once per clone: turns on the git hooks in .githooks/
bun run check        # cargo fmt --check, clippy -D warnings, cargo test
bun run dev          # run the app (needs an X11 or XWayland display)
bun run icons        # rebuild design/icons from traces + brush, then the sprite
bun run design:render  # render every FigCraft page to references/previews/
```

Bun only runs scripts; each one works without Bun (see `package.json`).

**Build setup:** the build needs `pkg-config` and `libasound2-dev`. If
`cargo build` fails in `alsa-sys` with "pkg-config could not be found", stop
and ask the maintainer to install them. Do not try to install system packages
yourself.

The design tools need Python 3, Pillow, librsvg's Python bindings (PyGObject)
and `figcraft-cli`.

## Rules

**Never publish third-party material.** The repo is public.
- Never commit or force-add anything under `references/`,
  `design/traces/` or `design/illustrations/`. They follow third-party
  mock-ups. The pre-commit hook enforces this.
- Don't copy layouts, art or text from the mock-ups verbatim. Use them as cues.

**Code**
- `engine.rs` stays pure: no I/O, and it never calls `Instant::now()`; every
  time-dependent method takes `now: Instant`.
- Never hold the engine mutex across a file write or a channel send.
- Assets are embedded at compile time from `assets/`. No network access.
- `bun run check` must pass before you finish.

**Design**
- Light theme, small desktop window. Not mobile.
- English UI copy only. Ignore the Mandarin text in the mock-ups.
- Colours, type and sizes come from `design/tokens.json`. Don't hard-code new
  values; add a token, and record why in `docs/decisions.md`.
- Never write `design/tamatisi.figcraft` while the FigCraft app is running.
  Make changes with an edit script and `design/tools/figcraft_apply.py`.
  See [docs/workflows/figcraft-edit.md](docs/workflows/figcraft-edit.md).
- Generated files are rebuilt, not hand-edited: `design/icons/*.svg` (from
  `brush.py` or `normalise_traces.py`) and `design/icons/sprite.svg`.

**Changes**
- Record user-visible changes under "Unreleased" in [CHANGELOG.md](CHANGELOG.md).
- Record design or product decisions in [docs/decisions.md](docs/decisions.md).
- Only commit or push when asked.
