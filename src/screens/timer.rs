//! Timer screen (Window mode). Focus · Ready shows the Home layout (T1, FigCraft
//! screens 1, 15 and 16). Every other engine state shows the running layout
//! (T2, screens 2–6, 12 and 13): chip, mascot, time, task line and controls.
//!
//! The layout and the copy of each state are pure functions, so tests can place
//! clicks exactly and check the table of T2. The screen only draws from the
//! rectangles they return.

use std::time::{Duration, Instant};

use chrono::NaiveDate;
use eframe::egui::{
    text::LayoutJob, Align, Align2, Color32, Key, Pos2, Rect, ScrollArea, Sense, Ui, UiBuilder,
    Vec2,
};

use crate::art::{self, DialTexture};
use crate::brush::ShapeCache;
use crate::engine::{Phase, Snapshot, Status};
use crate::glass::{self, Look};
use crate::icons::{self, Icon};
use crate::mascot::{self, MascotCache, Mood, Pose};
use crate::settings::Settings;
use crate::tasks::{self, TaskList};
use crate::theme::{color, icon, motion, radius, space, type_};
use crate::ui::{Action, Screen, TaskChange, TaskTab};
use crate::widgets::chip::chip;
use crate::widgets::countdown::countdown;
use crate::widgets::round_button::{round_button, round_button_with_glyph, Kind};
use crate::widgets::tabs;
use crate::widgets::task_row::{self, task_row, RowState, TaskAction, TaskView};
use crate::widgets::text_input::{text_input, INPUT_H};
use crate::widgets::{dot_fill, focus_ring, paint_mesh, point_cursor, ppp};

// ---------- design values ----------
//
// Positions come from screen 1 (483 × 640, content below the 56 px top bar).
// They are not tokens yet: the look is what has to match, as with the other
// layout constants in the widgets. Colours and type come from `theme`.

/// The right-hand column: its left edge from the window's left edge, and width.
const COLUMN_X: f32 = 200.0;
const COLUMN_W: f32 = 259.0;
/// Gap between the column's parts (dial, input, card).
const GAP: f32 = space::M;
/// The main button's bottom edge stays this far above the window's bottom edge
/// (30 px on FigCraft screen 1, measured on the button). The controls row moves
/// up only when a short window needs it.
const BOTTOM_PAD: f32 = 30.0;
/// Gap between the task card and the controls row (12 px in screen 15).
const CONTROLS_GAP: f32 = space::M;
/// Controls: the main button is 64, the side buttons 44, 28 px between neighbours.
const MAIN_D: f32 = 64.0;
const SIDE_D: f32 = 44.0;
/// The Home side buttons' glyphs: `icon.size.l`, the size of their ink on screen 15.
const SIDE_GLYPH: f32 = icon::L;
/// The main button's glyph is half its size on screen 2 (15 × 16 px ink). This is
/// not a token yet: the look has to match, as with the other values here.
const MAIN_GLYPH: f32 = MAIN_D / 2.0;
const CONTROL_GAP: f32 = 28.0;

/// The dial: the tomato timer art (`art::DIAL_SVG`) in a 174 × 132 box at the
/// top of the column. The art's viewBox is 280 units wide, so it is drawn at
/// 174 / 280 points per unit, and the box clips its lower part (as screen 1 does).
const DIAL_W: f32 = 174.0;
const DIAL_H: f32 = 132.0;
/// The focus length ("25 min") is a text box 150 × 28 at (12, 47) in the dial
/// box, centred in it (screen 1's "Dial value").
const DIAL_TEXT_TOP: f32 = 47.0;
/// egui sets Gaegu's ink 2 px higher than the design's line box, so the text
/// is dropped by this much to put its ink where screen 1 has it (measured).
const DIAL_TEXT_DROP: f32 = 2.0;

/// Task card: inset of its contents, and the top of the tabs row.
const CARD_PAD_X: f32 = 20.0;
const CARD_PAD_TOP: f32 = space::L;
/// Click width of the "See all" link, right-aligned in the tabs row.
const SEE_ALL_W: f32 = 56.0;
/// Rows of the list (screen 1): 12 px below the tabs, 4 px between 48 px rows.
/// The bottom pad is 14 px: the design's card ends 2 px lower than 12 px gives
/// (measured on FigCraft screen 1 against the rows).
const LIST_PAD_TOP: f32 = space::M;
const LIST_PAD_BOTTOM: f32 = 14.0;
const LIST_INSET: f32 = space::M;
const ROW_GAP: f32 = 4.0;
/// The width of a row: the column less the list's insets (screen 1: 235 px).
const ROW_W: f32 = COLUMN_W - 2.0 * LIST_INSET;
/// Empty state: tomato icon, then gaps to the title and caption.
const EMPTY_ICON: f32 = 32.0;
/// Icon-to-title and title-to-caption gaps, measured on screen 15 (1x).
const EMPTY_GAP: f32 = 5.0;
const TITLE_GAP: f32 = 7.0;
/// Space from the tabs to the empty state, and from the empty state to the
/// card's bottom edge, measured on screen 15. The card hugs its content:
/// tabs, these two pads and the empty state (228 px in screen 15).
const EMPTY_PAD_TOP: f32 = 44.0;
const EMPTY_PAD_BOTTOM: f32 = 52.0;
/// The caption wraps to two lines at the card's width (screen 15).
const EMPTY_CAPTION_LINES: f32 = 2.0;

/// Text from screens 1, 15 and 16.
const INPUT_PLACEHOLDER: &str = "What do you want to do?";
const INPUT_HINT: &str = "Enter";
const EMPTY_TITLE: &str = "No tasks yet";
const EMPTY_CAPTION: &str =
    "Type one above and press Enter. You can also start the timer without one.";
const TABS: [&str; 2] = ["To-do", "Completed"];
const SEE_ALL: &str = "See all";

/// Running layout (screens 2–6, 12, 13). Positions are read from the FigCraft
/// frames at 1x: the chip's top is 20 px under the top bar, the column's parts
/// are 12 px apart, and the controls sit 20 px under the task line.
const RUN_CHIP_TOP: f32 = 20.0;
/// Chip padding in `widgets::chip` (4 px vertical), so the chip is 24 px tall.
const CHIP_PAD_Y: f32 = 4.0;
const CHIP_H: f32 = type_::CAPTION.line_height + 2.0 * CHIP_PAD_Y;
const RUN_GAP: f32 = space::M;
const RUN_LINE_TO_CONTROLS: f32 = 20.0;
/// Room kept under the controls for the Stop caption (12 px gap and 16 px line),
/// so it stays on the window at 520 px.
const RUN_BOTTOM: f32 = space::XXL;
/// The task dot: 10 px, 12 px before the title (screen 2).
const RUN_DOT: f32 = 10.0;
const RUN_DOT_GAP: f32 = 12.0;
const LINE_H: f32 = type_::BODY.line_height;
const CAPTION_H: f32 = type_::CAPTION.line_height;

/// Copy of the running states (FigCraft screens 2–6, 12, 13).
const CHIP_LAST_MINUTE: &str = "Focus · last minute";
const CHIP_PAUSED: &str = "Paused";
const CHIP_FOCUS_DONE: &str = "Focus done";
const CHIP_BREAK_PAUSED: &str = "Break paused";
const BREAK_STRETCH: &str = "Stretch, drink some water";
const TIME_UP: &str = "Time up!";
const STOP_CAPTION: &str = "Click stop again to end this block";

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
    hovered: Option<u64>,
    /// Debug builds only: a row kept hovered, so the compare tool can draw its
    /// actions (`--debug-hover`). The pointer cannot be moved there.
    #[cfg(debug_assertions)]
    pinned_hover: Option<u64>,
    /// A first Stop click in Focus, waiting for the second (T3's rule).
    armed: Option<Armed>,
    shapes: ShapeCache,
    /// The mascot's rasterised frames and textures.
    mascot: MascotCache,
    /// The tomato dial's texture, rebuilt only when its pixel size changes.
    dial: DialTexture,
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
struct Armed {
    phase: Phase,
    until: Instant,
}

