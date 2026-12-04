//! Debug builds only: `--debug-state <name>` starts the app in one timer state,
//! so its screens can be compared with FigCraft (`design/tools/compare_screen.py`).
//! `--debug-task <title>` sets the task the line under the time shows.
//!
//! The engine is driven through its public methods with made-up instants. The
//! UI then reads a frozen clock, so the countdown keeps the value the design
//! shows instead of drifting during the capture. Release builds do not compile
//! this file.

use std::time::{Duration, Instant};

use chrono::{DateTime, Days, Local, NaiveDate, NaiveTime, TimeZone};

use crate::app::TamatisiApp;
use crate::engine::{Config, Engine, Phase};
use crate::history::BlockRecord;
use crate::tasks::TaskList;
use crate::ui::{Screen, TaskTab, UiState};

/// The line the Focus states show when no `--debug-task` is given: the sample
/// task on the FigCraft running screens.
const SAMPLE_TASK: &str = "Design the Tamatisi screens";

/// The design's sample tasks (FigCraft screen 1), in order, with their pomodoros.
const SAMPLE_TASKS: [(&str, u32); 4] = [
    ("Slice the timer layout", 2),
    ("Design the Tamatisi screens", 1),
    ("Write the settings page", 2),
    ("Evening run", 0),
];

/// The text the edit field opens with on screen 17 (the design's words).
const EDIT_TITLE: &str = "Design the Tamatisi screens and pill";

/// The open rows of the Tasks frames: screen 7 shows the first five, and the
/// sixth scrolls below the card. Screen 17 has two other pomodoro counts.
const TASKS_OPEN: [(&str, u32); 6] = [
    ("Slice the timer layout", 2),
    ("Design the Tamatisi screens", 1),
    ("Write the settings page", 2),
    ("Evening run", 1),
    ("Read for 30 minutes", 0),
    ("Plan tomorrow", 3),
];
const TASKS_EDIT_OPEN: [(&str, u32); 6] = [
    ("Slice the timer layout", 2),
    ("Design the Tamatisi screens", 1),
    ("Write the settings page", 1),
    ("Evening run", 2),
    ("Read for 30 minutes", 0),
    ("Plan tomorrow", 3),
];

/// Screen 8's completed rows, with the time each was completed.
const TASKS_DONE: [(&str, u32, (u32, u32)); 5] = [
    ("Sketch the mascot faces", 2, (9, 40)),
    ("Pick the type scale", 1, (10, 35)),
    ("Trace the icon set", 3, (13, 20)),
    ("Check colour contrast", 1, (14, 5)),
    ("Reply to design feedback", 1, (15, 10)),
];

/// Whether `--debug-tasks sample` is on the command line. Any other value is
/// reported and ignored.
pub fn sample_requested(args: impl IntoIterator<Item = String>) -> bool {
    let args: Vec<String> = args.into_iter().collect();
    let value = args
        .iter()
        .position(|arg| arg == "--debug-tasks")
        .and_then(|at| args.get(at + 1));
    match value.map(String::as_str) {
        Some("sample") => true,
        Some(other) => {
            eprintln!("unknown --debug-tasks {other:?}; expected: sample");
            false
        }
        None => false,
    }
}

/// The index `--debug-hover <index>` names (0-based, in the shown tab's order), if any.
fn hover_index(args: impl IntoIterator<Item = String>) -> Option<usize> {
    let args: Vec<String> = args.into_iter().collect();
    args.iter()
        .position(|arg| arg == "--debug-hover")
        .and_then(|at| args.get(at + 1))
        .and_then(|value| value.parse().ok())
}

/// The value of `--debug-screen`, if any.
fn screen_arg(args: &[String]) -> Option<String> {
    args.iter()
        .position(|arg| arg == "--debug-screen")
        .and_then(|at| args.get(at + 1))
        .cloned()
}

