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
| 2026-11-30 | While the timer runs, the mascot takes over the Home screen: status chip, mascot, countdown, current task, controls. The task list is hidden until the timer is idle | One thing to look at while focusing; matches the mock-ups' flow |
| 2026-11-30 | Mascot face per state: calm (focus), question (paused), worried (last 3 min), time-up (block done), rest (break) | The face tells you the state at a glance |
| 2026-11-30 | Tasks screen picks a day from a week strip (today highlighted) with a calendar popover for other dates | Most planning is this week; the calendar covers the rest without taking space |
| 2026-11-30 | Stats use bar charts (pomodoros per hour for Today, per day for the last 7 days), not the mock-ups' area chart | Counts per hour or day are separate amounts; bars read them exactly |
| 2026-11-30 | Chart bars use Text 3 (`#656869`), today's bar Primary with its value; hovered bar Text 2 with a tooltip | `slate-400` is only 2.5:1 on the window background; Text 3 passes 3:1 for graphics |
| 2026-11-30 | Back links and stat numbers use Primary deep, not Primary | Primary on the window background or Surface is below AA (about 3.9:1 and 3:1) |
| 2026-11-30 | The pill becomes a **mini mode** of the full window: Mini shrinks the window to it, Expand (or double-click) opens it again | Keeps the always-on-top pill people already use, and links it to the new screens |
| 2026-11-30 | Light pill: Paper capsule, 56 px, progress ring round the tomato instead of the bottom track | Matches the light theme; the ring reads at a glance in a small space |
| 2026-11-30 | Pill shows controls only on hover, except Ready, Paused and Time up, which keep their next action visible | Running state stays quiet; stopped states need a one-click way on |
| 2026-11-30 | Breaks use the Primary soft ring and the outline tomato; no green | The palette has no green token; a softer red keeps the set small |
| 2026-11-30 | Added `shadow.raised` and `size.pill` tokens | The pill, popover and tooltip needed one shared shadow; the pill size had no token |
| 2026-11-30 | Pill outline, progress ring and round buttons are hand-drawn pen strokes (Ink outline with a faint Primary-soft echo, like the mascot); supersedes the plain Paper capsule | Matches the hand-drawn icons and mascot |
| 2026-11-30 | Pill body is frosted glass (`color.bg.glass` Paper 50 %, 12 px background blur); solid Paper without a compositor | Floats over other apps without hiding them; X11 needs a compositor to blur |
| 2026-11-30 | The pill shows no task name: time plus a state word (Ready, Paused, Almost done…), nothing while focus runs | Keeps the pill small and calm |
| 2026-11-30 | "Almost done" is the engine's warning: the last 60 s of a running focus block (supersedes "last 3 min") | The design must show what the engine does |
| 2026-11-30 | Once a break is ready or running, the stop button shows Skip (`skip` icon) | The engine's stop and skip are one control in a break |
| 2026-11-30 | Stop needs two clicks: the first fills the button red and says "Click again to stop" for 2 s | Matches the engine; avoids losing a block by accident |
| 2026-11-30 | A Settings screen (from a `settings` button next to Mini, and from the tray) holds every setting in `settings.rs` | The tray menu alone hid focus and break length and idle reset |
| 2026-11-30 | The main window uses the pill's material: frosted glass (`color.bg.window-glass` 80 %, 40 px blur), panels in lighter glass (`color.bg.panel-glass`), hand-drawn outline | One material for the window and the pill |
| 2026-11-30 | The window glass is more opaque and blurred than the pill's (80 % / 40 px vs 50 % / 12 px) | The window holds lists and small text; it must stay readable over any wallpaper |
| 2026-11-30 | Focused inputs, hovered rows, popovers and tooltips stay solid Paper | Where you type or read closely, nothing should show through |
| 2026-11-30 | Main window is 483 × 640 (`size.window`), down from 483 × 803 | 803 tall read as a phone; this is a desktop window |
| 2026-11-30 | Timer / stats nav sits top-left in the window's top bar, opposite Settings and Mini; the bottom hill and "‹ Timer" back links are gone | Frees ~100 px of height; one bar for all window-level controls |
| 2026-11-30 | Every mascot mood has a 2 s animation of four key poses; calm (breathe, blink, settle) added | The focus face is on screen longest and was the only one still |
| 2026-11-30 | Mascot animations play once on their trigger, then hold pose 1; with reduced motion, pose 1 only | Keeps the "no looping animations" rule; motion marks a change of state |
| 2026-11-30 | README banner and palette are rendered from a FigCraft Brand page (`docs/brand/`), using only our own art: tomato icon, glass pill, brush strokes | Brand images stay in the design system, and nothing from the mock-ups is published |
| 2026-11-30 | Brand type sizes (wordmark 72, tagline 22) live under `brand` in tokens, apart from the UI scale | Marketing images need bigger type than the small window ever uses |
| 2026-11-30 | Build the redesign as **one native window that morphs** between a 483 × 640 window and the mini pill (D1) | `x11.rs` already owns hints, input shape and drag for one window; two viewports would double that |
| 2026-11-30 | Render icons and art from SVG with `resvg` into cached egui textures (D2) | Crisp at any scale; recolour by swapping `currentColor` |
| 2026-11-30 | Port the hand-drawn brush to Rust as triangle-strip and fan meshes (D3) | egui fills only convex paths; strips and fans need no triangulation crate |
| 2026-11-30 | Mascot animation from pre-rendered sprite sheets (D4) | Matches the 2 s previews; simple playback |
| 2026-11-30 | Glass = translucent fill + KWin blur hint; solid fills without a compositor (D5) | X11 apps cannot blur the desktop themselves |
| 2026-11-30 | Tasks in `~/.local/share/tamatisi/tasks.json`, finished blocks in `history.jsonl` (D6) | User data in the XDG data dir; append-only history cannot corrupt earlier days |
| 2026-11-30 | Window mode is a normal window; only Pill mode is always on top (D7, P4) | A 483 × 640 window floating over everything gets in the way |
| 2026-11-30 | `src/theme.rs` mirrors `tokens.json` by hand, guarded by a test (D8) | Readable constants without a build script; the test stops drift |
| 2026-11-30 | Local dates with `chrono` (D9) | "Today", the week strip and stats need the local time zone |
| 2026-11-30 | The mascot, Home half-face and dial art never ship; the app uses a placeholder mascot drawn with our brush until original art exists (P1) | That art follows third-party mock-ups and the repo is public |
| 2026-11-30 | New `daily_goal` setting (default 4); the Focus chip reads "Focus · N of goal" (P2) | Gives "1 of 4" a real meaning |
| 2026-11-30 | Task rows show pomodoros spent ("Today · 2 pomodoros"), not time estimates (P3) | Counted automatically; no extra input when adding a task |
| 2026-11-30 | Right-click on the pill opens a menu (Expand, Settings…, Quit) instead of quitting (P5) | Quitting by accident lost the running block |
| 2026-11-30 | "See all" on the Home task card opens the Tasks screen (P6) | The Tasks screen had no way in |
| 2026-11-30 | "Reduce motion" setting: still mascot, short fades (P7) | Respects people who find motion distracting |
| 2026-12-01 | Desktop testing in three tiers: maintainer on Ubuntu GNOME (XWayland) at 100 % and 200 %, CI on Xvfb + openbox, community reports through a checklist and issue form | Tamatisi should work on any Linux desktop; nobody owns them all |
| 2026-12-01 | Three glass tiers: Blur (KWin), Frost (compositor without blur: GNOME, Cinnamon, Xfce, picom), Solid (no compositor); `TAMATISI_GLASS` overrides | GNOME, the main target, never blurs; 50 % glass without blur is unreadable |
| 2026-12-01 | Remove third-party-derived art (mascot, half-face, dial) from the tracked design file; keep a full copy in git-ignored `design/private/`; rewriting published history needs the maintainer's approval (plan R1, R2) | The repo is public and the art follows someone else's mock-ups |
| 2026-12-01 | Commit `design/tamatisi.figcraft` only at milestone ends; do not commit edit JSON that a generator rebuilds (P12, P13) | The design file is 15 MB per version; edits 14–15 alone were 18 MB of points |
| 2026-12-01 | Remove unused files: old logo sources, `icon.png`, `sprite.svg` and `build_sprite.py`; drop Gaegu and set the dial to Montserrat ExtraBold 24 (P10) | Nothing used them; Gaegu was 2.9 MB for six characters |
| 2026-12-01 | First release: tasks are today-only (P8), stats show the last 7 days only (P9), glass has Frost and Solid looks only (P11) | Keep a Pomodoro timer small; week planning, hourly stats and KDE blur come later |
| 2026-12-01 | CI launch check runs from outside the app (`xdotool`, `xprop`); no test-only code path in `main.rs` | Test hooks in shipping code are a liability |
| 2026-12-01 | The X11 window type is Normal in both modes; Pill mode's behaviour comes from `_NET_WM_STATE` (above, sticky, skip taskbar, skip pager) and the `WM_HINTS` input flag (revises D7) | Window managers do not reliably accept a type change after the window is mapped; states and hints can change at any time |
| 2026-12-01 | Closing the window in Window mode shrinks it to the pill; Quit lives in the tray and the pill's right-click menu (P14) | A timer should keep running when its window is closed; undecorated windows still get Alt+F4 |
| 2026-12-01 | If the work area is shorter than 640 px the window shrinks to fit, never below 520, and long lists scroll (P15) | 483 × 640 does not fit small screens or high scaling |
| 2026-12-01 | Maintainer's manual tests run at 100 % and 150 % scaling, not 200 % | A 640 px window cannot fit a 1080p screen at 200 % (540 logical px) |
| 2026-12-01 | The redesign plan is split into `docs/plans/redesign/` (index, conventions, context, one file per epic) | Agents load only what a story needs; each story lists steps, tests and checks |
| 2026-12-01 | Placeholder art replaces third-party-derived mascot and dial art in the tracked design file | The repo is public; third-party-derived art must not ship (R1) |
| 2026-12-01 | Icons are rasterised with `resvg` 0.50 (`default-features = false`, no text) via its `usvg` and `tiny-skia` re-exports; `currentColor` takes the tint, explicit colours keep theirs | Crisp at any display scale; one approved dependency (D2) |
| 2026-12-01 | The Frost window draws a 1 px Paper line at 40 % along its top inner edge in place of FigCraft's glass effect | egui cannot refract a blurred backdrop; a top highlight reads as the same glass without a shader |
| 2026-12-01 | Added `radius.window` = 12 px for the main window and screen corners | The design draws every screen at 12; none of the 6 / 10 / 16 steps fits |
| 2026-12-01 | Widget-level measurements with no design token (hover overlay 6 %, press scale 0.96, 32 px minimum hit target, 2 px focus ring, slider/toggle knob 16 px, input height 36, stepper Shift step 5, etc.) live as named constants at the top of each widget file | They are component details, not shared design values; promote one to `tokens.json` only when a second component needs it |
| 2026-12-01 | `icons::paint` takes its texture cache out of egui's context data before loading textures | Loading inside `data_mut` deadlocks in egui 0.37 (found by F6's tests) |
| 2026-12-01 | Panels are solid Surface in every look; captions on panels use Text 2. Frost applies to the window (98.8 %) and the pill (90 %) only | Text 3 on Surface is 3.5:1 even when opaque; Text 2 passes only from ~97 % opacity, so translucent panels cannot carry readable captions (WCAG AA) |
| 2026-12-01 | Sync the FigCraft radius and spacing variables to `tokens.json` (6/10/16, space M 12, L 16) | The design file still used the mobile values; tokens are the source of truth |
| 2026-12-01 | `tomato-700` (Primary deep, `text.accent`) darkened from `#954436` to `#8C3F32` | Small accent text on solid Surface panels measured 4.18:1; the new value is 4.6:1 there and darker everywhere else |
| 2026-12-01 | Pill mode sets skip-taskbar and skip-pager itself (with above, sticky and no focus), since the window type is Normal in both modes | Without them the pill would appear in the taskbar and Alt-Tab |
| 2026-12-01 | Full-screen hiding applies to Pill mode only (W5's rule, built in W1) | The window is a normal window and must never vanish |
| 2026-12-01 | Window height follows the monitor's work area (`_NET_WORKAREA`): full when it fits, else work area − 32, never below 520 (P15) | Small screens and high scaling |
| 2026-12-01 | Added `size.top-bar.height` (56) and `size.control.round` (32) | W1 needed them; values must come from tokens |
| 2026-12-01 | Esc leaves Tasks, Stats or Settings for the Timer, but not while a text field had focus in the previous frame | egui clears focus before the Esc frame runs, so checking focus in that frame would discard a task being typed |
| 2026-12-01 | The plain dial is drawn in Ink with ticks at the rim; the duration stays `TEXT_ACCENT` | Matches FigCraft screen 1; Primary ticks ran into the text |
| 2026-12-01 | Screen layout measurements (column x, gaps, dial box) are named constants in each screen file, like the widget constants | They are layout details of one screen, not shared values |
| 2026-12-01 | The placeholder mascot is an outline tomato (Primary pen ring, Primary-soft echo, no fill), in the design file and the app; supersedes the filled body from R1/M0 | The original screens drew an outline tomato; the filled body was an error in the plan text, not a design choice |
| 2026-12-01 | Every UI story must pass a side-by-side check against its FigCraft frame (`design/tools/compare_screen.py`); where the plan text and the design disagree, the design wins | The app drifted from the designs because stories were checked against prose |
| 2026-12-01 | Round buttons use egui's antialiased circles (thin 1.5 px Primary ring, clean disc) instead of wobbly meshes | The design draws neat buttons; egui meshes are not antialiased and looked lumpy |
| 2026-12-01 | In Focus · Ready, Stop is drawn as a normal Outline button that does nothing; active tabs use Text accent with a Text accent underline | That is what the FigCraft screens show; the plan text said otherwise and the design wins |
| 2026-12-01 | The countdown uses natural digit spacing, centred, like the design; supersedes the fixed-width digit slots | Slots left visible gaps around narrow digits ("04:1 2"); the maintainer prefers matching the design over a perfectly steady width |
| 2026-12-01 | The DST stats tests use fixed Berlin times on 29 March 2026 and assume the test machine's zone is between UTC−10 and UTC+13 | Covers the maintainer's zone and CI (UTC); a fully zone-independent fixture would need injecting the local zone into the aggregation |
| 2026-12-02 | The maintainer's original mascot, Home half-face and tomato timer are restored and may be published; this supersedes P1 (placeholder art), R1 and M0 as to the art, and reverses P10 (Gaegu returns for the dial label) | The art is the maintainer's design and their call to publish; replacing it was never requested |
| 2026-12-02 | Glassmorphism is a core part of the design and is restored: translucent window (80 %), panels (55 %) and pill (50 %) with background blur and the glass edge, as in edits 11 and 14; supersedes the solid-panel / no-blur decisions of 2026-12-01 (F7b) and the 'KDE blur later' scope cut (P11) | The maintainer designed and asked for glass on the pill and every screen; removing it was not requested |
| 2026-12-02 | The pill's right-click menu opens to the right of the pill, top-aligned, as in the FigCraft frame; the pill window grows right and down while it is open | The design wins over the plan text ("below the pill") |
| 2026-12-02 | Glass is a real blurred backdrop on every desktop, built by the app (blurred wallpaper first, live capture of windows behind if feasible, KWin hint where available); supersedes the claim that GNOME cannot blur | GNOME offers no blur-behind request, but the app can blur what it can see; the maintainer wants true glassmorphism |
| 2026-12-02 | No task is current by default; only a click chooses one (K2) | Design screen 1 shows no ring on any row, so the first open task is not auto-selected (supersedes K1 criterion 6's default) |
| 2026-12-02 | Measured Home card offsets (bottom pad 30, list pad 14, dot drop 1 px, meta drop 3 px) stay as layout constants in `screens/timer.rs` | They come from matching FigCraft screen 1 pixel for pixel; they are layout details of one screen |
| 2026-12-02 | `glass::Look::Backdrop`: the app blurs the desktop wallpaper itself (gsettings/KDE/Xfce/feh discovery, Gaussian at 1/4 scale with sigma = half the design radius: 40 px window, 12 px pill) and draws the crop behind the translucent glass; default when a wallpaper and a compositor exist; `TAMATISI_GLASS=backdrop|frost|solid` overrides | GNOME offers no blur-behind, but the app can blur what it can read |
| 2026-12-02 | Panels are translucent again (55 %), so Text 2 captions measure 4.61:1 over the blurred wallpaper (passes AA by a thin margin); Text 3 captions fail AA in every look and are not used on panels | Glass is the design; contrast is reported, not traded away silently |
| 2026-12-02 | `image` gets the `jpeg` feature (already in the local crate cache); no new crate | Wallpapers are usually JPEG |
| 2026-12-02 | The original `dial.svg` is embedded in the app (`assets/art/`) and drawn through resvg; Gaegu Bold is the `hand` font family again (`typography.dial`) | Restores the maintainer's tomato timer exactly; supersedes the plain dial |
| 2026-12-02 | The FigCraft glass is restored from the original file: windows 80 % + blur 40, panels 55 %, pills 50 % + blur 12; the focused input stays solid Paper | Matches the maintainer's original design; Text 2 captions on panel glass measure 4.61–5.26:1 (pass), Text 3 fails and is not used there |
| 2026-12-02 | The pre-commit hook and `.gitignore` no longer block `design/illustrations/`, `design/traces/` or the art-name check; only `references/` and `design/private/` stay local | The maintainer decided the original art is part of the design and may be published |
| 2026-12-02 | The stats chart axis never goes below 12 (`AXIS_FLOOR`); bar tops snap to whole pixels; the stats tooltip is its own drawing (date in Micro Text 3 above the count in Caption Ink) | Frames 11 and 18 both use a 0–12 axis and the design's tooltip line styles are the reverse of the shared widget's |
| 2026-12-02 | Settings → Pill position Reset clears the saved pill position instead of moving a window; the Window group order follows the design (Pill position before Reduce motion); saves happen 300 ms after the last change | The pill only exists in Pill mode; the design wins over the plan's order |
| 2026-12-02 | The engine records each focus block with the length it ran with | Changing the focus length mid-block must not log wrong minutes to history |
| 2026-12-02 | Inputs and cards share one translucent panel fill (`glass::field_fill`) drawn with a rounded rect; focused and editing outlines are plain 1.5 px strokes | Hand-drawn fan meshes overlap, which shows as streaks once a fill is translucent |
