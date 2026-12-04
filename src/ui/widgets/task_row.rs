//! Task row (screens 1 and 16): a dot, a title and a meta line. The dot is
//! `ACCENT` (a 2 px `ACCENT_SOFT` ring when the row is the current task). On
//! hover, or when a button in the row has keyboard focus, the row shows Edit,
//! Delete and a Grip. Done rows show a tick and Delete only, and their title
//! is struck through.
//!
//! The title wraps when the row shows its actions (screen 1's hover row), so a
//! row can be taller than one line. `height` gives the height before drawing.
//!
//! Editing shows the title as a single-line field on a Paper row with a
//! 1.5 px Primary stroke. Enter submits and Esc cancels; the caller decides
//! what that means for the task.

use eframe::egui::{
    self, Color32, Id, Key, Pos2, Rect, Response, Role, Sense, Stroke, StrokeKind, TextEdit, Ui,
    UiBuilder, Vec2, WidgetInfo,
};

use crate::brush::ShapeCache;
use crate::icons::{self, Icon};
use crate::theme::{color, icon, opacity, radius, space, type_};

use super::{
    dot_fill, focus_ring, hit_rect, paint_mesh, point_cursor, ppp, with_alpha, EDIT_STROKE, MIN_HIT,
};

/// Clickable size of each action, and the distance between their centres.
/// Not a token: it matches the 22 px step of the design's hover icons.
pub const ACTION_HIT: f32 = 22.0;
const ACTION_STEP: f32 = 22.0;
/// Glyph size for the dot, the actions and the grip.
const GLYPH: f32 = icon::S;
/// The task dot's diameter (screen 16), the same as the timer's task line.
const DOT: f32 = 10.0;
/// The dot's centre, from the row's left edge (screen 1: 16 px).
const DOT_X: f32 = space::S * 2.0;
/// Where the title starts, from the row's left edge: the dot's right edge plus
/// 11 px (screen 1 puts the title at x 244 for a row at x 212).
const TEXT_X: f32 = 32.0;
/// Gap between the last glyph and the row's right edge.
const RIGHT_PAD: f32 = space::S;
/// Space above the title and below the meta line.
const PAD_Y: f32 = space::S;
/// Ring around the current task's dot: 2 px wide, 2 px outside the dot.
const CURRENT_RING: f32 = 2.0;
const CURRENT_GAP: f32 = 2.0;
/// The brush's dot sits 1 px above the row's centre; screen 1 has it on the centre.
const DOT_DROP: f32 = 1.0;
/// The meta line starts 2 px under the title's line box (screens 1, 7 and 8: the
/// title box is 8–24 and the meta box 26–40 in a 48 px row).
const META_DROP: f32 = 2.0;
/// What the editing row says under the field (screen 17).
pub const EDIT_HINT: &str = "Enter to save · Esc to cancel";

/// The text a row shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaskView {
    pub title: String,
    pub meta: String,
    /// The current task: its dot gets the ring.
    pub current: bool,
}

/// How a row looks and what it accepts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowState {
    Normal,
    /// Actions shown, as when the pointer is over the row.
    Hover,
    /// The title is a text field.
    Editing,
    /// Completed: tick icon, struck title, Delete only.
    Done,
}

/// What the user asked for in a row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskAction {
    /// A click on the dot of an open task.
    Complete,
    /// A click on the row itself (not on a button).
    Select,
    Edit,
    Delete,
    /// Enter in the editing field.
    Submit,
    /// Esc in the editing field.
    Cancel,
}

pub struct TaskRowResponse {
    pub response: Response,
    pub action: Option<TaskAction>,
}

/// Where each part of a row sits. Pure, so tests can find the buttons.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RowLayout {
    /// The dot's click area (its glyph is centred in it).
    pub dot: Rect,
    /// Left edge of the title and meta text.
    pub text_x: f32,
    /// Right edge the title wraps at.
    pub text_right: f32,
    pub edit: Option<Rect>,
    pub delete: Rect,
    pub grip: Option<Rect>,
}

