# Epic H: History and stats (milestone M-D)

Every finished focus block is appended to `history.jsonl`. The UI keeps the
records in memory and computes the stats from them.

---

## H1 · Block history · M

**Depends on:** F0 (and K1 for `fsutil` and `chrono`; if K1 is not done, add them here).

**Story:** As a user, I want each finished focus block remembered, so that I
can see my progress.

**Read first:** `src/runtime.rs`, `src/domain/engine.rs` (`Event::PhaseEnded`), context.md §7.

**Acceptance criteria**
1. `src/domain/history.rs`: `BlockRecord` (context.md §7, `Copy`) and `History { records: Vec<BlockRecord> }`. `src/store/history.rs`: `load(dir) -> History` (missing file → empty; each line parsed separately; a bad line is skipped and counted; one `eprintln!` with the count), and `spawn_writer(dir, event_tx, ctx) -> Sender<BlockRecord>`.
2. The writer appends one line per record (`OpenOptions::new().create(true).append(true)`, `writeln!`, `flush`), then sends `AppEvent::BlockFinished(record)` and requests a repaint. If the append fails it logs and still sends the event (the UI count stays right for the session).
3. `runtime::spawn_tick_loop` takes a `Sender<BlockRecord>` and an `Arc<AtomicU64>` (current task, K5). On `Event::PhaseEnded(Phase::Focus)` it builds the record (`ended_at: Local::now()`, `minutes` = the engine's configured focus minutes, `task_id` from the atomic, 0 → `None`) and sends it **after** releasing the engine lock.
   - `Local::now()` is called in `runtime.rs`, not in `engine.rs` (the engine stays pure).
   - Add `Engine::focus_minutes(&self) -> u32` (pure getter) for `minutes`.
4. Only blocks that reach 0:00 produce a record (that is when the engine emits `PhaseEnded(Focus)`); stopping never does.
5. The UI loads history at start and pushes each `BlockFinished` record into memory.

**Tests:** append then load returns the records in order; a corrupt middle line is skipped and the others load; engine-level test with made-up `Instant`s: start, tick past the end → one `PhaseEnded(Focus)`; start, stop → none.

**Verify:** run a 1-minute focus; `~/.local/share/tamatisi/history.jsonl` gains one line.

---

## H2 · Stats aggregation · S

**Depends on:** H1, K1.

**Story:** As a developer, I want pure functions that turn history and tasks
into the numbers on the stats screen.

**Acceptance criteria**
1. In `history.rs`:
   - `by_day(records, today: NaiveDate) -> [(NaiveDate, u32); 7]`: counts per local date for the 7 days ending today, oldest first, zero-filled;
   - `focus_minutes(records, from: NaiveDate, to: NaiveDate) -> u32`;
   - `done_today(records, today) -> u32` (used by T2's chip).
2. In `tasks.rs`: `open_count(today) -> usize`, `done_count(from, to) -> usize`.
3. Dates come from `record.ended_at.date_naive()` (already local). A day with a DST change still counts correctly because buckets are by local date, not by 24-hour steps.
4. `fn nice_ticks(max: u32) -> Vec<u32>`: 3–4 round gridline values starting at 0 whose top value is above `max` with headroom (e.g. max 10 → 0, 4, 8, 12; max 2 → 0, 1, 2, 3; max 0 → 0, 1).

**Tests:** fixed fixtures across a week, including the last Sunday of March in Europe/Berlin built with explicit `FixedOffset` times; empty history; `nice_ticks` for 0, 1, 2, 9, 10, 41.

**Verify:** `cargo test history`.

---

## H3 · Stats screen (this week) · M

**Depends on:** H2, W3, F6, F7.

**Story:** As a user, I want to see how much I focused this week.

**Read first:** FigCraft screens 11 and 18 (after F7: title "This week", no tabs).

**Acceptance criteria**
1. Layout below the top bar: two totals cards side by side (panel, radius `L`): **To-do** = `open_count(today)`, **Completed** = `done_count(today − 6, today)`, labels Subtitle `TEXT_2`, numbers `type_::DISPLAY` `TEXT_ACCENT`. Then the title `This week` (Title, Ink). Then `Pomodoros by day` (Caption `TEXT_2`) and a summary in Body Ink: `41 pomodoros · 17h 5m of focus` (`1 pomodoro`; minutes under an hour as `25m`; 0 → see 3).
2. A bar chart 300 tall: gridlines from `nice_ticks` in `SURFACE` (1 px), tick labels Micro `TEXT_3` on the left, 7 bars (`DATA_NEUTRAL`, today's bar `DATA_HIGHLIGHT` with its value above in Caption Ink), top corners rounded 4 px, x labels Micro `TEXT_3` (`Tue`, `Wed`, …, `Today` in Ink). Hovering a bar turns it `TEXT_2` and shows a tooltip (F6) with the date (`Fri 27 Nov`) and `9 pomodoros`.
3. No records in the 7 days (screen 18): no bars, summary `No pomodoros yet`, and the centred note `Finish a focus block and it shows up here` (Body `TEXT_3`) over the empty grid.
4. The chart never puts numbers on every bar and has no legend.

**Tests:** `fn bar_rects(counts, rect, ticks) -> [Rect; 7]` heights proportional and below the top gridline; hover hit-testing returns the right day; summary strings for 0, 1 and many; empty state.

**Verify:** with no history, compare with screen 18; run two or three 1-minute focus blocks (set `focus_min` to 1 in settings.json, then set it back) and compare with screen 11. The full-week look is covered by the `bar_rects` tests. Never edit the real `history.jsonl` by hand.
