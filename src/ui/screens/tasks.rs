//! Tasks screen (Window mode): today's to-do and completed tasks (P8). FigCraft
//! screens 7 (To-do), 8 (Completed) and 17 (a row being edited).
//!
//! The screen never changes the list. It says what the user asked for as
//! `TaskChange`s, and `ui.rs` applies them after the draw, as the Home card
//! does. The screen keeps its own state: the input text, the row being edited,
//! a row fading out after Complete, and a drag that reorders. The layout is a
//! pure function (`layout`), so the tests can check it against the design.

use std::time::Instant;

use chrono::NaiveDate;
use eframe::egui::{
    self, scroll_area::ScrollBarVisibility, Key, Pos2, Rect, Role, ScrollArea, Sense, Ui,
    UiBuilder, Vec2, WidgetInfo,
};

use crate::brush::ShapeCache;
use crate::glass::{self, Look};
use crate::screens::timer::{card_rows, CardRow};
use crate::tasks::{self, TaskList};
use crate::theme::{color, size, space, type_};
use crate::ui::{Action, Screen, TaskChange, TaskTab};
use crate::widgets::focus_ring;
use crate::widgets::hit_rect;
use crate::widgets::point_cursor;
use crate::widgets::task_row::{self, task_row, RowState, TaskAction};
use crate::widgets::text_input::{text_input, INPUT_H};

// ---------- design values (FigCraft screen 7; the frame is 483 × 640) ----------
//
// Positions are relative to the content column, which starts at the top of the
// body (below the top bar). They are not tokens: as in the other screens, the
// look has to match, and colours and type come from `theme`.

/// The content column is 403 px wide, centred in the window (40 px each side).
const CONTENT_INSET: f32 = 40.0;
const CONTENT_W: f32 = size::WINDOW_W - 2.0 * CONTENT_INSET;
/// The heading tabs: 8 px either side of the "/".
const SLASH_GAP: f32 = space::S;
/// The active label's underline: 2 px, 4 px under the label.
const UNDERLINE_GAP: f32 = space::XS;
const UNDERLINE_W: f32 = 2.0;
/// The heading row is the title's line plus the underline.
const HEADING_H: f32 = type_::TITLE.line_height + UNDERLINE_GAP + UNDERLINE_W;
/// The input's top, 40 px below the content top, and the gap from the input to
/// the card (and from the heading to the input's top, by the same rule).
const INPUT_TOP: f32 = 40.0;
const GAP: f32 = 14.0;
/// Card: the summary's text starts 20 px in and 16 px down; the rows start 12 px
/// in, 40 px down, and end 12 px above the card's bottom.
const SUMMARY_X: f32 = 20.0;
const SUMMARY_TOP: f32 = 16.0;
const CARD_INSET: f32 = space::M;
const LIST_TOP: f32 = 40.0;
const LIST_BOTTOM: f32 = space::M;
/// Space between rows (screen 7: 48 px rows 52 px apart).
const ROW_GAP: f32 = 4.0;
/// The card holds five rows of the design; more rows scroll inside it.
const VISIBLE_ROWS: usize = 5;
/// The width of a row: the card less the insets on each side (379 px).
const ROW_W: f32 = CONTENT_W - 2.0 * CARD_INSET;
/// The 2 px line that shows where a dragged row will drop (`ACCENT`).
const DROP_LINE: f32 = 2.0;

const HEADING_LABELS: [&str; 2] = ["To-do", "Completed"];
const INPUT_PLACEHOLDER: &str = "What do you want to do?";
const INPUT_HINT: &str = "Enter";

/// The state of the screen between frames.
#[derive(Default)]
pub struct TasksUiState {
    /// The task input's text. Enter adds it as a task; Esc clears it.
    pub draft: String,
    shapes: ShapeCache,
    /// The row being edited and the text in its field.
    edit: Option<Edit>,
    /// The edit field takes keyboard focus on the next frame it is drawn.
    focus_edit: bool,
    /// A row fading out after Complete. The change is sent when the fade ends,
    /// so the row stays where it was while it fades.
    leaving: Option<Leaving>,
    /// The row whose grip is being dragged.
    drag: Option<u64>,
    /// The row the pointer was over last frame. Its actions show, and its title
    /// may wrap, so the card's height needs it before the rows are drawn.
    hovered: Option<u64>,
    /// Debug builds only: a row kept hovered, so the compare tool can draw its
    /// actions (`--debug-hover`). The pointer cannot be moved there.
    #[cfg(debug_assertions)]
    pub pinned_hover: Option<u64>,
    /// Debug builds only: the text the edit field opens with, so the editing
    /// frame (screen 17) shows the design's words.
    #[cfg(debug_assertions)]
    pub debug_edit_title: Option<String>,
}

/// What the screen reads each frame. `ui.rs` builds it from the frame.
pub struct TasksCtx<'a> {
    pub tasks: &'a TaskList,
    /// Today's local date: the screen shows only today's tasks (P8).
    pub today: NaiveDate,
    /// The frame's clock, for the fade of a completed row.
    pub now: Instant,
    /// The current task: its dot gets the ring.
    pub current_task: Option<u64>,
    /// The tab open (from `Screen::Tasks`).
    pub tab: TaskTab,
    /// The row to edit (from `Screen::Tasks`).
    pub editing: Option<u64>,
    /// Length of the fade of a completed row: `motion::STATE`, or `MICRO` with
    /// Reduce motion on (P7).
    pub fade: f32,
}

/// A row being edited.
struct Edit {
    id: u64,
    text: String,
}

