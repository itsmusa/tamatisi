//! `tasks.json`: loading, quarantine of unreadable files, and the coalescing
//! writer thread.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::domain::tasks::{TaskList, VERSION};

use super::{fsutil, FLUSH_TIMEOUT};

const FILE_NAME: &str = "tasks.json";
/// Snapshots that arrive within this time of the first one of a burst are
/// merged into a single write.
const COALESCE: Duration = Duration::from_millis(300);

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

/// The tasks writer: the channel snapshots go on, and the thread's handle so
/// Quit can wait for the last write (R3).
pub struct TaskWriter {
    sender: Sender<TaskList>,
    handle: Option<JoinHandle<()>>,
}

impl TaskWriter {
    /// Sends a whole-list snapshot. The writer coalesces bursts and keeps the
    /// newest.
    pub fn send(&self, list: TaskList) -> Result<(), mpsc::SendError<TaskList>> {
        self.sender.send(list)
    }

    /// Closes the channel and waits up to `FLUSH_TIMEOUT` for the newest
    /// snapshot to reach disk. Returns whether the writer finished in time.
    pub fn flush(self) -> bool {
        self.flush_with(FLUSH_TIMEOUT)
    }

    pub(crate) fn flush_with(mut self, timeout: Duration) -> bool {
        let handle = self.handle.take();
        // Closing the channel makes the writer save the newest snapshot and
        // stop instead of waiting out its coalescing window.
        drop(self.sender);
        match handle {
            Some(handle) => super::join_with_timeout(handle, timeout),
            None => true,
        }
    }

    #[cfg(test)]
    pub(crate) fn for_test(sender: Sender<TaskList>) -> Self {
        Self {
            sender,
            handle: None,
        }
    }
}

/// Starts the writer thread for `dir` and returns the writer. If the thread
/// cannot start, its sender fails on send and the app runs without saving
/// tasks.
pub fn spawn_writer(dir: PathBuf) -> TaskWriter {
    match spawn_with(COALESCE, move |list| write_file(&dir, list)) {
        Ok(writer) => writer,
        Err(err) => {
            eprintln!("tasks writer unavailable: {err}");
            TaskWriter {
                sender: mpsc::channel().0,
                handle: None,
            }
        }
    }
}

fn write_file(dir: &Path, list: &TaskList) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(list).map_err(|err| format!("serialize tasks: {err}"))?;
    fsutil::write_atomic(&dir.join(FILE_NAME), &bytes)
}

fn spawn_with<F>(window: Duration, mut write: F) -> io::Result<TaskWriter>
where
    F: FnMut(&TaskList) -> Result<(), String> + Send + 'static,
{
    let (sender, rx) = mpsc::channel();
    let handle = thread::Builder::new()
        .name("tasks-writer".into())
        .spawn(move || writer_loop(&rx, window, &mut write))?;
    Ok(TaskWriter {
        sender,
        handle: Some(handle),
    })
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
    use chrono::{DateTime, Local, NaiveDate, TimeZone};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    fn today() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 6, 15).unwrap()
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

    fn list_with(titles: &[&str]) -> TaskList {
        let mut list = TaskList::default();
        for title in titles {
            list.add(title, today()).unwrap();
        }
        list
    }

    fn open_titles(list: &TaskList) -> Vec<String> {
        list.open_today(today())
            .iter()
            .map(|task| task.title.clone())
            .collect()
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
    fn load_repairs_zero_and_repeated_ids_from_the_file() {
        let dir = temp_dir("load-hostile-ids");
        fs::write(
            dir.join(FILE_NAME),
            r#"{"version":1,"next_id":3,"tasks":[
                {"id":0,"title":"zero","day":"2026-06-15","order":0,"pomodoros":0,"done_at":null},
                {"id":5,"title":"first five","day":"2026-06-15","order":1,"pomodoros":0,"done_at":null},
                {"id":5,"title":"second five","day":"2026-06-15","order":2,"pomodoros":0,"done_at":null}
            ]}"#,
        )
        .unwrap();

        let list = load(&dir);
        let ids: Vec<u64> = list.tasks.iter().map(|task| task.id).collect();
        let unique: std::collections::HashSet<u64> = ids.iter().copied().collect();
        assert!(ids.iter().all(|id| *id != 0), "zero ids are replaced");
        assert_eq!(unique.len(), ids.len(), "no two tasks share an id");
        assert!(list.next_id > ids.iter().copied().max().unwrap());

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
        let writer = spawn_with(COALESCE, move |list| {
            counter.fetch_add(1, Ordering::SeqCst);
            write_file(&target, list)
        })
        .unwrap();

        let mut list = TaskList::default();
        for title in ["one", "two", "three"] {
            list.add(title, today()).unwrap();
            writer.send(list.clone()).unwrap();
        }
        assert!(writer.flush(), "the writer finished");

        assert_eq!(writes.load(Ordering::SeqCst), 1);
        assert_eq!(load(&dir), list);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn flush_uses_the_pending_snapshot_without_waiting_for_the_window() {
        let dir = temp_dir("writer-flush");
        let target = dir.clone();
        // A window long enough that only a flush can make the write happen now.
        let writer = spawn_with(Duration::from_secs(30), move |list| {
            write_file(&target, list)
        })
        .expect("the writer starts");

        let list = list_with(&["pending"]);
        writer.send(list.clone()).unwrap();
        let started = Instant::now();
        assert!(writer.flush(), "the writer finished within the bound");
        assert!(
            started.elapsed() < FLUSH_TIMEOUT,
            "flush must not wait out the coalescing window"
        );
        assert_eq!(
            load(&dir),
            list,
            "the snapshot is on disk when flush returns"
        );

        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn flush_gives_up_after_the_bound_when_the_writer_is_stuck() {
        let (release_tx, release_rx) = mpsc::channel::<()>();
        let handle = thread::spawn(move || {
            let _ = release_rx.recv();
        });
        let (sender, _rx) = mpsc::channel();
        let writer = TaskWriter {
            sender,
            handle: Some(handle),
        };

        let started = Instant::now();
        assert!(!writer.flush_with(Duration::from_millis(100)));
        let elapsed = started.elapsed();
        assert!(elapsed >= Duration::from_millis(100));
        assert!(elapsed < FLUSH_TIMEOUT, "a stuck writer cannot hold Quit");

        // Let the parked writer end so the waiter thread can finish too.
        drop(release_tx);
    }

    #[test]
    fn writer_saves_again_for_a_change_after_the_window() {
        let dir = temp_dir("writer-gap");
        let writes = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&writes);
        let target = dir.clone();
        let (wrote_tx, wrote_rx) = mpsc::channel();
        // A zero window closes each burst as soon as the channel is empty, so
        // the test waits for the first write instead of guessing a delay (R20).
        let writer = spawn_with(Duration::ZERO, move |list| {
            counter.fetch_add(1, Ordering::SeqCst);
            let result = write_file(&target, list);
            let _ = wrote_tx.send(());
            result
        })
        .unwrap();

        let mut list = list_with(&["first"]);
        writer.send(list.clone()).unwrap();
        wrote_rx
            .recv_timeout(Duration::from_secs(5))
            .expect("the first snapshot is written");

        list.add("second", today()).unwrap();
        writer.send(list.clone()).unwrap();
        assert!(writer.flush(), "the writer finished");

        assert_eq!(writes.load(Ordering::SeqCst), 2);
        assert_eq!(load(&dir), list);
        fs::remove_dir_all(&dir).unwrap();
    }
}
