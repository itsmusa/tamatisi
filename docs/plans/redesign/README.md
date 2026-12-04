# Redesign plan: start here

> **Historical build plan.** The source of truth for what shipped is the code,
> [CHANGELOG.md](../../../CHANGELOG.md) and [docs/decisions.md](../../decisions.md).

The step-by-step plan for building the Tamatisi redesign in Rust. It is written
for coding agents: every story says what to build, in which files, in what
order, how to test it and how to know it is done. People can use it to review
and to track progress.

**Status:** built and being checked. The redesign is in the tree: Window and
Pill modes, the four screens, tasks, stats, settings and the tray. Rows below
are changed only when this pass could confirm the code: `done` means the code is
present, `review` means it still needs a check on a real desktop (see
`docs/workflows/manual-qa.md`). Q1 and F8 are partly verified, Q2's checklist
is written but not run, Q3 is measured (see `docs/decisions.md`), and G1 is
paused.
**One open approval:** story R2 (rewriting git history) is deferred.

## Files in this folder

Read them in this order. A story only needs its own epic file plus the first
three.

| File | What is in it | When to read |
|---|---|---|
| [README.md](README.md) | This page: how to work, milestones, progress tracker | Always, first |
| [conventions.md](conventions.md) | Rules, commands, definition of done, test patterns, stop conditions, PR template | Always, before any story |
| [context.md](context.md) | What we build, design-to-state map, decisions, desktop support, architecture, facts about the current code | Always, before any story |
| [epic-R-cleanup.md](epic-R-cleanup.md) | Repo cleanup (R1–R6) | Milestone M-0 |
| [epic-F-foundations.md](epic-F-foundations.md) | Theme, fonts, brush, icons, glass, widgets, design sync (F0–F7) | M-A |
| [epic-W-window.md](epic-W-window.md) | Window shell, modes, routing, glass looks, full-screen hide (W1–W5) | M-B, M-F |
| [epic-T-timer.md](epic-T-timer.md) | Home and running screens, stop, flash (T1–T4) | M-B |
| [epic-PL-pill.md](epic-PL-pill.md) | Pill body, states, interaction (PL1–PL3) | M-B |
| [epic-K-tasks.md](epic-K-tasks.md) | Task store, Home card, Tasks screen, block link (K1, K2, K3, K5) | M-C, M-D |
| [epic-H-stats.md](epic-H-stats.md) | History, aggregation, stats screen (H1–H3) | M-D |
| [epic-S-settings.md](epic-S-settings.md) | Settings model, live config, settings screen, tray (S1–S4) | M-B, M-E |
| [epic-M-mascot.md](epic-M-mascot.md) | Mascot stills (M0; M2 dropped, M1 deferred) | M-B, M-F |
| [epic-Q-quality.md](epic-Q-quality.md) | Accessibility, QA checklist, performance, CI, docs, old code removal (Q1–Q4, Z1, Z2) | M-A, M-G |
| [tokens.md](tokens.md) | Every design token and its Rust name | F1 and any UI story |
| [later.md](later.md) | What is deliberately not in this release | When tempted to add scope |

## How to work (the loop)

1. Open the progress tracker below and take the **first story whose status is
   "todo" and whose dependencies are all "done"**. Follow the milestone order.
   Never start two stories at once in the same working tree.