/// A row fading out after Complete.
#[derive(Clone, Copy)]
struct Leaving {
    id: u64,
    started: Instant,
}

/// Where each part of the screen sits, for the frame's rows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    /// The heading tabs' row starts here (the content column's top-left).
    pub heading: Pos2,
    pub input: Rect,
    pub card: Rect,
    /// Where the summary line's text starts.
    pub summary: Pos2,
    /// Where the rows scroll.
    pub list: Rect,
}

/// The heading tabs (screen 7): the two labels, and the "/" between them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeadingLayout {
    pub tabs: [Rect; 2],
    pub slash: Pos2,
}

/// The height of rows of `heights` with the gaps between them.
fn rows_height(heights: &[f32]) -> f32 {
    heights.iter().sum::<f32>() + ROW_GAP * heights.len().saturating_sub(1) as f32
}

/// The card's height for rows of `heights`. It holds the first five rows; a
/// longer list scrolls. An editing row is taller, so the card grows with it
/// (screen 17 is 3 px taller than screen 7).
pub fn card_height(heights: &[f32]) -> f32 {
    let shown = &heights[..heights.len().min(VISIBLE_ROWS)];
    LIST_TOP + rows_height(shown) + LIST_BOTTOM
}

/// Pure layout for a body that starts at `body.min` (the content column is
/// centred in the window's width).
pub fn layout(body: Rect, heights: &[f32]) -> Layout {
    let heading = Pos2::new(body.left() + CONTENT_INSET, body.top());
    let input = Rect::from_min_size(
        heading + Vec2::new(0.0, INPUT_TOP),
        Vec2::new(CONTENT_W, INPUT_H),
    );
    let card_top = input.bottom() + GAP;
    let card = Rect::from_min_size(
        Pos2::new(heading.x, card_top),
        Vec2::new(CONTENT_W, card_height(heights)),
    );
    let list = Rect::from_min_max(
        card.min + Vec2::new(CARD_INSET, LIST_TOP),
        card.max - Vec2::new(CARD_INSET, LIST_BOTTOM),
    );
    Layout {
        heading,
        input,
        card,
        summary: card.min + Vec2::new(SUMMARY_X, SUMMARY_TOP),
        list,
    }
}

/// The heading tabs at `origin` for labels `widths` wide, with a "/" of
/// `slash_width` between them (screen 7: To-do 0–45, "/" at 53, Completed at 67).
pub fn heading_layout(origin: Pos2, widths: [f32; 2], slash_width: f32) -> HeadingLayout {
    let first = Rect::from_min_size(origin, Vec2::new(widths[0], HEADING_H));
    let slash = Pos2::new(first.right() + SLASH_GAP, origin.y);
    let second_left = slash.x + slash_width + SLASH_GAP;
    let second = Rect::from_min_size(
        Pos2::new(second_left, origin.y),
        Vec2::new(widths[1], HEADING_H),
    );
    HeadingLayout {
        tabs: [first, second],
        slash,
    }
}

/// The index a dragged row drops into: the number of rows whose centre is above
/// the pointer. 0 is above the first row; `row_rects.len()` is below the last.
pub fn drop_index(pointer_y: f32, row_rects: &[Rect]) -> usize {
    row_rects
        .iter()
        .filter(|rect| pointer_y > rect.center().y)
        .count()
}

/// The index `move_to` takes for a row at `from` dropped at slot `slot`. Taking
/// the row out first shifts the slots below it up by one.
pub fn final_index(from: usize, slot: usize) -> usize {
    if slot > from {
        slot - 1
    } else {
        slot
    }
}

/// How opaque a row leaving the list is: 1 when it is completed, 0 when the
/// fade of `duration` seconds is over.
pub fn fade_alpha(started: Instant, now: Instant, duration: f32) -> f32 {
    if duration <= 0.0 {
        return 0.0;
    }
    let passed = now.saturating_duration_since(started).as_secs_f32() / duration;
    (1.0 - passed).clamp(0.0, 1.0)
}

/// The summary line (screen 7, P3): `6 tasks · 9 pomodoros` on To-do and
/// `5 done · 8 pomodoros` on Completed, singular where the count is one.
pub fn summary_text(tab: TaskTab, list: &TaskList, today: NaiveDate) -> String {
    match tab {
        TaskTab::ToDo => {
            let open = list.open_today(today);
            let pomodoros: u32 = open.iter().map(|task| task.pomodoros).sum();
            format!(
                "{} · {}",
                counted(open.len() as u64, "task", "tasks"),
                counted(u64::from(pomodoros), "pomodoro", "pomodoros"),
            )
        }
        TaskTab::Completed => {
            let done = list.done_on(today);
            let pomodoros: u32 = done.iter().map(|task| task.pomodoros).sum();
            format!(
                "{} done · {}",
                done.len(),
                counted(u64::from(pomodoros), "pomodoro", "pomodoros"),
            )
        }
    }
}

/// `1 task`, `6 tasks`, `0 tasks`.
fn counted(count: u64, one: &str, many: &str) -> String {
    if count == 1 {
        format!("1 {one}")
    } else {
        format!("{count} {many}")
    }
}

