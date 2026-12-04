# Conventions for every story

Read this before starting any story. It applies to all of them.

## Ground rules (from `AGENTS.md`, made concrete)

| Rule | What it means in practice |
|---|---|
| `engine.rs` stays pure | No file, network, thread, channel or clock use inside `engine.rs`. Every time-dependent method takes `now: Instant` from the caller. Tests pass made-up `Instant`s |
| Never hold a lock across I/O | Lock, change, **clone**, unlock, then write the file or send on a channel. Applies to the engine, settings, task and history mutexes. Clippy will not catch this; reviewers will |
| Assets are embedded | Use `include_bytes!` / `include_str!` on files under `assets/`. The app never reads asset files at run time and never touches the network |
| No magic values in UI code | Colours, sizes, radii, spacing, type and timings come from `src/ui/theme.rs` (story F1). If a value is missing, add a token to `design/tokens.json` first, then to `theme.rs`, and add a row to `docs/decisions.md` |
| Stick to the original design | The FigCraft designs are fixed. Never replace, restyle or "improve" art or UI, and never substitute a placeholder for original art. Be creative in the code (rendering, caching, animation, structure), not in the design. If something cannot be reproduced exactly, stop and ask |
| Third-party material stays out | Never commit anything under `references/` or `design/private/`. `design/traces/` and `design/illustrations/` are the maintainer's original art and are committed (2026-12-02 decision). Never import third-party art into the tracked design file or into `assets/` |
| Captions on panels use Text 2 | On Surface panels (cards, unfocused inputs, tabs on a card) secondary text is `TEXT_2`; `TEXT_3` fails AA there (tokens.md) |
| English UI copy | All strings in the app are English. Copy comes from the FigCraft screens or this plan |
| Errors never crash the app | Background threads log with `eprintln!` and keep going or stop quietly. No `unwrap()`/`expect()` on I/O, parsing or locks outside tests; recover poisoned locks with `unwrap_or_else(|p| p.into_inner())` as the existing code does |
| No new dependencies by default | Only `resvg` and `chrono` are approved (see context.md, D2 and D9). Anything else needs a stop-and-ask |
| Commit only when asked | Leave changes uncommitted unless the maintainer asks. Never push. Never force-push (except R2, with approval) |

## Commands

| Task | Command | Without Bun |
|---|---|---|
| Full check (must pass) | `bun run check` | `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test` |
| Format | `cargo fmt` | |
| Run the app | `bun run dev` | `cargo run` |
| Rebuild icons | `bun run icons` | see `package.json` |
| Render the design | `bun run design:render` | `python3 design/tools/figcraft_apply.py --render` |
| Apply a FigCraft edit | `python3 design/tools/figcraft_apply.py design/edits/<file>.json` (add `--dry-run` first) | |
| Is FigCraft open? | `pgrep -x figcraft` (must print nothing before any design edit) | |

If `cargo build` fails in `alsa-sys` with "pkg-config could not be found",
stop and ask the maintainer to install `pkg-config` and `libasound2-dev`.
Never install system packages yourself.

## Definition of done

A story is done only when **all** of these hold:

- [ ] Every acceptance criterion in the story is met. Tick them in the PR description.
- [ ] Every test the story names exists and passes; new code has tests in the same change.
- [ ] `bun run check` passes with no warnings.
- [ ] The **Verify** block of the story has been run, line by line.
- [ ] **Design fidelity (UI stories, mandatory).** Run
      `python3 design/tools/compare_screen.py "<FigCraft frame name>"` for every
      screen the story touches (it exports the frame, runs the app with isolated
      settings, captures the window, and writes `references/compare/<slug>-side.png`
      and `-diff.png`). **Open the side-by-side image and look at it.** Every visible
      difference in layout, size, colour, font, stroke or spacing is fixed, or listed
      in the PR description with a reason the maintainer can accept. States the tool
      cannot reach (timer running, hover) are compared by hand from a capture.
- [ ] **The design wins.** Where this plan's text and the FigCraft screen disagree,
      build what the screen shows and note the plan text as wrong in the PR.
- [ ] No literal colours, sizes or durations were added outside `theme.rs`
      (`rg -n "Color32::from_rgb|from_rgba" src --glob '!theme.rs'` shows only old code that Z2 removes).