/// The row's layout for `rect` and `state`.
pub fn layout(rect: Rect, state: RowState) -> RowLayout {
    let mid = rect.center().y;
    let show_grip = state != RowState::Done;

    let dot = Rect::from_center_size(Pos2::new(rect.left() + DOT_X, mid), Vec2::splat(ACTION_HIT));
    // The grip's glyph ends `RIGHT_PAD` from the right edge.
    let grip_x = rect.right() - RIGHT_PAD - GLYPH / 2.0;
    let grip =
        show_grip.then(|| Rect::from_center_size(Pos2::new(grip_x, mid), Vec2::splat(GLYPH)));
    // A done row has no grip, so its Delete takes the grip's place (screen 8).
    let delete_x = if show_grip {
        grip_x - ACTION_STEP
    } else {
        grip_x
    };
    let delete = action_at(delete_x, mid);
    let edit = show_grip.then(|| action_at(grip_x - 2.0 * ACTION_STEP, mid));

    let shown_left = edit.unwrap_or(delete).left();
    let text_right = match state {
        RowState::Hover => shown_left - space::XS,
        _ => rect.right() - RIGHT_PAD,
    };
    // The editing row is drawn with its 1.5 px stroke inside the row, so its
    // text starts that much further in (screen 17).
    let inset = if state == RowState::Editing {
        EDIT_STROKE
    } else {
        0.0
    };

    RowLayout {
        dot,
        text_x: rect.left() + TEXT_X + inset,
        text_right,
        edit,
        delete,
        grip,
    }
}

fn action_at(centre_x: f32, mid: f32) -> Rect {
    Rect::from_center_size(Pos2::new(centre_x, mid), Vec2::splat(ACTION_HIT))
}

/// The interactive area of one row action: its own column, 1 px narrower than
/// the column so two touching columns do not count as overlapping, and at
/// least [`MIN_HIT`] tall.
pub fn action_hit(rect: Rect) -> Rect {
    Rect::from_center_size(
        rect.center(),
        Vec2::new((rect.width() - 1.0).max(1.0), rect.height().max(MIN_HIT)),
    )
}

/// Number of lines `title` takes when the row is `width` wide in `state`.
fn title_lines(ui: &Ui, title: &str, width: f32, state: RowState) -> usize {
    let origin = Rect::from_min_size(Pos2::ZERO, Vec2::new(width, 0.0));
    let parts = layout(origin, state);
    let wrap = (parts.text_right - parts.text_x).max(1.0);
    let galley = ui
        .painter()
        .layout(title.to_owned(), type_::CAPTION.font_id(), color::INK, wrap);
    galley.rows.len().max(1)
}

/// The row's height for a title of `lines` lines: padding, the title, the gap
/// to the meta line, the meta line and padding. One line gives 48 px, two lines
/// 64 px (screens 1, 7 and 8).
fn height_for(lines: usize) -> f32 {
    2.0 * PAD_Y + lines as f32 * type_::CAPTION.line_height + META_DROP + type_::MICRO.line_height
}

/// The height `task_row` will take for `title` in a row `width` wide.
pub fn height(ui: &Ui, title: &str, width: f32, state: RowState) -> f32 {
    let lines_state = if state == RowState::Editing {
        RowState::Normal
    } else {
        state
    };
    let base = height_for(title_lines(ui, title, width, lines_state));
    // The stroke sits inside the row, so an editing row is 1.5 px taller on each side.
    if state == RowState::Editing {
        base + 2.0 * EDIT_STROKE
    } else {
        base
    }
}

/// Draw a task row. `task.title` is edited in place while the row is in
/// `RowState::Editing`. The row fills the available width.
pub fn task_row(
    ui: &mut Ui,
    task: &mut TaskView,
    state: RowState,
    cache: &mut ShapeCache,
) -> TaskRowResponse {
    let width = ui.available_width();
    let size = Vec2::new(width, height(ui, &task.title, width, state));
    let (rect, row) = ui.allocate_exact_size(size, Sense::CLICK);
    let painter = ui.painter().clone();
    let parts = layout(rect, state);
    let hovered = ui.rect_contains_pointer(rect);

    if state == RowState::Editing {
        painter.rect_filled(rect, radius::M, color::PAPER);
        // A plain stroke: the hand-drawn outline breaks into dashes at 1.5 px.
        // The design puts the stroke's outer edge on the row's edge (screen 17).
        painter.rect_stroke(
            rect,
            radius::M,
            Stroke::new(EDIT_STROKE, color::ACCENT),
            StrokeKind::Inside,
        );
        // The dot stays, moved in with the text (screen 17). It is not a button here.
        let mesh = dot_fill(cache, "widget.task_row.dot", DOT, ppp(ui), color::ACCENT);
        let centre = parts.dot.center() + Vec2::new(EDIT_STROKE, DOT_DROP);
        paint_mesh(&painter, &mesh, centre, 1.0);
    } else if hovered || state == RowState::Hover {
        painter.rect_filled(rect, radius::M, color::PAPER);
    }

    let action = if state == RowState::Editing {
        edit_title(ui, task, rect, row.id)
    } else {
        draw_text(ui, task, state, &parts, rect);
        // The dot is always there, so the row can be reached by Tab. The rest
        // appear on hover, or while one of them has keyboard focus.
        let dot = dot(ui, &parts, task.current, state, row.id, cache);
        let show_actions = hovered || state == RowState::Hover || focus_in_row(ui, row.id);
        let rest = actions(ui, &parts, row.id, show_actions);
        let clicked_row = (row.clicked() && state != RowState::Done).then_some(TaskAction::Select);
        dot.or(rest).or(clicked_row)
    };

    TaskRowResponse {
        response: row,
        action,
    }
}