/// Shows the Tasks screen in `body` and returns the action of this frame, if any.
/// Changes to the list are pushed onto `changes` for `ui.rs` to apply.
pub fn show(
    ui: &mut Ui,
    body: Rect,
    ctx: &TasksCtx,
    state: &mut TasksUiState,
    changes: &mut Vec<TaskChange>,
) -> Option<Action> {
    sync_edit(ctx, state);
    finish_fade(ui.ctx(), ctx, state, changes);

    let rows = visible_rows(ctx, state);
    let heights: Vec<f32> = rows
        .iter()
        .map(|row| task_row::height(ui, &row.view.title, ROW_W, row.state))
        .collect();
    let places = layout(body, &heights);
    let painter = ui.painter().clone();

    let picked = heading(ui, places.heading, ctx.tab);
    let typed = at(ui, places.input, |ui| {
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
            changes.push(TaskChange::Add(state.draft.trim().to_owned()));
            state.draft.clear();
        }
        typed.response.request_focus();
    }

    glass::panel(&painter, places.card, Look::Frost);
    let summary = painter.layout_no_wrap(
        summary_text(ctx.tab, ctx.tasks, ctx.today),
        type_::CAPTION.font_id(),
        color::TEXT_2,
    );
    painter.galley(places.summary, summary, color::TEXT_2);

    let rows_action = list(ui, places.list, rows, ctx, state, changes);
    picked
        .filter(|tab| *tab != ctx.tab)
        .map(|tab| Action::Go(Screen::Tasks { tab, editing: None }))
        .or(rows_action)
}

/// The heading tabs: "To-do / Completed" in Bold 16. The open tab is INK with a
/// 2 px `ACCENT` underline; the other and the "/" are `TEXT_3` (screen 7). Returns
/// the tab clicked, if any.
fn heading(ui: &mut Ui, origin: Pos2, active: TaskTab) -> Option<TaskTab> {
    let font = type_::TITLE.font_id();
    let widths = HEADING_LABELS.map(|label| {
        ui.painter()
            .layout_no_wrap(label.to_owned(), font.clone(), color::INK)
            .size()
            .x
    });
    let slash_width = ui
        .painter()
        .layout_no_wrap("/".to_owned(), font.clone(), color::TEXT_3)
        .size()
        .x;
    let layout = heading_layout(origin, widths, slash_width);
    let painter = ui.painter().clone();

    let mut clicked = None;
    for (index, tab) in layout.tabs.iter().enumerate() {
        let response = ui.interact(
            hit_rect(*tab),
            ui.make_persistent_id(("tasks-heading", index)),
            Sense::click(),
        );
        point_cursor(ui, &response);
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, HEADING_LABELS[index]));
        if response.clicked() {
            clicked = Some(tab_at(index));
        }
        let is_active = tab_at(index) == active;
        let colour = if is_active { color::INK } else { color::TEXT_3 };
        let label = painter.layout_no_wrap(HEADING_LABELS[index].to_owned(), font.clone(), colour);
        painter.galley(tab.min, label, colour);
        if is_active {
            painter.rect_filled(
                Rect::from_min_max(Pos2::new(tab.left(), tab.bottom() - UNDERLINE_W), tab.max),
                0.0,
                color::ACCENT,
            );
        }
        focus_ring(ui, &response, *tab, 0.0);
    }
    let slash = painter.layout_no_wrap("/".to_owned(), font, color::TEXT_3);
    painter.galley(layout.slash, slash, color::TEXT_3);
    clicked
}

/// The rows of the open tab, with the row being edited shown as an editing row.
fn visible_rows(ctx: &TasksCtx, state: &TasksUiState) -> Vec<CardRow> {
    let mut rows = card_rows(
        ctx.tasks,
        ctx.today,
        ctx.current_task,
        ctx.tab,
        state.shown_hover(),
    );
    for row in &mut rows {
        if let Some(edit) = state.edit.as_ref().filter(|edit| edit.id == row.id) {
            row.state = RowState::Editing;
            row.view.title = edit.text.clone();
        }
    }
    rows
}

impl TasksUiState {
    /// The row drawn with its actions: the one under the pointer last frame, or
    /// the debug pin.
    fn shown_hover(&self) -> Option<u64> {
        let hovered = self.hovered;
        // The pin wins over the real pointer, so the compare tool's frame is the same every run.
        #[cfg(debug_assertions)]
        let hovered = self.pinned_hover.or(hovered);
        hovered
    }
}

/// Opens the edit field when `ctx.editing` names a different open task, and
/// closes it when the screen no longer asks for one.
fn sync_edit(ctx: &TasksCtx, state: &mut TasksUiState) {
    let wanted = ctx.editing.filter(|id| {
        ctx.tasks
            .get(*id)
            .is_some_and(|task| task.done_at.is_none())
    });
    if state.edit.as_ref().map(|edit| edit.id) == wanted {
        return;
    }
    let edit = wanted.map(|id| Edit {
        id,
        text: ctx
            .tasks
            .get(id)
            .map(|task| task.title.clone())
            .unwrap_or_default(),
    });
    #[cfg(debug_assertions)]
    let edit = edit.map(|edit| match state.debug_edit_title.take() {
        Some(text) => Edit { text, ..edit },
        None => edit,
    });
    state.focus_edit = edit.is_some();
    state.edit = edit;
}

/// Sends the completion of a row whose fade is over (see `start_fade`).
fn finish_fade(
    ctx: &egui::Context,
    screen: &TasksCtx,
    state: &mut TasksUiState,
    changes: &mut Vec<TaskChange>,
) {
    let Some(fade) = state.leaving else {
        return;
    };
    if fade_alpha(fade.started, screen.now, screen.fade) <= 0.0 {
        state.leaving = None;
        changes.push(TaskChange::Complete(fade.id));
    } else {
        ctx.request_repaint();
    }
}

/// Starts the fade of a row that was completed. One fade runs at a time.
fn start_fade(state: &mut TasksUiState, id: u64, now: Instant) {
    if state.leaving.is_none() {
        state.leaving = Some(Leaving { id, started: now });
    }
}

