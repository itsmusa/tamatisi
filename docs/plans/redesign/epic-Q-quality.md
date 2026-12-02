# Epic Q: Quality, CI and release (milestones M-A, M-B, M-G)

---

## Q4a · CI: build and check · S

**Depends on:** F0. **Milestone:** M-A.

**Story:** As a contributor, I want every push and pull request built and
tested automatically, so that breakage shows up without anyone's desktop.

**Acceptance criteria**
1. `.github/workflows/ci.yml`, triggered on `push` and `pull_request` to `main`, one job `check` on `ubuntu-latest`:
   - `sudo apt-get update && sudo apt-get install -y pkg-config libasound2-dev`
   - `dtolnay/rust-toolchain@stable` with components `rustfmt, clippy`
   - `Swatinem/rust-cache@v2`
   - `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`
2. No secrets, no deploy, no network use by the tests.
3. README's facts line gains a CI badge link once the first run is green (an image from `github.com/<owner>/tamatisi/actions/workflows/ci.yml/badge.svg`, which is served by GitHub itself).

**Verify:** the maintainer pushes a branch (the agent does not push) and the job passes.

---

## Q4b · CI: launch check on Xvfb · S

**Depends on:** Q4a, W2. **Milestone:** M-B.

**Story:** As a contributor, I want CI to start the real app on an X server, so
that start-up crashes and window problems are caught.

**Acceptance criteria**
1. A second job `launch` (needs `check`) installs `xvfb openbox xdotool x11-utils dbus` plus the build packages, builds `--release`, and runs a script `scripts/ci-launch-check.sh` with `xvfb-run -a`.
2. The script, with `HOME`, `XDG_CONFIG_HOME`, `XDG_DATA_HOME` and `XDG_RUNTIME_DIR` (mode 700) pointing into a temp dir so no real settings, data or single-instance socket are touched:
   - starts `openbox &`, waits 1 s;
   - starts `dbus-run-session -- ./target/release/tamatisi &` and records the PID;
   - polls up to 10 s for `xdotool search --name '^Tamatisi$'`;
   - checks with `xprop -id <win> _NET_WM_WINDOW_TYPE` that the type is `_NET_WM_WINDOW_TYPE_NORMAL`;
   - checks the process is still alive after 3 more seconds;
   - kills it and exits 0; any failed check exits 1 with a message.
3. Expected stderr noise (no audio device, no tray host, no logind) is allowed; a panic is not (`grep -q 'panicked' log && exit 1`).
4. No test-only code is added to the app.

**Verify:** run the script locally under `xvfb-run` if the maintainer has `xvfb` installed; otherwise in CI.

---

## Q1 · Accessibility pass · M

**Depends on:** all screen stories (T*, PL*, K2, K3, H3, S3). **Milestone:** M-G.

**Acceptance criteria**
1. Contrast: every text/background pair used in the app meets WCAG AA (4.5:1 for text under 18 px bold, 3:1 for larger text and for icons and chart bars) in both looks. Write `docs/workflows/contrast.md` with the pairs and ratios (compute with a small test that uses the theme constants and composites Frost fills over white and over `#2E3B43` as the worst cases).
2. Keyboard: Tab reaches every control in visual order; Space and Enter activate; Esc closes popovers, cancels editing, then leaves a screen (W3); focus rings are visible (F6).
3. Screen readers: enable eframe's `accesskit` feature in `Cargo.toml` (it is off today because `default-features = false`); every icon-only button gets a label: "Start", "Pause", "Resume", "Stop", "Skip break", "Sound on/off", "Shrink to pill", "Open window", "Settings", "Timer", "Stats", "Edit task", "Delete task", "Reorder task".
4. Hit targets are at least 32 × 32 logical px.

**Tests:** the contrast test; a test that walks the Tab order on Home and asserts the sequence.

**Verify:** navigate every screen with the keyboard only; with Orca on GNOME, button names are read.

---

## Q2 · Manual QA checklist · S

**Depends on:** PL3, W4. **Milestone:** M-G (the maintainer uses a draft from M-B on).

**Acceptance criteria**
1. `docs/workflows/manual-qa.md`, about 20 numbered checks, each with the expected result: launch in each mode; window in taskbar and Alt-Tab, not on top; Mini → pill on top, not in Alt-Tab, clicks pass beside it; Expand and double-click back; drag in both modes; close button → pill; right-click menu items; glass look (and `TAMATISI_GLASS`); full-screen hide; Ctrl+Alt+P; tray items; lock and suspend pause; Reduce motion; 100 % and 150 % scaling; work area shorter than 640 (P15).
2. `CONTRIBUTING.md` links it. `.github/ISSUE_TEMPLATE/bug_report.yml` gains required fields: distribution and version, desktop, session type (X11/Wayland), compositor (if known), display scaling.

**Verify:** the maintainer runs it once on GNOME and records the result in the PR.

---

## Q3 · Performance budget · S

**Depends on:** all screen stories. **Milestone:** M-G.

**Acceptance criteria**
1. Timer running, no pointer over the window, no animation: CPU ≤ 1 % on the maintainer's laptop (measure with `top -p <pid>` over 60 s) and repaints no more often than every 250 ms.
2. RSS ≤ 80 MB after visiting every screen once (`ps -o rss`).
3. In debug builds, counters for mesh builds and texture uploads; on an idle frame both stay at 0. Remove or `cfg(debug_assertions)` them afterwards.

**Verify:** numbers in the PR description.

---

## Z1 · Docs and changelog · S

**Depends on:** everything above. **Milestone:** M-G.

**Acceptance criteria**
1. `docs/architecture.md` rewritten for the new modules, modes, threads, files and UI states (keep the engine section; replace "UI states and theme" and "Material").
2. `README.md`: How to use (modes, screens, controls table incl. right-click menu and Esc), Settings (new fields, live changes), Tray menu, Troubleshooting (glass looks, window too tall, quitting), "Good to know" (today-only tasks, data files).
3. `CHANGELOG.md` → Unreleased describes the redesign for users.
4. `docs/decisions.md` has rows for every decision taken during implementation.
5. The progress tracker shows every story `done` (or `deferred`).

---

## Z2 · Remove the old pill code and fonts · S

**Depends on:** PL3, F2. **Milestone:** M-G.

**Acceptance criteria**
1. Removed once nothing uses them: the old colour constants and drawing in `ui.rs` (`TOMATO`, `CORAL`, `LEAF`, `CREAM`, `BERRY_DARK`, `BLUSH`, `GLASS`, `BG_RAISED*`, `TEXT_DIM`, `paint_glass`, `paint_pearl`), `assets/fonts/Inter-*.ttf`, `JetBrainsMono-SemiBold.ttf` and their licence files, and their registration in `fonts.rs`.
2. `cargo clippy --all-targets -- -D warnings` passes with no `#[allow(dead_code)]` left from this work.
3. The release binary size before and after is noted in `CHANGELOG.md`.