/// Debug builds only: keeps the row named by `--debug-hover <index>` hovered, so
/// its actions show (screen 1's hover row, screens 7 and 8). The compare tool
/// cannot move the pointer, so this stands in for it. On `tasks-edit` the edit
/// field opens with the design's words (screen 17).
pub fn pin_hover(ui: &mut UiState, args: impl IntoIterator<Item = String>, today: NaiveDate) {
    let args: Vec<String> = args.into_iter().collect();
    let screen = screen_arg(&args);
    if screen.as_deref() == Some("tasks-edit") {
        ui.tasks_screen.debug_edit_title = Some(EDIT_TITLE.to_owned());
    }
    let Some(index) = hover_index(args) else {
        return;
    };
    match screen.as_deref() {
        Some("tasks-done") => {
            let done: Vec<u64> = ui
                .tasks
                .list
                .done_on(today)
                .iter()
                .map(|task| task.id)
                .collect();
            ui.tasks_screen.pinned_hover = done.get(index).copied();
        }
        Some("tasks" | "tasks-edit") => {
            ui.tasks_screen.pinned_hover = ui.tasks.list.open_ids(today).get(index).copied();
        }
        _ => {
            if let Some(task) = ui.tasks.list.open_today(today).get(index) {
                ui.timer.pin_hover_for_debug(task.id);
            }
        }
    }
}

/// The design's sample tasks, all for `today`. They replace the saved list, so
/// run this with an isolated data folder (`compare_screen.py` does). The Tasks
/// frames have their own rows, chosen by `--debug-screen`.
pub fn sample_tasks(today: NaiveDate) -> TaskList {
    let args: Vec<String> = std::env::args().collect();
    sample_for_screen(today, screen_arg(&args).as_deref())
}

/// The sample for the screen `--debug-screen` names (`None` for Home).
fn sample_for_screen(today: NaiveDate, screen: Option<&str>) -> TaskList {
    match screen {
        Some("tasks") => tasks_sample(today, &TASKS_OPEN, &[]),
        Some("tasks-edit") => tasks_sample(today, &TASKS_EDIT_OPEN, &[]),
        Some("tasks-done") => tasks_sample(today, &TASKS_OPEN, &TASKS_DONE),
        _ => home_sample(today),
    }
}

/// Screen 1's four rows.
fn home_sample(today: NaiveDate) -> TaskList {
    let mut list = TaskList::default();
    for (title, pomodoros) in SAMPLE_TASKS {
        if let Ok(id) = list.add(title, today) {
            for _ in 0..pomodoros {
                let _ = list.add_pomodoro(id);
            }
        }
    }
    list
}

/// Open rows, then done rows with the time each was completed.
fn tasks_sample(
    today: NaiveDate,
    open: &[(&str, u32)],
    done: &[(&str, u32, (u32, u32))],
) -> TaskList {
    let mut list = TaskList::default();
    for (title, pomodoros) in open {
        if let Ok(id) = list.add(title, today) {
            for _ in 0..*pomodoros {
                let _ = list.add_pomodoro(id);
            }
        }
    }
    for (title, pomodoros, (hour, minute)) in done {
        let Ok(id) = list.add(title, today) else {
            continue;
        };
        for _ in 0..*pomodoros {
            let _ = list.add_pomodoro(id);
        }
        if let Some(at) = today
            .and_hms_opt(*hour, *minute, 0)
            .and_then(|at| at.and_local_timezone(Local).single())
        {
            let _ = list.complete(id, at);
        }
    }
    list
}

/// The timer states the flag can name (the FigCraft frames in T2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// Frame 2 · Focus: 24:59.
    FocusRunning,
    /// Frame 3 · Paused: 13:14.
    FocusPaused,
    /// Frame 4 · Almost done: 00:48, the last minute.
    FocusWarn,
    /// Frame 5 · Time up: Break · Ready.
    BreakReady,
    /// Frame 6 · Break: 04:12.
    BreakRunning,
    /// Frame 12 · Break paused: 03:27.
    BreakPaused,
    /// Frame 13 · Stop?: Focus running with the first Stop click made.
    StopArmed,
}

const NAMES: [(&str, State); 7] = [
    ("focus-running", State::FocusRunning),
    ("focus-paused", State::FocusPaused),
    ("focus-warn", State::FocusWarn),
    ("break-ready", State::BreakReady),
    ("break-running", State::BreakRunning),
    ("break-paused", State::BreakPaused),
    ("stop-armed", State::StopArmed),
];

