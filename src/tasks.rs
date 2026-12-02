//! Today's task list (P8): the model, its pure operations, loading from
//! `tasks.json`, and the writer thread that saves it (context.md §7, D6).
//!
//! The UI thread owns the `TaskList`. It sends whole snapshots to the writer
//! and never shares the list with a thread, so no lock is held across a write.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use chrono::{DateTime, Local, NaiveDate};
use serde::{Deserialize, Serialize};

use crate::fsutil;

const FILE_NAME: &str = "tasks.json";
const VERSION: u32 = 1;
const MAX_TITLE_CHARS: usize = 120;
/// Snapshots that arrive within this time of the first one of a burst are
/// merged into a single write.
const COALESCE: Duration = Duration::from_millis(300);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Task {
    pub id: u64,
    pub title: String,
    /// The day the task belongs to. After roll-over this is always today.
    pub day: NaiveDate,
    /// Position among the open tasks of `day`, counted from 0.
    pub order: u32,
    /// Focus blocks finished while this task was current.
    pub pomodoros: u32,
    pub done_at: Option<DateTime<Local>>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TaskList {
    pub version: u32,
    /// Id for the next added task. Starts at 1 because 0 means "no task"
    /// in the tick thread's atomic (K5).
    pub next_id: u64,
    pub tasks: Vec<Task>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskError {
    /// The title is empty after trimming.
    Empty,
    /// The title is longer than 120 characters after trimming.
    TooLong,
    /// No task has this id.
    NotFound,
    /// The task is completed, so it has no place among the open tasks.
    NotOpen,
}

impl std::fmt::Display for TaskError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Empty => "task title is empty",
            Self::TooLong => "task title is longer than 120 characters",
            Self::NotFound => "no task has that id",
            Self::NotOpen => "task is completed",
        })
    }
}

impl Default for TaskList {
    fn default() -> Self {
        Self {
            version: VERSION,
            next_id: 1,
            tasks: Vec::new(),
        }
    }
}

impl TaskList {
    /// Adds a task to the end of `today`'s open tasks and returns its id.
    pub fn add(&mut self, title: &str, today: NaiveDate) -> Result<u64, TaskError> {
        let title = clean_title(title)?;
        let id = self.next_id;
        let order = self.open_ids(today).len() as u32;
        self.tasks.push(Task {
            id,
            title,
            day: today,
            order,
            pomodoros: 0,
            done_at: None,
        });
        self.next_id += 1;
        Ok(id)
    }

    pub fn rename(&mut self, id: u64, title: &str) -> Result<(), TaskError> {
        let title = clean_title(title)?;
        self.find_mut(id)?.title = title;
        Ok(())
    }

    /// Removes the task. Later open tasks of its day move up one place.
    pub fn delete(&mut self, id: u64) -> Result<(), TaskError> {
        let index = self.index_of(id)?;
        let task = self.tasks.remove(index);
        if task.done_at.is_none() {
            self.renumber(task.day);
        }
        Ok(())
    }

    /// Marks the task done at `now`. A task that is already done keeps its
    /// first `done_at`.
    pub fn complete(&mut self, id: u64, now: DateTime<Local>) -> Result<(), TaskError> {
        let task = self.find_mut(id)?;
        if task.done_at.is_some() {
            return Ok(());
        }
        task.done_at = Some(now);
        let day = task.day;
        self.renumber(day);
        Ok(())
    }

    /// Reopens a done task at the end of its day's open tasks.
    pub fn uncomplete(&mut self, id: u64) -> Result<(), TaskError> {
        let day = match self.get(id) {
            None => return Err(TaskError::NotFound),
            Some(task) if task.done_at.is_none() => return Ok(()),
            Some(task) => task.day,
        };
        // Counted before the task rejoins the open list, so it lands last.
        let last = self.open_ids(day).len() as u32;
        let task = self.find_mut(id)?;
        task.done_at = None;
        task.order = last;
        Ok(())
    }

    /// Moves an open task so it sits at `index` among its day's open tasks.
    /// An index past the end puts the task last.
    pub fn move_to(&mut self, id: u64, index: usize) -> Result<(), TaskError> {
        let task = self.get(id).ok_or(TaskError::NotFound)?;
        if task.done_at.is_some() {
            return Err(TaskError::NotOpen);
        }
        let day = task.day;
        let mut ids = self.open_ids(day);
        let from = ids
            .iter()
            .position(|&open| open == id)
            .ok_or(TaskError::NotOpen)?;
        ids.remove(from);
        ids.insert(index.min(ids.len()), id);
        self.assign_orders(&ids);
        Ok(())
    }

