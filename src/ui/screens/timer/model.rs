//! Timer state, the copy of each running state, and the Home card's rows.
//!
//! Pure values and functions: no drawing. `timer` re-exports them so the
//! screen and its tests use the same names as before.

use super::*;

// ---------- state ----------

/// What the screen reads each frame. `ui.rs` builds it from the frame.
pub struct TimerCtx<'a> {
    pub snapshot: &'a Snapshot,
    pub settings: &'a Settings,
    pub look: Look,
    pub now: Instant,
    /// Finished focus blocks today (P2): the chip's N is this plus one.
    pub done_today: u32,
    /// The current task's title, if there is one (the line under the time).
    pub task: Option<&'a str>,
    /// Every task. The card reads today's rows from it.
    pub tasks: &'a TaskList,
    /// Today's local date: the card shows only today's tasks (P8).
    pub today: NaiveDate,
    /// The current task's id: its row gets the ring on its dot.
    pub current_task: Option<u64>,
}

/// What the screen keeps between frames.
pub struct TimerUiState {
    /// The task input's text. Enter adds it as a task; Esc clears it.
    pub draft: String,
    /// The tab open on the Home task card.
    pub card_tab: TaskTab,
    /// Changes to the task list the card asked for this frame. `ui.rs` applies
    /// them after the screen has drawn (the screen never owns the list).
    pub changes: Vec<TaskChange>,
    /// The row the pointer was over last frame. The row is drawn taller when
    /// its title wraps (screen 1's hover row), so the height needs it first.
    pub(super) hovered: Option<u64>,
    /// Debug builds only: a row kept hovered, so the compare tool can draw its
    /// actions (`--debug-hover`). The pointer cannot be moved there.
    #[cfg(debug_assertions)]
    pub(super) pinned_hover: Option<u64>,
    /// A first Stop click in Focus, waiting for the second (T3's rule).
    pub(super) armed: Option<Armed>,
    pub(super) shapes: ShapeCache,
    /// The mascot's rasterised frames and textures.
    pub(super) mascot: MascotCache,
    /// The tomato dial's texture, rebuilt only when its pixel size changes.
    pub(super) dial: DialTexture,
}

impl Default for TimerUiState {
    fn default() -> Self {
        Self {
            draft: String::new(),
            card_tab: TaskTab::ToDo,
            changes: Vec::new(),
            hovered: None,
            #[cfg(debug_assertions)]
            pinned_hover: None,
            armed: None,
            shapes: ShapeCache::new(),
            mascot: MascotCache::default(),
            dial: DialTexture::default(),
        }
    }
}

impl TimerUiState {
    /// Makes the first Stop click for frame 13 (debug builds only, `--debug-state
    /// stop-armed`). It goes through the same rule as a click.
    #[cfg(debug_assertions)]
    pub fn arm_stop_for_debug(&mut self, phase: Phase, now: Instant) {
        self.armed = stop_click(self.armed, phase, now).0;
    }

    /// Keeps task `id` hovered from now on (debug builds only, `--debug-hover`).
    #[cfg(debug_assertions)]
    pub fn pin_hover_for_debug(&mut self, id: u64) {
        self.pinned_hover = Some(id);
        self.hovered = Some(id);
    }
}

/// The Stop button is armed for `motion::ARMED` after the first click, in the
/// phase it was clicked in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Armed {
    pub(super) phase: Phase,
    until: Instant,
}

// ---------- pure logic ----------

/// Focus · Ready: the Home layout. Every other state is a running layout.
pub fn is_home(snapshot: &Snapshot) -> bool {
    snapshot.phase == Phase::Focus && snapshot.status == Status::Ready
}

/// Whether Stop is armed at `now` in `phase`. A phase change disarms it.
pub(super) fn is_armed(armed: Option<Armed>, phase: Phase, now: Instant) -> bool {
    armed.is_some_and(|armed| armed.phase == phase && now < armed.until)
}

/// The state after a Stop click in a focus block: the first click arms it, a
/// second click within the window stops (`Action::Stop`).
pub(super) fn stop_click(
    armed: Option<Armed>,
    phase: Phase,
    now: Instant,
) -> (Option<Armed>, Option<Action>) {
    if is_armed(armed, phase, now) {
        (None, Some(Action::Stop))
    } else {
        let until = now + Duration::from_secs_f32(motion::ARMED);
        (Some(Armed { phase, until }), None)
    }
}

/// The main control of a running state: its icon and the action it sends.
pub fn main_control(snapshot: &Snapshot) -> (Icon, Action) {
    match snapshot.status {
        Status::Running => (Icon::Pause, Action::Pause),
        Status::Paused => (Icon::Play, Action::Resume),
        // Break · Ready: the break starts from the main button.
        Status::Ready => (Icon::Play, Action::Start),
    }
}

/// The third control of a running state: Stop in Focus, Skip in Break.
pub fn third_icon(phase: Phase) -> Icon {
    match phase {
        Phase::Focus => Icon::Close,
        Phase::Break => Icon::Skip,
    }
}

/// The music button's glyph for the sound setting.
pub fn music_icon(sound: bool) -> Icon {
    if sound {
        Icon::Music
    } else {
        Icon::MusicMuted
    }
}