/// The dot: a Complete button on open tasks, a plain tick on done ones. The
/// current task's dot has a ring.
fn dot(
    ui: &mut Ui,
    parts: &RowLayout,
    current: bool,
    state: RowState,
    row_id: Id,
    cache: &mut ShapeCache,
) -> Option<TaskAction> {
    if state == RowState::Done {
        paint_glyph(ui, Icon::TaskDone, parts.dot, color::ICON_MUTED);
        return None;
    }
    let button = button(
        ui,
        parts.dot,
        hit_rect(parts.dot),
        row_id.with("dot"),
        "Complete task",
    );
    let centre = parts.dot.center() + Vec2::new(0.0, DOT_DROP);
    if current {
        ui.painter().circle_stroke(
            centre,
            DOT / 2.0 + CURRENT_GAP + CURRENT_RING / 2.0,
            Stroke::new(CURRENT_RING, color::ACCENT_SOFT),
        );
    }
    let mesh = dot_fill(cache, "widget.task_row.dot", DOT, ppp(ui), color::ACCENT);
    paint_mesh(ui.painter(), &mesh, centre, 1.0);
    button.clicked().then_some(TaskAction::Complete)
}

/// Edit, Delete and Grip. Returns the first action clicked.
///
/// The buttons are always registered, so Tab reaches them in order even on a
/// row whose actions are not drawn. egui only sees a focusable widget that was
/// registered before the Tab press, so registering them only when shown would
/// drop focus. They are drawn only when `show` is true. Focus on one of them
/// shows the row's actions, so a hidden button never keeps focus.
fn actions(ui: &mut Ui, parts: &RowLayout, row_id: Id, show: bool) -> Option<TaskAction> {
    let mut action = None;
    if let Some(edit_rect) = parts.edit {
        let edit = button(
            ui,
            edit_rect,
            action_hit(edit_rect),
            row_id.with("edit"),
            "Edit task",
        );
        if show {
            paint_glyph(ui, Icon::Edit, edit_rect, color::TEXT_2);
        }
        if edit.clicked() {
            action.get_or_insert(TaskAction::Edit);
        }
    }
    let delete = button(
        ui,
        parts.delete,
        action_hit(parts.delete),
        row_id.with("delete"),
        "Delete task",
    );
    if show {
        paint_glyph(ui, Icon::Delete, parts.delete, color::TEXT_2);
    }
    if delete.clicked() {
        action.get_or_insert(TaskAction::Delete);
    }
    if let (true, Some(grip)) = (show, parts.grip) {
        paint_glyph(ui, Icon::Grip, grip, color::TEXT_2);
    }
    action
}

/// A focusable, clickable area for one action, with its focus ring. `hit` is
/// the interactive rectangle: the row actions keep their 22 px column so
/// neighbours never overlap, but grow to [`MIN_HIT`] tall.
fn button(ui: &mut Ui, rect: Rect, hit: Rect, id: Id, label: &str) -> Response {
    let response = ui.interact(hit, id, Sense::click());
    point_cursor(ui, &response);
    let ring = Rect::from_center_size(rect.center(), Vec2::splat(GLYPH));
    focus_ring(ui, &response, ring, GLYPH / 2.0);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
    response
}

