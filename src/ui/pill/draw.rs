//! Drawing for the pill: measured text widths, the controls and the
//! right-click menu.
//!
//! All rectangles come from [`PillLayout`]; this module paints only.

use super::model::{format_time, line_text, Style};
use super::*;

/// Text widths measured with the fonts the frame has loaded. The time is the one
/// `draw_text` will paint, so the pill is exactly as wide as its text.
pub(super) fn measure(
    ui: &mut egui::Ui,
    state: PillState,
    snapshot: &Snapshot,
    focus_min: u32,
) -> Widths {
    let time = if state == PillState::TimeUp {
        0.0
    } else {
        countdown::text_width(ui, &format_time(snapshot.remaining_secs), &type_::HEADLINE)
    };
    let headline = countdown::text_width(ui, "Time up!", &type_::HEADLINE);
    let line = line_text(state, focus_min)
        .map_or(0.0, |text| countdown::text_width(ui, &text, &type_::MICRO));
    Widths {
        time,
        headline,
        line,
    }
}

fn accent(phase: Phase) -> Color32 {
    match phase {
        Phase::Focus => color::ACCENT,
        Phase::Break => color::ACCENT_SOFT,
    }
}
fn menu_label(item: MenuItem) -> &'static str {
    match item {
        MenuItem::Expand => "Expand",
        MenuItem::Settings => "Settings…",
        MenuItem::Quit => "Quit",
    }
}
/// Paints the menu beside the pill (Paper, radius `radius::S`, the raised
/// shadow) and returns the row clicked this frame, if any.
pub(super) fn draw_menu(ui: &mut egui::Ui, body: Rect) -> Option<MenuItem> {
    let layout = menu_layout(body);
    let painter = ui.painter().clone();
    painter.add(shadow::RAISED.as_shape(layout.panel, radius::S));
    painter.rect_filled(layout.panel, radius::S, color::PAPER);

    let mut clicked = None;
    for (item, rect) in layout.rows {
        let id = ui.make_persistent_id(("pill-menu", item));
        let response = ui.interact(rect, id, Sense::click());
        point_cursor(ui, &response);
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, menu_label(item)));
        if response.hovered() {
            let tint = with_alpha(color::INK, HOVER_OVERLAY);
            painter.rect_filled(rect.shrink2(Vec2::new(space::XS, 0.0)), radius::S, tint);
        }
        focus_ring(
            ui,
            &response,
            rect.shrink2(Vec2::new(space::XS, 0.0)),
            radius::S,
        );
        painter.text(
            rect.left_center() + Vec2::new(MENU_LABEL_LEFT, 0.0),
            Align2::LEFT_CENTER,
            menu_label(item),
            type_::BODY.font_id(),
            color::INK,
        );
        if response.clicked() {
            clicked = Some(item);
        }
    }
    clicked
}
/// The big text (the time, or "Time up!") and the small line, left aligned in
/// the text column.
pub(super) fn draw_text(
    ui: &mut egui::Ui,
    layout: &PillLayout,
    state: PillState,
    snapshot: &Snapshot,
    focus_min: u32,
    style: &Style,
) {
    if state == PillState::TimeUp {
        ui.painter().text(
            layout.time.left_center(),
            Align2::LEFT_CENTER,
            "Time up!",
            type_::HEADLINE.font_id(),
            style.time,
        );
    } else {
        countdown::countdown(
            ui,
            &format_time(snapshot.remaining_secs),
            &type_::HEADLINE,
            style.time,
            layout.time.center(),
        );
    }
    if let (Some(rect), Some(text)) = (layout.line, line_text(state, focus_min)) {
        ui.painter().text(
            rect.left_center(),
            Align2::LEFT_CENTER,
            text,
            type_::MICRO.font_id(),
            style.line,
        );
    }
}
/// The phase-end flash for `motion::FLASH`: a hand-drawn pen ring in the phase
/// colour that swells out from the body and fades, like the Echo line.
pub(super) fn paint_flash(painter: &egui::Painter, body: Rect, view: &PillView, now: Instant) {
    let Some(until) = view.flash_until else {
        return;
    };
    let t = 1.0 - until.saturating_duration_since(now).as_secs_f32() / view.flash_duration;
    let glow = flash_envelope(t);
    if glow > 0.0 {
        let reach = FLASH_REACH * glow;
        painter.rect_stroke(
            body.expand(reach),
            body.height() / 2.0 + reach,
            Stroke::new(brush::WIDTH, with_alpha(accent(view.flash_phase), glow)),
            StrokeKind::Middle,
        );
    }
}
/// Draws one control, faded to `alpha`, and returns the action its click makes.
/// A control that is not `live` (it is leaving) is drawn but takes no input.
pub(super) fn draw_faded(
    ui: &mut egui::Ui,
    view: &mut PillView,
    control: Control,
    rect: Rect,
    (alpha, live): (f32, bool),
    snapshot: &Snapshot,
    now: Instant,
) -> Option<Action> {
    ui.scope(|ui| {
        if alpha < 1.0 {
            ui.multiply_opacity(alpha);
        }
        ui.add_enabled_ui(live, |ui| {
            draw_control(ui, view, control, rect, snapshot, now)
        })
        .inner
    })
    .inner
}

