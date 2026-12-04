//! What the window shows and what a click means.
//!
//! Window mode draws the window body, the top bar and the current screen.
//! Pill mode is drawn by `pill.rs`.

pub(crate) mod art;
pub(crate) mod backdrop;
pub(crate) mod brush;
#[cfg(debug_assertions)]
pub(crate) mod debug_state;
pub(crate) mod fonts;
#[allow(dead_code)]
pub(crate) mod glass;
#[allow(dead_code)]
pub(crate) mod icons;
pub(crate) mod mascot;
pub(crate) mod motion;
pub(crate) mod pill;
pub(crate) mod screens;
#[allow(dead_code)]
pub(crate) mod theme;
#[allow(dead_code)]
pub(crate) mod widgets;
pub(crate) mod window_icon;

#[cfg(test)]
mod a11y_tests;

use std::time::{Duration, Instant};

use chrono::{DateTime, Local, NaiveDate};
use eframe::egui::{self, Key, Pos2, Rect, Vec2};

use crate::brush::ShapeCache;
use crate::engine::Snapshot;
use crate::glass::{GlassCache, Look};
use crate::history::{self, History};
use crate::screens::settings::SettingChange;
use crate::screens::timer::{self, TimerCtx};
use crate::screens::top_bar;
use crate::settings::{Mode, Settings};
use crate::tasks::{self, TaskError, TaskList};
use crate::theme::{color, motion as theme_motion, radius, size, space};
use crate::widgets::with_alpha;

/// Fixed seed for the window body's hand-drawn edge, so it keeps its shape.
const WINDOW_SEED: u64 = 0x7A4D_0000_0001;

/// Which tab of the Tasks screen is open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskTab {
    ToDo,
    Completed,
}

/// The screen shown under the top bar in Window mode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Screen {
    #[default]
    Timer,
    Tasks {
        tab: TaskTab,
        editing: Option<u64>,
    },
    Stats,
    Settings,
}

// `Eq` is not derived: a volume change carries an `f32`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    // engine
    Start,
    Pause,
    Resume,
    Stop,
    Skip,
    // window and mode
    Drag,
    Quit,
    /// Mini button (Window mode) and the pill's own shrink path.
    ShrinkToPill,
    /// Double-click on the pill (Pill mode), or the pill's Expand button (PL3).
    Expand,
    Go(Screen),
    /// The Music button: flips `settings.sound` (T1).
    ToggleSound,
    /// A change made on the Settings screen (S3). `main.rs` applies it.
    Setting(SettingChange),
}

/// A change to today's tasks that a screen asks for. The screen says what the
/// user did; `apply_task_change` does the work after the screen has drawn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TaskChange {
    /// Enter in the input: the title, already checked by the screen.
    Add(String),
    Rename {
        id: u64,
        title: String,
    },
    Delete(u64),
    Complete(u64),
    Uncomplete(u64),
    MoveTo {
        id: u64,
        index: usize,
    },
    /// A click on a row: that task becomes the current one.
    Select(u64),
}

/// The task list the UI thread owns, and the writer that saves it (K1). Only
/// the UI thread changes the list; a save sends a copy to the writer.
#[derive(Default)]
pub struct TaskStore {
    pub list: TaskList,
    /// `None` when the data folder is unavailable: changes then live in memory only.
    pub writer: Option<crate::store::tasks::TaskWriter>,
    /// The local day the list was last rolled over for. `None` until the first frame.
    pub day: Option<NaiveDate>,
}

impl TaskStore {
    /// Sends a copy of the list to the writer. A failed send is logged; the list
    /// in memory stays right either way.
    pub fn save(&self) {
        let Some(writer) = &self.writer else {
            return;
        };
        if writer.send(self.list.clone()).is_err() {
            eprintln!("tasks not saved: the writer has stopped");
        }
    }
}