    /// Moves every open task from an earlier day to `today`. They go after
    /// today's own open tasks, in their earlier order (oldest day first).
    /// Returns how many tasks moved, so the caller knows whether to save.
    pub fn roll_over(&mut self, today: NaiveDate) -> usize {
        let mut carried: Vec<(NaiveDate, u32, u64)> = self
            .tasks
            .iter()
            .filter(|task| task.done_at.is_none() && task.day < today)
            .map(|task| (task.day, task.order, task.id))
            .collect();
        if carried.is_empty() {
            return 0;
        }
        carried.sort();

        let mut ids = self.open_ids(today);
        ids.extend(carried.iter().map(|&(_, _, id)| id));
        for task in self.tasks.iter_mut() {
            if task.done_at.is_none() && task.day < today {
                task.day = today;
            }
        }
        self.assign_orders(&ids);
        carried.len()
    }

    /// Open tasks for `today`, in list order.
    pub fn open_today(&self, today: NaiveDate) -> Vec<&Task> {
        let mut open: Vec<&Task> = self
            .tasks
            .iter()
            .filter(|task| task.done_at.is_none() && task.day == today)
            .collect();
        open.sort_by_key(|task| task.order);
        open
    }

    /// Tasks completed on `day` (local time), in the order they were completed.
    pub fn done_on(&self, day: NaiveDate) -> Vec<&Task> {
        let mut done: Vec<&Task> = self
            .tasks
            .iter()
            .filter(|task| task.done_at.is_some_and(|at| at.date_naive() == day))
            .collect();
        done.sort_by_key(|task| task.done_at);
        done
    }

    /// How many tasks are open for `today` (the To-do figure on the stats screen).
    pub fn open_count(&self, today: NaiveDate) -> usize {
        self.open_today(today).len()
    }

    /// How many tasks were completed on a local day from `from` to `to`, both
    /// days included.
    pub fn done_count(&self, from: NaiveDate, to: NaiveDate) -> usize {
        self.tasks
            .iter()
            .filter(|task| {
                task.done_at
                    .is_some_and(|at| (from..=to).contains(&at.date_naive()))
            })
            .count()
    }

    pub fn get(&self, id: u64) -> Option<&Task> {
        self.tasks.iter().find(|task| task.id == id)
    }

    /// Counts one finished focus block on the task. Unknown ids are an error;
    /// the caller decides whether that matters.
    pub fn add_pomodoro(&mut self, id: u64) -> Result<(), TaskError> {
        let task = self.find_mut(id)?;
        task.pomodoros = task.pomodoros.saturating_add(1);
        Ok(())
    }

    pub fn open_ids(&self, day: NaiveDate) -> Vec<u64> {
        self.open_today(day).iter().map(|task| task.id).collect()
    }

    /// Gives each id its position in `ids` as its `order`.
    fn assign_orders(&mut self, ids: &[u64]) {
        for (order, id) in ids.iter().enumerate() {
            if let Some(task) = self.tasks.iter_mut().find(|task| task.id == *id) {
                task.order = order as u32;
            }
        }
    }

    /// Closes any gap in `order` among the open tasks of `day`.
    fn renumber(&mut self, day: NaiveDate) {
        let ids = self.open_ids(day);
        self.assign_orders(&ids);
    }

    fn index_of(&self, id: u64) -> Result<usize, TaskError> {
        self.tasks
            .iter()
            .position(|task| task.id == id)
            .ok_or(TaskError::NotFound)
    }

    fn find_mut(&mut self, id: u64) -> Result<&mut Task, TaskError> {
        self.tasks
            .iter_mut()
            .find(|task| task.id == id)
            .ok_or(TaskError::NotFound)
    }

    /// Fixes what a hand edit could break: gaps or repeats in `order`, and a
    /// `next_id` that would reuse an existing id.
    fn repair(&mut self) {
        let mut days: Vec<NaiveDate> = self
            .tasks
            .iter()
            .filter(|task| task.done_at.is_none())
            .map(|task| task.day)
            .collect();
        days.sort();
        days.dedup();
        for day in days {
            self.renumber(day);
        }

        let highest = self.tasks.iter().map(|task| task.id).max().unwrap_or(0);
        self.next_id = self.next_id.max(highest.saturating_add(1)).max(1);
    }
}