/// What the flags ask for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scenario {
    pub state: State,
    /// The task title for the Focus states; `None` hides the line.
    pub task: Option<String>,
}

/// What the app needs once the engine is in the state.
pub struct Start {
    /// The instant the UI reads as "now" for every frame.
    clock: Instant,
    task: Option<String>,
    stop_armed: bool,
}

impl Scenario {
    /// Reads `--debug-state` and `--debug-task` from the command line. An
    /// unknown state name prints the choices and exits, so a typo is not silent.
    pub fn from_args(args: impl IntoIterator<Item = String>) -> Option<Scenario> {
        let args: Vec<String> = args.into_iter().collect();
        let value = |flag: &str| {
            args.iter()
                .position(|arg| arg == flag)
                .and_then(|at| args.get(at + 1))
                .cloned()
        };
        let name = value("--debug-state")?;
        let Some((_, state)) = NAMES.iter().find(|(known, _)| *known == name) else {
            let choices: Vec<&str> = NAMES.iter().map(|(known, _)| *known).collect();
            eprintln!(
                "unknown --debug-state {name:?}; expected one of: {}",
                choices.join(", ")
            );
            std::process::exit(2);
        };
        let task = match value("--debug-task") {
            Some(title) if title.trim().is_empty() => None,
            Some(title) => Some(title),
            None => Some(SAMPLE_TASK.to_owned()),
        };
        Some(Scenario {
            state: *state,
            task,
        })
    }
}

/// Puts `engine` in the scenario's state. Without a scenario the engine is
/// returned as it is and no start is needed.
pub fn start(
    scenario: Option<Scenario>,
    mut engine: Engine,
    cfg: Config,
) -> (Engine, Option<Start>) {
    let Some(scenario) = scenario else {
        return (engine, None);
    };
    let base = Instant::now();
    let (clock, stop_armed) = drive(scenario.state, &mut engine, base, cfg);
    let start = Start {
        clock,
        task: scenario.task,
        stop_armed,
    };
    (engine, Some(start))
}

/// Sets the app to the start state: the frozen clock, the task line and, for
/// frame 13, the first Stop click.
pub fn install(start: Start, app: &mut TamatisiApp) {
    app.debug_clock = Some(start.clock);
    app.ui.task_title = start.task;
    if start.stop_armed {
        app.ui.timer.arm_stop_for_debug(Phase::Focus, start.clock);
    }
}

/// Drives the engine into `state` from `base` and returns the instant the UI
/// reads as now, and whether the first Stop click is made.
fn drive(state: State, engine: &mut Engine, base: Instant, cfg: Config) -> (Instant, bool) {
    match state {
        State::FocusRunning => {
            engine.start(base);
            (left_at(base, cfg.focus, 24 * 60 + 59), false)
        }
        State::StopArmed => {
            engine.start(base);
            (left_at(base, cfg.focus, 24 * 60 + 59), true)
        }
        State::FocusWarn => {
            engine.start(base);
            (left_at(base, cfg.focus, 48), false)
        }
        State::FocusPaused => {
            engine.start(base);
            let at = left_at(base, cfg.focus, 13 * 60 + 14);
            engine.pause(at);
            (at, false)
        }
        State::BreakReady => (break_ready(engine, base, cfg.focus), false),
        State::BreakRunning => {
            let end = break_ready(engine, base, cfg.focus);
            engine.start(end);
            (left_at(end, cfg.brk, 4 * 60 + 12), false)
        }
        State::BreakPaused => {
            let end = break_ready(engine, base, cfg.focus);
            engine.start(end);
            let at = left_at(end, cfg.brk, 3 * 60 + 27);
            engine.pause(at);
            (at, false)
        }
    }
}

/// The instant at which a phase of length `total` started at `start` has
/// `secs` left.
fn left_at(start: Instant, total: Duration, secs: u64) -> Instant {
    start + total.saturating_sub(Duration::from_secs(secs))
}

/// Runs a focus block from `base` to its end, ticking once a second (a larger
/// gap would read as a suspend). Returns the end: the engine is then Break · Ready.
fn break_ready(engine: &mut Engine, base: Instant, focus: Duration) -> Instant {
    engine.start(base);
    let mut now = base;
    for _ in 0..focus.as_secs() {
        now += Duration::from_secs(1);
        engine.tick(now);
    }
    now
}