/// The action that opens (`Some`) or closes (`None`) the edit field of a row on
/// `tab`.
fn edit_action(tab: TaskTab, editing: Option<u64>) -> Action {
    Action::Go(Screen::Tasks { tab, editing })
}

/// What one row asked for, and where it is on screen.
struct RowOutcome {
    action: Option<Action>,
    hovered: bool,
    /// The row's rectangle, for an open row (the drop line needs it).
    open_rect: Option<Rect>,
}

/// The rows, in a scroll area inside `rect`. Returns the action of the first row
/// that asked for one.
fn list(
    ui: &mut Ui,
    rect: Rect,
    rows: Vec<CardRow>,
    ctx: &TasksCtx,
    state: &mut TasksUiState,
    changes: &mut Vec<TaskChange>,
) -> Option<Action> {
    let mut action = None;
    let mut hovered = None;
    let mut open: Vec<(u64, Rect)> = Vec::new();
    at(ui, rect, |ui| {
        // The design shows no scroll bar; the wheel still scrolls the rows.
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .scroll_bar_visibility(ScrollBarVisibility::AlwaysHidden)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for (index, row) in rows.into_iter().enumerate() {
                    if index > 0 {
                        ui.add_space(ROW_GAP);
                    }
                    let id = row.id;
                    let outcome = draw_row(ui, row, ctx, state, changes);
                    if outcome.hovered {
                        hovered = Some(id);
                    }
                    if let Some(rect) = outcome.open_rect {
                        open.push((id, rect));
                    }
                    action = action.or(outcome.action);
                }
                drop_line(ui, ctx, state, changes, &open);
            });
    });
    state.hovered = hovered;
    action
}

/// Draws one row and turns what it reports into changes, or an action.
fn draw_row(
    ui: &mut Ui,
    row: CardRow,
    ctx: &TasksCtx,
    state: &mut TasksUiState,
    changes: &mut Vec<TaskChange>,
) -> RowOutcome {
    let id = row.id;
    let is_open = row.state != RowState::Done;
    let editing = state.edit.as_ref().is_some_and(|edit| edit.id == id);
    let fading = state.leaving.filter(|fade| fade.id == id);
    let mut view = row.view;

    let out = match fading {
        Some(fade) => {
            ui.scope(|ui| {
                ui.multiply_opacity(fade_alpha(fade.started, ctx.now, ctx.fade));
                task_row(ui, &mut view, row.state, &mut state.shapes)
            })
            .inner
        }
        None => task_row(ui, &mut view, row.state, &mut state.shapes),
    };
    let rect = out.response.rect;
    let hovered = ui.rect_contains_pointer(rect);
    let mut action = None;

    if editing {
        if let Some(edit) = state.edit.as_mut() {
            edit.text = view.title.clone();
        }
        if std::mem::take(&mut state.focus_edit) {
            ui.memory_mut(|memory| memory.request_focus(out.response.id.with("title")));
        }
    }

    // A row that is fading out takes no more input.
    if fading.is_none() {
        match out.action {
            Some(TaskAction::Complete) => start_fade(state, id, ctx.now),
            Some(TaskAction::Select) => changes.push(TaskChange::Select(id)),
            Some(TaskAction::Delete) => changes.push(TaskChange::Delete(id)),
            Some(TaskAction::Edit) => action = Some(edit_action(ctx.tab, Some(id))),
            Some(TaskAction::Submit) => action = submit(state, changes, id, ctx.tab),
            Some(TaskAction::Cancel) => {
                state.edit = None;
                action = Some(edit_action(ctx.tab, None));
            }
            None => {}
        }

        if row.state == RowState::Done
            && out.response.clicked()
            && out
                .response
                .interact_pointer_pos()
                .is_some_and(|pos| task_row::layout(rect, RowState::Done).dot.contains(pos))
        {
            changes.push(TaskChange::Uncomplete(id));
        }

        if is_open && !editing {
            if out.response.double_clicked() {
                action = Some(edit_action(ctx.tab, Some(id)));
            }
            // Ctrl+Enter on a focused row completes it, as a click on the dot does.
            let dot_focused =
                ui.memory(|memory| memory.focused()) == Some(out.response.id.with("dot"));
            let ctrl_enter =
                ui.input(|input| input.modifiers.command && input.key_pressed(Key::Enter));
            if dot_focused && ctrl_enter {
                start_fade(state, id, ctx.now);
            }
            if let Some(grip) = task_row::layout(rect, RowState::Normal).grip {
                // A pointer drag handle, not a keyboard control: `Sense::DRAG`
                // (unlike `Sense::drag()`) does not take a Tab stop, and there
                // is no button role or focus ring for a glyph that is invisible
                // until the actions are shown.
                let response = ui.interact(
                    task_row::action_hit(grip),
                    out.response.id.with("grip"),
                    Sense::DRAG,
                );
                point_cursor(ui, &response);
                if response.drag_started() {
                    state.drag = Some(id);
                }
            }
        }
    }

    RowOutcome {
        action,
        hovered,
        open_rect: is_open.then_some(rect),
    }
}

/// Enter in the edit field. A title is saved; an empty one is refused and the
/// field keeps focus.
fn submit(
    state: &mut TasksUiState,
    changes: &mut Vec<TaskChange>,
    id: u64,
    tab: TaskTab,
) -> Option<Action> {
    let text = state
        .edit
        .as_ref()
        .map(|edit| edit.text.clone())
        .unwrap_or_default();
    if tasks::accepts_title(&text) {
        changes.push(TaskChange::Rename {
            id,
            title: text.trim().to_owned(),
        });
        state.edit = None;
        Some(edit_action(tab, None))
    } else {
        state.focus_edit = true;
        None
    }
}