// ---------- pure logic ----------

/// Focus · Ready: the Home layout. Every other state is a running layout.
pub fn is_home(snapshot: &Snapshot) -> bool {
    snapshot.phase == Phase::Focus && snapshot.status == Status::Ready
}

/// Whether Stop is armed at `now` in `phase`. A phase change disarms it.
fn is_armed(armed: Option<Armed>, phase: Phase, now: Instant) -> bool {
    armed.is_some_and(|armed| armed.phase == phase && now < armed.until)
}

/// The state after a Stop click in a focus block: the first click arms it, a
/// second click within the window stops (`Action::Stop`).
fn stop_click(armed: Option<Armed>, phase: Phase, now: Instant) -> (Option<Armed>, Option<Action>) {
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

// ---------- layout ----------

/// The row of controls: Music, main and third, centred on `centre_x`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Controls {
    pub music: Rect,
    pub main: Rect,
    pub third: Rect,
}

/// Every rectangle of the Home layout.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HomeLayout {
    /// The half-face mascot's area, from the window's left edge to the column.
    pub mascot: Rect,
    pub dial: Rect,
    pub input: Rect,
    pub card: Rect,
    pub tabs: Rect,
    pub see_all: Rect,
    /// Where the empty state sits: the card below the tabs.
    pub empty: Rect,
    /// Where the rows scroll: the card below the tabs. `None` for the empty state.
    pub list: Option<Rect>,
    pub controls: Controls,
}

/// What the card holds below its tabs. The card hugs it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CardBody {
    /// No rows: the empty state (screen 15).
    Empty,
    /// Rows of this total height, gaps included. The card grows to hold them
    /// until the controls need the room; the list then scrolls.
    List(f32),
}

/// The total height of rows with heights `heights`, with the gaps between them.
pub fn list_height(heights: &[f32]) -> f32 {
    let rows: f32 = heights.iter().sum();
    rows + ROW_GAP * heights.len().saturating_sub(1) as f32
}

/// The controls row with its centre line at `main_centre_y`.
fn controls_at(centre_x: f32, main_centre_y: f32) -> Controls {
    let main = Rect::from_center_size(Pos2::new(centre_x, main_centre_y), Vec2::splat(MAIN_D));
    let reach = MAIN_D / 2.0 + CONTROL_GAP + SIDE_D / 2.0;
    let side = |dx: f32| {
        Rect::from_center_size(Pos2::new(centre_x + dx, main_centre_y), Vec2::splat(SIDE_D))
    };
    Controls {
        music: side(-reach),
        main,
        third: side(reach),
    }
}

/// Every rectangle of a running layout.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RunningLayout {
    /// The chip's row: full body width, the chip centred in it.
    pub chip: Rect,
    /// The mascot's box, 260 px wide (less when the window is short).
    pub mascot: Rect,
    /// The time, or "Time up!": the box the text is centred in.
    pub time: Rect,
    /// The task line, when the state has one.
    pub line: Option<Rect>,
    pub controls: Controls,
    /// Under the controls: the Stop caption while Stop is armed.
    pub caption: Rect,
}

/// The running layout (screens 2–6, 12, 13) for the body below the top bar.
///
/// The column is top-anchored, as in the design: the chip sits 20 px under the
/// top bar, and everything below it follows. `time_h` is the height of the time
/// block (36 for the countdown, 28 for "Time up!"), so "Time up!" lifts the
/// controls by 8 px. With no line, the column moves so that it stays centred on
/// the same line. In a short window the mascot gives up height first.
pub fn running_layout(body: Rect, has_line: bool, time_h: f32) -> RunningLayout {
    let centre_x = body.center().x;
    // Without a line the column loses the line and its gap (30 px); half of it
    // comes off the top, so the column stays centred.
    let line_block = if has_line { LINE_H + RUN_GAP } else { 0.0 };
    let top = body.top() + RUN_CHIP_TOP + (LINE_H + RUN_GAP - line_block) / 2.0;

    // Everything in the column except the mascot, from the chip's top.
    let fixed = CHIP_H + RUN_GAP + RUN_GAP + time_h + line_block + RUN_LINE_TO_CONTROLS + MAIN_D;
    let room = body.bottom() - RUN_BOTTOM - top - fixed;
    // Whole pixels: a fractional height moves the controls off the design's grid
    // (the main button's outline then covers 65 rows instead of 64).
    let mascot_h = room.clamp(0.0, mascot::BOX_H).round();

    let chip_row =
        Rect::from_min_size(Pos2::new(body.left(), top), Vec2::new(body.width(), CHIP_H));
    let mascot = Rect::from_min_size(
        Pos2::new(centre_x - mascot::BOX_W / 2.0, chip_row.bottom() + RUN_GAP),
        Vec2::new(mascot::BOX_W, mascot_h),
    );
    let time = Rect::from_min_size(
        Pos2::new(body.left(), mascot.bottom() + RUN_GAP),
        Vec2::new(body.width(), time_h),
    );
    let line = has_line.then(|| {
        Rect::from_min_size(
            Pos2::new(body.left(), time.bottom() + RUN_GAP),
            Vec2::new(body.width(), LINE_H),
        )
    });
    let above_controls = line.map_or(time.bottom(), |line| line.bottom());
    let controls = controls_at(
        centre_x,
        above_controls + RUN_LINE_TO_CONTROLS + MAIN_D / 2.0,
    );
    let caption = Rect::from_min_size(
        Pos2::new(body.left(), controls.main.bottom() + RUN_GAP),
        Vec2::new(body.width(), CAPTION_H),
    );

    RunningLayout {
        chip: chip_row,
        mascot,
        time,
        line,
        controls,
        caption,
    }
}

/// The Home controls: they follow the card (`CONTROLS_GAP` below `card_bottom`),
/// and stay on the window when a short window would push them off the bottom.
fn home_controls(body: Rect, centre_x: f32, card_bottom: f32) -> Controls {
    let follows_card = card_bottom + CONTROLS_GAP + MAIN_D / 2.0;
    let pinned = body.bottom() - BOTTOM_PAD - MAIN_D / 2.0;
    controls_at(centre_x, follows_card.min(pinned))
}

/// The height of the empty state: icon, title and two caption lines. Pure, so
/// the layout needs no font measurement; the text is centred inside this box.
fn empty_block_height() -> f32 {
    EMPTY_ICON
        + EMPTY_GAP
        + type_::SUBTITLE.line_height
        + TITLE_GAP
        + EMPTY_CAPTION_LINES * type_::CAPTION.line_height
}