/// The screen `--debug-screen <name>` names: `home`, `tasks`, `tasks-done`,
/// `tasks-edit` (edits the second open task), `stats` or `settings`. The compare
/// tool cannot click the top bar, so this opens the app on that screen.
pub fn screen_requested(
    args: impl IntoIterator<Item = String>,
    first_open_task: Option<u64>,
) -> Option<Screen> {
    let args: Vec<String> = args.into_iter().collect();
    let value = args
        .iter()
        .position(|arg| arg == "--debug-screen")
        .and_then(|at| args.get(at + 1))?;
    match value.as_str() {
        "home" => Some(Screen::Timer),
        "tasks" => Some(Screen::Tasks {
            tab: TaskTab::ToDo,
            editing: None,
        }),
        "tasks-done" => Some(Screen::Tasks {
            tab: TaskTab::Completed,
            editing: None,
        }),
        "tasks-edit" => Some(Screen::Tasks {
            tab: TaskTab::ToDo,
            editing: first_open_task,
        }),
        "stats" => Some(Screen::Stats),
        "settings" => Some(Screen::Settings),
        other => {
            eprintln!("unknown --debug-screen {other:?}; expected: home, tasks, tasks-done, tasks-edit, stats, settings");
            None
        }
    }
}

// ---------- Stats sample (H3, `--debug-history`, `--debug-hover-bar`) ----------

/// The week the Stats sample is built for: Monday 30 November 2026. FigCraft
/// screens 11 and 18 label the bars Tue … Today and the tooltip reads "Fri 27
/// Nov", so the sample is that week, not the real one.
const STATS_DAY: (i32, u32, u32) = (2026, 11, 30);
/// Pomodoros per day of the sample week, oldest first: Tue 6, Wed 8, Thu 5,
/// Fri 9, Sat 3, Sun 0, Today 10 (screen 11). They add up to 41.
const WEEK_POMODOROS: [u32; 7] = [6, 8, 5, 9, 3, 0, 10];
/// Focus length of each sample block: 41 × 25 min = 17 h 5 min (screen 11).
const SAMPLE_MINUTES: u32 = 25;
/// Open tasks for the sample day: To-do 11 on screens 11 and 18.
const SAMPLE_OPEN_TASKS: usize = 11;

/// What `--debug-history` asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HistorySample {
    /// `sample`: screen 11, a full week.
    Week,
    /// `none`: screen 18, nothing done this week.
    Empty,
}

/// The value after `flag` on the command line, if both are there.
fn flag_value(args: &[String], flag: &str) -> Option<String> {
    args.iter()
        .position(|arg| arg == flag)
        .and_then(|at| args.get(at + 1))
        .cloned()
}

/// Reads `--debug-history sample|none`. Any other value is reported and ignored.
pub fn history_sample_requested(args: &[String]) -> Option<HistorySample> {
    match flag_value(args, "--debug-history")?.as_str() {
        "sample" => Some(HistorySample::Week),
        "none" => Some(HistorySample::Empty),
        other => {
            eprintln!("unknown --debug-history {other:?}; expected: sample, none");
            None
        }
    }
}

/// Reads `--debug-hover-bar <index>` (0 = six days ago, 3 = Fri on screen 11).
pub fn hover_bar_index(args: &[String]) -> Option<usize> {
    flag_value(args, "--debug-hover-bar")?.parse().ok()
}

/// What the Stats screen shows in a debug run: the day its chart ends on, and
/// the block records of the week.
#[derive(Clone, Debug, PartialEq)]
pub struct StatsSample {
    pub day: NaiveDate,
    pub records: Vec<BlockRecord>,
}

/// The local time `hour:minute` on `day`. A time the clock skips (DST) falls
/// back to midnight, which the sample never uses.
fn local_at(day: NaiveDate, hour: u32, minute: u32) -> DateTime<Local> {
    let naive = day
        .and_hms_opt(hour, minute, 0)
        .unwrap_or_else(|| day.and_time(NaiveTime::MIN));
    Local
        .from_local_datetime(&naive)
        .earliest()
        .unwrap_or_else(Local::now)
}

