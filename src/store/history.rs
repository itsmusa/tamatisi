//! `history.jsonl`: loading the file and the append-only writer thread.

use std::fs::{self, OpenOptions};
use std::io::{self, BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::domain::history::{BlockRecord, History};

use super::FLUSH_TIMEOUT;

const FILE_NAME: &str = "history.jsonl";

/// One message on the history writer's channel.
pub enum HistoryCommand {
    Record(BlockRecord),
    /// Write every record before this, acknowledge, then stop the writer.
    /// Quit sends one so the last line reaches disk before the process exits.
    Flush(Sender<()>),
}

/// Loads `dir/history.jsonl`. A missing file is an empty history. Each line is
/// parsed on its own: a line that does not parse is skipped and counted, and
/// the others still load. Blank lines are ignored.
pub fn load(dir: &Path) -> History {
    let path = dir.join(FILE_NAME);
    let file = match fs::File::open(&path) {
        Ok(file) => file,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return History::default(),
        Err(err) => {
            eprintln!("cannot read {}: {err}", path.display());
            return History::default();
        }
    };

    let mut reader = BufReader::new(file);
    let mut records = Vec::new();
    let mut skipped = 0usize;
    let mut line = Vec::new();
    loop {
        line.clear();
        match reader.read_until(b'\n', &mut line) {
            Ok(0) => break,
            Ok(_) => {}
            // Stop at a read error rather than spin on it; keep what loaded.
            Err(_) => {
                skipped += 1;
                break;
            }
        }
        let text = line.trim_ascii();
        if text.is_empty() {
            continue;
        }
        match serde_json::from_slice::<BlockRecord>(text) {
            Ok(record) => records.push(record),
            Err(_) => skipped += 1,
        }
    }

    if skipped > 0 {
        eprintln!(
            "history: skipped {skipped} unreadable line(s) in {}",
            path.display()
        );
    }
    History { records }
}

/// The history writer: the channel records go on, and the thread's handle so
/// Quit can flush the last line (R3).
pub struct HistoryWriter {
    sender: Sender<HistoryCommand>,
    handle: Option<JoinHandle<()>>,
}

impl HistoryWriter {
    /// A writer that saves nothing, used when the data folder is unavailable.
    pub fn disabled() -> Self {
        Self {
            sender: mpsc::channel().0,
            handle: None,
        }
    }

    /// A sender for the tick thread's finished blocks.
    pub fn sender(&self) -> Sender<HistoryCommand> {
        self.sender.clone()
    }

    /// Queues one record. Returns false when the writer has stopped.
    pub fn record(&self, record: BlockRecord) -> bool {
        self.sender.send(HistoryCommand::Record(record)).is_ok()
    }

    /// Appends every queued record and waits up to `FLUSH_TIMEOUT` for the
    /// writer to confirm and stop. Returns whether the flush finished in time.
    pub fn flush(self) -> bool {
        self.flush_with(FLUSH_TIMEOUT)
    }

    pub(crate) fn flush_with(mut self, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        let handle = self.handle.take();
        let (ack_tx, ack_rx) = mpsc::channel();
        let sent = self.sender.send(HistoryCommand::Flush(ack_tx)).is_ok();
        let flushed = if sent {
            ack_rx
                .recv_timeout(deadline.saturating_duration_since(Instant::now()))
                .is_ok()
        } else {
            true
        };
        // The flush command stops the writer, so this join is only a bounded
        // wait for it to finish. A stuck writer is left detached.
        drop(self.sender);
        let joined = match handle {
            Some(handle) => {
                super::join_with_timeout(handle, deadline.saturating_duration_since(Instant::now()))
            }
            None => true,
        };
        flushed && joined
    }
}

/// Starts the writer thread for `dir` and returns the writer. Each record is
/// appended to `dir/history.jsonl`, then `on_written` is called with it,
/// whether or not the append worked, so the UI's count stays right for the
/// session.
pub fn spawn_writer<F>(dir: PathBuf, on_written: F) -> HistoryWriter
where
    F: Fn(BlockRecord) + Send + 'static,
{
    let (sender, rx) = mpsc::channel::<HistoryCommand>();
    let spawned = thread::Builder::new()
        .name("history-writer".into())
        .spawn(move || {
            while let Ok(command) = rx.recv() {
                match command {
                    HistoryCommand::Record(record) => {
                        if let Err(err) = append(&dir, &record) {
                            eprintln!("history not saved: {err}");
                        }
                        on_written(record);
                    }
                    HistoryCommand::Flush(ack) => {
                        let _ = ack.send(());
                        break;
                    }
                }
            }
        });
    let handle = match spawned {
        Ok(handle) => Some(handle),
        Err(err) => {
            eprintln!("history writer unavailable: {err}");
            None
        }
    };
    HistoryWriter { sender, handle }
}

fn append(dir: &Path, record: &BlockRecord) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|err| format!("create {}: {err}", dir.display()))?;
    let path = dir.join(FILE_NAME);
    let line = serde_json::to_string(record).map_err(|err| format!("serialize block: {err}"))?;
    let mut file = OpenOptions::new()
        .read(true)
        .create(true)
        .append(true)
        .open(&path)
        .map_err(|err| format!("open {}: {err}", path.display()))?;
    // A crash or hand edit can leave a partial last line. Start the record on
    // its own line so it is not merged into the corrupt one (R14).
    let length = file
        .metadata()
        .map_err(|err| format!("stat {}: {err}", path.display()))?
        .len();
    if length > 0 {
        file.seek(SeekFrom::End(-1))
            .map_err(|err| format!("seek {}: {err}", path.display()))?;
        let mut last = [0u8; 1];
        file.read_exact(&mut last)
            .map_err(|err| format!("read {}: {err}", path.display()))?;
        if last[0] != b'\n' {
            file.write_all(b"\n")
                .map_err(|err| format!("write {}: {err}", path.display()))?;
        }
    }
    writeln!(file, "{line}")
        .and_then(|()| file.flush())
        .map_err(|err| format!("write {}: {err}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{Local, TimeZone};
    use std::sync::mpsc::Receiver;
    use std::time::Duration;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "tamatisi-test-{}-history-{name}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn record(minute: u32, task_id: Option<u64>) -> BlockRecord {
        BlockRecord {
            ended_at: Local.with_ymd_and_hms(2026, 6, 15, 9, minute, 0).unwrap(),
            minutes: 25,
            task_id,
        }
    }

    /// Starts a writer whose callback forwards each record to the returned
    /// receiver, so a test can wait until a record is written.
    fn writer_with_feedback(dir: PathBuf) -> (HistoryWriter, Receiver<BlockRecord>) {
        let (done_tx, done_rx) = mpsc::channel();
        let writer = spawn_writer(dir, move |record| {
            let _ = done_tx.send(record);
        });
        (writer, done_rx)
    }

    fn wait_for(rx: &Receiver<BlockRecord>, count: usize) {
        for _ in 0..count {
            rx.recv_timeout(Duration::from_secs(5))
                .expect("writer reported the record");
        }
    }

    #[test]
    fn append_then_load_returns_records_in_order() {
        let dir = temp_dir("append-load");
        let first = vec![record(0, Some(3)), record(25, None), record(50, Some(3))];

        let (writer, done) = writer_with_feedback(dir.clone());
        for r in &first {
            assert!(writer.record(*r), "the writer accepts the record");
        }
        wait_for(&done, first.len());
        assert!(writer.flush());
        assert_eq!(load(&dir).records, first);

        // A later session appends after the existing lines.
        let (writer, done) = writer_with_feedback(dir.clone());
        assert!(writer.record(record(5, None)));
        wait_for(&done, 1);
        assert!(writer.flush());

        let mut expected = first.clone();
        expected.push(record(5, None));
        assert_eq!(load(&dir).records, expected);

        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn missing_file_loads_empty() {
        let dir = temp_dir("missing");
        assert_eq!(load(&dir), History::default());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn corrupt_middle_line_is_skipped_and_others_load() {
        let dir = temp_dir("corrupt");
        let good_a = serde_json::to_string(&record(0, None)).unwrap();
        let good_b = serde_json::to_string(&record(30, Some(9))).unwrap();
        let text = format!("{good_a}\n{{\"ended_at\": \"not a date\n\n{good_b}\n");
        fs::write(dir.join(FILE_NAME), text).unwrap();

        assert_eq!(
            load(&dir).records,
            vec![record(0, None), record(30, Some(9))]
        );

        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn failed_append_still_reports_the_block() {
        // The "directory" is a regular file, so creating it fails.
        let dir = temp_dir("write-fail");
        let blocker = dir.join("not-a-dir");
        fs::write(&blocker, b"x").unwrap();

        let (writer, done) = writer_with_feedback(blocker);
        assert!(writer.record(record(10, None)));
        wait_for(&done, 1);
        assert!(writer.flush());

        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn flush_appends_pending_records_before_it_returns() {
        let dir = temp_dir("flush");
        let writer = spawn_writer(dir.clone(), |_| {});
        let saved = record(5, Some(7));

        assert!(writer.record(saved));
        assert!(writer.flush(), "the writer finished within the bound");
        assert_eq!(load(&dir).records, vec![saved], "the line is on disk");

        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn append_after_a_truncated_line_keeps_the_repaired_and_new_records() {
        let dir = temp_dir("truncated-tail");
        let good = record(0, None);
        let kept = record(25, Some(4));
        let good_line = serde_json::to_string(&good).unwrap();
        let truncated = r#"{"ended_at":"2026-06-15T09:30:00"#;
        fs::write(dir.join(FILE_NAME), format!("{good_line}\n{truncated}")).unwrap();

        append(&dir, &kept).unwrap();

        assert_eq!(
            load(&dir).records,
            vec![good, kept],
            "the corrupt tail is dropped and the new record stays"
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
        let writer = HistoryWriter {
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
}