/// The Home layout (screens 1, 15 and 16). The task card hugs its content, so
/// the controls sit just under it. A short window (520 px) shrinks the card
/// first, from the bottom, and a long list scrolls inside it.
pub fn home_layout(body: Rect, body_kind: CardBody) -> HomeLayout {
    let column_x = body.left() + COLUMN_X;
    let centre_x = column_x + COLUMN_W / 2.0;

    let dial = Rect::from_min_size(
        Pos2::new(centre_x - DIAL_W / 2.0, body.top()),
        Vec2::new(DIAL_W, DIAL_H),
    );
    let input = Rect::from_min_size(
        Pos2::new(column_x, dial.bottom() + GAP),
        Vec2::new(COLUMN_W, INPUT_H),
    );

    let card_top = input.bottom() + GAP;
    let tabs_h = tabs::row_height(&type_::CAPTION);
    let content_h = match body_kind {
        CardBody::Empty => {
            CARD_PAD_TOP + tabs_h + EMPTY_PAD_TOP + empty_block_height() + EMPTY_PAD_BOTTOM
        }
        CardBody::List(height) => CARD_PAD_TOP + tabs_h + LIST_PAD_TOP + height + LIST_PAD_BOTTOM,
    };
    let controls = home_controls(body, centre_x, card_top + content_h);
    let card_bottom = (card_top + content_h)
        .min(controls.main.top() - CONTROLS_GAP)
        .max(card_top);
    let card = Rect::from_min_max(
        Pos2::new(column_x, card_top),
        Pos2::new(column_x + COLUMN_W, card_bottom),
    );

    let tabs_rect = Rect::from_min_size(
        card.min + Vec2::new(CARD_PAD_X, CARD_PAD_TOP),
        Vec2::new(
            card.width() - 2.0 * CARD_PAD_X,
            tabs::row_height(&type_::CAPTION),
        ),
    );
    let see_all = Rect::from_min_max(
        Pos2::new(card.right() - CARD_PAD_X - SEE_ALL_W, tabs_rect.top()),
        Pos2::new(card.right() - CARD_PAD_X, tabs_rect.bottom()),
    );
    let empty = Rect::from_min_max(Pos2::new(card.left(), tabs_rect.bottom()), card.max);
    let list = match body_kind {
        CardBody::Empty => None,
        CardBody::List(_) => {
            let top = tabs_rect.bottom() + LIST_PAD_TOP;
            Some(Rect::from_min_max(
                Pos2::new(card.left() + LIST_INSET, top),
                Pos2::new(
                    card.right() - LIST_INSET,
                    (card.bottom() - LIST_PAD_BOTTOM).max(top),
                ),
            ))
        }
    };

    // Kept where it was when the controls sat at the bottom: the controls now
    // move up with the card, and the mascot must not move with them.
    let mascot_bottom = body.bottom() - BOTTOM_PAD - MAIN_D / 2.0;
    let mascot = Rect::from_min_max(body.min, Pos2::new(column_x, mascot_bottom));

    HomeLayout {
        mascot,
        dial,
        input,
        card,
        tabs: tabs_rect,
        see_all,
        empty,
        list,
        controls,
    }
}

// ---------- screen ----------

/// Draws the timer screen in `body` and returns the action of this frame.
pub fn show(ui: &mut Ui, body: Rect, ctx: &TimerCtx, state: &mut TimerUiState) -> Option<Action> {
    // A phase change clears a half-finished Stop (T3's rule).
    if state
        .armed
        .is_some_and(|armed| armed.phase != ctx.snapshot.phase)
    {
        state.armed = None;
    }
    if is_home(ctx.snapshot) {
        show_home(ui, body, ctx, state)
    } else {
        show_running(ui, body, ctx, state)
    }
}