/// The day `days` before `day`, as the chart counts them.
fn days_before(day: NaiveDate, days: usize) -> NaiveDate {
    day.checked_sub_days(Days::new(days as u64)).unwrap_or(day)
}

/// The block records of the sample week: `WEEK_POMODOROS[i]` blocks on the
/// i-th day, oldest first, each `SAMPLE_MINUTES` long.
fn sample_records(today: NaiveDate) -> Vec<BlockRecord> {
    let mut records = Vec::new();
    for (index, count) in WEEK_POMODOROS.iter().enumerate() {
        let on = days_before(today, WEEK_POMODOROS.len() - 1 - index);
        for minute in 0..*count {
            records.push(BlockRecord {
                ended_at: local_at(on, 9, minute),
                minutes: SAMPLE_MINUTES,
                task_id: None,
            });
        }
    }
    records
}

/// The task list the Stats frames show: 11 open tasks on `today`. For the full
/// week it also has one completed task per pomodoro, on the day it counts for,
/// so "Completed" reads 41.
pub fn stats_tasks(choice: HistorySample, today: NaiveDate) -> TaskList {
    let mut list = TaskList::default();
    for number in 1..=SAMPLE_OPEN_TASKS {
        let _ = list.add(&format!("Sample to-do {number}"), today);
    }
    if choice == HistorySample::Week {
        for (index, count) in WEEK_POMODOROS.iter().enumerate() {
            let on = days_before(today, WEEK_POMODOROS.len() - 1 - index);
            for minute in 0..*count {
                if let Ok(id) = list.add(&format!("Sample done {}-{minute}", index + 1), on) {
                    let _ = list.complete(id, local_at(on, 17, minute));
                }
            }
        }
    }
    list
}