/// Applies one change to `list` and returns the current task after it (K2).
/// A refused change leaves the list as it was and returns the error. `today`
/// is the day the open list means; `now` stamps a completion.
///
/// Nothing becomes current by itself: only a click (`Select`) chooses a task,
/// so with no current task a change leaves it `None` (FigCraft screen 1 shows
/// no ring). A current task that leaves the open list hands over to its
/// neighbour.
pub fn apply_task_change(
    list: &mut TaskList,
    current: Option<u64>,
    change: &TaskChange,
    today: NaiveDate,
    now: DateTime<Local>,
) -> Result<Option<u64>, TaskError> {
    if let TaskChange::Select(id) = change {
        // Only an open task of today can be the current one.
        return Ok(if list.open_ids(today).contains(id) {
            Some(*id)
        } else {
            current
        });
    }
    let before = list.open_ids(today);
    match change {
        TaskChange::Add(title) => {
            list.add(title, today)?;
        }
        TaskChange::Rename { id, title } => list.rename(*id, title)?,
        TaskChange::Delete(id) => list.delete(*id)?,
        TaskChange::Complete(id) => list.complete(*id, now)?,
        TaskChange::Uncomplete(id) => list.uncomplete(*id)?,
        TaskChange::MoveTo { id, index } => list.move_to(*id, *index)?,
        TaskChange::Select(_) => {}
    }
    let after = list.open_ids(today);
    Ok(current.and_then(|id| tasks::current_after_change(Some(id), &before, &after)))
}

/// Rolls the list over when the local day has changed (P8, K1 §7). Returns true
/// when tasks moved, so the caller saves. The current task stays if it is still
/// open; a current task that is done (or gone) is dropped.
fn roll_to_today(state: &mut UiState, today: NaiveDate) -> bool {
    if state.tasks.day == Some(today) {
        return false;
    }
    let moved = state.tasks.list.roll_over(today);
    state.tasks.day = Some(today);
    let open = state.tasks.list.open_ids(today);
    state.current_task = state.current_task.filter(|id| open.contains(id));
    moved > 0
}

/// Applies the changes the screen asked for this frame, then saves once if the
/// list changed. A refused change is logged; the list stays as it was.
fn apply_changes(state: &mut UiState, now: DateTime<Local>) {
    let changes = std::mem::take(&mut state.timer.changes);
    let today = now.date_naive();
    let mut changed = false;
    for change in &changes {
        match apply_task_change(
            &mut state.tasks.list,
            state.current_task,
            change,
            today,
            now,
        ) {
            Ok(current) => {
                state.current_task = current;
                changed |= !matches!(change, TaskChange::Select(_));
            }
            Err(err) => eprintln!("task change {change:?} refused: {err}"),
        }
    }
    if changed {
        state.tasks.save();
    }
}

/// The screen after `action` (W3). Tabs, the Settings button and "See all"
/// name their target in `Action::Go`; every other action keeps the screen.
pub fn route(screen: Screen, action: &Action) -> Screen {
    match action {
        Action::Go(target) => *target,
        _ => screen,
    }
}

/// The action Esc asks for (W3): back to the Timer from any other screen,
/// unless a text field or popover has focus, which takes the key first.
/// Esc on the Timer does nothing.
///
/// It is `Action::Go(Screen::Timer)`, not its own variant, so `main.rs` needs
/// no new arm.
pub fn escape_action(screen: Screen, field_focused: bool) -> Option<Action> {
    if field_focused || screen == Screen::Timer {
        None
    } else {
        Some(Action::Go(Screen::Timer))
    }
}

/// What the window does with a close request (P14).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloseOutcome {
    Quit,
    ShrinkToPill,
}

/// Closing the window shrinks it to the pill (P14).
const SHRINK_ON_CLOSE: bool = true;

/// `quitting` is set when the app itself closes the window (Quit). That close
/// must go through: egui reports it as a close request too, and shrinking it
/// would cancel the quit.
pub fn on_close_request(mode: Mode, quitting: bool) -> CloseOutcome {
    close_outcome(mode, quitting, SHRINK_ON_CLOSE)
}

fn close_outcome(mode: Mode, quitting: bool, shrink_ready: bool) -> CloseOutcome {
    match (mode, quitting, shrink_ready) {
        (Mode::Window, false, true) => CloseOutcome::ShrinkToPill,
        _ => CloseOutcome::Quit,
    }
}

/// The mode an action moves the window to, if it switches modes.
pub fn switch_target(mode: Mode, action: Action) -> Option<Mode> {
    match (mode, action) {
        (Mode::Window, Action::ShrinkToPill) => Some(Mode::Pill),
        (Mode::Pill, Action::Expand) => Some(Mode::Window),
        _ => None,
    }
}

/// A mode switch in progress: the content fades out, the window changes when
/// the fade ends, and the content fades back in. Fades only, no slide.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Switch {
    FadeOut { to: Mode, started: Instant },
    FadeIn { started: Instant },
}

/// How long one fade lasts: `theme::motion::STATE`, or `theme::motion::MICRO` with Reduce
/// motion on (P7).
pub fn fade_duration(reduce_motion: bool) -> f32 {
    if reduce_motion {
        theme_motion::MICRO
    } else {
        theme_motion::STATE
    }
}