/// Draws one control and returns the action its click makes. The two-step
/// stop arms on the first click and emits `Stop` on the second.
fn draw_control(
    ui: &mut egui::Ui,
    view: &mut PillView,
    control: Control,
    rect: Rect,
    snapshot: &Snapshot,
    now: Instant,
) -> Option<Action> {
    let paused = snapshot.status == Status::Paused;
    let shapes = &mut view.shapes;
    let mut round = |ui: &mut egui::Ui, kind: Round, label: &str, symbol: Icon, glyph: f32| {
        ui.scope_builder(UiBuilder::new().max_rect(rect), |ui| {
            round_button::round_button_with_glyph(
                ui,
                kind,
                label,
                symbol,
                size::ROUND,
                glyph,
                shapes,
            )
        })
        .inner
    };

    match control {
        Control::Start => round(ui, Round::Filled, "Start", Icon::Play, GLYPH_BUTTON)
            .clicked()
            .then_some(Action::Start),
        Control::Toggle => {
            let (symbol, label, action) = if paused {
                (Icon::Play, "Resume", Action::Resume)
            } else {
                (Icon::Pause, "Pause", Action::Pause)
            };
            round(ui, Round::Filled, label, symbol, GLYPH_BUTTON)
                .clicked()
                .then_some(action)
        }
        Control::Stop => {
            if round(ui, Round::Outline, "Stop", Icon::Close, GLYPH_BUTTON).clicked() {
                view.armed_until = Some(now + Duration::from_secs_f32(motion::ARMED));
            }
            None
        }
        Control::StopArmed => {
            if round(ui, Round::Armed, "Stop", Icon::Close, GLYPH_BUTTON).clicked() {
                view.armed_until = None;
                Some(Action::Stop)
            } else {
                None
            }
        }
        Control::Skip => round(ui, Round::Outline, "Skip break", Icon::Skip, GLYPH_BUTTON)
            .clicked()
            .then_some(Action::Skip),
        Control::Expand => round(ui, Round::Ghost, "Open window", Icon::Expand, icon::M)
            .clicked()
            .then_some(Action::Expand),
        Control::StartBreak => {
            let clicked = ui
                .scope_builder(UiBuilder::new().max_rect(rect), |ui| {
                    start_break_button(ui, shapes)
                })
                .inner
                .clicked();
            clicked.then_some(Action::Start)
        }
    }
}

/// The "Start break" capsule: the hand-drawn Primary blob the text buttons use,
/// at the fixed size, with the label centred in Paper.
fn start_break_button(ui: &mut egui::Ui, cache: &mut ShapeCache) -> Response {
    let size = Vec2::new(START_BREAK_W, size::ROUND);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    point_cursor(ui, &response);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, "Start break"));
    let pixels = ppp(ui);
    let painter = ui.painter().clone();
    let blob = capsule_fill(cache, "pill.start-break", size, pixels, color::ACCENT);
    paint_mesh(&painter, &blob, rect.center(), 1.0);
    if response.hovered() {
        let overlay = with_alpha(color::INK, HOVER_OVERLAY);
        let tint = capsule_fill(cache, "pill.start-break.hover", size, pixels, overlay);
        paint_mesh(&painter, &tint, rect.center(), 1.0);
    }
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        "Start break",
        type_::CAPTION.font_id(),
        color::ON_ACCENT,
    );
    focus_ring(ui, &response, rect, radius::FULL);
    response
}