/// Whether `raw` would be accepted as a title (the UI keeps the typed text when not).
pub fn accepts_title(raw: &str) -> bool {
    clean_title(raw).is_ok()
}

/// The pomodoro count as the rows say it (P3): `No pomodoros yet`, `1 pomodoro`,
/// `N pomodoros`.
pub fn pomodoro_text(count: u32) -> String {
    match count {
        0 => "No pomodoros yet".to_owned(),
        1 => "1 pomodoro".to_owned(),
        n => format!("{n} pomodoros"),
    }
}

/// Meta line of an open task (P3): `Today · 2 pomodoros`, and `No pomodoros yet`
/// alone when there are none (screens 1, 7 and 17 show it that way).
pub fn open_meta(pomodoros: u32) -> String {
    match pomodoros {
        0 => pomodoro_text(0),
        _ => format!("Today · {}", pomodoro_text(pomodoros)),
    }
}

/// Meta line of a completed task: `Done 09:40 · 2 pomodoros`, in local time.
pub fn done_meta(done_at: DateTime<Local>, pomodoros: u32) -> String {
    format!(
        "Done {} · {}",
        done_at.format("%H:%M"),
        pomodoro_text(pomodoros)
    )
}

/// Trims the title and checks its length. The limit counts characters, not
/// bytes, so accented letters count once.
fn clean_title(raw: &str) -> Result<String, TaskError> {
    let title = raw.trim();
    match title.chars().count() {
        0 => Err(TaskError::Empty),
        count if count > MAX_TITLE_CHARS => Err(TaskError::TooLong),
        _ => Ok(title.to_string()),
    }
}

/// Works out the current task after the open list changed (K2, criterion 6).
///
/// `before` and `after` are today's open task ids in order, before and after
/// the change. A current task that is still open stays current. A current task
/// that left the list moves to the nearest open task below it, or above it if
/// it was last. With nothing open, the result is `None`. With no current task,
/// the first open task is chosen.
pub fn current_after_change(current: Option<u64>, before: &[u64], after: &[u64]) -> Option<u64> {
    let first = || after.first().copied();
    let Some(id) = current else {
        return first();
    };
    if after.contains(&id) {
        return Some(id);
    }
    let Some(pos) = before.iter().position(|&open| open == id) else {
        return first();
    };
    let below = before[pos + 1..].iter().find(|open| after.contains(open));
    let above = before[..pos].iter().rev().find(|open| after.contains(open));
    below.or(above).copied()
}

/// Loads the list from `dir/tasks.json`. A missing file is an empty list. A
/// file that cannot be read or parsed, or that has a newer version, is moved
/// aside to `tasks.json.bad-<unix time>` so no data is lost, and an empty list
/// is returned.
pub fn load(dir: &Path) -> TaskList {
    let path = dir.join(FILE_NAME);
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return TaskList::default(),
        Err(err) => return quarantine(dir, &format!("cannot read: {err}")),
    };
    match parse(&text) {
        Ok(list) => list,
        Err(reason) => quarantine(dir, &reason),
    }
}

fn parse(text: &str) -> Result<TaskList, String> {
    let mut list: TaskList = serde_json::from_str(text.trim_start_matches('\u{feff}'))
        .map_err(|err| format!("invalid JSON: {err}"))?;
    if list.version > VERSION {
        return Err(format!("unknown version {}", list.version));
    }
    list.version = VERSION;
    list.repair();
    Ok(list)
}

fn quarantine(dir: &Path, reason: &str) -> TaskList {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or(0);
    let from = dir.join(FILE_NAME);
    let to = dir.join(format!("{FILE_NAME}.bad-{stamp}"));
    match fs::rename(&from, &to) {
        Ok(()) => eprintln!("tasks file unusable ({reason}); moved to {}", to.display()),
        Err(err) => eprintln!("tasks file unusable ({reason}) and could not be moved: {err}"),
    }
    TaskList::default()
}

