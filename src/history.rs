//! Finished focus blocks (H1, context.md §7): the record, loading the history
//! file, and the writer thread that appends to it.
//!
//! The file is `history.jsonl`: one JSON object per line, append only. The
//! tick thread sends a `BlockRecord` when a focus block reaches 0:00. The
//! writer thread appends it, then calls the closure it was given so the UI
//! can be told. The UI thread owns the in-memory `History`; no thread locks it.

use std::fs::{self, OpenOptions};
use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Sender};
use std::thread;

use chrono::{DateTime, Days, Local, NaiveDate};
use serde::{Deserialize, Serialize};

const FILE_NAME: &str = "history.jsonl";

/// One finished focus block.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BlockRecord {
    pub ended_at: DateTime<Local>,
    /// Configured focus length of that block, in minutes.
    pub minutes: u32,
    /// The task that was current when the block ended, if any.
    pub task_id: Option<u64>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct History {
    pub records: Vec<BlockRecord>,
}

/// Finished focus blocks whose end falls on `day`, by local date (P2). The
/// Focus chip counts today's blocks plus the one now running.
pub fn finished_on(records: &[BlockRecord], day: NaiveDate) -> u32 {
    let count = records
        .iter()
        .filter(|record| record.ended_at.date_naive() == day)
        .count();
    u32::try_from(count).unwrap_or(u32::MAX)
}

/// Finished focus blocks today: the number the Focus chip reads (P2, T2). It
/// is `finished_on` for today, so the two cannot disagree.
pub fn done_today(records: &[BlockRecord], today: NaiveDate) -> u32 {
    finished_on(records, today)
}

/// Focus blocks per local day for the seven days ending on `today`, oldest
/// first. Days with no blocks are zero. Buckets are whole calendar days, never
/// 24-hour steps, so a day with a DST change (23 or 25 hours) keeps its own
/// blocks.
pub fn by_day(records: &[BlockRecord], today: NaiveDate) -> [(NaiveDate, u32); 7] {
    std::array::from_fn(|index| {
        let day = days_before(today, 6 - index as u64);
        (day, finished_on(records, day))
    })
}

/// Focus minutes of the blocks that ended on a local day from `from` to `to`,
/// both days included.
pub fn focus_minutes(records: &[BlockRecord], from: NaiveDate, to: NaiveDate) -> u32 {
    records
        .iter()
        .filter(|record| (from..=to).contains(&record.ended_at.date_naive()))
        .fold(0, |total, record| total.saturating_add(record.minutes))
}

fn days_before(day: NaiveDate, days: u64) -> NaiveDate {
    day.checked_sub_days(Days::new(days))
        .unwrap_or(NaiveDate::MIN)
}

/// Gridline values for the stats bar chart (H2): round values from 0, at most
/// three intervals, with the top value above `max`. A step is 1, 2, 4 or 5
/// times a power of ten; the first step that fits wins.
///
/// `0 → [0, 1]`, `1 → [0, 1, 2]`, `2 → [0, 1, 2, 3]`, `9` and `10` →
/// `[0, 4, 8, 12]`, `41 → [0, 20, 40, 60]`.
pub fn nice_ticks(max: u32) -> Vec<u32> {
    const MAX_INTERVALS: u64 = 3;
    let max = u64::from(max);
    (0..=9u32)
        .flat_map(|decade| [1u64, 2, 4, 5].map(|mantissa| mantissa * 10u64.pow(decade)))
        .find_map(|step| {
            let intervals = max / step + 1;
            (intervals <= MAX_INTERVALS).then(|| {
                (0..=intervals)
                    .map(|i| u32::try_from(i * step).unwrap_or(u32::MAX))
                    .collect()
            })
        })
        // Always found: a step of 2 × 10⁹ fits any u32 in at most three intervals.
        .unwrap_or_default()
}

