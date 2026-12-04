# Epic K: Tasks (milestones M-C, M-D)

Today-only task list (P8). The UI thread owns the list in memory; a writer
thread saves it. Days roll over: unfinished tasks from earlier days become
today's.

---

## K1 · Task store · M

**Depends on:** F0.

**Story:** As a user, I want my tasks saved on my computer, so that they are
still there tomorrow.

**Read first:** `src/store/settings.rs` (`save`, temp file + rename), context.md §7 (files and the `Task` struct).

**Acceptance criteria**
1. `Cargo.toml` adds `chrono` with features `clock` and `serde` (D9). Record the version in the D9 row.
2. `src/store/fsutil.rs`: `pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String>` (create parent dirs, write `path.tmp`, `sync_all`, rename) and `pub fn data_dir() -> Result<PathBuf, String>` (`dirs::data_dir()/tamatisi`). `settings::save` is refactored to use `write_atomic` with no behaviour change.
3. `src/domain/tasks.rs`: `TaskList { version: u32, next_id: u64, tasks: Vec<Task> }` with pure methods:
   - `add(&mut self, title: &str, today: NaiveDate) -> Result<u64, TaskError>` (trims; 1–120 characters counted as `chars()`; appended last among today's open tasks);
   - `rename(id, title) -> Result<(), TaskError>`, `delete(id)`, `complete(id, now: DateTime<Local>)`, `uncomplete(id)`, `move_to(id, index)` (among today's open tasks; renumbers `order` 0..n);
   - `roll_over(today)`: every open task with `day < today` gets `day = today` and goes after today's own open tasks, keeping relative order;
   - `open_today(today) -> Vec<&Task>` (sorted by `order`), `done_on(day) -> Vec<&Task>` (sorted by `done_at`), `get(id)`, `add_pomodoro(id)`.
4. `load(dir) -> TaskList`: missing file → empty list; unreadable or invalid JSON → rename the file to `tasks.json.bad-<unix time>`, log once, return an empty list; unknown `version` > 1 → same as invalid.
5. Writer thread: `spawn_writer(dir) -> Sender<TaskList>`. It receives whole snapshots, waits 300 ms for more, writes only the newest (coalescing), with `write_atomic`. The UI clones the list after each change and sends it; no lock is held across the send.
6. `UiState` holds `current_task: Option<u64>`; default = the first of `open_today`. If the current task is completed or deleted, it moves to the next open task (or `None`).
7. `main.rs` loads at start, calls `roll_over(today)`, and the UI calls `roll_over` again whenever the local date it last saw changes (checked once per frame, cheap).

**Tests:** every operation (including refusing an empty or 121-character title); `move_to` renumbering; `roll_over` keeps order and puts carried tasks after today's; JSON round trip; corrupt file is renamed and an empty list returned; the writer coalesces three quick sends into one write (count writes with a test hook writing into a temp dir); `write_atomic` leaves no `.tmp` file behind.

**Verify:** `cargo test tasks fsutil settings`.

---

## K2 · Home task card · M

**Depends on:** K1, T1.

**Story:** As a user, I want to add a task and see today's list on the Home
screen, and choose what I am working on.

**Read first:** FigCraft screens 1, 15, 16; F6 `text_input`, `task_row`, `tabs`.

**Acceptance criteria**
1. Task input: clicking it or pressing Ctrl+N focuses it (screen 16: Paper, Primary stroke, "Enter" hint); typing then Enter adds a task to today and keeps focus for the next one; Esc clears the text and removes focus; an empty or whitespace-only Enter does nothing.
2. The card shows today's open tasks (To-do tab) or today's done tasks (Completed tab), at most as many rows as fit (4 at 640 px), scrolling beyond. Row meta (P3): `Today · No pomodoros yet`, `Today · 1 pomodoro`, `Today · N pomodoros`; done rows: `Done HH:MM · N pomodoros`.
3. Clicking a row (not its actions) makes it the current task; the current task's dot has a 2 px `ACCENT_SOFT` ring. Hover shows Edit, Delete, Grip (Edit opens the Tasks screen in editing mode for that task: `Action::Go(Screen::Tasks { tab: ToDo, editing: Some(id) })`).
4. Delete removes the task immediately (no confirm; there is no undo in this release).
5. **See all** opens the Tasks screen (W3 route).
6. With no open tasks today, the empty state (screen 15) shows instead of rows.

**Tests:** add via Enter; refuse empty; Esc clears; click sets current; current moves on delete/complete; tab switch shows done tasks; meta strings for 0, 1, 2 pomodoros.

**Wiring left over from K1** (K1 could not touch `main.rs`/`ui.rs`; do it here):

```rust
// main.rs, at start, beside settings::load():
let tasks_dir = fsutil::data_dir().map_err(|err| eprintln!("tasks disabled: {err}")).ok();
let today = chrono::Local::now().date_naive();
let mut tasks = tasks_dir.as_deref().map(tasks::load).unwrap_or_default();
let tasks_tx = tasks_dir.map(tasks::spawn_writer); // Option<Sender<TaskList>>, moved into the UI
if tasks.roll_over(today) > 0 { if let Some(tx) = &tasks_tx { let _ = tx.send(tasks.clone()); } }
let current_task = tasks::current_after_change(None, &[], &tasks.open_ids(today)); // UiState.current_task

// ui, each frame: check the local date (cheap); on change, roll_over + current_after_change + save
// around every change: before = open_ids(today); apply (log Err, skip save); after = open_ids(today);
// current_task = current_after_change(current_task, &before, &after); send a clone to tasks_tx
```

**Verify:** compare with screens 1, 15, 16; restart the app and see tasks persist.

---

## K3 · Tasks screen (today) · L

**Depends on:** K2, W3, F7.

**Story:** As a user, I want today's full task list on its own screen, so that I
can see and arrange more than fits on Home.

**Read first:** FigCraft screens 7, 8, 17 (after F7: no week strip).

**Acceptance criteria**
1. Screen 7: below the top bar, `tabs` "To-do / Completed" in `type_::TITLE` as the heading, the task input, and a task card filling the rest of the height with a summary line (`6 tasks · 9 pomodoros`, singular forms per P3) and scrolling rows.
2. Screen 8: the Completed tab lists today's done tasks (TaskDone icon, struck-through title, `Done HH:MM · N pomodoros`); hover shows Delete only; clicking the TaskDone icon un-completes the task.
3. Screen 17: Edit or double-click on a row turns it into a single-line field (Paper, 1.5 px Primary stroke) with the hint `Enter to save · Esc to cancel`; Enter saves (refusing empty), Esc cancels. Opening with `editing: Some(id)` starts in this state.
4. Dragging a row by its grip reorders today's open tasks; a 2 px `ACCENT` line shows the drop position; the drop calls `move_to`.
5. Clicking a row's dot, or Ctrl+Enter on a focused row, completes it; the row fades out over `motion::STATE` and appears in Completed.

**Tests:** summary strings; edit save and cancel; `fn drop_index(pointer_y, row_rects) -> usize`; complete and un-complete move between tabs.

**Verify:** compare with screens 7, 8, 17; reorder and restart: order persists.

---

## K5 · Task and block link · S

**Depends on:** K1, H1. **Milestone:** M-D.

**Story:** As a user, I want each finished focus block counted on the task I was
working on.

**Acceptance criteria**
1. The UI keeps the current task id in an `Arc<AtomicU64>` (0 = none) that the tick thread reads when a focus block ends (H1 puts it into the `BlockRecord`).
2. When the UI receives `AppEvent::BlockFinished(record)` with `task_id = Some(id)`, it calls `tasks.add_pomodoro(id)` and sends a snapshot to the writer.
3. Break blocks never count.

**Tests:** `add_pomodoro` increments only the matching task; a record without a task changes nothing; handling the event sends one snapshot.

**Verify:** run a 1-minute focus with a current task; its row shows `1 pomodoro`.