/// Starts the writer thread for `dir` and returns the channel to send
/// snapshots on. If the thread cannot start, the returned sender fails on
/// send and the app runs without saving tasks.
pub fn spawn_writer(dir: PathBuf) -> Sender<TaskList> {
    match spawn_with(COALESCE, move |list| write_file(&dir, list)) {
        Ok((tx, _handle)) => tx,
        Err(err) => {
            eprintln!("tasks writer unavailable: {err}");
            mpsc::channel().0
        }
    }
}

fn write_file(dir: &Path, list: &TaskList) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(list).map_err(|err| format!("serialize tasks: {err}"))?;
    fsutil::write_atomic(&dir.join(FILE_NAME), &bytes)
}

fn spawn_with<F>(window: Duration, mut write: F) -> io::Result<(Sender<TaskList>, JoinHandle<()>)>
where
    F: FnMut(&TaskList) -> Result<(), String> + Send + 'static,
{
    let (tx, rx) = mpsc::channel();
    let handle = thread::Builder::new()
        .name("tasks-writer".into())
        .spawn(move || writer_loop(&rx, window, &mut write))?;
    Ok((tx, handle))
}

/// Takes the first snapshot of a burst, keeps taking snapshots for `window`
/// after it, then writes only the newest. The window is fixed, not a quiet
/// period, so a long stream of changes still gets saved every `window`.
/// Returns when every sender has gone and the last snapshot is written.
fn writer_loop<F>(rx: &Receiver<TaskList>, window: Duration, write: &mut F)
where
    F: FnMut(&TaskList) -> Result<(), String>,
{
    while let Ok(first) = rx.recv() {
        let mut latest = first;
        let deadline = Instant::now() + window;
        let mut closed = false;
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            match rx.recv_timeout(remaining) {
                Ok(next) => latest = next,
                Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => {
                    closed = true;
                    break;
                }
            }
        }
        if let Err(err) = write(&latest) {
            eprintln!("cannot save tasks: {err}");
        }
        if closed {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    use chrono::{FixedOffset, TimeZone};

    fn today() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 6, 15).unwrap()
    }

    fn yesterday() -> NaiveDate {
        today().pred_opt().unwrap()
    }

    fn day_before() -> NaiveDate {
        yesterday().pred_opt().unwrap()
    }

    fn at(hour: u32) -> DateTime<Local> {
        Local
            .with_ymd_and_hms(2026, 6, 15, hour, 0, 0)
            .single()
            .unwrap()
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("tamatisi-test-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Titles of today's open tasks, in order.
    fn open_titles(list: &TaskList) -> Vec<String> {
        list.open_today(today())
            .iter()
            .map(|task| task.title.clone())
            .collect()
    }

    fn list_with(titles: &[&str]) -> TaskList {
        let mut list = TaskList::default();
        for title in titles {
            list.add(title, today()).unwrap();
        }
        list
    }

    #[test]
    fn add_trims_and_appends_to_todays_open_list() {
        let mut list = TaskList::default();
        let first = list.add("  Write report  ", today()).unwrap();
        let second = list.add("Review", today()).unwrap();

        assert_eq!((first, second), (1, 2));
        assert_eq!(list.next_id, 3);
        assert_eq!(list.get(first).unwrap().title, "Write report");
        assert_eq!(list.get(first).unwrap().order, 0);
        assert_eq!(list.get(second).unwrap().order, 1);
        assert_eq!(open_titles(&list), ["Write report", "Review"]);
    }

    #[test]
    fn add_refuses_empty_and_whitespace_titles() {
        let mut list = TaskList::default();
        assert_eq!(list.add("", today()), Err(TaskError::Empty));
        assert_eq!(list.add("   \t ", today()), Err(TaskError::Empty));
        assert!(list.tasks.is_empty());
        assert_eq!(list.next_id, 1);
    }

    #[test]
    fn add_accepts_120_characters_and_refuses_121() {
        let mut list = TaskList::default();
        let accented_120 = "é".repeat(120);
        assert!(
            accented_120.len() > 120,
            "the test must use multi-byte characters"
        );
        assert!(list.add(&accented_120, today()).is_ok());

        let too_long = "a".repeat(121);
        assert_eq!(list.add(&too_long, today()), Err(TaskError::TooLong));

        let padded = format!("  {}  ", "b".repeat(120));
        assert!(list.add(&padded, today()).is_ok(), "padding does not count");
    }

    #[test]
    fn rename_changes_title_and_refuses_bad_input() {
        let mut list = list_with(&["Draft"]);
        list.rename(1, "  Final  ").unwrap();
        assert_eq!(list.get(1).unwrap().title, "Final");

        assert_eq!(list.rename(1, " "), Err(TaskError::Empty));
        assert_eq!(list.rename(1, &"c".repeat(121)), Err(TaskError::TooLong));
        assert_eq!(list.get(1).unwrap().title, "Final");
        assert_eq!(list.rename(99, "Other"), Err(TaskError::NotFound));
    }

    #[test]
    fn delete_removes_task_and_renumbers_open_tasks() {
        let mut list = list_with(&["a", "b", "c"]);
        list.delete(2).unwrap();

        assert_eq!(open_titles(&list), ["a", "c"]);
        assert_eq!(list.get(3).unwrap().order, 1);
        assert_eq!(list.delete(2), Err(TaskError::NotFound));
    }

    #[test]
    fn complete_removes_from_open_list_and_keeps_first_done_time() {
        let mut list = list_with(&["a", "b", "c"]);
        list.complete(1, at(9)).unwrap();
        assert_eq!(open_titles(&list), ["b", "c"]);
        assert_eq!(list.get(2).unwrap().order, 0);

        list.complete(1, at(11)).unwrap();
        assert_eq!(list.get(1).unwrap().done_at, Some(at(9)));

        assert_eq!(list.complete(99, at(9)), Err(TaskError::NotFound));
    }

    #[test]
    fn uncomplete_puts_task_last_among_open_tasks() {
        let mut list = list_with(&["a", "b"]);
        list.complete(1, at(9)).unwrap();
        list.uncomplete(1).unwrap();

        assert!(list.get(1).unwrap().done_at.is_none());
        assert_eq!(open_titles(&list), ["b", "a"]);
        assert_eq!(list.uncomplete(99), Err(TaskError::NotFound));
    }

    #[test]
    fn move_to_renumbers_and_clamps_the_index() {
        let mut list = list_with(&["a", "b", "c", "d"]);
        list.move_to(1, 2).unwrap();
        assert_eq!(open_titles(&list), ["b", "c", "a", "d"]);

        list.move_to(4, 0).unwrap();
        assert_eq!(open_titles(&list), ["d", "b", "c", "a"]);

        list.move_to(4, 99).unwrap();
        assert_eq!(open_titles(&list), ["b", "c", "a", "d"]);

        let orders: Vec<u32> = list.open_today(today()).iter().map(|t| t.order).collect();
        assert_eq!(orders, [0, 1, 2, 3]);
    }

    #[test]
    fn move_to_refuses_completed_and_missing_tasks() {
        let mut list = list_with(&["a", "b"]);
        list.complete(1, at(9)).unwrap();
        assert_eq!(list.move_to(1, 0), Err(TaskError::NotOpen));
        assert_eq!(list.move_to(99, 0), Err(TaskError::NotFound));
    }

    #[test]
    fn roll_over_puts_carried_tasks_after_todays_in_their_order() {
        let mut list = TaskList::default();
        list.add("day before 1", day_before()).unwrap();
        list.add("yesterday 1", yesterday()).unwrap();
        list.add("yesterday 2", yesterday()).unwrap();
        list.add("today 1", today()).unwrap();

        assert_eq!(list.roll_over(today()), 3);
        assert_eq!(
            open_titles(&list),
            ["today 1", "day before 1", "yesterday 1", "yesterday 2"]
        );
        assert!(list.tasks.iter().all(|task| task.day == today()));
    }

    #[test]
    fn roll_over_leaves_completed_tasks_alone_and_reports_no_change() {
        let mut list = TaskList::default();
        list.add("old, done", yesterday()).unwrap();
        list.complete(1, at(8)).unwrap();

        assert_eq!(list.roll_over(today()), 0);
        assert_eq!(list.get(1).unwrap().day, yesterday());
        assert_eq!(list.roll_over(today()), 0);
    }

    #[test]
    fn done_on_lists_completed_tasks_for_that_day_in_completion_order() {
        let mut list = list_with(&["a", "b", "c"]);
        list.complete(2, at(15)).unwrap();
        list.complete(1, at(10)).unwrap();

        let done: Vec<&str> = list
            .done_on(today())
            .iter()
            .map(|task| task.title.as_str())
            .collect();
        assert_eq!(done, ["a", "b"]);
        assert!(list.done_on(yesterday()).is_empty());
    }

    #[test]
    fn add_pomodoro_changes_only_the_matching_task() {
        let mut list = list_with(&["a", "b"]);
        list.add_pomodoro(2).unwrap();
        list.add_pomodoro(2).unwrap();

        assert_eq!(list.get(1).unwrap().pomodoros, 0);
        assert_eq!(list.get(2).unwrap().pomodoros, 2);
        assert_eq!(list.add_pomodoro(99), Err(TaskError::NotFound));
    }

    #[test]
    fn json_round_trip_keeps_every_field() {
        let mut list = list_with(&["a", "b"]);
        list.complete(1, at(9)).unwrap();
        list.add_pomodoro(2).unwrap();

        let text = serde_json::to_string(&list).unwrap();
        let loaded: TaskList = serde_json::from_str(&text).unwrap();
        assert_eq!(loaded, list);
        assert!(text.starts_with(r#"{"version":1,"next_id":3,"tasks":["#));
    }

    #[test]
    fn load_missing_file_gives_an_empty_list() {
        let dir = temp_dir("load-missing");
        let list = load(&dir);
        assert!(list.tasks.is_empty());
        assert_eq!(list.next_id, 1);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn load_reads_back_what_the_writer_saved() {
        let dir = temp_dir("load-saved");
        let mut list = list_with(&["a", "b"]);
        list.complete(1, at(9)).unwrap();
        write_file(&dir, &list).unwrap();

        assert_eq!(load(&dir), list);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn load_corrupt_file_is_moved_aside_and_gives_an_empty_list() {
        let dir = temp_dir("load-corrupt");
        fs::write(dir.join(FILE_NAME), "{ not json").unwrap();

        let list = load(&dir);
        assert!(list.tasks.is_empty());
        assert!(!dir.join(FILE_NAME).exists());
        assert!(backup_exists(&dir));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn load_newer_version_is_treated_as_invalid() {
        let dir = temp_dir("load-version");
        fs::write(
            dir.join(FILE_NAME),
            r#"{"version":2,"next_id":1,"tasks":[]}"#,
        )
        .unwrap();

        assert!(load(&dir).tasks.is_empty());
        assert!(!dir.join(FILE_NAME).exists());
        assert!(backup_exists(&dir));
        fs::remove_dir_all(&dir).unwrap();
    }

    fn backup_exists(dir: &Path) -> bool {
        fs::read_dir(dir).unwrap().any(|entry| {
            entry
                .unwrap()
                .file_name()
                .to_string_lossy()
                .starts_with("tasks.json.bad-")
        })
    }

    #[test]
    fn load_repairs_next_id_and_open_order() {
        let dir = temp_dir("load-repair");
        fs::write(
            dir.join(FILE_NAME),
            r#"{"version":1,"next_id":0,"tasks":[
                {"id":5,"title":"a","day":"2026-06-15","order":3,"pomodoros":0,"done_at":null},
                {"id":7,"title":"b","day":"2026-06-15","order":7,"pomodoros":0,"done_at":null}
            ]}"#,
        )
        .unwrap();

        let list = load(&dir);
        assert_eq!(list.next_id, 8);
        assert_eq!(open_titles(&list), ["a", "b"]);
        assert_eq!(list.get(7).unwrap().order, 1);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn writer_coalesces_a_burst_into_one_write() {
        let (tx, rx) = mpsc::channel();
        let mut list = TaskList::default();
        for title in ["one", "two", "three"] {
            list.add(title, today()).unwrap();
            tx.send(list.clone()).unwrap();
        }
        drop(tx);

        let mut written: Vec<TaskList> = Vec::new();
        writer_loop(&rx, COALESCE, &mut |snapshot: &TaskList| {
            written.push(snapshot.clone());
            Ok(())
        });

        assert_eq!(written.len(), 1);
        assert_eq!(written[0], list);
    }

    #[test]
    fn spawned_writer_coalesces_three_quick_sends_into_one_file_write() {
        let dir = temp_dir("writer-burst");
        let writes = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&writes);
        let target = dir.clone();
        let (tx, handle) = spawn_with(COALESCE, move |list| {
            counter.fetch_add(1, Ordering::SeqCst);
            write_file(&target, list)
        })
        .unwrap();

        let mut list = TaskList::default();
        for title in ["one", "two", "three"] {
            list.add(title, today()).unwrap();
            tx.send(list.clone()).unwrap();
        }
        drop(tx);
        handle.join().unwrap();

        assert_eq!(writes.load(Ordering::SeqCst), 1);
        assert_eq!(load(&dir), list);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn writer_saves_again_for_a_change_after_the_window() {
        let dir = temp_dir("writer-gap");
        let writes = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&writes);
        let target = dir.clone();
        let (tx, handle) = spawn_with(Duration::from_millis(100), move |list| {
            counter.fetch_add(1, Ordering::SeqCst);
            write_file(&target, list)
        })
        .unwrap();

        let mut list = list_with(&["first"]);
        tx.send(list.clone()).unwrap();
        thread::sleep(Duration::from_millis(400));
        list.add("second", today()).unwrap();
        tx.send(list.clone()).unwrap();
        drop(tx);
        handle.join().unwrap();

        assert_eq!(writes.load(Ordering::SeqCst), 2);
        assert_eq!(load(&dir), list);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn current_stays_while_it_is_still_open() {
        assert_eq!(
            current_after_change(Some(2), &[1, 2, 3], &[1, 2, 3]),
            Some(2)
        );
    }

    #[test]
    fn current_moves_to_the_next_open_task_when_completed() {
        assert_eq!(current_after_change(Some(2), &[1, 2, 3], &[1, 3]), Some(3));
    }

    #[test]
    fn current_moves_up_when_the_last_task_leaves() {
        assert_eq!(current_after_change(Some(3), &[1, 2, 3], &[1, 2]), Some(2));
    }

    #[test]
    fn current_skips_tasks_that_left_in_the_same_change() {
        assert_eq!(current_after_change(Some(2), &[1, 2, 3], &[1]), Some(1));
    }

    #[test]
    fn current_is_none_when_nothing_open_is_left() {
        assert_eq!(current_after_change(Some(1), &[1], &[]), None);
    }

    #[test]
    fn no_current_task_takes_the_first_open_one() {
        assert_eq!(current_after_change(None, &[], &[4, 5]), Some(4));
        assert_eq!(current_after_change(None, &[], &[]), None);
    }

    #[test]
    fn unknown_current_task_takes_the_first_open_one() {
        assert_eq!(current_after_change(Some(9), &[1, 2], &[1, 2]), Some(1));
    }

    #[test]
    fn open_count_counts_only_todays_open_tasks() {
        let mut list = TaskList::default();
        let done = list.add("Done", today()).unwrap();
        list.add("Open", today()).unwrap();
        list.add("Also open", today()).unwrap();
        list.add("Left over", yesterday()).unwrap();
        list.complete(done, at(9)).unwrap();

        assert_eq!(list.open_count(today()), 2);
        assert_eq!(TaskList::default().open_count(today()), 0);
    }

    /// A Berlin wall-clock time, converted to local time. Fixtures use
    /// 11:00–12:30 Berlin, so the date holds in any zone from UTC-10 to UTC+13.
    fn berlin(day: u32, hour: u32, offset: i32) -> DateTime<Local> {
        FixedOffset::east_opt(offset)
            .unwrap()
            .with_ymd_and_hms(2026, 3, day, hour, 0, 0)
            .single()
            .unwrap()
            .with_timezone(&Local)
    }

    #[test]
    fn done_count_counts_completions_by_local_day_across_a_dst_change() {
        const CET: i32 = 3600;
        const CEST: i32 = 7200;
        let mut list = TaskList::default();
        // Completed on the 22nd (before), 23rd, 28th, 29th (DST day), 30th (after).
        let completions = [
            (22, 11, CET),
            (23, 11, CET),
            (28, 11, CET),
            (29, 12, CEST),
            (30, 12, CEST),
        ];
        for (day, hour, offset) in completions {
            let id = list.add(&format!("Task {day}"), today()).unwrap();
            list.complete(id, berlin(day, hour, offset)).unwrap();
        }
        list.add("Still open", today()).unwrap();

        let march = |day| NaiveDate::from_ymd_opt(2026, 3, day).unwrap();
        assert_eq!(list.done_count(march(23), march(29)), 3);
        assert_eq!(list.done_count(march(29), march(29)), 1);
        assert_eq!(list.done_count(march(1), march(22)), 1);
        assert_eq!(list.done_count(march(31), march(31)), 0);
    }
}
