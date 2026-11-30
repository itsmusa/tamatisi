# Decisions

Product and design decisions, newest last. Add a row when you make a choice
someone might later ask "why?" about. Don't rewrite old rows; add a new one
that supersedes them.

| Date | Decision | Why |
|---|---|---|
| 2026-11-15 | Rewrite as a pure-Rust Linux app (`eframe`/`egui`, X11) instead of Tauri on Windows | Native, small, no webview. See [architecture.md](architecture.md) |
| 2026-11-30 | Redesign targets a **light theme** for a **small desktop window**, not mobile | The reference mock-ups are mobile, but the app is a desktop timer |
| 2026-11-30 | Design in FigCraft (`design/tamatisi.figcraft`), edited headlessly with `figcraft-cli` scripts | Open-source, offline, scriptable; edits are reviewable files in `design/edits/` |
| 2026-11-30 | `design/tokens.json` (W3C design tokens) is the source of truth | One place for colours, type and sizes that both the design file and the code can follow |
| 2026-11-30 | Darken Primary `#CF492F` → `#C7462D`, Text 2 → `#4E565A`, Text 3 → `#656869`; text on red is white | Meet WCAG AA contrast. Cream on red was 3.1:1; white is 4.8:1 |
| 2026-11-30 | Drop "Ink strong"; merge Accent into Primary soft and Chart fill into Text inactive | "Ink strong" was lighter than Ink; the merged pairs were near-duplicates |
| 2026-11-30 | Desktop type scale: countdown 32 px (was 56), smallest text 11 px (was 10) | The mobile sizes don't fit a small window; 10 px is too small on desktop |
| 2026-11-30 | Icons are hand-drawn on a 24 px grid, ~2 px line, ink in `currentColor` | Keeps the sketchy character while lining up and recolouring cleanly |
| 2026-11-30 | English UI copy only; ignore the Mandarin text in the mock-ups | Product language |
| 2026-11-30 | Task rows show edit, delete and the drag grip **only on hover** | Desktop pattern; frees width so titles don't wrap |
| 2026-11-30 | Reorder tasks with a **drag grip**, not up/down chevrons | The chevrons weren't understood as "reorder" |
| 2026-11-30 | Removed the "Time setting" label from the dial | The dial reads clearly without it |
| 2026-11-30 | Gaegu Bold for the dial duration only | Matches the dial's hand-drawn numbers; too informal for running text |
| 2026-11-30 | Third-party mock-ups, and art that closely follows them (`design/traces/`, `design/illustrations/`), stay out of git | The repo is public; that material is someone else's work |