/// The music button's accessible name for the sound setting.
pub fn sound_label(sound: bool) -> &'static str {
    if sound {
        "Sound on"
    } else {
        "Sound off"
    }
}

/// The main button's accessible name for the engine state.
pub fn main_label(status: Status) -> &'static str {
    match status {
        Status::Running => "Pause",
        Status::Paused => "Resume",
        Status::Ready => "Start",
    }
}

/// `MM:SS` for the countdown.
pub fn clock(seconds: u32) -> String {
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

/// What the inputs of a running state are, besides the engine's snapshot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RunningInput<'a> {
    /// `settings.daily_goal` (P2).
    pub goal: u32,
    /// Finished focus blocks today (P2).
    pub done_today: u32,
    /// `settings.break_min`.
    pub break_min: u32,
    /// The current task's title; `None` when there is none.
    pub task: Option<&'a str>,
}

/// What a running state shows: the table in T2, one row per state.
#[derive(Clone, Debug, PartialEq)]
pub struct RunningCopy {
    pub chip: String,
    pub mood: Mood,
    /// `None` when the countdown is replaced by "Time up!".
    pub time_colour: Option<Color32>,
    /// `None` hides the line (Focus with no current task).
    pub line: Option<String>,
    /// Focus lines lead with the task dot; break lines do not.
    pub dot: bool,
    pub main: Action,
    pub third: Action,
}

/// The copy of a running state (every row of T2's table). Focus · Ready is the
/// Home layout and never reaches this.
pub fn running_copy(snapshot: &Snapshot, input: &RunningInput) -> RunningCopy {
    let (_, main) = main_control(snapshot);
    let focus_line = input.task.map(str::to_owned);
    let break_line = format!("Take a {} min break", input.break_min);
    let stretch = Some(BREAK_STRETCH.to_owned());
    let copy = |chip: String, mood, time_colour, line: Option<String>, third| RunningCopy {
        chip,
        mood,
        time_colour,
        dot: line.is_some() && snapshot.phase == Phase::Focus,
        line,
        main,
        third,
    };
    match (snapshot.phase, snapshot.status) {
        (Phase::Focus, Status::Paused) => copy(
            CHIP_PAUSED.to_owned(),
            Mood::Question,
            // The design keeps the paused focus time in Ink (FigCraft frame 3).
            Some(color::INK),
            focus_line,
            Action::Stop,
        ),
        (Phase::Focus, _) if snapshot.warn => copy(
            CHIP_LAST_MINUTE.to_owned(),
            Mood::Worried,
            Some(color::INK),
            focus_line,
            Action::Stop,
        ),
        (Phase::Focus, _) => copy(
            focus_chip(input.done_today, input.goal),
            Mood::Calm,
            Some(color::INK),
            focus_line,
            Action::Stop,
        ),
        (Phase::Break, Status::Ready) => copy(
            CHIP_FOCUS_DONE.to_owned(),
            Mood::TimeUp,
            None,
            Some(break_line),
            Action::Skip,
        ),
        (Phase::Break, Status::Running) => copy(
            format!("Short break · {} min", input.break_min),
            Mood::Rest,
            Some(color::INK),
            stretch,
            Action::Skip,
        ),
        (Phase::Break, Status::Paused) => copy(
            CHIP_BREAK_PAUSED.to_owned(),
            Mood::Rest,
            Some(color::TEXT_3),
            stretch,
            Action::Skip,
        ),
    }
}

/// `Focus · N of G`: N is today's finished blocks plus the one now running. Past
/// the goal it reads `Focus · N today` (P2).
pub fn focus_chip(done_today: u32, goal: u32) -> String {
    let n = done_today.saturating_add(1);
    if n > goal {
        format!("Focus · {n} today")
    } else {
        format!("Focus · {n} of {goal}")
    }
}
/// One row of the Home card: its task and how it is drawn.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct CardRow {
    pub(crate) id: u64,
    pub(crate) view: TaskView,
    pub(crate) state: RowState,
}

/// The rows of the card's tab, in order. To-do lists today's open tasks; Completed
/// lists today's done tasks (P8). `hovered` is the row the pointer was over last
/// frame; it is drawn with its actions (screen 1).
pub(crate) fn card_rows(
    list: &TaskList,
    today: NaiveDate,
    current: Option<u64>,
    tab: TaskTab,
    hovered: Option<u64>,
) -> Vec<CardRow> {
    match tab {
        TaskTab::ToDo => list
            .open_today(today)
            .into_iter()
            .map(|task| CardRow {
                id: task.id,
                view: TaskView {
                    title: task.title.clone(),
                    meta: tasks::open_meta(task.pomodoros),
                    current: current == Some(task.id),
                },
                state: if hovered == Some(task.id) {
                    RowState::Hover
                } else {
                    RowState::Normal
                },
            })
            .collect(),
        TaskTab::Completed => list
            .done_on(today)
            .into_iter()
            .filter_map(|task| {
                let done_at = task.done_at?;
                Some(CardRow {
                    id: task.id,
                    view: TaskView {
                        title: task.title.clone(),
                        meta: tasks::done_meta(done_at, task.pomodoros),
                        current: false,
                    },
                    state: RowState::Done,
                })
            })
            .collect(),
    }
}