/// The summary line on the stats screen (H3): "41 pomodoros · 17h 5m of focus",
/// "1 pomodoro · 25m of focus", or "No pomodoros yet" when there are none.
pub fn week_summary(pomodoros: u32, minutes: u32) -> String {
    if pomodoros == 0 {
        return "No pomodoros yet".to_owned();
    }
    let noun = if pomodoros == 1 {
        "pomodoro"
    } else {
        "pomodoros"
    };
    let focus = if minutes < 60 {
        format!("{minutes}m")
    } else {
        format!("{}h {}m", minutes / 60, minutes % 60)
    };
    format!("{pomodoros} {noun} · {focus} of focus")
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

/// Starts the writer thread for `dir` and returns the channel to send finished
/// blocks on. Each record is appended to `dir/history.jsonl`, then `on_written`
/// is called with it, whether or not the append worked, so the UI's count
/// stays right for the session. If the thread cannot start, the returned
/// sender fails on send and blocks are not recorded.
pub fn spawn_writer<F>(dir: PathBuf, on_written: F) -> Sender<BlockRecord>
where
    F: Fn(BlockRecord) + Send + 'static,
{
    let (tx, rx) = mpsc::channel::<BlockRecord>();
    let spawned = thread::Builder::new()
        .name("history-writer".into())
        .spawn(move || {
            while let Ok(record) = rx.recv() {
                if let Err(err) = append(&dir, &record) {
                    eprintln!("history not saved: {err}");
                }
                on_written(record);
            }
        });
    if let Err(err) = spawned {
        eprintln!("history writer unavailable: {err}");
    }
    tx
}

fn append(dir: &Path, record: &BlockRecord) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|err| format!("create {}: {err}", dir.display()))?;
    let path = dir.join(FILE_NAME);
    let line = serde_json::to_string(record).map_err(|err| format!("serialize block: {err}"))?;
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .map_err(|err| format!("open {}: {err}", path.display()))?;
    writeln!(file, "{line}")
        .and_then(|()| file.flush())
        .map_err(|err| format!("write {}: {err}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{Config, Engine, Event, Phase};
    use chrono::{FixedOffset, TimeZone};
    use std::sync::mpsc::Receiver;
    use std::time::{Duration, Instant};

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
    fn writer_with_feedback(dir: PathBuf) -> (Sender<BlockRecord>, Receiver<BlockRecord>) {
        let (done_tx, done_rx) = mpsc::channel();
        let tx = spawn_writer(dir, move |record| {
            let _ = done_tx.send(record);
        });
        (tx, done_rx)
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

        let (tx, done) = writer_with_feedback(dir.clone());
        for r in &first {
            tx.send(*r).unwrap();
        }
        wait_for(&done, first.len());
        drop(tx);
        assert_eq!(load(&dir).records, first);

        // A later session appends after the existing lines.
        let (tx, done) = writer_with_feedback(dir.clone());
        tx.send(record(5, None)).unwrap();
        wait_for(&done, 1);
        drop(tx);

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

        let (tx, done) = writer_with_feedback(blocker);
        tx.send(record(10, None)).unwrap();
        wait_for(&done, 1);
        drop(tx);

        fs::remove_dir_all(&dir).unwrap();
    }

    fn engine_with_focus(focus_min: u64) -> Engine {
        Engine::new(Config {
            focus: Duration::from_secs(focus_min * 60),
            brk: Duration::from_secs(5 * 60),
            idle_reset: Duration::from_secs(15 * 60),
        })
    }

    #[test]
    fn running_focus_past_its_end_emits_one_phase_ended_focus() {
        let t0 = Instant::now();
        let mut engine = engine_with_focus(1);
        engine.start(t0);

        let mut events: Vec<Event> = Vec::new();
        for sec in 1..=75 {
            events.extend(engine.tick(t0 + Duration::from_secs(sec)));
        }
        assert_eq!(events, vec![Event::PhaseEnded(Phase::Focus)]);
    }

    #[test]
    fn stopping_a_focus_block_emits_no_phase_ended() {
        let t0 = Instant::now();
        let mut engine = engine_with_focus(1);
        engine.start(t0);

        let mut events: Vec<Event> = Vec::new();
        for sec in 1..=30 {
            events.extend(engine.tick(t0 + Duration::from_secs(sec)));
        }
        engine.stop();
        for sec in 31..=90 {
            events.extend(engine.tick(t0 + Duration::from_secs(sec)));
        }
        assert!(events.is_empty());
    }

    #[test]
    fn focus_minutes_is_the_configured_length() {
        assert_eq!(engine_with_focus(25).focus_minutes(), 25);
        assert_eq!(engine_with_focus(1).focus_minutes(), 1);
    }

    #[test]
    fn finished_on_counts_blocks_by_local_date() {
        let day = chrono::NaiveDate::from_ymd_opt(2026, 6, 15).unwrap();
        let other = chrono::NaiveDate::from_ymd_opt(2026, 6, 14).unwrap();
        let records = vec![record(0, None), record(25, Some(3)), record(50, None)];

        assert_eq!(finished_on(&records, day), 3);
        assert_eq!(finished_on(&records, other), 0);
        assert_eq!(finished_on(&[], day), 0);
    }

    const CET: i32 = 3600; // Berlin before the switch: +01:00
    const CEST: i32 = 7200; // Berlin after the switch: +02:00

    fn march(day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 3, day).unwrap()
    }

    /// A Berlin wall-clock time with an explicit offset, as the local time the
    /// app would store. Fixtures use 11:00–12:30 Berlin, which keeps the same
    /// date in every zone from UTC-10 to UTC+13, so the tests pass on any machine.
    fn berlin(day: u32, hour: u32, minute: u32, offset: i32) -> DateTime<Local> {
        FixedOffset::east_opt(offset)
            .unwrap()
            .with_ymd_and_hms(2026, 3, day, hour, minute, 0)
            .single()
            .unwrap()
            .with_timezone(&Local)
    }

    fn block(day: u32, hour: u32, minute: u32, offset: i32, minutes: u32) -> BlockRecord {
        BlockRecord {
            ended_at: berlin(day, hour, minute, offset),
            minutes,
            task_id: None,
        }
    }

    /// A week of blocks around the DST switch in Berlin (Sunday 29 March 2026,
    /// 02:00 → 03:00, so that day is 23 hours long). The 22nd is one day
    /// before a window ending on the 29th; the 30th is after it.
    fn march_week() -> Vec<BlockRecord> {
        vec![
            block(22, 11, 0, CET, 25),
            block(23, 11, 0, CET, 25),
            block(23, 11, 30, CET, 25),
            block(25, 11, 0, CET, 25),
            block(26, 11, 0, CET, 25),
            block(26, 11, 20, CET, 25),
            block(26, 11, 40, CET, 50),
            block(28, 11, 0, CET, 25),
            block(29, 12, 0, CEST, 25),
            block(29, 12, 10, CEST, 25),
            block(29, 12, 20, CEST, 25),
            block(29, 12, 30, CEST, 25),
            block(30, 12, 0, CEST, 25),
        ]
    }

    #[test]
    fn by_day_counts_the_seven_days_ending_today_across_a_dst_change() {
        let counts = by_day(&march_week(), march(29));

        assert_eq!(
            counts,
            [
                (march(23), 2),
                (march(24), 0),
                (march(25), 1),
                (march(26), 3),
                (march(27), 0),
                (march(28), 1),
                (march(29), 4),
            ]
        );
    }

    #[test]
    fn by_day_on_an_empty_history_is_seven_zero_days() {
        let counts = by_day(&[], march(29));

        assert_eq!(counts.len(), 7);
        assert_eq!(counts[0].0, march(23));
        assert_eq!(counts[6].0, march(29));
        assert!(counts.iter().all(|&(_, count)| count == 0));
    }

    #[test]
    fn focus_minutes_sums_minutes_over_an_inclusive_day_range() {
        let records = march_week();

        // Eleven blocks in the window; one of them is 50 minutes long.
        assert_eq!(focus_minutes(&records, march(23), march(29)), 300);
        assert_eq!(focus_minutes(&records, march(29), march(29)), 100);
        // Days with no blocks inside the range add nothing.
        assert_eq!(focus_minutes(&records, march(24), march(27)), 125);
        assert_eq!(focus_minutes(&[], march(23), march(29)), 0);
    }

    #[test]
    fn done_today_is_the_finished_on_count_for_today() {
        let records = march_week();

        assert_eq!(done_today(&records, march(29)), 4);
        assert_eq!(
            done_today(&records, march(29)),
            finished_on(&records, march(29))
        );
        assert_eq!(done_today(&[], march(29)), 0);
    }

    #[test]
    fn nice_ticks_gives_round_gridlines_above_the_max() {
        assert_eq!(nice_ticks(0), vec![0, 1]);
        assert_eq!(nice_ticks(1), vec![0, 1, 2]);
        assert_eq!(nice_ticks(2), vec![0, 1, 2, 3]);
        assert_eq!(nice_ticks(9), vec![0, 4, 8, 12]);
        assert_eq!(nice_ticks(10), vec![0, 4, 8, 12]);
        assert_eq!(nice_ticks(41), vec![0, 20, 40, 60]);
    }

    #[test]
    fn nice_ticks_always_starts_at_zero_with_an_even_step_and_headroom() {
        for max in 0..=1000 {
            let ticks = nice_ticks(max);
            assert!(ticks.len() <= 4, "max {max}: {ticks:?}");
            assert_eq!(ticks[0], 0, "max {max}");
            assert!(*ticks.last().unwrap() > max, "max {max}: {ticks:?}");
            let step = ticks[1];
            assert!(
                ticks.windows(2).all(|pair| pair[1] - pair[0] == step),
                "max {max}: {ticks:?}"
            );
        }
    }

    #[test]
    fn week_summary_reads_pomodoros_and_focus_time() {
        assert_eq!(week_summary(0, 0), "No pomodoros yet");
        assert_eq!(week_summary(1, 25), "1 pomodoro · 25m of focus");
        assert_eq!(week_summary(2, 60), "2 pomodoros · 1h 0m of focus");
        assert_eq!(week_summary(41, 1025), "41 pomodoros · 17h 5m of focus");
    }
}