/// While a row is dragged, draws the 2 px drop line at its slot and, on release,
/// sends the move. The slots are the open rows' rectangles, top to bottom.
fn drop_line(
    ui: &Ui,
    ctx: &TasksCtx,
    state: &mut TasksUiState,
    changes: &mut Vec<TaskChange>,
    open: &[(u64, Rect)],
) {
    let Some(dragged) = state.drag else {
        return;
    };
    let Some(from) = open.iter().position(|(id, _)| *id == dragged) else {
        state.drag = None;
        return;
    };
    let released = ui.input(|input| input.pointer.primary_released());
    let Some(pointer) = ui.input(|input| input.pointer.interact_pos()) else {
        if released {
            state.drag = None;
        }
        return;
    };
    let rects: Vec<Rect> = open.iter().map(|(_, rect)| *rect).collect();
    let slot = drop_index(pointer.y, &rects);
    let y = match rects.get(slot) {
        Some(below) => below.top() - ROW_GAP / 2.0,
        None => rects[rects.len() - 1].bottom() + ROW_GAP / 2.0,
    };
    let line = Rect::from_min_size(
        Pos2::new(rects[0].left(), y - DROP_LINE / 2.0),
        Vec2::new(rects[0].width(), DROP_LINE),
    );
    ui.painter().rect_filled(line, 0.0, color::ACCENT);

    if released {
        state.drag = None;
        let index = final_index(from, slot);
        if index != from && ctx.tab == TaskTab::ToDo {
            changes.push(TaskChange::MoveTo { id: dragged, index });
        }
    }
}