/// How long the phase-end flash lasts (T4): `theme::motion::FLASH`, or `theme::motion::MICRO`
/// with Reduce motion on (P7).
pub fn flash_duration(reduce_motion: bool) -> f32 {
    if reduce_motion {
        theme_motion::MICRO
    } else {
        theme_motion::FLASH
    }
}

/// Moves a switch on. Returns the switch that follows, and the mode the window
/// must change to when the fade-out has just ended.
pub fn advance_switch(
    switch: Option<Switch>,
    now: Instant,
    duration: f32,
) -> (Option<Switch>, Option<Mode>) {
    match switch {
        Some(Switch::FadeOut { to, started }) if fraction(started, now, duration) >= 1.0 => {
            (Some(Switch::FadeIn { started: now }), Some(to))
        }
        Some(Switch::FadeIn { started }) if fraction(started, now, duration) >= 1.0 => (None, None),
        other => (other, None),
    }
}

/// Opacity of the whole content during a switch: 1 when no switch runs.
pub fn switch_opacity(switch: Option<Switch>, now: Instant, duration: f32) -> f32 {
    match switch {
        None => 1.0,
        Some(Switch::FadeOut { started, .. }) => 1.0 - fraction(started, now, duration),
        Some(Switch::FadeIn { started }) => fraction(started, now, duration),
    }
}

/// Share of a fade that has passed, 0..=1.
fn fraction(started: Instant, now: Instant, duration: f32) -> f32 {
    if duration <= 0.0 {
        return 1.0;
    }
    (now.saturating_duration_since(started).as_secs_f32() / duration).clamp(0.0, 1.0)
}

/// Two clicks on the pill close enough together are a double-click. `prev` is
/// the time of the earlier click, in seconds (egui's input time).
pub fn is_double_click(prev: Option<f64>, now: f64) -> bool {
    prev.is_some_and(|prev| (0.0..=f64::from(theme_motion::DOUBLE_CLICK)).contains(&(now - prev)))
}

/// The pill window's size (W2): the widest pill state plus `space::XL` on each
/// side, and the pill's 56 px plus `space::XL` above and below. The margin
/// holds the shadow.
pub fn pill_window_size(widest: f32) -> Vec2 {
    Vec2::new(widest + 2.0 * space::XL, size::PILL_H + 2.0 * space::XL)
}

/// The window height for a work area of `work_area` logical px (P15): the full
/// height when it fits with 32 px to spare, otherwise the work area less 32 px,
/// never below the minimum. Without a work area, the full height.
pub fn window_height(work_area: Option<f32>) -> f32 {
    match work_area {
        None => size::WINDOW_H,
        Some(height) => (height - space::XXL).clamp(size::WINDOW_MIN_H, size::WINDOW_H),
    }
}

#[derive(Default)]
pub struct UiState {
    pub screen: Screen,
    pub timer: timer::TimerUiState,
    /// Today's tasks and the writer that saves them (K1).
    pub tasks: TaskStore,
    /// The Tasks screen's own state: input text, row being edited, fades and drags (K3).
    pub tasks_screen: screens::tasks::TasksUiState,
    /// The current task (K2): the line under the time, and the ring on its dot.
    /// `main.rs` copies it to the tick thread for the block records (K5).
    pub current_task: Option<u64>,
    /// The Focus line's title when there is no current task. Debug builds set it
    /// with `--debug-task`.
    pub task_title: Option<String>,
    /// Whether a text field had keyboard focus when the last window frame
    /// ended. egui drops focus on Esc before the frame runs, so Esc needs this.
    field_focused: bool,
    /// When the phase-end flash ends (T4). `None` when not flashing.
    flash_until: Option<Instant>,
    /// Length of the running flash, for its envelope (T4).
    flash_duration: f32,
    shapes: ShapeCache,
    glass: GlassCache,
    /// The Stats screen's hover state (H3).
    pub stats: screens::stats::StatsUiState,
    /// Debug builds only: the Stats sample of `--debug-history`, set once on the
    /// first frame (see `debug_state::seed_stats_once`).
    #[cfg(debug_assertions)]
    pub debug_stats: Option<crate::debug_state::StatsSample>,
    /// Debug builds only: whether the debug seeding has run.
    #[cfg(debug_assertions)]
    pub debug_stats_seeded: bool,
}