/// Paints an icon of `GLYPH` size centred in `area`.
fn paint_glyph(ui: &mut Ui, glyph: Icon, area: Rect, tint: Color32) {
    let glyph_rect = Rect::from_center_size(area.center(), Vec2::splat(GLYPH));
    icons::paint(ui, glyph, GLYPH, tint, glyph_rect);
}

/// True when one of the row's buttons has keyboard focus, so the row keeps its
/// actions on screen while the user tabs through them.
fn focus_in_row(ui: &Ui, row_id: Id) -> bool {
    let focused = ui.memory(|memory| memory.focused());
    focused.is_some_and(|id| {
        [
            row_id.with("dot"),
            row_id.with("edit"),
            row_id.with("delete"),
        ]
        .contains(&id)
    })
}

/// The title (wrapped to the row's text width) and the meta line. A done row
/// strikes the title through.
fn draw_text(ui: &Ui, task: &TaskView, state: RowState, parts: &RowLayout, rect: Rect) {
    let painter = ui.painter();
    let title_color = if state == RowState::Done {
        color::TEXT_2
    } else {
        color::INK
    };
    let wrap = (parts.text_right - parts.text_x).max(1.0);
    let title = painter.layout(
        task.title.clone(),
        type_::CAPTION.font_id(),
        title_color,
        wrap,
    );
    let lines = title.rows.len().max(1);
    let title_pos = Pos2::new(parts.text_x, rect.top() + PAD_Y);
    let title_size = title.size();
    painter.galley(title_pos, title, title_color);
    if state == RowState::Done {
        let strike_y = title_pos.y + type_::CAPTION.line_height / 2.0;
        painter.line_segment(
            [
                Pos2::new(parts.text_x, strike_y),
                Pos2::new(parts.text_x + title_size.x.min(wrap), strike_y),
            ],
            Stroke::new(1.0, with_alpha(color::TEXT_2, opacity::STRIKE)),
        );
    }

    let meta = painter.layout_no_wrap(task.meta.clone(), type_::MICRO.font_id(), color::TEXT_2);
    painter.galley(
        Pos2::new(
            parts.text_x,
            title_pos.y + lines as f32 * type_::CAPTION.line_height + META_DROP,
        ),
        meta,
        color::TEXT_2,
    );
}