2. Read the story fully, then the files it lists under **Read first**.
3. Follow its **Steps** in order. Do not skip the tests.
4. Run the **Verify** block. Every line must pass.
5. Check the **definition of done** in [conventions.md](conventions.md#definition-of-done).
6. Set the story's status in the tracker to **"review"** and write the PR
   description using the template in conventions.md. Do not commit or push
   unless the maintainer asks.
7. If anything in the story is wrong, unclear or impossible, **stop** (see
   [stop conditions](conventions.md#stop-conditions)). Do not improvise around
   the plan.

## Milestones

Each milestone ends with an app the maintainer can run and check with
`docs/workflows/manual-qa.md`.

| Milestone | Stories, in order | Result |
|---|---|---|
| **M-0 Repo cleanup** | R1, R3, R4, R5, R6 (R2 only after explicit approval) | No third-party art in tracked files, unused files gone, small history from now on |
| **M-A Foundations** | F0, F1, F2, F3, F4, F5, F6, F7, Q4a | The building blocks exist and are tested; CI was added here and later removed by the maintainer. The app still looked like the old pill |
| **M-B Two modes, timer only** | S1, W1, W2, W3, M0, T1, T2, T3, T4, PL1, PL2, PL3, W5, Q4b | The new look end to end for the timer: window and pill, without tasks or stats |
| **M-C Tasks** | K1, K2, K3 | Plan today's tasks |
| **M-D History and stats** | H1, K5, H2, H3 | See this week's focus |
| **M-E Settings** | S2, S3, S4 | Change everything in the app |
| **M-F Glass and motion** | W4 (M2 dropped) | Frost and Solid looks; the mascot stays still |
| **M-G Quality and release** | Q1, Q2, Q3, Z1, Z2 | Ready to tag |

Parallel work (only with separate working trees and one agent per story):
inside M-A, F3, F4 and F7 can run alongside each other after F1; K1 and H1
(pure stores) can be built during M-B.

## Progress tracker

Status values: `todo`, `doing`, `review`, `done`, `deferred`, `dropped`. Update
the status in the same change as the story's code.

| ID | Story | Size | Depends on | Status |
|---|---|---|---|---|
| R1 | Take the mascot and dial art out of the tracked design file | M | — | done |
| R2 | Remove the published art from git history ⛔ approval | M | R1 | deferred |
| R3 | Edit-script hygiene | S | — | done |
| R4 | Design file commit policy | S | R1 | done |
| R5 | Remove unused files | S | — | done |
| R6 | Trim `package.json` | S | R5 | done |
| F0 | Kick-off and baseline | S | R1, R3, R4, R5, R6 | done |
| F1 | Theme from tokens | M | F0 | done |
| F2 | Brand fonts and fixed-width countdown | S | F1 | done |
| F3 | Hand-drawn brush in Rust | M | F1 | done |
| F4 | Icons as textures | M | F1 | done |
| F5 | Glass surfaces | M | F1, F3 | done |
| F6 | Widget kit | L | F2, F3, F4, F5 | review |
| F7 | Design file catches up with the decisions | M | F0, R1 | done |
| F7b | Design sync: radius/space to tokens, solid panels, Text 2 captions, no blur | S | F7 | done |
| Q4a | CI: build and check (dropped: workflow removed by the maintainer) | S | F0 | deferred |
| S1 | Settings model additions | S | F0 | done |
| W1 | Window mode shell | L | F6, S1 | done |
| W2 | Mini ↔ pill switching | M | W1 | done |
| W3 | Screen routing and top bar | S | W1, F7 | done |
| M0 | Placeholder mascot (superseded by A1; the app now draws the original stills) | M | F3 | done |
| T1 | Home (Focus · Ready) | L | W3, F6, M0 | done |
| T2 | Running layouts | L | T1, M0 | done |
| T3 | Two-step stop | S | T2 | done |
| T4 | Phase-end flash | S | T2 | done |
| PL1 | Pill body and layout | M | W2, F6 | done |
| PL2 | Pill states | M | PL1 | done |
| PL3 | Pill interaction and right-click menu | S | PL2, W3 | done |
| W5 | Full-screen hide per mode | S | W2 | review |
| Q4b | CI: launch check on Xvfb (dropped with Q4a) | S | Q4a, W2 | deferred |
| A1 | Restore original art (design file, tomato timer, mascot and repo policy done 2026-12-02; M2 dropped 2026-12-04, so the app draws the original stills only): design file, app assets (mascot, half-face, tomato timer), Gaegu font, tokens, repo policy | L | T1, M0 | done |
| G1 | Glassmorphism: paused by the maintainer 2026-12-03; the glass code stays in `glass.rs` behind `GLASS_PAUSED` and `TAMATISI_GLASS` turns it back on | L | A1 | deferred |
| F8 | Polish: antialiased hand-drawn meshes, Play glyph size, tomato icon crown | S | T1 | partly — Play glyph 28 px and window outline antialiased; tomato crown needs `design/traces` + `normalise_traces.py` + `bun run icons`; `brush.rs` `strip_mesh` remains |
| K1 | Task store | M | F0 | done |
| K2 | Home task card | M | K1, T1 | done |
| K3 | Tasks screen (today) | L | K2, W3, F7 | done |
| H1 | Block history | M | F0 | done |
| K5 | Task and block link | S | K1, H1 | done (a finished focus block calls `add_pomodoro` and saves the list in `src/app.rs` `apply_block`) |
| H2 | Stats aggregation | S | H1, K1 | done |
| H3 | Stats screen (this week) | M | H2, W3, F6, F7 | done |
| S2 | Live config in the engine | S | S1 | done |
| S3 | Settings screen | M | S1, S2, F6, W3, F7 | done |
| S4 | Tray update | S | S3, W2 | done |
| W4 | Glass looks: Frost and Solid | M | W2, F5, F7 | done |
| M2 | Mascot playback and triggers (update 2026-12-03: each mood's 2 s timeline loops while painted; supersedes AC 1–3's plays-once-and-holds; update 2026-12-04: animation removed and the mascot shows the still pose of its mood) | M | M0, T2, S1 | dropped |
| Q1 | Accessibility pass | M | all screen stories | partly — Tab order, focus rings and hit targets verified; real screen reader (Orca) and keyboard check not verified |
| Q2 | Manual QA checklist | S | PL3, W4 | review — checklist written, not run |
| Q3 | Performance budget | S | all screen stories | review — measured; see `docs/decisions.md` |
| Z1 | Docs and changelog | S | everything above | review |
| Z2 | Remove the old pill code and fonts | S | PL3, F2 | done |
| M1 | Mascot sprite sheets from original art | M | M0, original art | deferred |

Story IDs are stable. Do not renumber; add new stories with a new ID and a
row here.

## Open questions for the maintainer

**Release gates still open for 0.2.0.** These must be closed or explicitly
accepted by the maintainer before the tag:

- Sounds provenance (R1): both phase-end WAVs have unknown authorship and
  licence; confirm or replace them (see (e)).
- C2PA marks (R2/f): 22 of the 26 art SVGs record an AI-assisted origin; confirm
  that the provenance and MIT licence are the intended public record (see (f)).
- Manual QA not run (R4): `docs/workflows/manual-qa.md` has not been run on a
  real desktop; Q2 is still `review` and Q1's Orca/keyboard check is unverified.
- Focus-ring contrast: `ACCENT_SOFT` is below 3:1 on every surface; see (a) and
  `docs/workflows/contrast.md`.
- Pill keyboard focus: the pill asks for no keyboard focus, so Tab, Space and
  Esc on the pill depend on the window manager; see (g).

- (a) The focus ring (`ACCENT_SOFT`) measures 2.32:1 on the window, 2.01:1 on
  `PANEL_SOLID` and 2.81:1 on Paper, below the 3:1 WCAG 2.2 non-text threshold.
  The focus-ring pair is also missing from the contrast test.
- (b) Resolved 2026-12-04: the four measured per-screen values (`BODY_INK_DROP`,
  `TICK_GAP`, `STRIKE_OPACITY` and `MAIN_GLYPH`) became tokens
  (`size.settings.body-ink-drop`, `size.stats.tick-gap`, `opacity.strike` and
  `icon.size.xl`), so the "sizes come from tokens" rule holds. The remaining
  local layout constants stay local under the 2026-12-01 and 2026-12-02
  decisions.
- (c) The release binary measured about 30.9 MB (30,910,488 bytes) on
  2026-12-04. `CHANGELOG.md` records 28,291,512 bytes before `accesskit` and
  32,858,832 bytes for an earlier after-build that also carried other
  unreleased work.
- (d) The `winit = 0.30.13` pin in `Cargo.toml` must follow eframe if it moves
  to winit 0.31.
- (e) The two phase-end WAVs (`assets/sounds/focus_end.wav` and
  `assets/sounds/break_end.wav`) have no author or licence in the repository or
  its history; `assets/PROVENANCE.md` marks both **UNKNOWN, maintainer must
  confirm**.
- (f) 22 of the 26 art SVGs carry a C2PA manifest recording an AI-assisted
  origin (the dial, all five mascot stills, and 16 of the 20 animation frames);
  the repository treats them as the maintainer's MIT art. The maintainer should
  confirm that this provenance and licence are the intended public record.
- (g) The pill asks the window manager for no keyboard focus
  (`WM_HINTS.input = 0`), so Tab, Space and Esc on the pill depend on the window
  manager. Keyboard access is verified in Window mode and in the in-process
  tests only.