/// Runs `add` with a child `Ui` that starts at `rect`'s top-left and is
/// `rect` wide, so widgets land where the layout put them.
fn at<R>(ui: &mut Ui, rect: Rect, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.scope_builder(UiBuilder::new().max_rect(rect), add).inner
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

fn show_home(ui: &mut Ui, body: Rect, ctx: &TimerCtx, state: &mut TimerUiState) -> Option<Action> {
    let rows = card_rows(
        ctx.tasks,
        ctx.today,
        ctx.current_task,
        state.card_tab,
        state.hovered,
    );
    let body_kind = if rows.is_empty() {
        CardBody::Empty
    } else {
        let heights: Vec<f32> = rows
            .iter()
            .map(|row| task_row::height(ui, &row.view.title, ROW_W, row.state))
            .collect();
        CardBody::List(list_height(&heights))
    };
    let layout = home_layout(body, body_kind);
    let painter = ui.painter().clone();
    let mut action = None;

    mascot::paint_half(&painter, layout.mascot, ctx.look, &mut state.mascot);
    paint_dial(ui, layout.dial, ctx.settings.focus_min, &mut state.dial);

    let typed = at(ui, layout.input, |ui| {
        text_input(
            ui,
            &mut state.draft,
            INPUT_PLACEHOLDER,
            INPUT_HINT,
            false,
            &mut state.shapes,
        )
    });
    if typed.cancelled {
        state.draft.clear();
    }
    if typed.submitted {
        // An empty or blank Enter does nothing; the field keeps focus either way.
        if tasks::accepts_title(&state.draft) {
            state
                .changes
                .push(TaskChange::Add(state.draft.trim().to_owned()));
            state.draft.clear();
        }
        typed.response.request_focus();
    }

    glass::panel(&painter, layout.card, ctx.look);
    let picked = at(ui, layout.tabs, |ui| {
        tabs::tabs(ui, TABS, tab_index(state.card_tab), &type_::CAPTION)
    });
    if let Some(index) = picked {
        state.card_tab = tab_at(index);
    }
    if see_all_link(ui, layout.see_all) {
        action = Some(Action::Go(Screen::Tasks {
            tab: state.card_tab,
            editing: None,
        }));
    }
    let row_action = match layout.list {
        Some(list) => task_list(ui, list, rows, state),
        None => {
            empty_state(ui, layout.empty);
            None
        }
    };
    action = row_action.or(action);

    let controls = layout.controls;
    if at(ui, controls.music, |ui| {
        round_button_with_glyph(
            ui,
            Kind::Outline,
            music_icon(ctx.settings.sound),
            SIDE_D,
            SIDE_GLYPH,
            &mut state.shapes,
        )
    })
    .clicked()
    {
        action = Some(Action::ToggleSound);
    }
    if at(ui, controls.main, |ui| {
        round_button(ui, Kind::Filled, Icon::Play, MAIN_D, &mut state.shapes)
    })
    .clicked()
        || space_starts(ui)
    {
        action = Some(Action::Start);
    }
    // Stop does nothing in Focus · Ready: it is drawn, but inert.
    at(ui, controls.third, |ui| {
        round_button_with_glyph(
            ui,
            Kind::Disabled,
            third_icon(Phase::Focus),
            SIDE_D,
            SIDE_GLYPH,
            &mut state.shapes,
        )
    });

    action
}

/// Space starts the timer when no widget has keyboard focus. A focused text
/// field, or a focused button, takes the key itself.
fn space_starts(ui: &Ui) -> bool {
    ui.input(|input| input.key_pressed(Key::Space))
        && ui.memory(|memory| memory.focused().is_none())
}

fn show_running(
    ui: &mut Ui,
    body: Rect,
    ctx: &TimerCtx,
    state: &mut TimerUiState,
) -> Option<Action> {
    let snapshot = ctx.snapshot;
    let copy = running_copy(
        snapshot,
        &RunningInput {
            goal: ctx.settings.daily_goal,
            done_today: ctx.done_today,
            break_min: ctx.settings.break_min,
            task: ctx.task,
        },
    );
    let time_h = if copy.time_colour.is_some() {
        type_::DISPLAY.line_height
    } else {
        type_::HEADLINE.line_height
    };
    let layout = running_layout(body, copy.line.is_some(), time_h);
    let painter = ui.painter().clone();
    let controls = layout.controls;
    let mut action = None;

    at(ui, layout.chip, |ui| {
        ui.vertical_centered(|ui| {
            chip(ui, &copy.chip);
        });
    });
    mascot::paint(
        &painter,
        layout.mascot,
        copy.mood,
        Pose::REST,
        ctx.look,
        &mut state.mascot,
    );
    match copy.time_colour {
        Some(colour) => {
            countdown(
                ui,
                &clock(snapshot.remaining_secs),
                &type_::DISPLAY,
                colour,
                layout.time.center(),
            );
        }
        None => {
            painter.text(
                layout.time.center(),
                Align2::CENTER_CENTER,
                TIME_UP,
                type_::HEADLINE.font_id(),
                color::INK,
            );
        }
    }
    if let (Some(rect), Some(text)) = (layout.line, copy.line.as_deref()) {
        task_line(ui, rect, text, copy.dot, &mut state.shapes);
    }

    if at(ui, controls.music, |ui| {
        round_button_with_glyph(
            ui,
            Kind::Outline,
            music_icon(ctx.settings.sound),
            SIDE_D,
            SIDE_GLYPH,
            &mut state.shapes,
        )
    })
    .clicked()
    {
        action = Some(Action::ToggleSound);
    }

    let (main_icon, main_action) = main_control(snapshot);
    if at(ui, controls.main, |ui| {
        round_button_with_glyph(
            ui,
            Kind::Filled,
            main_icon,
            MAIN_D,
            MAIN_GLYPH,
            &mut state.shapes,
        )
    })
    .clicked()
    {
        action = Some(main_action);
    }

    let armed = is_armed(state.armed, snapshot.phase, ctx.now);
    match snapshot.phase {
        Phase::Focus => {
            let kind = if armed { Kind::Armed } else { Kind::Outline };
            let clicked = at(ui, controls.third, |ui| {
                round_button_with_glyph(
                    ui,
                    kind,
                    third_icon(snapshot.phase),
                    SIDE_D,
                    SIDE_GLYPH,
                    &mut state.shapes,
                )
            })
            .clicked();
            if clicked {
                let (next, stop) = stop_click(state.armed, snapshot.phase, ctx.now);
                state.armed = next;
                action = stop.or(action);
            }
            if armed {
                painter.text(
                    layout.caption.center(),
                    Align2::CENTER_CENTER,
                    STOP_CAPTION,
                    type_::CAPTION.font_id(),
                    color::TEXT_ACCENT,
                );
            }
        }
        Phase::Break => {
            let clicked = at(ui, controls.third, |ui| {
                round_button_with_glyph(
                    ui,
                    Kind::Outline,
                    third_icon(snapshot.phase),
                    SIDE_D,
                    SIDE_GLYPH,
                    &mut state.shapes,
                )
            })
            .clicked();
            if clicked {
                action = Some(Action::Skip);
            }
        }
    }

    action
}

/// The line under the time: the task dot and the title, or a break's line.
/// The dot and the title are centred as one group on `rect`.
fn task_line(ui: &mut Ui, rect: Rect, text: &str, dot: bool, shapes: &mut ShapeCache) {
    let px = ppp(ui);
    let painter = ui.painter().clone();
    let galley = painter.layout_no_wrap(text.to_owned(), type_::BODY.font_id(), color::TEXT_2);
    let lead = if dot { RUN_DOT + RUN_DOT_GAP } else { 0.0 };
    let left = rect.center().x - (lead + galley.size().x) / 2.0;
    if dot {
        let mesh = dot_fill(shapes, "timer.line.dot", RUN_DOT, px, color::ACCENT);
        let centre = Pos2::new(left + RUN_DOT / 2.0, rect.center().y);
        paint_mesh(&painter, &mesh, centre, 1.0);
    }
    let top_left = Pos2::new(left + lead, rect.center().y - galley.size().y / 2.0);
    painter.galley(top_left, galley, color::TEXT_2);
}

/// The dial: the tomato timer art, drawn at the box's pixel grid so it is not
/// blurred, with the focus length in white over its body (screen 1).
fn paint_dial(ui: &mut Ui, dial: Rect, focus_min: u32, texture: &mut DialTexture) {
    let ppp = ppp(ui);
    let rect = snap_to_pixels(dial, ppp);
    let px = [
        (rect.width() * ppp).round() as u32,
        (rect.height() * ppp).round() as u32,
    ];
    // The art is 174 / 280 points per SVG unit, so the scale follows the box.
    let handle = texture.get(ui.ctx(), px, ppp * DIAL_W / art::DIAL_VIEW_W);
    let painter = ui.painter();
    painter.image(
        handle.id(),
        rect,
        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
        Color32::WHITE,
    );
    painter.text(
        Pos2::new(dial.center().x, dial.top() + DIAL_TEXT_TOP + DIAL_TEXT_DROP),
        Align2::CENTER_TOP,
        format!("{focus_min} min"),
        type_::DIAL.font_id(),
        color::ON_ACCENT,
    );
}

/// `rect` with each edge moved to the nearest physical pixel, so an image drawn
/// into it maps one texel to one pixel.
fn snap_to_pixels(rect: Rect, ppp: f32) -> Rect {
    let snap = |v: f32| (v * ppp).round() / ppp;
    Rect::from_min_max(
        Pos2::new(snap(rect.left()), snap(rect.top())),
        Pos2::new(snap(rect.right()), snap(rect.bottom())),
    )
}

/// "See all": a Caption link in `TEXT_ACCENT`, right-aligned. True when clicked.
fn see_all_link(ui: &mut Ui, rect: Rect) -> bool {
    let response = ui.interact(rect, ui.make_persistent_id("timer-see-all"), Sense::click());
    point_cursor(ui, &response);
    let galley = ui.painter().layout_no_wrap(
        SEE_ALL.to_owned(),
        type_::CAPTION.font_id(),
        color::TEXT_ACCENT,
    );
    let pos = Pos2::new(
        rect.right() - galley.size().x,
        rect.center().y - galley.size().y / 2.0,
    );
    ui.painter().galley(pos, galley, color::TEXT_ACCENT);
    focus_ring(ui, &response, rect, radius::S);
    response.clicked()
}

/// The empty card (screen 15): a tomato, "No tasks yet" and a caption, centred
/// in `region`.
fn empty_state(ui: &mut Ui, region: Rect) {
    let painter = ui.painter().clone();
    let title = painter.layout_no_wrap(
        EMPTY_TITLE.to_owned(),
        type_::SUBTITLE.font_id(),
        color::INK,
    );
    let mut job = LayoutJob::simple(
        EMPTY_CAPTION.to_owned(),
        type_::CAPTION.font_id(),
        color::TEXT_2,
        region.width() - 2.0 * CARD_PAD_X,
    );
    job.halign = Align::Center;
    let caption = painter.layout_job(job);

    // Top-down from the tabs, as on screen 15; a short card moves it up so it
    // never runs past the card's bottom edge.
    let top = (region.top() + EMPTY_PAD_TOP)
        .min(region.bottom() - empty_block_height())
        .max(region.top());
    let icon_rect = Rect::from_min_size(
        Pos2::new(region.center().x - EMPTY_ICON / 2.0, top),
        Vec2::splat(EMPTY_ICON),
    );
    // The tint replaces the leaves (currentColor) and keeps the Primary body.
    icons::paint(ui, Icon::Tomato, EMPTY_ICON, color::ICON, icon_rect);

    let title_top = top + EMPTY_ICON + EMPTY_GAP;
    let title_pos = Pos2::new(region.center().x - title.size().x / 2.0, title_top);
    painter.galley(title_pos, title.clone(), color::INK);
    // A centred galley is laid out around its origin, not its top-left corner,
    // so the caption is anchored at the centre line.
    let caption_pos = Pos2::new(
        region.center().x,
        title_top + type_::SUBTITLE.line_height + TITLE_GAP,
    );
    painter.galley(caption_pos, caption, color::TEXT_2);
}

/// The card's rows, scrolling inside `rect`. Dot clicks, row clicks and Delete
/// become `TaskChange`s for `ui.rs`. Edit opens the Tasks screen for that task
/// (K2), so it is returned as the action.
fn task_list(
    ui: &mut Ui,
    rect: Rect,
    rows: Vec<CardRow>,
    state: &mut TimerUiState,
) -> Option<Action> {
    let mut action = None;
    let mut hovered = None;
    at(ui, rect, |ui| {
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                // `ROW_GAP` is the only space between rows (screen 1: 4 px).
                ui.spacing_mut().item_spacing.y = 0.0;
                for (index, row) in rows.into_iter().enumerate() {
                    if index > 0 {
                        ui.add_space(ROW_GAP);
                    }
                    let mut view = row.view;
                    let out = task_row(ui, &mut view, row.state, &mut state.shapes);
                    if ui.rect_contains_pointer(out.response.rect) {
                        hovered = Some(row.id);
                    }
                    match out.action {
                        Some(TaskAction::Complete) => {
                            state.changes.push(TaskChange::Complete(row.id));
                        }
                        Some(TaskAction::Select) => {
                            state.changes.push(TaskChange::Select(row.id));
                        }
                        Some(TaskAction::Delete) => {
                            state.changes.push(TaskChange::Delete(row.id));
                        }
                        Some(TaskAction::Edit) => {
                            action = Some(Action::Go(Screen::Tasks {
                                tab: TaskTab::ToDo,
                                editing: Some(row.id),
                            }));
                        }
                        // Only the editing field produces these.
                        Some(TaskAction::Submit | TaskAction::Cancel) | None => {}
                    }
                }
            });
    });
    #[cfg(debug_assertions)]
    let hovered = hovered.or(state.pinned_hover);
    state.hovered = hovered;
    action
}