- [ ] `CHANGELOG.md` → `## [Unreleased]` lists user-visible changes (Added / Changed / Removed).
- [ ] `docs/decisions.md` has a dated row for any choice someone could ask "why?" about.
- [ ] The story's status in the [progress tracker](README.md#progress-tracker) is set to `review`.

## Test patterns

### Pure logic

Plain `#[test]` functions in a `#[cfg(test)] mod tests` at the bottom of the
module. Use made-up times: `let t0 = Instant::now(); let t1 = t0 + Duration::from_secs(60);`.
For dates, build fixed values with `chrono::NaiveDate::from_ymd_opt(2026, 3, 29).unwrap()`
(allowed in tests).

### UI interaction

Follow the existing harness in `src/ui/mod.rs` (`mod tests`, function `frame`):

```rust
fn frame(ctx: &egui::Context, /* state… */, time: f64, events: Vec<egui::Event>) -> Option<Action> {
    let input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(W, H))),
        time: Some(time),
        events,
        ..Default::default()
    };
    let mut action = None;
    let mut output = ctx.run_ui(input, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| { action = show(ui, /* … */); });
    });
    output.textures_delta.clear();
    action
}
```

- Run ~20 empty frames first (time 0.0 → 2.0) so fades and layout settle.
- Click = `PointerMoved(pos)`, then `PointerButton { pressed: true }`, then `pressed: false`, in one frame.
- Keys = `egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }`.
- Text = `egui::Event::Text(String)`.
- Assert on the returned action or the state, never on pixels.
- Put each screen's layout maths in a pure function (`fn layout(rect) -> Layout`) so tests can find button positions without hard-coding them.

### Files

Use a unique temp directory per test:
`let dir = std::env::temp_dir().join(format!("tamatisi-test-{}-{}", std::process::id(), name));`
Create it, run, then `std::fs::remove_dir_all(&dir)`. Never touch the real
`~/.config/tamatisi` or `~/.local/share/tamatisi`: every store takes its
directory as a parameter, and only `main.rs` passes the real one.

## Design edits (FigCraft)

Some stories change `design/tamatisi.figcraft`. Always:

1. `pgrep -x figcraft` prints nothing (FigCraft closed). If it prints, stop and ask the maintainer to close it.
2. Write a generator `design/edits/YYYY-MM-DD-NN-short-name.generator.py` that writes its JSON to `references/edits/` (after R3). Look at existing generators for helpers.
3. `--dry-run` it, open the previews in `references/previews/`, fix, repeat.
4. Apply it. Add a row to `design/edits/README.md`.
5. Do **not** commit the design file mid-milestone (R4).

Full procedure: `docs/workflows/figcraft-edit.md`. Page indices for
`page.select` are the order `page.list` returns (today: 0 Icons, 1 Screens,
2 Foundations, 3 Pill, 4 Motion, 5 Brand). Check with `page.list` before relying on them.

## Stop conditions

Stop work on the story, write down what you found, and ask the maintainer when:

- a step would need a crate other than `resvg` or `chrono`;
- a step would need a system package, a network download or a font/asset file not in the repo;
- the design (FigCraft) and this plan disagree and the story does not say which wins;
- an acceptance criterion cannot be met as written (explain why and propose a change);
- FigCraft is running and a design edit is needed;
- a change would touch `references/`, `design/traces/`, `design/illustrations/` or `design/private/` content in a tracked file;
- anything marked ⛔.

Do not "temporarily" work around a stop condition.

## PR description template

```markdown
## <ID> · <title>

<one paragraph: what changed and why>

### Acceptance criteria
- [x] …each criterion from the story…

### Tests
- `module::tests::name` — what it proves

### Verify
- `bun run check` — pass
- Ran the app: <what was checked, against which FigCraft screen>

### Differences from the design
- <none, or each difference with a reason>

### Decisions recorded
- <rows added to docs/decisions.md, or none>
```

## Writing style for code and docs

- Names follow the design: `Screen::Tasks`, `PillState::BreakHover`, `Look::Frost`.
- Comments explain why, not what. Keep functions short; put layout maths in pure functions.
- UI copy uses the exact strings from the plan (they match the FigCraft screens). Use the middle dot `·` (U+00B7) where the design does.
- Docs: plain English, short sentences, no marketing words.
