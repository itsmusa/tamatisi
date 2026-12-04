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
    text::LayoutJob, Align, Align2, Color32, Key, Pos2, Rect, Role, ScrollArea, Sense, Ui,
    UiBuilder, Vec2, WidgetInfo,
};

use crate::art::{self, DialTexture};
use crate::brush::ShapeCache;
use crate::engine::{Phase, Snapshot, Status};
use crate::glass::{self, Look};
use crate::icons::{self, Icon};
use crate::mascot::{self, MascotCache, Mood};
use crate::settings::Settings;
use crate::tasks::{self, TaskList};
use crate::theme::{color, icon, motion, radius, space, type_};
use crate::ui::{Action, Screen, TaskChange, TaskTab};
use crate::widgets::chip::chip;
use crate::widgets::countdown::countdown;
use crate::widgets::round_button::{round_button_with_glyph, Kind};
use crate::widgets::tabs;
use crate::widgets::task_row::{self, task_row, RowState, TaskAction, TaskView};
use crate::widgets::text_input::text_input;
use crate::widgets::{dot_fill, focus_ring, hit_rect, paint_mesh, point_cursor, ppp};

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
/// Rows of the list (screen 1): 12 px below the tabs, 4 px between 48 px rows,
/// and 12 px below the last row (screens 1 and 16). The card hugs its content.
const LIST_PAD_TOP: f32 = space::M;
const LIST_PAD_BOTTOM: f32 = space::M;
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

// ---------- child modules ----------

mod model;

pub(crate) use model::{card_rows, CardRow};
// Re-exported so `crate::screens::timer::*` keeps its public surface.
#[allow(unused_imports)]
pub use model::{
    clock, focus_chip, is_home, main_control, main_label, music_icon, running_copy, sound_label,
    third_icon, RunningCopy, RunningInput, TimerCtx, TimerUiState,
};
use model::{is_armed, stop_click};

mod layout;

pub use layout::*;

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
            sound_label(ctx.settings.sound),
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
        round_button_with_glyph(
            ui,
            Kind::Filled,
            "Start",
            Icon::Play,
            MAIN_D,
            icon::XL,
            &mut state.shapes,
        )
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
            "Stop",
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
            sound_label(ctx.settings.sound),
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
            main_label(snapshot.status),
            main_icon,
            MAIN_D,
            icon::XL,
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
                    "Stop",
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
                    "Skip break",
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
    // The hit target grows to 32 px; the caption keeps its drawn size and place.
    let response = ui.interact(
        hit_rect(rect),
        ui.make_persistent_id("timer-see-all"),
        Sense::click(),
    );
    point_cursor(ui, &response);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, SEE_ALL));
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
mod tests;