/// The title as a single-line field. Enter submits; Esc cancels and gives up focus.
fn edit_title(ui: &mut Ui, task: &mut TaskView, rect: Rect, row_id: Id) -> Option<TaskAction> {
    let parts = layout(rect, RowState::Editing);
    let top = rect.top() + PAD_Y + EDIT_STROKE;
    // The field keeps its text where it was and grows to the minimum hit
    // target: 32 px tall, centred on the line's centre.
    let field = Rect::from_center_size(
        Pos2::new(
            (parts.text_x + rect.right() - RIGHT_PAD - EDIT_STROKE) / 2.0,
            top + type_::CAPTION.line_height / 2.0,
        ),
        Vec2::new(
            rect.right() - RIGHT_PAD - EDIT_STROKE - parts.text_x,
            MIN_HIT,
        ),
    );
    let id = row_id.with("title");
    // A child Ui: the row already reserved its space.
    let mut field_ui = ui.new_child(UiBuilder::new().max_rect(field));
    let response = field_ui.add(
        TextEdit::singleline(&mut task.title)
            .id(id)
            .frame(egui::Frame::NONE)
            .font(type_::CAPTION.font_id())
            .text_color(color::INK)
            .desired_width(field.width())
            .min_size(Vec2::new(field.width(), MIN_HIT))
            .align(egui::Align2::LEFT_CENTER),
    );
    // The hint replaces the meta line while the title is edited (screen 17).
    let painter = ui.painter();
    let hint = painter.layout_no_wrap(EDIT_HINT.to_owned(), type_::MICRO.font_id(), color::TEXT_3);
    painter.galley(
        Pos2::new(parts.text_x, top + type_::CAPTION.line_height + META_DROP),
        hint,
        color::TEXT_3,
    );

    if response.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter)) {
        return Some(TaskAction::Submit);
    }
    // TextEdit gives up focus on Esc itself, so accept either state.
    let escaped = ui.input(|input| input.key_pressed(Key::Escape));
    if escaped && (response.has_focus() || response.lost_focus()) {
        ui.memory_mut(|memory| memory.surrender_focus(id));
        return Some(TaskAction::Cancel);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widgets::test_support::{self, click_events, key_events, settle};
    use eframe::egui::{Event, Vec2};

    const SIZE: Vec2 = Vec2::new(320.0, 200.0);

    fn task() -> TaskView {
        TaskView {
            title: "Write the report".into(),
            meta: "Today · 2 pomodoros".into(),
            current: false,
        }
    }

    /// One frame of a row. Returns the action and the row's rectangle.
    fn frame(
        ctx: &egui::Context,
        cache: &mut ShapeCache,
        task: &mut TaskView,
        state: RowState,
        time: f64,
        events: Vec<egui::Event>,
    ) -> (Option<TaskAction>, Rect) {
        let mut out = (None, Rect::NOTHING);
        test_support::frame(ctx, SIZE, time, events, |ui| {
            let row = task_row(ui, task, state, cache);
            out = (row.action, row.response.rect);
        });
        out
    }

    /// The row's rectangle after the layout settles, with `state` shown.
    fn settled(ctx: &egui::Context, cache: &mut ShapeCache, state: RowState) -> Rect {
        let mut rect = Rect::NOTHING;
        settle(ctx, SIZE, |ui| {
            let mut task = task();
            rect = task_row(ui, &mut task, state, cache).response.rect;
        });
        rect
    }

    #[test]
    fn clicking_the_dot_completes_the_task() {
        let ctx = test_support::ctx();
        let mut cache = ShapeCache::new();
        let rect = settled(&ctx, &mut cache, RowState::Hover);
        let dot = layout(rect, RowState::Hover).dot.center();
        let (action, _) = frame(
            &ctx,
            &mut cache,
            &mut task(),
            RowState::Hover,
            3.0,
            click_events(dot),
        );
        assert_eq!(action, Some(TaskAction::Complete));
    }

    #[test]
    fn clicking_the_title_selects_the_task() {
        let ctx = test_support::ctx();
        let mut cache = ShapeCache::new();
        let rect = settled(&ctx, &mut cache, RowState::Normal);
        let on_title = Pos2::new(
            layout(rect, RowState::Normal).text_x + 20.0,
            rect.center().y,
        );
        let (action, _) = frame(
            &ctx,
            &mut cache,
            &mut task(),
            RowState::Normal,
            3.0,
            click_events(on_title),
        );
        assert_eq!(action, Some(TaskAction::Select));
    }

    #[test]
    fn clicking_edit_and_delete_emit_their_actions() {
        for (edit, expected) in [(true, TaskAction::Edit), (false, TaskAction::Delete)] {
            let ctx = test_support::ctx();
            let mut cache = ShapeCache::new();
            let rect = settled(&ctx, &mut cache, RowState::Hover);
            let parts = layout(rect, RowState::Hover);
            let pos = if edit {
                parts.edit.expect("edit shown").center()
            } else {
                parts.delete.center()
            };
            let (action, _) = frame(
                &ctx,
                &mut cache,
                &mut task(),
                RowState::Hover,
                3.0,
                click_events(pos),
            );
            assert_eq!(action, Some(expected));
        }
    }

    #[test]
    fn keyboard_reaches_complete_edit_and_delete_in_order() {
        let ctx = test_support::ctx();
        let mut cache = ShapeCache::new();
        settled(&ctx, &mut cache, RowState::Normal);

        let mut actions = Vec::new();
        for step in 0..3 {
            let time = 3.0 + f64::from(step) * 0.1;
            let (none, _) = frame(
                &ctx,
                &mut cache,
                &mut task(),
                RowState::Normal,
                time,
                key_events(egui::Key::Tab),
            );
            assert_eq!(none, None);
            let (action, _) = frame(
                &ctx,
                &mut cache,
                &mut task(),
                RowState::Normal,
                time + 0.05,
                key_events(egui::Key::Enter),
            );
            actions.push(action);
        }
        assert_eq!(
            actions,
            vec![
                Some(TaskAction::Complete),
                Some(TaskAction::Edit),
                Some(TaskAction::Delete)
            ]
        );
    }

    #[test]
    fn done_rows_offer_delete_only() {
        let ctx = test_support::ctx();
        let mut cache = ShapeCache::new();
        let rect = settled(&ctx, &mut cache, RowState::Done);
        let parts = layout(rect, RowState::Done);
        assert!(parts.edit.is_none());
        assert!(parts.grip.is_none());
        let (action, _) = frame(
            &ctx,
            &mut cache,
            &mut task(),
            RowState::Done,
            3.0,
            click_events(parts.dot.center()),
        );
        assert_eq!(action, None, "the dot of a done row completes nothing");

        // The actions appear on hover, so hover first, then click Delete.
        let hover = vec![egui::Event::PointerMoved(rect.center())];
        frame(&ctx, &mut cache, &mut task(), RowState::Done, 3.1, hover);
        let (action, _) = frame(
            &ctx,
            &mut cache,
            &mut task(),
            RowState::Done,
            3.2,
            click_events(parts.delete.center()),
        );
        assert_eq!(action, Some(TaskAction::Delete));
    }

    #[test]
    fn enter_submits_and_escape_cancels_an_edit() {
        let ctx = test_support::ctx();
        let mut cache = ShapeCache::new();
        let mut title = task();
        settle(&ctx, SIZE, |ui| {
            task_row(ui, &mut title, RowState::Editing, &mut cache);
        });
        frame(
            &ctx,
            &mut cache,
            &mut title,
            RowState::Editing,
            3.0,
            key_events(egui::Key::Tab),
        );
        frame(
            &ctx,
            &mut cache,
            &mut title,
            RowState::Editing,
            3.1,
            vec![Event::Text("!".into())],
        );
        assert_eq!(title.title, "Write the report!");

        let (action, _) = frame(
            &ctx,
            &mut cache,
            &mut title,
            RowState::Editing,
            3.2,
            key_events(egui::Key::Escape),
        );
        assert_eq!(action, Some(TaskAction::Cancel));

        frame(
            &ctx,
            &mut cache,
            &mut title,
            RowState::Editing,
            3.3,
            key_events(egui::Key::Tab),
        );
        let (action, _) = frame(
            &ctx,
            &mut cache,
            &mut title,
            RowState::Editing,
            3.4,
            key_events(egui::Key::Enter),
        );
        assert_eq!(action, Some(TaskAction::Submit));
    }

    #[test]
    fn every_row_hit_target_is_at_least_32_px_tall() {
        let rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(235.0, 46.0));
        let parts = layout(rect, RowState::Hover);
        let dot = hit_rect(parts.dot);
        assert!(
            dot.width() >= MIN_HIT && dot.height() >= MIN_HIT,
            "the dot {dot:?} is smaller than {MIN_HIT} × {MIN_HIT}"
        );
        for area in [
            parts.delete,
            parts.edit.expect("edit shown"),
            parts.grip.expect("grip shown"),
        ] {
            let hit = action_hit(area);
            assert!(
                hit.height() >= MIN_HIT,
                "action hit {hit:?} is shorter than {MIN_HIT}"
            );
            assert!(
                hit.width() > 0.0 && hit.width() <= area.width(),
                "action hit {hit:?} runs past its column {area:?}"
            );
        }
    }

    #[test]
    fn adjacent_action_hit_targets_do_not_overlap() {
        let rect = Rect::from_min_size(Pos2::new(212.0, 0.0), Vec2::new(235.0, 46.0));
        let parts = layout(rect, RowState::Hover);
        let edit = action_hit(parts.edit.expect("edit shown"));
        let delete = action_hit(parts.delete);
        let grip = action_hit(parts.grip.expect("grip shown"));
        assert!(!edit.intersects(delete), "{edit:?} overlaps {delete:?}");
        assert!(!delete.intersects(grip), "{delete:?} overlaps {grip:?}");
    }

    #[test]
    fn clicking_each_action_glyphs_edges_emits_that_action() {
        for (edit, expected) in [(true, TaskAction::Edit), (false, TaskAction::Delete)] {
            let ctx = test_support::ctx();
            let mut cache = ShapeCache::new();
            let rect = settled(&ctx, &mut cache, RowState::Hover);
            let parts = layout(rect, RowState::Hover);
            let area = if edit {
                parts.edit.expect("edit shown")
            } else {
                parts.delete
            };
            let glyph = Rect::from_center_size(area.center(), Vec2::splat(GLYPH));
            for x in [glyph.left(), glyph.right()] {
                let (action, _) = frame(
                    &ctx,
                    &mut cache,
                    &mut task(),
                    RowState::Hover,
                    3.0,
                    click_events(Pos2::new(x, glyph.center().y)),
                );
                assert_eq!(action, Some(expected), "click at x {x}");
            }
        }
    }

    #[test]
    fn editing_field_hit_target_is_at_least_32_px() {
        let ctx = test_support::ctx();
        let mut cache = ShapeCache::new();
        let mut title = task();
        let mut row = Id::NULL;
        settle(&ctx, SIZE, |ui| {
            row = task_row(ui, &mut title, RowState::Editing, &mut cache)
                .response
                .id;
        });
        let field = ctx
            .read_response(row.with("title"))
            .expect("the editing field was drawn");
        assert!(field.rect.width() >= MIN_HIT && field.rect.height() >= MIN_HIT);
    }

    #[test]
    fn layout_keeps_actions_inside_the_row_and_right_of_the_title() {
        let rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(235.0, 46.0));
        let parts = layout(rect, RowState::Normal);
        let edit = parts.edit.expect("edit shown");
        assert!(edit.left() > parts.text_x, "actions sit right of the title");
        assert!(parts.delete.right() <= rect.right());
        assert!(parts.grip.expect("grip shown").right() <= rect.right());
    }

    #[test]
    fn layout_matches_screen_1_positions() {
        // Screen 1: the row starts at x 212; the dot is centred at 228, the title
        // starts at 244, and the grip, delete and edit centres are 431, 409, 387.
        let rect = Rect::from_min_size(Pos2::new(212.0, 0.0), Vec2::new(235.0, 46.0));
        let hover = layout(rect, RowState::Hover);
        assert_eq!(hover.dot.center().x, 228.0);
        assert_eq!(hover.text_x, 244.0);
        assert_eq!(hover.grip.expect("grip").center().x, 431.0);
        assert_eq!(hover.delete.center().x, 409.0);
        assert_eq!(hover.edit.expect("edit").center().x, 387.0);
    }

    #[test]
    fn hover_wraps_the_title_before_the_actions() {
        let normal = layout(
            Rect::from_min_size(Pos2::new(212.0, 0.0), Vec2::new(235.0, 46.0)),
            RowState::Normal,
        );
        let hover = layout(
            Rect::from_min_size(Pos2::new(212.0, 0.0), Vec2::new(235.0, 46.0)),
            RowState::Hover,
        );
        assert!(hover.text_right < normal.text_right);
        assert!(hover.text_right <= hover.edit.expect("edit").left());
    }

    #[test]
    fn height_is_48_for_one_line_and_grows_per_wrapped_line() {
        assert_eq!(height_for(1), 48.0, "screens 1, 7 and 8");
        assert_eq!(height_for(2), 64.0, "screen 1's hover row");
    }

    #[test]
    fn the_editing_outline_sits_on_the_rows_edge() {
        let ctx = test_support::ctx();
        let mut cache = ShapeCache::new();
        let mut title = task();
        let mut row = Rect::NOTHING;
        let (_, output) = test_support::frame_output(&ctx, SIZE, 3.0, Vec::new(), |ui| {
            row = task_row(ui, &mut title, RowState::Editing, &mut cache)
                .response
                .rect;
        });
        let outline = output
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(shape)
                    if shape.stroke.width == EDIT_STROKE && shape.stroke.color == color::ACCENT =>
                {
                    Some(shape)
                }
                _ => None,
            })
            .expect("the editing row is outlined");
        assert_eq!(
            outline.rect, row,
            "screen 17 puts the stroke's outer edge on the row's edge"
        );
        assert_eq!(outline.stroke_kind, StrokeKind::Inside);
    }

    #[test]
    fn a_done_title_is_struck_at_half_ink() {
        let ctx = test_support::ctx();
        let mut cache = ShapeCache::new();
        let mut title = task();
        let (_, output) = test_support::frame_output(&ctx, SIZE, 3.0, Vec::new(), |ui| {
            task_row(ui, &mut title, RowState::Done, &mut cache);
        });
        let expected = with_alpha(color::TEXT_2, opacity::STRIKE);
        let strike = output
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::LineSegment { points, stroke } if stroke.color == expected => {
                    Some(*points)
                }
                _ => None,
            })
            .expect("the done row strikes its title");
        assert_eq!(strike[0].y, strike[1].y, "the strike is horizontal");
        assert!(strike[1].x > strike[0].x, "it runs left to right");
    }
}