/// Runs `add` in a child `Ui` that covers `rect`, so widgets land where the
/// layout put them.
fn at<R>(ui: &mut Ui, rect: Rect, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.scope_builder(UiBuilder::new().max_rect(rect), add).inner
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
    use std::time::Duration;

    use chrono::{DateTime, Local, NaiveDate, TimeZone};
    use eframe::egui::Event;

    use super::*;
    use crate::theme::motion;
    use crate::widgets::test_support::{self, click_events, key_events};

    const SIZE: Vec2 = Vec2::new(483.0, 640.0);
    /// The body below the 56 px top bar of a 483 × 640 window.
    const BODY: Rect = Rect::from_min_max(Pos2::new(0.0, 56.0), Pos2::new(483.0, 640.0));

    fn day() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, 2).unwrap()
    }

    fn at_hour(hour: u32, minute: u32) -> DateTime<Local> {
        Local
            .with_ymd_and_hms(2026, 12, 2, hour, minute, 0)
            .single()
            .unwrap()
    }

    /// Runs one frame of the screen at `time` seconds into the test.
    fn frame(
        ctx: &egui::Context,
        state: &mut TasksUiState,
        list: &TaskList,
        tab: TaskTab,
        editing: Option<u64>,
        time: f64,
        events: Vec<Event>,
    ) -> (Option<Action>, Vec<TaskChange>) {
        let (action, changes, _) = frame_with_output(ctx, state, list, tab, editing, time, events);
        (action, changes)
    }

    /// Like [`frame`], and also returns the frame's output, so a test can read
    /// the accessibility tree.
    fn frame_with_output(
        ctx: &egui::Context,
        state: &mut TasksUiState,
        list: &TaskList,
        tab: TaskTab,
        editing: Option<u64>,
        time: f64,
        events: Vec<Event>,
    ) -> (Option<Action>, Vec<TaskChange>, egui::FullOutput) {
        let mut out: (Option<Action>, Vec<TaskChange>) = (None, Vec::new());
        let (_, output) = test_support::frame_output(ctx, SIZE, time, events, |ui| {
            let screen = TasksCtx {
                tasks: list,
                today: day(),
                now: Instant::now(),
                current_task: None,
                tab,
                editing,
                fade: motion::STATE,
            };
            let mut changes = Vec::new();
            let action = show(ui, BODY, &screen, state, &mut changes);
            out = (action, changes);
        });
        (out.0, out.1, output)
    }

    /// Twenty frames of the screen, so the layout settles.
    fn settle_screen(
        ctx: &egui::Context,
        state: &mut TasksUiState,
        list: &TaskList,
        tab: TaskTab,
        editing: Option<u64>,
    ) {
        for step in 0..20 {
            frame(
                ctx,
                state,
                list,
                tab,
                editing,
                f64::from(step) * 0.1,
                Vec::new(),
            );
        }
    }

    fn sample_list() -> TaskList {
        let mut list = TaskList::default();
        list.add("Write the report", day()).unwrap();
        list.add("Read for 30 minutes", day()).unwrap();
        list
    }

    /// The focused widget's accessible name and bounds from a frame's tree.
    fn focused_stop(output: &egui::FullOutput) -> (Option<String>, Rect) {
        let update = output
            .platform_output
            .accesskit_update
            .as_ref()
            .expect("accesskit is enabled for this test");
        let node = update
            .nodes
            .iter()
            .find(|(id, _)| *id == update.focus)
            .map(|(_, node)| node)
            .expect("the focused node is in the tree");
        let bounds = node.bounds().expect("the focused node has bounds");
        (
            node.label().map(str::to_owned),
            Rect::from_min_max(
                Pos2::new(bounds.x0 as f32, bounds.y0 as f32),
                Pos2::new(bounds.x1 as f32, bounds.y1 as f32),
            ),
        )
    }

    /// The visible focus rings (2 px `ACCENT_SOFT` outlines) a frame drew.
    fn focus_ring_rects(output: &egui::FullOutput) -> Vec<Rect> {
        fn collect(shape: &egui::Shape, out: &mut Vec<Rect>) {
            match shape {
                egui::Shape::Rect(rect)
                    if rect.stroke.color == color::ACCENT_SOFT
                        && (rect.stroke.width - crate::widgets::FOCUS_RING_WIDTH).abs()
                            < f32::EPSILON =>
                {
                    out.push(rect.rect);
                }
                egui::Shape::Vec(shapes) => {
                    for shape in shapes {
                        collect(shape, out);
                    }
                }
                _ => {}
            }
        }
        let mut rings = Vec::new();
        for clipped in &output.shapes {
            collect(&clipped.shape, &mut rings);
        }
        rings
    }

    #[test]
    fn heading_tabs_are_named_and_have_32_px_hit_targets() {
        let ctx = test_support::ctx();
        ctx.enable_accesskit();
        let list = sample_list();
        let mut state = TasksUiState::default();
        settle_screen(&ctx, &mut state, &list, TaskTab::ToDo, None);
        let (_, _, output) = frame_with_output(
            &ctx,
            &mut state,
            &list,
            TaskTab::ToDo,
            None,
            3.0,
            Vec::new(),
        );
        let labels = test_support::labels(&output);
        for expected in ["To-do", "Completed"] {
            assert!(
                labels.iter().any(|label| label == expected),
                "missing label {expected:?} in {labels:?}"
            );
        }

        for (step, expected) in [(0, "To-do"), (1, "Completed")] {
            let (_, _, output) = frame_with_output(
                &ctx,
                &mut state,
                &list,
                TaskTab::ToDo,
                None,
                3.1 + f64::from(step) * 0.1,
                key_events(Key::Tab),
            );
            let (label, rect) = focused_stop(&output);
            assert_eq!(label.as_deref(), Some(expected));
            assert!(
                rect.width() >= crate::widgets::MIN_HIT && rect.height() >= crate::widgets::MIN_HIT,
                "{expected} hit target {rect:?} is smaller than 32 × 32"
            );
        }
    }

    #[test]
    fn the_reorder_grip_is_not_a_focus_stop_and_gets_no_ring() {
        let ctx = test_support::ctx();
        ctx.enable_accesskit();
        let list = sample_list();
        let mut state = TasksUiState::default();
        settle_screen(&ctx, &mut state, &list, TaskTab::ToDo, None);

        // Two heading tabs, the input, the first row's dot, Edit and Delete,
        // then the second row's dot: the grip is not a Tab stop.
        let mut labels = Vec::new();
        let mut rings = Vec::new();
        let mut delete_center = None;
        for step in 0..7 {
            let (_, _, output) = frame_with_output(
                &ctx,
                &mut state,
                &list,
                TaskTab::ToDo,
                None,
                3.0 + f64::from(step) * 0.1,
                key_events(Key::Tab),
            );
            let (label, rect) = focused_stop(&output);
            if label.as_deref() == Some("Delete task") {
                delete_center = Some(rect.center());
            }
            assert!(
                !test_support::labels(&output)
                    .iter()
                    .any(|label| label == "Reorder task"),
                "the grip must have no button role in the accessibility tree"
            );
            labels.push(label);
            rings.extend(focus_ring_rects(&output));
        }
        assert!(
            !labels
                .iter()
                .any(|label| label.as_deref() == Some("Reorder task")),
            "the pointer-only grip must not be a focus stop: {labels:?}"
        );
        assert_eq!(labels[5].as_deref(), Some("Delete task"));
        assert_eq!(
            labels[6].as_deref(),
            Some("Complete task"),
            "Tab goes from Delete to the next row's dot"
        );

        // The grip is one column right of Delete. No ring may cover it: the
        // glyph is not painted until the pointer or focus shows the actions.
        let delete = delete_center.expect("the Delete stop was reached");
        let grip_center = Pos2::new(delete.x + task_row::ACTION_HIT, delete.y);
        assert!(
            !rings.is_empty(),
            "the focused buttons drew rings, so the check is meaningful"
        );
        assert!(
            rings.iter().all(|ring| !ring.contains(grip_center)),
            "a ring was drawn around the unpainted grip: {rings:?}"
        );
    }

    #[test]
    fn summary_strings_match_the_design_and_the_singular_forms() {
        let mut list = TaskList::default();
        assert_eq!(
            summary_text(TaskTab::ToDo, &list, day()),
            "0 tasks · 0 pomodoros"
        );

        // The design's sample: six tasks and nine pomodoros in all (screen 7).
        for (title, pomodoros) in [("A", 2), ("B", 1), ("C", 2), ("D", 1), ("E", 0), ("F", 3)] {
            let id = list.add(title, day()).unwrap();
            for _ in 0..pomodoros {
                list.add_pomodoro(id).unwrap();
            }
        }
        assert_eq!(
            summary_text(TaskTab::ToDo, &list, day()),
            "6 tasks · 9 pomodoros"
        );

        let mut single = TaskList::default();
        let id = single.add("One", day()).unwrap();
        single.add_pomodoro(id).unwrap();
        assert_eq!(
            summary_text(TaskTab::ToDo, &single, day()),
            "1 task · 1 pomodoro"
        );
        single.complete(id, at_hour(9, 0)).unwrap();
        assert_eq!(
            summary_text(TaskTab::Completed, &single, day()),
            "1 done · 1 pomodoro"
        );
        assert_eq!(
            summary_text(TaskTab::ToDo, &single, day()),
            "0 tasks · 0 pomodoros"
        );
    }

    #[test]
    fn card_holds_five_rows_and_grows_for_an_editing_row() {
        // Screen 7: six rows of 48 px show five; the card is 308 px tall.
        let six = [48.0; 6];
        assert_eq!(card_height(&six), 308.0);
        // Screen 17: the second row is the 51 px editing row, so the card is 311 px.
        let editing = [48.0, 51.0, 48.0, 48.0, 48.0, 48.0];
        assert_eq!(card_height(&editing), 311.0);
        assert_eq!(card_height(&[]), 52.0, "no rows: the summary and the pads");
    }

    #[test]
    fn layout_matches_screen_7() {
        let heights = [48.0; 6];
        let places = layout(BODY, &heights);
        assert_eq!(
            places.heading,
            Pos2::new(40.0, 56.0),
            "tabs at the content top"
        );
        assert_eq!(
            places.input,
            Rect::from_min_size(Pos2::new(40.0, 96.0), Vec2::new(403.0, 40.0))
        );
        assert_eq!(
            places.card,
            Rect::from_min_max(Pos2::new(40.0, 150.0), Pos2::new(443.0, 458.0)),
            "the card is 308 px tall, from 94 px below the content top"
        );
        assert_eq!(places.summary, Pos2::new(60.0, 166.0));
        assert_eq!(
            places.list,
            Rect::from_min_max(Pos2::new(52.0, 190.0), Pos2::new(431.0, 446.0)),
            "rows start 40 px below the card and stop 12 px above its bottom"
        );
    }

    #[test]
    fn heading_positions_match_screen_7() {
        // "To-do" is 45 px, "Completed" 82 px, the "/" 6 px wide.
        let heading = heading_layout(Pos2::ZERO, [45.0, 82.0], 6.0);
        assert_eq!(
            heading.tabs[0],
            Rect::from_min_size(Pos2::ZERO, Vec2::new(45.0, 26.0))
        );
        assert_eq!(heading.slash, Pos2::new(53.0, 0.0));
        assert_eq!(heading.tabs[1].left(), 67.0);
        assert_eq!(heading.tabs[1].right(), 149.0, "the heading is 149 px wide");
    }

    #[test]
    fn drop_index_counts_the_rows_above_the_pointer() {
        // Rows 48 px tall, 4 px apart: their centres are 64, 116 and 168.
        let rows = [
            Rect::from_min_size(Pos2::new(0.0, 40.0), Vec2::new(10.0, 48.0)),
            Rect::from_min_size(Pos2::new(0.0, 92.0), Vec2::new(10.0, 48.0)),
            Rect::from_min_size(Pos2::new(0.0, 144.0), Vec2::new(10.0, 48.0)),
        ];
        assert_eq!(drop_index(0.0, &rows), 0, "above the first row");
        assert_eq!(drop_index(60.0, &rows), 0, "above the first row's centre");
        assert_eq!(drop_index(70.0, &rows), 1, "below the first centre");
        assert_eq!(drop_index(120.0, &rows), 2);
        assert_eq!(drop_index(500.0, &rows), 3, "below the last row");
        assert_eq!(drop_index(70.0, &[]), 0, "no rows");
    }

    #[test]
    fn final_index_accounts_for_the_row_taken_out() {
        assert_eq!(final_index(0, 0), 0, "dropped where it was");
        assert_eq!(final_index(1, 1), 1, "dropped where it was");
        assert_eq!(final_index(0, 2), 1, "below the second row ends second");
        assert_eq!(final_index(2, 0), 0, "to the top");
        assert_eq!(final_index(0, 3), 2, "to the bottom of three");
    }

    #[test]
    fn fade_runs_from_full_to_none_over_its_duration() {
        let t0 = Instant::now();
        let d = motion::STATE;
        assert!((fade_alpha(t0, t0, d) - 1.0).abs() < 1e-6);
        let half = t0 + Duration::from_secs_f32(d / 2.0);
        assert!((fade_alpha(t0, half, d) - 0.5).abs() < 1e-3);
        assert_eq!(fade_alpha(t0, t0 + Duration::from_secs(1), d), 0.0);
    }

    #[test]
    fn completing_moves_a_row_to_completed_and_back() {
        let mut list = sample_list();
        list.complete(1, at_hour(9, 40)).unwrap();
        let to_do: Vec<u64> = card_rows(&list, day(), None, TaskTab::ToDo, None)
            .iter()
            .map(|row| row.id)
            .collect();
        let done: Vec<u64> = card_rows(&list, day(), None, TaskTab::Completed, None)
            .iter()
            .map(|row| row.id)
            .collect();
        assert_eq!(to_do, vec![2], "the open list loses the row");
        assert_eq!(done, vec![1], "the completed list gains it");

        list.uncomplete(1).unwrap();
        let to_do: Vec<u64> = card_rows(&list, day(), None, TaskTab::ToDo, None)
            .iter()
            .map(|row| row.id)
            .collect();
        assert_eq!(to_do, vec![2, 1], "it comes back at the end");
        assert!(card_rows(&list, day(), None, TaskTab::Completed, None).is_empty());
    }

    #[test]
    fn edit_save_renames_the_task_and_enter_closes_the_field() {
        let ctx = test_support::ctx();
        let list = sample_list();
        let mut state = TasksUiState::default();
        settle_screen(&ctx, &mut state, &list, TaskTab::ToDo, Some(1));

        let (none, changes) = frame(
            &ctx,
            &mut state,
            &list,
            TaskTab::ToDo,
            Some(1),
            3.0,
            vec![Event::Text("!".into())],
        );
        assert_eq!(none, None);
        assert!(changes.is_empty(), "typing changes nothing yet");

        let (action, changes) = frame(
            &ctx,
            &mut state,
            &list,
            TaskTab::ToDo,
            Some(1),
            3.1,
            key_events(Key::Enter),
        );
        assert_eq!(action, Some(edit_action(TaskTab::ToDo, None)));
        assert_eq!(
            changes,
            vec![TaskChange::Rename {
                id: 1,
                title: "Write the report!".into()
            }]
        );
    }

    #[test]
    fn edit_cancel_keeps_the_title() {
        let ctx = test_support::ctx();
        let list = sample_list();
        let mut state = TasksUiState::default();
        settle_screen(&ctx, &mut state, &list, TaskTab::ToDo, Some(1));

        frame(
            &ctx,
            &mut state,
            &list,
            TaskTab::ToDo,
            Some(1),
            3.0,
            vec![Event::Text("!".into())],
        );
        let (action, changes) = frame(
            &ctx,
            &mut state,
            &list,
            TaskTab::ToDo,
            Some(1),
            3.1,
            key_events(Key::Escape),
        );
        assert_eq!(action, Some(edit_action(TaskTab::ToDo, None)));
        assert!(changes.is_empty(), "Esc renames nothing");
    }

    #[test]
    fn an_empty_title_is_refused_and_the_field_stays_open() {
        let ctx = test_support::ctx();
        let list = sample_list();
        let mut state = TasksUiState::default();
        settle_screen(&ctx, &mut state, &list, TaskTab::ToDo, Some(1));

        // Clear the title: select all, then delete.
        let select_all = vec![Event::Key {
            key: Key::A,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::COMMAND,
        }];
        frame(
            &ctx,
            &mut state,
            &list,
            TaskTab::ToDo,
            Some(1),
            3.0,
            select_all,
        );
        frame(
            &ctx,
            &mut state,
            &list,
            TaskTab::ToDo,
            Some(1),
            3.1,
            key_events(Key::Delete),
        );
        let (action, changes) = frame(
            &ctx,
            &mut state,
            &list,
            TaskTab::ToDo,
            Some(1),
            3.2,
            key_events(Key::Enter),
        );
        assert_eq!(action, None, "a blank title keeps the field open");
        assert!(changes.is_empty());
        assert_eq!(state.edit.as_ref().map(|edit| edit.id), Some(1));
    }

    #[test]
    fn clicking_completed_opens_the_completed_tab() {
        let ctx = test_support::ctx();
        let list = sample_list();
        let mut state = TasksUiState::default();
        settle_screen(&ctx, &mut state, &list, TaskTab::ToDo, None);

        // The second heading label: its left edge is 67 px into the heading.
        let on_completed = Pos2::new(40.0 + 67.0 + 20.0, 56.0 + 10.0);
        let (action, _) = frame(
            &ctx,
            &mut state,
            &list,
            TaskTab::ToDo,
            None,
            3.0,
            click_events(on_completed),
        );
        assert_eq!(
            action,
            Some(Action::Go(Screen::Tasks {
                tab: TaskTab::Completed,
                editing: None
            }))
        );
    }

    #[test]
    fn clicking_the_tick_of_a_done_row_uncompletes_it() {
        let ctx = test_support::ctx();
        let mut list = sample_list();
        list.complete(1, at_hour(9, 40)).unwrap();
        let mut state = TasksUiState::default();
        settle_screen(&ctx, &mut state, &list, TaskTab::Completed, None);

        // The first done row: its dot sits 16 px in from the list's left edge,
        // at the middle of the row, which starts at the list's top.
        let row = Rect::from_min_size(Pos2::new(52.0, 190.0), Vec2::new(ROW_W, 48.0));
        let tick = task_row::layout(row, RowState::Done).dot.center();
        let (_, changes) = frame(
            &ctx,
            &mut state,
            &list,
            TaskTab::Completed,
            None,
            3.0,
            click_events(tick),
        );
        assert_eq!(changes, vec![TaskChange::Uncomplete(1)]);
    }

    #[test]
    fn completing_waits_for_the_fade_before_the_change_is_sent() {
        let base = Instant::now();
        let mut state = TasksUiState {
            leaving: Some(Leaving {
                id: 1,
                started: base,
            }),
            ..TasksUiState::default()
        };
        let mut changes = Vec::new();

        let ctx = egui::Context::default();
        let during = base + Duration::from_secs_f32(motion::STATE / 2.0);
        finish_fade(
            &ctx,
            &TasksCtx {
                tasks: &TaskList::default(),
                today: day(),
                now: during,
                current_task: None,
                tab: TaskTab::ToDo,
                editing: None,
                fade: motion::STATE,
            },
            &mut state,
            &mut changes,
        );
        assert!(changes.is_empty(), "still fading");
        assert!(state.leaving.is_some());

        let after = base + Duration::from_secs_f32(motion::STATE + 0.01);
        finish_fade(
            &ctx,
            &TasksCtx {
                tasks: &TaskList::default(),
                today: day(),
                now: after,
                current_task: None,
                tab: TaskTab::ToDo,
                editing: None,
                fade: motion::STATE,
            },
            &mut state,
            &mut changes,
        );
        assert_eq!(changes, vec![TaskChange::Complete(1)]);
        assert!(state.leaving.is_none());
    }
}
