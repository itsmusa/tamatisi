# Contributing to Tamatisi

Thanks for helping. Tamatisi is a small project with one maintainer, so small,
focused changes are easiest to review.

## Before you start

- **Bugs:** check the [issues](https://github.com/itsmusa/tamatisi/issues)
  first, then open one with the bug template.
- **Features or design changes:** open an issue to discuss it before writing
  code. Tamatisi stays small on purpose (see "Good to know" in the
  [README](README.md)).
- **Security problems:** don't open a public issue. See [SECURITY.md](SECURITY.md).

## Set up

You need Linux with X11 or XWayland, Rust stable, and the build packages:

```bash
sudo apt install pkg-config libasound2-dev
git clone https://github.com/itsmusa/tamatisi.git
cd tamatisi
bun run setup      # or: git config core.hooksPath .githooks
bun run dev        # or: cargo run
```

Bun is optional; every script in `package.json` is a plain command you can run
yourself.

## Making a change

1. Branch from `main`.
2. Keep the change to one topic.
3. Run the checks; they must pass:
   ```bash
   bun run check   # cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test
   ```
4. Add tests for behaviour changes, especially in `src/engine.rs`.
5. Add a line under "Unreleased" in [CHANGELOG.md](CHANGELOG.md) for anything a
   user would notice.
6. Open a pull request and fill in the template.

## Code guidelines

- Read [docs/architecture.md](docs/architecture.md) first.
- `src/engine.rs` is a pure state machine: no I/O, and time is always passed
  in as `now: Instant`.
- Never hold the engine lock across a file write or a channel send.
- No network requests; fonts, sounds and icons are embedded from `assets/`.
- Format with `rustfmt` and keep `clippy` clean.

## Design guidelines

- The design system is in [design/](design/README.md). Colours, type and sizes
  come from `design/tokens.json`.
- Icons are generated; see [docs/workflows/icons.md](docs/workflows/icons.md).
- The FigCraft file is changed with edit scripts; see
  [docs/workflows/figcraft-edit.md](docs/workflows/figcraft-edit.md).
- UI copy is in English, for a light theme in a small desktop window.
- Commit `design/tamatisi.figcraft` only at the end of a milestone, in its
  own commit. Previews and generated edit JSON stay local.
- Record design decisions in [docs/decisions.md](docs/decisions.md).

## What not to commit

The repo is public. `references/` (third-party mock-ups, previews, backups) and
`design/private/` are git-ignored, and the pre-commit hook rejects them if they
are forced in. The maintainer's own art in `design/` is committed. New fonts or images
must have a license that allows redistribution; add the license file next to
them (as in `assets/fonts/`).

## Commit messages

Short imperative summary (under ~70 characters), then a blank line and the why
if it isn't obvious. For example: `Show task actions only on hover`.

## Agents

Coding agents should read [AGENTS.md](AGENTS.md). The same rules apply to their
changes, and a person reviews every pull request.

## License

By contributing you agree that your work is released under the
[MIT License](LICENSE).

## Code of conduct

Everyone taking part is expected to follow the
[Code of Conduct](CODE_OF_CONDUCT.md).