impl UiState {
    /// Starts with `tasks` loaded and no current task. The design's Home shows
    /// none until a row is clicked (FigCraft screen 1), which differs from K1 §6.
    pub fn set_tasks(&mut self, tasks: TaskStore) {
        self.current_task = None;
        self.tasks = tasks;
    }

    /// Starts the phase-end flash (T4): the window body glows for
    /// `theme::motion::FLASH`, or `theme::motion::MICRO` with Reduce motion on (P7).
    pub fn flash(&mut self, now: Instant, reduce_motion: bool) {
        let duration = flash_duration(reduce_motion);
        self.flash_until = Some(now + Duration::from_secs_f32(duration));
        self.flash_duration = duration;
    }

    /// The glow at `now`: `None` when no flash runs, otherwise its envelope
    /// (0 at the start and end). A finished flash is cleared here.
    fn flash_glow(&mut self, now: Instant) -> Option<f32> {
        let until = self.flash_until?;
        if now >= until {
            self.flash_until = None;
            return None;
        }
        let remaining = until.saturating_duration_since(now).as_secs_f32();
        Some(crate::motion::flash_envelope(
            1.0 - remaining / self.flash_duration,
        ))
    }
}

/// Draws Window mode and returns the action of this frame, if any. Pill mode is
/// chosen and drawn by `main.rs`.
///
/// `settings` is a copy of the shared settings for this frame; `now` is the
/// frame's clock (the timer screen reads it, the engine does not); `today` is
/// the local day the window shows, so tests can fix it.
pub fn show(
    ui: &mut egui::Ui,
    snapshot: &Snapshot,
    settings: &Settings,
    history: &History,
    now: Instant,
    today: NaiveDate,
    state: &mut UiState,
) -> Option<Action> {
    let full = ui.max_rect();
    glass::window(
        ui.painter(),
        full,
        WINDOW_SEED,
        Look::Frost,
        &mut state.glass,
    );
    if let Some(glow) = state.flash_glow(now) {
        if glow > 0.0 {
            paint_flash(ui.painter(), full, glow);
        }
        // The glow is animated: keep frames coming until it ends.
        ui.ctx().request_repaint();
    }

    let bar = Rect::from_min_size(full.min, Vec2::new(full.width(), top_bar::HEIGHT));
    let body = Rect::from_min_max(Pos2::new(full.left(), bar.bottom()), full.max);

    // A new local day rolls unfinished tasks over to it (P8). The caller
    // passes the date so the harness can use a fixed day.
    #[cfg(debug_assertions)]
    crate::debug_state::seed_stats_once(state, std::env::args());
    if roll_to_today(state, today) {
        state.tasks.save();
    }

    // Read before the screen draws: the field that had focus last frame is the
    // one Esc is for, even if the screen then takes the key.
    let escape = escape(ui, state);

    let bar_action = top_bar::show(ui, bar, state.screen, &mut state.shapes);
    let clock = Local::now();
    let timer_ctx = TimerCtx {
        snapshot,
        settings,
        look: Look::Frost,
        now,
        done_today: history::finished_on(&history.records, today),
        // The real current task wins; the debug title shows only without one.
        task: state
            .current_task
            .and_then(|id| state.tasks.list.get(id))
            .map(|task| task.title.as_str())
            .or(state.task_title.as_deref()),
        tasks: &state.tasks.list,
        today,
        current_task: state.current_task,
    };
    let screen_action = match state.screen {
        Screen::Timer => timer::show(ui, body, &timer_ctx, &mut state.timer),
        Screen::Tasks { tab, editing } => {
            let tasks_ctx = screens::tasks::TasksCtx {
                tasks: &state.tasks.list,
                today,
                now,
                current_task: state.current_task,
                tab,
                editing,
                fade: fade_duration(settings.reduce_motion),
            };
            screens::tasks::show(
                ui,
                body,
                &tasks_ctx,
                &mut state.tasks_screen,
                &mut state.timer.changes,
            )
        }
        Screen::Stats => {
            // Debug builds with `--debug-history` show the sample's week.
            #[cfg(debug_assertions)]
            let (records, stats_today) = match &state.debug_stats {
                Some(sample) => (sample.records.as_slice(), sample.day),
                None => (history.records.as_slice(), today),
            };
            #[cfg(not(debug_assertions))]
            let (records, stats_today) = (history.records.as_slice(), today);
            let stats = screens::stats::StatsCtx {
                records,
                tasks: &state.tasks.list,
                today: stats_today,
                look: Look::Frost,
            };
            screens::stats::show(ui, body, &stats, &mut state.stats)
        }
        Screen::Settings => screens::settings::show(ui, body, settings, &mut state.shapes),
    };
    remember_focus(ui, state);
    if !state.timer.changes.is_empty() {
        // The list changes after the draw; the next frame shows the change.
        ui.ctx().request_repaint();
    }
    apply_changes(state, clock);
    let action = bar_action.or(screen_action).or(escape);
    if let Some(action) = action {
        state.screen = route(state.screen, &action);
    }
    action
}