fn tab_index(tab: TaskTab) -> usize {
    match tab {
        TaskTab::ToDo => 0,
        TaskTab::Completed => 1,
    }
}

fn tab_at(index: usize) -> TaskTab {
    if index == 0 {
        TaskTab::ToDo
    } else {
        TaskTab::Completed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::size::TOP_BAR_H;
    use crate::widgets::test_support::{self, click_events, key_events};
    use eframe::egui::{self};

    const WIDTH: f32 = 483.0;

    /// The body below the top bar, for a window `height` tall.
    fn body(height: f32) -> Rect {
        Rect::from_min_max(Pos2::new(0.0, TOP_BAR_H), Pos2::new(WIDTH, height))
    }

    fn snapshot(phase: Phase, status: Status) -> Snapshot {
        Snapshot {
            phase,
            status,
            remaining_secs: 25 * 60,
            total_secs: 25 * 60,
            warn: false,
        }
    }

    fn home() -> Snapshot {
        snapshot(Phase::Focus, Status::Ready)
    }

    /// One frame of the screen at `height`. `time` drives egui's animations;
    /// `now` is the screen's clock.
    fn run(
        ctx: &egui::Context,
        height: f32,
        snap: &Snapshot,
        now: Instant,
        state: &mut TimerUiState,
        time: f64,
        events: Vec<egui::Event>,
    ) -> Option<Action> {
        run_with(
            ctx,
            height,
            snap,
            now,
            state,
            time,
            events,
            &TaskList::default(),
        )
    }

    /// `run` with a task list. The changes the card asks for are left in
    /// `state.changes`; `ui.rs` applies them.
    #[allow(clippy::too_many_arguments)]
    fn run_with(
        ctx: &egui::Context,
        height: f32,
        snap: &Snapshot,
        now: Instant,
        state: &mut TimerUiState,
        time: f64,
        events: Vec<egui::Event>,
        list: &TaskList,
    ) -> Option<Action> {
        let settings = Settings::default();
        let mut action = None;
        test_support::frame(ctx, Vec2::new(WIDTH, height), time, events, |ui| {
            let ctx = TimerCtx {
                snapshot: snap,
                settings: &settings,
                look: Look::Frost,
                now,
                done_today: 0,
                task: Some(TASK),
                tasks: list,
                today: today(),
                current_task: None,
            };
            action = show(ui, body(height), &ctx, state);
        });
        action
    }

    fn today() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, 2).unwrap()
    }

    /// A list of open tasks for today, with their pomodoros, in order.
    fn list_of(rows: &[(&str, u32)]) -> TaskList {
        let mut list = TaskList::default();
        for (title, pomodoros) in rows {
            let id = list.add(title, today()).unwrap();
            for _ in 0..*pomodoros {
                list.add_pomodoro(id).unwrap();
            }
        }
        list
    }

    /// Twenty empty frames with `list`, so the card settles.
    fn settle_with(ctx: &egui::Context, state: &mut TimerUiState, list: &TaskList) {
        for step in 0..20 {
            run_with(
                ctx,
                640.0,
                &home(),
                Instant::now(),
                state,
                f64::from(step) * 0.1,
                Vec::new(),
                list,
            );
        }
    }

    /// A row of the card: the rectangle a row of one line takes at 640 px.
    fn row_rect(index: usize) -> Rect {
        let list = home_layout(body(640.0), CardBody::List(0.0)).list.unwrap();
        let top = list.top() + index as f32 * (ROW_HEIGHT + ROW_GAP);
        Rect::from_min_size(Pos2::new(list.left(), top), Vec2::new(ROW_W, ROW_HEIGHT))
    }

    /// One line of title: the height of a row that does not show its actions.
    const ROW_HEIGHT: f32 = 46.0;

    const TASK: &str = "Write the tests";

    /// The running layout's third button (Stop or Skip) with a task line, at `height`.
    fn running_third(height: f32) -> Rect {
        running_layout(body(height), true, type_::DISPLAY.line_height)
            .controls
            .third
    }

    /// Twenty empty frames, so the layout and fades settle.
    fn settled(
        ctx: &egui::Context,
        height: f32,
        snap: &Snapshot,
        now: Instant,
        state: &mut TimerUiState,
    ) {
        for step in 0..20 {
            run(
                ctx,
                height,
                snap,
                now,
                state,
                f64::from(step) * 0.1,
                Vec::new(),
            );
        }
    }

    fn overlaps(a: Rect, b: Rect) -> bool {
        a.intersect(b).width() > 0.0 && a.intersect(b).height() > 0.0
    }

    #[test]
    fn dial_box_snaps_to_the_physical_pixel_grid() {
        // At 1.5x the dial's left edge (242.5 pt) falls between pixels. Snapped,
        // every edge is on a whole physical pixel and the box is 261 × 198 px.
        let dial = Rect::from_min_size(Pos2::new(242.5, 56.0), Vec2::new(DIAL_W, DIAL_H));
        let snapped = snap_to_pixels(dial, 1.5);
        for v in [
            snapped.left(),
            snapped.top(),
            snapped.right(),
            snapped.bottom(),
        ] {
            let px = v * 1.5;
            assert!((px - px.round()).abs() < 1e-3, "{v} pt is off the grid");
        }
        let size = snapped.size() * 1.5;
        assert!((size.x - 261.0).abs() < 1e-3 && (size.y - 198.0).abs() < 1e-3);
        assert!((dial.center().x - snapped.center().x).abs() <= 1.0);
    }

    #[test]
    fn home_layout_parts_do_not_overlap_and_stay_inside_at_640_and_520() {
        for height in [640.0, 520.0] {
            let body = body(height);
            let window = Rect::from_min_max(Pos2::ZERO, Pos2::new(WIDTH, height));
            let l = home_layout(body, CardBody::Empty);
            let parts = [
                ("mascot", l.mascot),
                ("dial", l.dial),
                ("input", l.input),
                ("card", l.card),
                ("music", l.controls.music),
                ("start", l.controls.main),
                ("stop", l.controls.third),
            ];
            for (name, rect) in parts {
                assert!(
                    window.contains_rect(rect),
                    "{name} at {height} leaves the window: {rect:?}"
                );
            }
            // The column parts, the mascot and the card's contents never overlap.
            let column = [
                l.dial,
                l.input,
                l.card,
                l.controls.music,
                l.controls.main,
                l.controls.third,
            ];
            for (i, a) in column.iter().enumerate() {
                for b in &column[i + 1..] {
                    assert!(!overlaps(*a, *b), "{a:?} overlaps {b:?} at {height}");
                }
            }
            assert!(
                !overlaps(l.mascot, l.input),
                "the mascot stays left of the column"
            );
            assert!(l.card.contains_rect(l.tabs) && l.card.contains_rect(l.see_all));
            assert!(l.card.contains_rect(l.empty), "empty state inside the card");
        }
    }

    #[test]
    fn home_layout_matches_screen_1_at_640() {
        let l = home_layout(body(640.0), CardBody::Empty);
        assert_eq!(l.dial.size(), Vec2::new(174.0, 132.0));
        assert_eq!(l.dial.left(), 242.5, "the dial is centred on the column");
        assert_eq!(l.input.left(), 200.0);
        assert_eq!(l.input.width(), 259.0);
        assert_eq!(l.card.left(), 200.0);
        assert_eq!(l.card.width(), 259.0);
        assert_eq!(l.controls.main.size(), Vec2::splat(64.0));
        assert_eq!(l.controls.music.size(), Vec2::splat(44.0));
        assert_eq!(
            l.card.height(),
            228.0,
            "the card hugs its content (screen 15)"
        );
        assert_eq!(l.card.bottom(), 480.0);
        assert_eq!(
            l.controls.main.center().y,
            524.0,
            "controls centre: 12 px under the card, on screen 15"
        );
        assert_eq!(
            l.controls.third.left() - l.controls.main.right(),
            28.0,
            "28 px between main and third"
        );
    }

    #[test]
    fn home_card_shrinks_first_at_520() {
        let short = home_layout(body(520.0), CardBody::Empty);
        let tall = home_layout(body(640.0), CardBody::Empty);
        assert_eq!(short.dial, tall.dial, "the dial does not move");
        assert_eq!(short.input, tall.input, "the input does not move");
        assert_eq!(
            short.card.height(),
            162.0,
            "228 at 640; the card gives up the 66 px the pinned controls need"
        );
        assert_eq!(
            short.controls.main.center().y,
            458.0,
            "pinned: the main button's bottom edge is 30 px above 520"
        );
    }

    #[test]
    fn home_card_height_follows_the_content() {
        // Tabs, the two pads and the empty state; nothing else.
        let l = home_layout(body(640.0), CardBody::Empty);
        let content = CARD_PAD_TOP
            + tabs::row_height(&type_::CAPTION)
            + EMPTY_PAD_TOP
            + empty_block_height()
            + EMPTY_PAD_BOTTOM;
        assert_eq!(l.card.height(), content);
    }

    /// The input's centre, from the Home layout at 640 px.
    fn input_centre() -> Pos2 {
        home_layout(body(640.0), CardBody::Empty).input.center()
    }

    #[test]
    fn enter_adds_the_typed_title_and_keeps_focus() {
        let ctx = test_support::ctx();
        let mut state = TimerUiState::default();
        let list = TaskList::default();
        settle_with(&ctx, &mut state, &list);

        let click = click_events(input_centre());
        run_with(
            &ctx,
            640.0,
            &home(),
            Instant::now(),
            &mut state,
            3.0,
            click,
            &list,
        );
        let typed = vec![egui::Event::Text("Plan the week".into())];
        run_with(
            &ctx,
            640.0,
            &home(),
            Instant::now(),
            &mut state,
            3.1,
            typed,
            &list,
        );
        let enter = key_events(Key::Enter);
        run_with(
            &ctx,
            640.0,
            &home(),
            Instant::now(),
            &mut state,
            3.2,
            enter,
            &list,
        );

        assert_eq!(state.changes, vec![TaskChange::Add("Plan the week".into())]);
        assert_eq!(state.draft, "", "the draft clears after adding");

        // Focus is kept: the next text goes into the field.
        let next = vec![egui::Event::Text("Next".into())];
        run_with(
            &ctx,
            640.0,
            &home(),
            Instant::now(),
            &mut state,
            3.3,
            next,
            &list,
        );
        assert_eq!(state.draft, "Next");
    }

    #[test]
    fn enter_on_a_blank_draft_adds_nothing() {
        let ctx = test_support::ctx();
        let mut state = TimerUiState::default();
        let list = TaskList::default();
        settle_with(&ctx, &mut state, &list);

        run_with(
            &ctx,
            640.0,
            &home(),
            Instant::now(),
            &mut state,
            3.0,
            click_events(input_centre()),
            &list,
        );
        let blank = vec![egui::Event::Text("   ".into())];
        run_with(
            &ctx,
            640.0,
            &home(),
            Instant::now(),
            &mut state,
            3.1,
            blank,
            &list,
        );
        run_with(
            &ctx,
            640.0,
            &home(),
            Instant::now(),
            &mut state,
            3.2,
            key_events(Key::Enter),
            &list,
        );

        assert!(state.changes.is_empty(), "a blank title is not a task");
    }

    #[test]
    fn escape_clears_the_draft_and_releases_focus() {
        let ctx = test_support::ctx();
        let mut state = TimerUiState::default();
        let list = TaskList::default();
        settle_with(&ctx, &mut state, &list);

        run_with(
            &ctx,
            640.0,
            &home(),
            Instant::now(),
            &mut state,
            3.0,
            click_events(input_centre()),
            &list,
        );
        let text = vec![egui::Event::Text("half a thought".into())];
        run_with(
            &ctx,
            640.0,
            &home(),
            Instant::now(),
            &mut state,
            3.1,
            text,
            &list,
        );
        run_with(
            &ctx,
            640.0,
            &home(),
            Instant::now(),
            &mut state,
            3.2,
            key_events(Key::Escape),
            &list,
        );
        assert_eq!(state.draft, "", "Esc clears the text");

        let later = vec![egui::Event::Text("x".into())];
        run_with(
            &ctx,
            640.0,
            &home(),
            Instant::now(),
            &mut state,
            3.3,
            later,
            &list,
        );
        assert_eq!(state.draft, "", "the field has lost focus");
        assert!(state.changes.is_empty());
    }

    #[test]
    fn clicking_a_row_asks_to_select_it() {
        let ctx = test_support::ctx();
        let mut state = TimerUiState::default();
        let list = list_of(&[("Write the report", 2), ("Review notes", 1)]);
        settle_with(&ctx, &mut state, &list);

        let second = list.open_today(today())[1].id;
        let on_title = Pos2::new(row_rect(1).left() + 60.0, row_rect(1).center().y);
        run_with(
            &ctx,
            640.0,
            &home(),
            Instant::now(),
            &mut state,
            3.0,
            click_events(on_title),
            &list,
        );
        assert_eq!(state.changes, vec![TaskChange::Select(second)]);
    }

    #[test]
    fn the_dot_asks_to_complete_and_delete_asks_to_delete() {
        let ctx = test_support::ctx();
        let mut state = TimerUiState::default();
        let list = list_of(&[("Write the report", 2), ("Review notes", 1)]);
        settle_with(&ctx, &mut state, &list);
        let first = list.open_today(today())[0].id;

        let dot = task_row::layout(row_rect(0), RowState::Normal).dot.center();
        run_with(
            &ctx,
            640.0,
            &home(),
            Instant::now(),
            &mut state,
            3.0,
            click_events(dot),
            &list,
        );
        assert_eq!(state.changes, vec![TaskChange::Complete(first)]);

        // Hover the row, then press its Delete.
        state.changes.clear();
        let hover = vec![egui::Event::PointerMoved(row_rect(0).center())];
        run_with(
            &ctx,
            640.0,
            &home(),
            Instant::now(),
            &mut state,
            3.1,
            hover,
            &list,
        );
        let delete = task_row::layout(row_rect(0), RowState::Hover)
            .delete
            .center();
        run_with(
            &ctx,
            640.0,
            &home(),
            Instant::now(),
            &mut state,
            3.2,
            click_events(delete),
            &list,
        );
        assert_eq!(state.changes, vec![TaskChange::Delete(first)]);
    }

    #[test]
    fn edit_opens_the_tasks_screen_for_that_task() {
        let ctx = test_support::ctx();
        let mut state = TimerUiState::default();
        let list = list_of(&[("Write the report", 2)]);
        settle_with(&ctx, &mut state, &list);
        let id = list.open_today(today())[0].id;

        let hover = vec![egui::Event::PointerMoved(row_rect(0).center())];
        run_with(
            &ctx,
            640.0,
            &home(),
            Instant::now(),
            &mut state,
            3.0,
            hover,
            &list,
        );
        let edit = task_row::layout(row_rect(0), RowState::Hover)
            .edit
            .expect("edit is shown on hover")
            .center();
        let action = run_with(
            &ctx,
            640.0,
            &home(),
            Instant::now(),
            &mut state,
            3.1,
            click_events(edit),
            &list,
        );
        assert_eq!(
            action,
            Some(Action::Go(Screen::Tasks {
                tab: TaskTab::ToDo,
                editing: Some(id),
            }))
        );
    }

    #[test]
    fn card_rows_read_today_and_mark_the_current_task() {
        let mut list = list_of(&[("Slice", 0), ("Design", 1), ("Settings", 2)]);
        let ids: Vec<u64> = list.open_today(today()).iter().map(|t| t.id).collect();
        let rows = card_rows(&list, today(), Some(ids[1]), TaskTab::ToDo, None);
        let meta: Vec<&str> = rows.iter().map(|r| r.view.meta.as_str()).collect();
        assert_eq!(
            meta,
            vec![
                "No pomodoros yet",
                "Today · 1 pomodoro",
                "Today · 2 pomodoros"
            ]
        );
        let current: Vec<bool> = rows.iter().map(|r| r.view.current).collect();
        assert_eq!(current, vec![false, true, false]);

        // Completing a task moves it to the Completed tab.
        let now = chrono::Local::now();
        list.complete(ids[0], now).unwrap();
        let open = card_rows(&list, today(), None, TaskTab::ToDo, None);
        assert_eq!(open.len(), 2, "the done task leaves To-do");
        let done = card_rows(&list, today(), None, TaskTab::Completed, None);
        assert_eq!(done.len(), 1);
        assert_eq!(done[0].id, ids[0]);
        assert_eq!(done[0].state, RowState::Done);
        assert!(
            done[0].view.meta.starts_with("Done "),
            "{}",
            done[0].view.meta
        );
        assert!(done[0].view.meta.ends_with("No pomodoros yet"));
    }

    #[test]
    fn card_is_empty_with_no_open_tasks_today() {
        let list = TaskList::default();
        assert!(card_rows(&list, today(), None, TaskTab::ToDo, None).is_empty());
        assert!(card_rows(&list, today(), None, TaskTab::Completed, None).is_empty());
    }

    #[test]
    fn start_click_emits_start() {
        let ctx = test_support::ctx();
        let mut state = TimerUiState::default();
        let snap = home();
        let now = Instant::now();
        settled(&ctx, 640.0, &snap, now, &mut state);

        let main = home_layout(body(640.0), CardBody::Empty)
            .controls
            .main
            .center();
        let action = run(&ctx, 640.0, &snap, now, &mut state, 3.0, click_events(main));
        assert_eq!(action, Some(Action::Start));
    }

    #[test]
    fn space_starts_when_no_field_has_focus() {
        let ctx = test_support::ctx();
        let mut state = TimerUiState::default();
        let snap = home();
        let now = Instant::now();
        settled(&ctx, 640.0, &snap, now, &mut state);

        let action = run(
            &ctx,
            640.0,
            &snap,
            now,
            &mut state,
            3.0,
            key_events(egui::Key::Space),
        );
        assert_eq!(action, Some(Action::Start));
    }

    #[test]
    fn space_is_ignored_while_the_input_has_focus() {
        let ctx = test_support::ctx();
        let mut state = TimerUiState::default();
        let snap = home();
        let now = Instant::now();
        settled(&ctx, 640.0, &snap, now, &mut state);

        let input = home_layout(body(640.0), CardBody::Empty).input.center();
        let focus = run(
            &ctx,
            640.0,
            &snap,
            now,
            &mut state,
            3.0,
            click_events(input),
        );
        assert_eq!(focus, None, "clicking the field starts nothing");

        // Space types into the field; it does not start the timer.
        let typed = vec![
            egui::Event::Text(" ".to_owned()),
            egui::Event::Key {
                key: egui::Key::Space,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::default(),
            },
        ];
        let action = run(&ctx, 640.0, &snap, now, &mut state, 3.1, typed);
        assert_eq!(action, None, "Space in the field does not start");
        assert_eq!(state.draft, " ", "the space went into the field");
    }

    #[test]
    fn music_click_asks_to_toggle_the_sound() {
        let ctx = test_support::ctx();
        let mut state = TimerUiState::default();
        let snap = home();
        let now = Instant::now();
        settled(&ctx, 640.0, &snap, now, &mut state);

        let music = home_layout(body(640.0), CardBody::Empty)
            .controls
            .music
            .center();
        let action = run(
            &ctx,
            640.0,
            &snap,
            now,
            &mut state,
            3.0,
            click_events(music),
        );
        assert_eq!(action, Some(Action::ToggleSound));
    }

    #[test]
    fn music_icon_is_muted_when_sound_is_off() {
        assert_eq!(music_icon(true), Icon::Music);
        assert_eq!(music_icon(false), Icon::MusicMuted);
    }

    #[test]
    fn stop_click_in_focus_ready_does_nothing() {
        let ctx = test_support::ctx();
        let mut state = TimerUiState::default();
        let snap = home();
        let now = Instant::now();
        settled(&ctx, 640.0, &snap, now, &mut state);

        let stop = home_layout(body(640.0), CardBody::Empty)
            .controls
            .third
            .center();
        for (step, time) in [3.0, 3.2, 3.4].into_iter().enumerate() {
            let action = run(
                &ctx,
                640.0,
                &snap,
                now,
                &mut state,
                time,
                click_events(stop),
            );
            assert_eq!(action, None, "click {step} on the disabled Stop");
        }
        assert_eq!(state.armed, None, "a disabled Stop never arms");
    }

    #[test]
    fn stop_in_focus_takes_two_clicks_on_the_screen() {
        let ctx = test_support::ctx();
        let mut state = TimerUiState::default();
        let snap = snapshot(Phase::Focus, Status::Running);
        let t0 = Instant::now();
        settled(&ctx, 640.0, &snap, t0, &mut state);

        let stop = running_third(640.0).center();
        let first = run(&ctx, 640.0, &snap, t0, &mut state, 3.0, click_events(stop));
        assert_eq!(first, None, "the first click arms");

        let second = run(
            &ctx,
            640.0,
            &snap,
            t0 + Duration::from_millis(500),
            &mut state,
            3.1,
            click_events(stop),
        );
        assert_eq!(
            second,
            Some(Action::Stop),
            "a second click within 2 s stops"
        );
    }

    #[test]
    fn skip_in_break_is_one_click() {
        let ctx = test_support::ctx();
        let mut state = TimerUiState::default();
        let snap = snapshot(Phase::Break, Status::Running);
        let now = Instant::now();
        settled(&ctx, 640.0, &snap, now, &mut state);

        let skip = running_third(640.0).center();
        let action = run(&ctx, 640.0, &snap, now, &mut state, 3.0, click_events(skip));
        assert_eq!(action, Some(Action::Skip));
    }

    #[test]
    fn stop_arms_then_stops_on_a_second_click_within_two_seconds() {
        let t0 = Instant::now();
        let (armed, first) = stop_click(None, Phase::Focus, t0);
        assert_eq!(first, None);
        assert!(is_armed(
            armed,
            Phase::Focus,
            t0 + Duration::from_millis(1900)
        ));

        let (armed, second) = stop_click(armed, Phase::Focus, t0 + Duration::from_millis(1900));
        assert_eq!(second, Some(Action::Stop));
        assert_eq!(armed, None);
    }

    #[test]
    fn armed_stop_expires_after_two_seconds() {
        let t0 = Instant::now();
        let (armed, _) = stop_click(None, Phase::Focus, t0);
        assert!(!is_armed(armed, Phase::Focus, t0 + Duration::from_secs(2)));

        let (armed, action) = stop_click(armed, Phase::Focus, t0 + Duration::from_secs(3));
        assert_eq!(action, None, "a click after the window arms again");
        assert!(armed.is_some());
    }

    #[test]
    fn phase_change_clears_the_armed_stop() {
        let t0 = Instant::now();
        let (armed, _) = stop_click(None, Phase::Focus, t0);
        assert!(!is_armed(
            armed,
            Phase::Break,
            t0 + Duration::from_millis(500)
        ));
    }

    #[test]
    fn only_focus_ready_is_the_home_layout() {
        assert!(is_home(&home()));
        assert!(!is_home(&snapshot(Phase::Break, Status::Ready)));
        assert!(!is_home(&snapshot(Phase::Focus, Status::Running)));
        assert!(!is_home(&snapshot(Phase::Focus, Status::Paused)));
    }

    #[test]
    fn running_controls_follow_context_section_2() {
        let rows = [
            (
                Phase::Focus,
                Status::Running,
                Icon::Pause,
                Action::Pause,
                Icon::Close,
            ),
            (
                Phase::Focus,
                Status::Paused,
                Icon::Play,
                Action::Resume,
                Icon::Close,
            ),
            (
                Phase::Break,
                Status::Ready,
                Icon::Play,
                Action::Start,
                Icon::Skip,
            ),
            (
                Phase::Break,
                Status::Running,
                Icon::Pause,
                Action::Pause,
                Icon::Skip,
            ),
            (
                Phase::Break,
                Status::Paused,
                Icon::Play,
                Action::Resume,
                Icon::Skip,
            ),
        ];
        for (phase, status, icon, action, third) in rows {
            let snap = snapshot(phase, status);
            assert_eq!(main_control(&snap), (icon, action), "{phase:?} {status:?}");
            assert_eq!(third_icon(phase), third, "third control in {phase:?}");
        }
    }

    #[test]
    fn clock_is_mm_ss() {
        assert_eq!(clock(25 * 60), "25:00");
        assert_eq!(clock(59), "00:59");
        assert_eq!(clock(0), "00:00");
    }

    fn snap(phase: Phase, status: Status, warn: bool) -> Snapshot {
        Snapshot {
            warn,
            ..snapshot(phase, status)
        }
    }

    /// (chip, mood, time colour, line, main, third) of one running state.
    type Row = (
        &'static str,
        Mood,
        Option<Color32>,
        Option<&'static str>,
        Action,
        Action,
    );

    #[test]
    fn running_copy_follows_the_t2_table() {
        let stretch = Some("Stretch, drink some water");
        let cases: Vec<(Snapshot, Option<&str>, u32, Row)> = vec![
            (
                snap(Phase::Focus, Status::Running, false),
                Some(TASK),
                0,
                (
                    "Focus · 1 of 4",
                    Mood::Calm,
                    Some(color::INK),
                    Some(TASK),
                    Action::Pause,
                    Action::Stop,
                ),
            ),
            (
                snap(Phase::Focus, Status::Running, true),
                Some(TASK),
                0,
                (
                    "Focus · last minute",
                    Mood::Worried,
                    Some(color::INK),
                    Some(TASK),
                    Action::Pause,
                    Action::Stop,
                ),
            ),
            (
                snap(Phase::Focus, Status::Paused, false),
                Some(TASK),
                0,
                (
                    "Paused",
                    Mood::Question,
                    Some(color::INK),
                    Some(TASK),
                    Action::Resume,
                    Action::Stop,
                ),
            ),
            (
                snap(Phase::Break, Status::Ready, false),
                Some(TASK),
                0,
                (
                    "Focus done",
                    Mood::TimeUp,
                    None,
                    Some("Take a 5 min break"),
                    Action::Start,
                    Action::Skip,
                ),
            ),
            (
                snap(Phase::Break, Status::Running, false),
                None,
                0,
                (
                    "Short break · 5 min",
                    Mood::Rest,
                    Some(color::INK),
                    stretch,
                    Action::Pause,
                    Action::Skip,
                ),
            ),
            (
                snap(Phase::Break, Status::Paused, false),
                None,
                0,
                (
                    "Break paused",
                    Mood::Rest,
                    Some(color::TEXT_3),
                    stretch,
                    Action::Resume,
                    Action::Skip,
                ),
            ),
        ];
        for (snap, task, done, expected) in cases {
            let input = RunningInput {
                goal: 4,
                done_today: done,
                break_min: 5,
                task,
            };
            let copy = running_copy(&snap, &input);
            let got = (
                copy.chip.as_str(),
                copy.mood,
                copy.time_colour,
                copy.line.as_deref(),
                copy.main,
                copy.third,
            );
            assert_eq!(got, expected, "{snap:?}, task {task:?}, {done} done today");
        }
    }

    #[test]
    fn focus_line_is_hidden_without_a_task_and_break_line_is_not() {
        let focus = snap(Phase::Focus, Status::Running, false);
        let copy = running_copy(
            &focus,
            &RunningInput {
                goal: 4,
                done_today: 0,
                break_min: 5,
                task: None,
            },
        );
        assert_eq!(copy.line, None, "no task, no line");

        let brk = snap(Phase::Break, Status::Running, false);
        let copy = running_copy(
            &brk,
            &RunningInput {
                goal: 4,
                done_today: 0,
                break_min: 5,
                task: None,
            },
        );
        assert_eq!(copy.line.as_deref(), Some("Stretch, drink some water"));
        assert!(!copy.dot, "break lines have no task dot");
    }

    #[test]
    fn focus_chip_counts_today_and_reads_today_past_the_goal() {
        assert_eq!(focus_chip(0, 4), "Focus · 1 of 4", "the first block");
        assert_eq!(focus_chip(3, 4), "Focus · 4 of 4", "the goal's block");
        assert_eq!(focus_chip(4, 4), "Focus · 5 today", "past the goal");
        assert_eq!(focus_chip(0, 1), "Focus · 1 of 1");
        assert_eq!(focus_chip(1, 1), "Focus · 2 today");
    }

    #[test]
    fn running_layout_matches_the_design_frames_at_640() {
        let l = running_layout(body(640.0), true, type_::DISPLAY.line_height);
        assert_eq!(l.chip.top(), 76.0, "chip 76–99 on screens 2–6");
        assert_eq!(l.chip.height(), 24.0);
        assert!(
            (l.mascot.top() - 112.0).abs() < 0.5,
            "mascot box 12 px under the chip"
        );
        assert_eq!(l.mascot.width(), 260.0);
        assert!(
            (l.time.center().y - 423.0).abs() < 1.0,
            "time glyphs 411–434"
        );
        let line = l.line.expect("a focus line");
        assert!((line.center().y - 462.0).abs() < 1.0, "line glyphs 457–468");
        assert!((l.controls.main.top() - 491.0).abs() < 0.5, "main 491–554");
        assert_eq!(l.controls.main.size(), Vec2::splat(64.0));
        assert!(
            (l.caption.top() - 567.0).abs() < 1.0,
            "caption under the controls"
        );

        // "Time up!" is 28 px tall, not 36, so the controls come up 8 px (screen 5).
        let up = running_layout(body(640.0), true, type_::HEADLINE.line_height);
        assert!((l.controls.main.top() - up.controls.main.top() - 8.0).abs() < 0.5);
    }

    #[test]
    fn running_layout_parts_do_not_overlap_and_stay_inside_at_640_and_520() {
        let cases = [
            (true, type_::DISPLAY.line_height),
            (true, type_::HEADLINE.line_height),
            (false, type_::DISPLAY.line_height),
        ];
        for height in [640.0, 520.0] {
            let window = Rect::from_min_max(Pos2::ZERO, Pos2::new(WIDTH, height));
            for (has_line, time_h) in cases {
                let l = running_layout(body(height), has_line, time_h);
                let mut parts = vec![
                    ("chip", l.chip),
                    ("mascot", l.mascot),
                    ("time", l.time),
                    ("music", l.controls.music),
                    ("main", l.controls.main),
                    ("third", l.controls.third),
                    ("caption", l.caption),
                ];
                if let Some(line) = l.line {
                    parts.push(("line", line));
                }
                for (name, rect) in &parts {
                    assert!(
                        window.contains_rect(*rect),
                        "{name} leaves the {height} px window: {rect:?}"
                    );
                }
                for (i, (a, ra)) in parts.iter().enumerate() {
                    for (b, rb) in &parts[i + 1..] {
                        assert!(
                            !overlaps(*ra, *rb),
                            "{a} overlaps {b} at {height} (line {has_line}): {ra:?} {rb:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn without_a_line_the_column_stays_centred() {
        let centre = |l: RunningLayout| (l.chip.top() + l.controls.main.bottom()) / 2.0;
        let with = running_layout(body(640.0), true, type_::DISPLAY.line_height);
        let without = running_layout(body(640.0), false, type_::DISPLAY.line_height);
        assert!((centre(with) - centre(without)).abs() < 0.01);
        assert_eq!(without.line, None);
        assert!(without.chip.top() > with.chip.top());
    }
}
