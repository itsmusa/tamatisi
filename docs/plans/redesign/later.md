# Later: deliberately not in this release

Do not build these now. Each needs its own small plan and the maintainer's go-ahead.

| Item | Design reference | Why later | What already prepares it |
|---|---|---|---|
| Week strip and calendar popover for planning other days | Screens 7–9 (originals in the "Later" row after F7) | P8: keep a Pomodoro timer small | `Task.day` exists; `roll_over` handles past days |
| Today-by-hour stats | Screen 10 | P9 | `history.jsonl` has exact end times |
| KDE blur look (`_KDE_NET_WM_BLUR_BEHIND_REGION`, glass values 80/55/50 %) | Pill and screens as designed | P11: only KWin benefits | `Look` enum, `glass.*` tokens |
| "Desktop report" issue form and README "Tested on" table | — | No users to report yet | Q2 checklist |
| Mascot from original art (sprite sheets) | Motion page | P1: needs redrawn, publishable art | `mascot::paint` API (M0) |
| Launcher icon (`.desktop` `Icon=`) from the new brand | Brand page | Old icon removed in R5 | Brand tokens and banner |
| Git LFS for the design file | — | Milestone-only commits (R4) keep history small | — |
| Undo for deleted tasks | — | Small first release | Writer keeps whole snapshots |
| Long breaks (every 4th break) | — | Engine change; not requested | Daily goal counts blocks |
| File watcher for `settings.json` edits | — | In-app settings cover it | `settings::load` |