/// The phase-end glow (T4): an `ACCENT_SOFT` band just inside the window edge,
/// swelling and fading with `motion::flash_envelope`. The window fills its whole
/// rect, so the band is inside the edge; a halo outside it would be clipped.
fn paint_flash(painter: &egui::Painter, full: Rect, glow: f32) {
    let inset = space::XS;
    // Half the stroke falls outside the inset path, so the band reaches the
    // window edge and its outer radius stays `radius::WINDOW`.
    painter.rect_stroke(
        full.shrink(inset),
        (radius::WINDOW - inset).max(0.0),
        egui::Stroke::new(space::S, with_alpha(color::ACCENT_SOFT, glow)),
        egui::StrokeKind::Middle,
    );
}

/// This frame's Esc action, if the key was pressed. A text field counts as
/// focused when it had focus last frame or has it now. Buttons with focus do
/// not block Esc.
fn escape(ui: &egui::Ui, state: &UiState) -> Option<Action> {
    if !ui.input(|input| input.key_pressed(Key::Escape)) {
        return None;
    }
    let field = state.field_focused || ui.ctx().text_edit_focused();
    escape_action(state.screen, field)
}

/// Records whether a text field has focus, for the next frame's Esc.
fn remember_focus(ui: &egui::Ui, state: &mut UiState) {
    state.field_focused = ui.ctx().text_edit_focused();
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn window_height_is_full_when_the_work_area_fits() {
        assert_eq!(window_height(Some(1080.0)), 640.0);
        assert_eq!(window_height(Some(672.0)), 640.0, "640 + 32 exactly fits");
        assert_eq!(window_height(None), 640.0, "unknown work area");
    }

    #[test]
    fn window_height_shrinks_to_the_work_area_less_32() {
        assert_eq!(window_height(Some(671.0)), 639.0);
        assert_eq!(window_height(Some(600.0)), 568.0);
    }

    #[test]
    fn window_height_never_drops_below_520() {
        assert_eq!(window_height(Some(552.0)), 520.0, "552 - 32 is the floor");
        assert_eq!(window_height(Some(540.0)), 520.0);
        assert_eq!(window_height(Some(0.0)), 520.0);
    }

    #[test]
    fn close_in_window_mode_shrinks_to_the_pill() {
        assert_eq!(
            on_close_request(Mode::Window, false),
            CloseOutcome::ShrinkToPill
        );
    }

    #[test]
    fn close_quits_in_pill_mode_and_when_the_app_is_quitting() {
        assert_eq!(on_close_request(Mode::Pill, false), CloseOutcome::Quit);
        assert_eq!(on_close_request(Mode::Window, true), CloseOutcome::Quit);
        assert_eq!(
            close_outcome(Mode::Window, false, false),
            CloseOutcome::Quit
        );
    }

    #[test]
    fn only_mini_and_the_pill_expand_switch_modes() {
        assert_eq!(
            switch_target(Mode::Window, Action::ShrinkToPill),
            Some(Mode::Pill)
        );
        assert_eq!(
            switch_target(Mode::Pill, Action::Expand),
            Some(Mode::Window)
        );
        assert_eq!(switch_target(Mode::Window, Action::Expand), None);
        assert_eq!(switch_target(Mode::Pill, Action::ShrinkToPill), None);
        assert_eq!(switch_target(Mode::Window, Action::Drag), None);
    }

    /// Drives a switch from `from` to `to` in 16 ms steps and returns the mode
    /// the window ends in.
    fn run_switch(from: Mode, to: Mode, start: Instant, duration: f32) -> Mode {
        let mut switch = Some(Switch::FadeOut { to, started: start });
        let mut mode = from;
        let mut now = start;
        while switch.is_some() {
            now += Duration::from_millis(16);
            let (next, change) = advance_switch(switch, now, duration);
            if let Some(changed) = change {
                mode = changed;
            }
            switch = next;
        }
        mode
    }

    #[test]
    fn round_trip_keeps_screen() {
        // The screen lives in UiState and no switch touches it, so it is the
        // same when the window is back in Window mode.
        let state = UiState {
            screen: Screen::Stats,
            ..UiState::default()
        };
        let t0 = Instant::now();

        let to_pill = switch_target(Mode::Window, Action::ShrinkToPill).unwrap();
        let mode = run_switch(Mode::Window, to_pill, t0, theme_motion::STATE);
        assert_eq!(mode, Mode::Pill);

        let back = switch_target(mode, Action::Expand).unwrap();
        let mode = run_switch(mode, back, t0 + Duration::from_secs(5), theme_motion::STATE);
        assert_eq!(mode, Mode::Window);

        assert_eq!(state.screen, Screen::Stats);
    }

    #[test]
    fn switch_changes_mode_only_after_the_fade_out_ends() {
        let t0 = Instant::now();
        let switch = Some(Switch::FadeOut {
            to: Mode::Pill,
            started: t0,
        });
        let half = t0 + Duration::from_millis(90);
        assert_eq!(
            advance_switch(switch, half, theme_motion::STATE),
            (switch, None)
        );

        let done = t0 + Duration::from_millis(200);
        let (next, change) = advance_switch(switch, done, theme_motion::STATE);
        assert_eq!(change, Some(Mode::Pill));
        assert_eq!(next, Some(Switch::FadeIn { started: done }));
    }

    #[test]
    fn fades_run_from_full_to_none_and_back() {
        let t0 = Instant::now();
        let out = Some(Switch::FadeOut {
            to: Mode::Pill,
            started: t0,
        });
        let d = theme_motion::STATE;
        assert!((switch_opacity(out, t0, d) - 1.0).abs() < 1e-6);
        assert!((switch_opacity(out, t0 + Duration::from_secs_f32(d / 2.0), d) - 0.5).abs() < 1e-3);
        assert!(switch_opacity(out, t0 + Duration::from_secs(1), d).abs() < 1e-6);

        let fade_in = Some(Switch::FadeIn { started: t0 });
        assert!(switch_opacity(fade_in, t0, d).abs() < 1e-6);
        assert!((switch_opacity(fade_in, t0 + Duration::from_secs(1), d) - 1.0).abs() < 1e-6);
        assert!((switch_opacity(None, t0, d) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn fade_finishes_with_no_switch() {
        let mode = run_switch(
            Mode::Pill,
            Mode::Window,
            Instant::now(),
            theme_motion::STATE,
        );
        assert_eq!(mode, Mode::Window);
        let t0 = Instant::now();
        let done = t0 + Duration::from_secs(1);
        assert_eq!(
            advance_switch(
                Some(Switch::FadeIn { started: t0 }),
                done,
                theme_motion::STATE
            ),
            (None, None)
        );
    }

    #[test]
    fn reduce_motion_uses_the_micro_fade() {
        assert_eq!(fade_duration(true), theme_motion::MICRO);
        assert_eq!(fade_duration(false), theme_motion::STATE);
    }

    #[test]
    fn a_flash_sets_flash_until_and_clears_after_its_duration() {
        let t0 = Instant::now();
        let mut state = UiState::default();
        state.flash(t0, false);
        assert_eq!(state.flash_duration, theme_motion::FLASH);
        assert_eq!(
            state.flash_until,
            Some(t0 + Duration::from_secs_f32(theme_motion::FLASH))
        );

        let half = t0 + Duration::from_secs_f32(theme_motion::FLASH / 2.0);
        let glow = state.flash_glow(half).expect("the flash is running");
        assert!(
            (glow - 1.0).abs() < 1e-3,
            "the envelope peaks in the middle"
        );
        assert!(state.flash_until.is_some(), "not cleared before the end");

        let end = t0 + Duration::from_secs_f32(theme_motion::FLASH);
        assert_eq!(state.flash_glow(end), None);
        assert_eq!(state.flash_until, None, "cleared at the end");
    }

    #[test]
    fn reduce_motion_shortens_the_flash_to_micro() {
        assert_eq!(flash_duration(true), theme_motion::MICRO);
        assert_eq!(flash_duration(false), theme_motion::FLASH);

        let t0 = Instant::now();
        let mut state = UiState::default();
        state.flash(t0, true);
        let nearly_done = t0 + Duration::from_secs_f32(theme_motion::MICRO * 0.99);
        assert!(
            state.flash_glow(nearly_done).is_some(),
            "still running before MICRO"
        );
        let end = t0 + Duration::from_secs_f32(theme_motion::MICRO);
        assert_eq!(state.flash_glow(end), None);
        assert_eq!(state.flash_until, None);
    }

    #[test]
    fn pill_window_size_adds_the_shadow_margin() {
        // 332 is a sample pill width; the window adds `space::XL` on each side.
        assert_eq!(pill_window_size(332.0), Vec2::new(380.0, 104.0));
        assert_eq!(pill_window_size(0.0), Vec2::new(48.0, 104.0));
    }

    #[test]
    fn double_click_needs_a_first_click_just_before_the_second() {
        assert!(!is_double_click(None, 10.0), "no earlier click");
        assert!(is_double_click(Some(10.0), 10.2), "inside 400 ms");
        assert!(is_double_click(Some(10.0), 10.35), "inside 400 ms");
        assert!(!is_double_click(Some(10.0), 10.5), "too slow");
        assert!(!is_double_click(Some(10.0), 9.9), "time went backwards");
    }

    fn day(n: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, n).unwrap()
    }

    fn at(n: u32) -> DateTime<Local> {
        day(n)
            .and_hms_opt(9, 0, 0)
            .unwrap()
            .and_local_timezone(Local)
            .unwrap()
    }

    /// Applies `change` with `now` on the 2nd, as the UI does each frame.
    fn apply(
        list: &mut TaskList,
        current: Option<u64>,
        change: TaskChange,
    ) -> Result<Option<u64>, TaskError> {
        apply_task_change(list, current, &change, day(2), at(2))
    }

    #[test]
    fn add_leaves_the_current_task_alone_and_refuses_a_blank_one() {
        let mut list = TaskList::default();
        let current = apply(&mut list, None, TaskChange::Add("Plan".into())).unwrap();
        assert_eq!(current, None, "nothing is chosen by adding a task");

        let current = apply(&mut list, current, TaskChange::Select(1)).unwrap();
        assert_eq!(current, Some(1), "a click chooses it");
        assert_eq!(
            apply(&mut list, current, TaskChange::Add("   ".into())),
            Err(TaskError::Empty)
        );
        assert_eq!(
            list.open_ids(day(2)),
            vec![1],
            "a refused add changes nothing"
        );
    }

    #[test]
    fn completing_the_current_task_moves_to_the_next_open_one() {
        let mut list = TaskList::default();
        for title in ["A", "B", "C"] {
            list.add(title, day(2)).unwrap();
        }
        let current = apply(&mut list, Some(2), TaskChange::Complete(2)).unwrap();
        assert_eq!(current, Some(3), "the task below takes over");

        let current = apply(&mut list, current, TaskChange::Complete(3)).unwrap();
        assert_eq!(current, Some(1), "with none below, the one above");

        let current = apply(&mut list, current, TaskChange::Complete(1)).unwrap();
        assert_eq!(current, None, "nothing open, nothing current");
    }

    #[test]
    fn deleting_the_current_task_moves_on_and_other_deletes_keep_it() {
        let mut list = TaskList::default();
        for title in ["A", "B"] {
            list.add(title, day(2)).unwrap();
        }
        assert_eq!(
            apply(&mut list, Some(1), TaskChange::Delete(2)).unwrap(),
            Some(1)
        );
        assert_eq!(
            apply(&mut list, Some(1), TaskChange::Delete(1)).unwrap(),
            None
        );
    }

    #[test]
    fn select_only_takes_an_open_task_of_today() {
        let mut list = TaskList::default();
        list.add("A", day(2)).unwrap();
        list.add("B", day(2)).unwrap();
        list.complete(2, at(2)).unwrap();
        assert_eq!(
            apply(&mut list, Some(1), TaskChange::Select(2)).unwrap(),
            Some(1)
        );
        assert_eq!(
            apply(&mut list, Some(1), TaskChange::Select(9)).unwrap(),
            Some(1)
        );
        assert_eq!(
            apply(&mut list, Some(1), TaskChange::Select(1)).unwrap(),
            Some(1)
        );
    }

    #[test]
    fn a_new_day_rolls_unfinished_tasks_over_and_keeps_a_current_one() {
        let mut state = UiState::default();
        state.tasks.list.add("Old", day(1)).unwrap();
        state.tasks.list.add("Older", day(1)).unwrap();
        state.current_task = Some(2);
        state.tasks.day = Some(day(1));

        assert!(roll_to_today(&mut state, day(2)), "tasks moved");
        assert_eq!(state.tasks.day, Some(day(2)));
        assert_eq!(state.tasks.list.open_ids(day(2)), vec![1, 2]);
        assert_eq!(state.current_task, Some(2), "still open, still current");

        assert!(
            !roll_to_today(&mut state, day(2)),
            "the same day moves nothing"
        );
    }

    #[test]
    fn screen_starts_on_the_timer() {
        assert_eq!(Screen::default(), Screen::Timer);
        assert_eq!(UiState::default().screen, Screen::Timer);
    }

    const TASKS: Screen = Screen::Tasks {
        tab: TaskTab::ToDo,
        editing: None,
    };

    #[test]
    fn routing_table_follows_tabs_buttons_and_see_all() {
        // Timer tab, Stats tab, Settings button and "See all" (Tasks).
        assert_eq!(
            route(Screen::Stats, &Action::Go(Screen::Timer)),
            Screen::Timer
        );
        assert_eq!(
            route(Screen::Timer, &Action::Go(Screen::Stats)),
            Screen::Stats
        );
        assert_eq!(
            route(Screen::Timer, &Action::Go(Screen::Settings)),
            Screen::Settings
        );
        assert_eq!(route(Screen::Timer, &Action::Go(TASKS)), TASKS);

        let editing = Screen::Tasks {
            tab: TaskTab::Completed,
            editing: Some(7),
        };
        assert_eq!(route(Screen::Timer, &Action::Go(editing)), editing);
    }

    #[test]
    fn actions_that_are_not_navigation_keep_the_screen() {
        let actions = [
            Action::Start,
            Action::Pause,
            Action::Resume,
            Action::Stop,
            Action::Skip,
            Action::Drag,
            Action::Quit,
            Action::ShrinkToPill,
            Action::Expand,
            Action::ToggleSound,
            Action::Setting(SettingChange::Sound(false)),
        ];
        for screen in [Screen::Timer, Screen::Stats, Screen::Settings, TASKS] {
            for action in actions {
                assert_eq!(route(screen, &action), screen, "{action:?} on {screen:?}");
            }
        }
    }

    #[test]
    fn esc_goes_to_the_timer_from_tasks_stats_and_settings() {
        for screen in [TASKS, Screen::Stats, Screen::Settings] {
            assert_eq!(
                escape_action(screen, false),
                Some(Action::Go(Screen::Timer)),
                "{screen:?}"
            );
        }
    }

    #[test]
    fn esc_does_nothing_on_the_timer_or_while_a_field_has_focus() {
        assert_eq!(escape_action(Screen::Timer, false), None);
        assert_eq!(escape_action(Screen::Timer, true), None);
        for screen in [TASKS, Screen::Stats, Screen::Settings] {
            assert_eq!(escape_action(screen, true), None, "{screen:?} with focus");
        }
    }

    /// Returns what Esc does in the window with one text field, focused or
    /// not. The field is focused in an earlier frame, as a user would have
    /// it; the Esc frame then runs as the window does.
    fn esc_with_field(focused: bool, screen: Screen) -> Option<Action> {
        use crate::widgets::test_support::{self, key_events, settle};

        let ctx = test_support::ctx();
        let id = egui::Id::unique("esc-test-field");
        let size = Vec2::new(320.0, 120.0);
        let mut text = String::from("draft");
        let mut state = UiState {
            screen,
            ..UiState::default()
        };
        settle(&ctx, size, |ui| {
            ui.add(egui::TextEdit::singleline(&mut text).id(id));
        });

        if focused {
            ctx.memory_mut(|memory| memory.request_focus(id));
            test_support::frame(&ctx, size, 2.9, Vec::new(), |ui| {
                ui.add(egui::TextEdit::singleline(&mut text).id(id));
                remember_focus(ui, &mut state);
            });
        }

        // egui drops focus on Esc before the frame runs, so the field is
        // only known from `state`.
        let mut action = None;
        test_support::frame(&ctx, size, 3.0, key_events(Key::Escape), |ui| {
            action = escape(ui, &state);
            ui.add(egui::TextEdit::singleline(&mut text).id(id));
        });
        action
    }

    #[test]
    fn esc_in_the_window_leaves_the_screen_when_no_field_has_focus() {
        assert_eq!(
            esc_with_field(false, Screen::Stats),
            Some(Action::Go(Screen::Timer))
        );
        assert_eq!(
            esc_with_field(false, Screen::Settings),
            Some(Action::Go(Screen::Timer))
        );
    }

    #[test]
    fn esc_in_the_window_is_taken_by_a_focused_text_field() {
        assert_eq!(esc_with_field(true, Screen::Stats), None);
        assert_eq!(esc_with_field(true, Screen::Settings), None);
    }
}