/// Debug builds only: applies `--debug-history` and `--debug-hover-bar` to the
/// UI, once, on the first frame. The sample replaces the tasks and the Stats
/// records in memory only; nothing is written to disk.
pub fn seed_stats_once(ui: &mut UiState, args: impl IntoIterator<Item = String>) {
    if std::mem::replace(&mut ui.debug_stats_seeded, true) {
        return;
    }
    let args: Vec<String> = args.into_iter().collect();
    let Some(choice) = history_sample_requested(&args) else {
        return;
    };
    let Some(day) = NaiveDate::from_ymd_opt(STATS_DAY.0, STATS_DAY.1, STATS_DAY.2) else {
        return;
    };
    ui.tasks.list = stats_tasks(choice, day);
    let records = match choice {
        HistorySample::Week => sample_records(day),
        HistorySample::Empty => Vec::new(),
    };
    ui.debug_stats = Some(StatsSample { day, records });
    if let Some(index) = hover_bar_index(&args) {
        ui.stats.pin_bar_for_debug(index);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::Snapshot;
    use crate::history;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|arg| (*arg).to_owned()).collect()
    }

    fn cfg() -> Config {
        Config {
            focus: Duration::from_secs(25 * 60),
            brk: Duration::from_secs(5 * 60),
            idle_reset: Duration::from_secs(15 * 60),
        }
    }

    #[test]
    fn tasks_frames_have_the_design_counts() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 2).unwrap();
        // Screen 7 and 17: six open rows and nine pomodoros (the summary).
        for screen in ["tasks", "tasks-edit"] {
            let list = sample_for_screen(today, Some(screen));
            assert_eq!(list.open_count(today), 6, "{screen}");
            let pomodoros: u32 = list.open_today(today).iter().map(|t| t.pomodoros).sum();
            assert_eq!(pomodoros, 9, "{screen}");
        }
        // Screen 8: five done rows and eight pomodoros.
        let list = sample_for_screen(today, Some("tasks-done"));
        let done = list.done_on(today);
        assert_eq!(done.len(), 5);
        let pomodoros: u32 = done.iter().map(|t| t.pomodoros).sum();
        assert_eq!(pomodoros, 8);
        assert_eq!(done[0].title, "Sketch the mascot faces");
        assert_eq!(
            crate::tasks::done_meta(done[0].done_at.unwrap(), done[0].pomodoros),
            "Done 09:40 · 2 pomodoros"
        );
    }

    #[test]
    fn hover_flag_pins_the_row_of_the_completed_tab() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 2).unwrap();
        let mut ui = UiState::default();
        ui.tasks.list = sample_for_screen(today, Some("tasks-done"));
        let args = [
            "tamatisi",
            "--debug-screen",
            "tasks-done",
            "--debug-hover",
            "2",
        ]
        .map(String::from);
        pin_hover(&mut ui, args, today);
        let done = ui.tasks.list.done_on(today);
        assert_eq!(done[2].title, "Trace the icon set");
        assert_eq!(ui.tasks_screen.pinned_hover, Some(done[2].id));
    }

    #[test]
    fn home_keeps_its_four_rows() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 2).unwrap();
        assert_eq!(sample_for_screen(today, None).open_count(today), 4);
    }

    #[test]
    fn hover_flag_names_a_row_by_its_index() {
        assert_eq!(
            hover_index(args(&["tamatisi", "--debug-hover", "1"])),
            Some(1)
        );
        assert_eq!(hover_index(args(&["tamatisi", "--debug-hover", "x"])), None);
        assert_eq!(hover_index(args(&["tamatisi"])), None);
    }

    #[test]
    fn tasks_sample_flag_is_read_and_seeds_the_design_tasks() {
        assert!(sample_requested(args(&[
            "tamatisi",
            "--debug-tasks",
            "sample"
        ])));
        assert!(!sample_requested(args(&["tamatisi", "--debug-tasks", "x"])));
        assert!(!sample_requested(args(&["tamatisi"])));

        let today = NaiveDate::from_ymd_opt(2026, 12, 2).unwrap();
        let list = sample_tasks(today);
        let rows: Vec<(&str, u32)> = list
            .open_today(today)
            .iter()
            .map(|task| (task.title.as_str(), task.pomodoros))
            .collect();
        assert_eq!(
            rows,
            vec![
                ("Slice the timer layout", 2),
                ("Design the Tamatisi screens", 1),
                ("Write the settings page", 2),
                ("Evening run", 0),
            ]
        );
    }

    #[test]
    fn no_flag_means_no_scenario() {
        assert_eq!(Scenario::from_args(args(&["tamatisi"])), None);
    }

    #[test]
    fn the_flag_names_a_state_and_the_task_defaults_to_the_sample() {
        let scenario = Scenario::from_args(args(&["tamatisi", "--debug-state", "focus-warn"]));
        assert_eq!(
            scenario,
            Some(Scenario {
                state: State::FocusWarn,
                task: Some(SAMPLE_TASK.to_owned()),
            })
        );
    }

    #[test]
    fn an_empty_task_flag_hides_the_line() {
        let scenario = Scenario::from_args(args(&[
            "tamatisi",
            "--debug-state",
            "focus-running",
            "--debug-task",
            "  ",
        ]));
        assert_eq!(scenario.and_then(|s| s.task), None);
    }

    #[test]
    fn each_state_name_maps_to_its_frame() {
        for (name, state) in NAMES {
            let scenario = Scenario::from_args(args(&["tamatisi", "--debug-state", name]));
            assert_eq!(scenario.map(|s| s.state), Some(state), "{name}");
        }
    }

    /// The snapshot the UI shows for `state` at its frozen clock, and whether
    /// the first Stop click is made.
    fn shown(state: State) -> (Snapshot, bool) {
        let mut engine = Engine::new(cfg());
        let (clock, armed) = drive(state, &mut engine, Instant::now(), cfg());
        (engine.snapshot(clock), armed)
    }

    #[test]
    fn every_state_shows_its_frame_time() {
        use crate::engine::{Phase, Status};
        let expected = [
            (
                State::FocusRunning,
                Phase::Focus,
                Status::Running,
                24 * 60 + 59,
            ),
            (
                State::StopArmed,
                Phase::Focus,
                Status::Running,
                24 * 60 + 59,
            ),
            (State::FocusWarn, Phase::Focus, Status::Running, 48),
            (
                State::FocusPaused,
                Phase::Focus,
                Status::Paused,
                13 * 60 + 14,
            ),
            (State::BreakReady, Phase::Break, Status::Ready, 5 * 60),
            (
                State::BreakRunning,
                Phase::Break,
                Status::Running,
                4 * 60 + 12,
            ),
            (
                State::BreakPaused,
                Phase::Break,
                Status::Paused,
                3 * 60 + 27,
            ),
        ];
        for (state, phase, status, secs) in expected {
            let (snap, _) = shown(state);
            assert_eq!((snap.phase, snap.status), (phase, status), "{state:?}");
            assert_eq!(snap.remaining_secs, secs, "{state:?}");
        }
    }

    #[test]
    fn only_warn_and_stop_armed_take_their_flags() {
        assert!(shown(State::FocusWarn).0.warn);
        assert!(!shown(State::FocusRunning).0.warn);
        assert!(shown(State::StopArmed).1, "frame 13 arms Stop");
        assert!(!shown(State::FocusRunning).1);
    }

    fn sample_day() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 11, 30).unwrap()
    }

    #[test]
    fn history_flag_reads_sample_and_none_and_hover_reads_an_index() {
        assert_eq!(
            history_sample_requested(&args(&["tamatisi", "--debug-history", "sample"])),
            Some(HistorySample::Week)
        );
        assert_eq!(
            history_sample_requested(&args(&["tamatisi", "--debug-history", "none"])),
            Some(HistorySample::Empty)
        );
        assert_eq!(
            history_sample_requested(&args(&["tamatisi", "--debug-history", "x"])),
            None
        );
        assert_eq!(history_sample_requested(&args(&["tamatisi"])), None);
        assert_eq!(
            hover_bar_index(&args(&["tamatisi", "--debug-hover-bar", "3"])),
            Some(3)
        );
        assert_eq!(hover_bar_index(&args(&["tamatisi"])), None);
    }

    #[test]
    fn sample_week_matches_screen_11_numbers() {
        let day = sample_day();
        let records = sample_records(day);
        assert_eq!(records.len(), 41);
        let per_day: Vec<u32> = history::by_day(&records, day)
            .iter()
            .map(|(_, count)| *count)
            .collect();
        assert_eq!(per_day, vec![6, 8, 5, 9, 3, 0, 10]);
        assert_eq!(
            history::focus_minutes(&records, days_before(day, 6), day),
            1025
        );
        assert_eq!(
            history::week_summary(41, 1025),
            "41 pomodoros · 17h 5m of focus"
        );
    }

    #[test]
    fn sample_tasks_give_to_do_11_and_completed_41() {
        let day = sample_day();
        let list = stats_tasks(HistorySample::Week, day);
        assert_eq!(list.open_count(day), 11);
        assert_eq!(list.done_count(days_before(day, 6), day), 41);
    }

    #[test]
    fn none_sample_gives_screen_18_numbers() {
        let day = sample_day();
        let list = stats_tasks(HistorySample::Empty, day);
        assert_eq!(list.open_count(day), 11);
        assert_eq!(list.done_count(days_before(day, 6), day), 0);
    }

    #[test]
    fn seeding_runs_once_and_pins_the_hovered_bar() {
        let mut ui = UiState::default();
        let seed = args(&[
            "tamatisi",
            "--debug-history",
            "sample",
            "--debug-hover-bar",
            "3",
        ]);
        seed_stats_once(&mut ui, seed.clone());
        assert_eq!(ui.tasks.list.open_count(sample_day()), 11);
        let sample = ui.debug_stats.clone().unwrap();
        assert_eq!(sample.day, sample_day());
        assert_eq!(sample.records.len(), 41);

        seed_stats_once(&mut ui, args(&["tamatisi", "--debug-history", "none"]));
        assert_eq!(
            ui.debug_stats.as_ref().map(|s| s.records.len()),
            Some(41),
            "a second call changes nothing"
        );
    }

    #[test]
    fn no_flag_seeds_nothing() {
        let mut ui = UiState::default();
        seed_stats_once(&mut ui, args(&["tamatisi"]));
        assert!(ui.debug_stats.is_none());
        assert!(ui.tasks.list.tasks.is_empty());
    }
}
