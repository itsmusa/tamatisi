//! Today's pill (v0.1). Pill mode no longer draws it: `pill.rs` does. The
//! Pill branch of `ui::show` still calls it, so this file goes when that
//! branch does.

use std::time::{Duration, Instant};

use eframe::egui::{self, Align2, Color32, CursorIcon, FontId, Pos2, Rect, Sense, Stroke, Vec2};

use crate::engine::{Phase, Snapshot, Status};
use crate::motion::{armed_fraction, breath, dot_pulse, flash_envelope};
use crate::ui::{self, Action};

const TOMATO: Color32 = Color32::from_rgb(240, 67, 44);
const CORAL: Color32 = Color32::from_rgb(255, 138, 116);
const LEAF: Color32 = Color32::from_rgb(108, 194, 74);
const CREAM: Color32 = Color32::from_rgb(255, 244, 236);
const BERRY_DARK: Color32 = Color32::from_rgb(143, 29, 24);
const BLUSH: Color32 = Color32::from_rgb(247, 177, 177);
const GLASS: Color32 = Color32::from_rgba_unmultiplied_const(42, 26, 24, 230);
const BG_RAISED: Color32 = Color32::from_rgba_unmultiplied_const(255, 244, 236, 18);
const BG_RAISED_HOVER: Color32 = Color32::from_rgba_unmultiplied_const(255, 244, 236, 36);
const TEXT_DIM: Color32 = Color32::from_rgba_unmultiplied_const(255, 244, 236, 153);

const PILL_LEFT: f32 = 24.0;
const PILL_TOP: f32 = 24.0;
const PILL_HEIGHT: f32 = 58.0;

const MICRO: f32 = 0.12;
const STATE_FADE: f32 = 0.18;
const WIDTH_FADE: f32 = 0.3;
const CONTROLS_FADE: f32 = 0.16;
const REVEAL_FADE: f32 = 0.42;
const FLASH_FADE: f32 = 0.6;
const ARMED_SECS: f32 = 2.0;
const BREATH_FADE: f32 = 0.4;
const DOT_PULSE_FADE: f32 = 0.18;
const HOVER_HOLD: Duration = Duration::from_millis(100);

pub struct PillState {
    width: f32,
    armed_until: Option<Instant>,
    flash_until: Option<Instant>,
    flash_phase: Phase,
    created_at: Instant,
    hover_lost_at: Option<Instant>,
    last_status: Status,
    last_phase: Phase,
    dot_pulse_at: Option<Instant>,
    exhale_at: Option<Instant>,
    /// Time (egui input seconds) of the last click on the body, for double-clicks.
    last_click: Option<f64>,
}

impl Default for PillState {
    fn default() -> Self {
        Self {
            width: 172.0,
            armed_until: None,
            flash_until: None,
            flash_phase: Phase::Focus,
            created_at: Instant::now(),
            hover_lost_at: None,
            last_status: Status::Ready,
            last_phase: Phase::Focus,
            dot_pulse_at: None,
            exhale_at: None,
            last_click: None,
        }
    }
}

fn format(seconds: u32) -> String {
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

fn accent(phase: Phase) -> Color32 {
    match phase {
        Phase::Focus => TOMATO,
        Phase::Break => LEAF,
    }
}

fn with_alpha(color: Color32, alpha: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(
        color.r(),
        color.g(),
        color.b(),
        (alpha.clamp(0.0, 1.0) * 255.0) as u8,
    )
}

fn paint_glass(painter: &egui::Painter, body: Rect, underlight: Option<(Color32, f32)>) {
    painter.rect_filled(
        body.translate(Vec2::new(0.0, 4.0)).expand(2.0),
        31.0,
        with_alpha(Color32::BLACK, 0.20),
    );
    painter.rect_filled(body.expand(1.0), 30.0, with_alpha(CREAM, 0.18));
    painter.rect_filled(body, 29.0, GLASS);

    if let Some((color, alpha)) = underlight {
        painter.rect_filled(
            Rect::from_min_max(
                Pos2::new(body.left() + 24.0, body.bottom() - 2.0),
                Pos2::new(body.right() - 24.0, body.bottom()),
            ),
            1.0,
            with_alpha(color, alpha),
        );
    }
}

fn paint_pearl(painter: &egui::Painter, rect: Rect, alpha: f32, hover: f32) {
    painter.rect_filled(rect, 16.0, with_alpha(CREAM, alpha));

    let top = Rect::from_min_max(rect.min, Pos2::new(rect.right(), rect.top() + 14.0));
    painter.with_clip_rect(top).rect_filled(
        rect,
        16.0,
        with_alpha(Color32::from_rgb(255, 250, 244), 0.55 * alpha),
    );

    let bottom = Rect::from_min_max(Pos2::new(rect.left(), rect.bottom() - 10.0), rect.max);
    painter.with_clip_rect(bottom).rect_filled(
        rect,
        16.0,
        with_alpha(Color32::from_rgb(247, 232, 220), 0.80 * alpha),
    );

    if hover > 0.01 {
        painter.rect_filled(rect, 16.0, with_alpha(BERRY_DARK, 0.05 * alpha * hover));
        painter.rect_stroke(
            rect,
            16.0,
            Stroke::new(1.0, with_alpha(BERRY_DARK, 0.30 * alpha * hover)),
            egui::StrokeKind::Inside,
        );
    }
}

pub fn show(ui: &mut egui::Ui, snapshot: &Snapshot, state: &mut PillState) -> Option<Action> {
    let ctx = ui.ctx().clone();
    let now = Instant::now();

    let reveal = (now
        .saturating_duration_since(state.created_at)
        .as_secs_f32()
        / REVEAL_FADE)
        .clamp(0.0, 1.0);
    // Multiplies, so the mode-switch fade (set by the caller) still applies.
    ui.multiply_opacity(reveal);

    if snapshot.phase == Phase::Break || snapshot.status == Status::Ready {
        state.armed_until = None;
    }
    if state.armed_until.is_some_and(|until| now >= until) {
        state.armed_until = None;
    }
    if state.flash_until.is_some_and(|until| now >= until) {
        state.flash_until = None;
    }

    if snapshot.phase != state.last_phase {
        state.exhale_at = Some(now);
    }
    if state.last_status == Status::Ready && snapshot.status == Status::Running {
        state.dot_pulse_at = Some(now);
    }
    state.last_status = snapshot.status;
    state.last_phase = snapshot.phase;
    if state
        .exhale_at
        .is_some_and(|at| now.saturating_duration_since(at).as_secs_f32() >= BREATH_FADE)
    {
        state.exhale_at = None;
    }
    if state
        .dot_pulse_at
        .is_some_and(|at| now.saturating_duration_since(at).as_secs_f32() >= DOT_PULSE_FADE)
    {
        state.dot_pulse_at = None;
    }

    let mut action = None;

    let full = ui.max_rect();
    let pointer = ctx.pointer_hover_pos();
    let provisional = Rect::from_min_size(
        Pos2::new(full.left() + PILL_LEFT, full.top() + PILL_TOP),
        Vec2::new(state.width, PILL_HEIGHT),
    );
    let pointer_over = pointer.is_some_and(|p| provisional.contains(p));
    if pointer_over {
        state.hover_lost_at = None;
    } else if state.hover_lost_at.is_none() {
        state.hover_lost_at = Some(now);
    }
    let hover = pointer_over
        || state
            .hover_lost_at
            .is_some_and(|at| now.saturating_duration_since(at) < HOVER_HOLD);

    let target = if snapshot.status == Status::Ready {
        210.0
    } else if hover {
        236.0
    } else {
        172.0
    };
    state.width =
        ctx.animate_value_with_time(ui.make_persistent_id("pill-width"), target, WIDTH_FADE);

    let pill = Rect::from_min_size(
        Pos2::new(full.left() + PILL_LEFT, full.top() + PILL_TOP),
        Vec2::new(state.width, PILL_HEIGHT),
    );
    let painter = ui.painter().clone();

    let flash_tint = accent(state.flash_phase);
    let accent = accent(snapshot.phase);
    let paused = snapshot.status == Status::Paused;
    let ready = snapshot.status == Status::Ready;
    let break_ready = ready && snapshot.phase == Phase::Break;

    let paused_alpha =
        ctx.animate_bool_with_time(ui.make_persistent_id("paused-alpha"), paused, STATE_FADE);
    let track_alpha =
        ctx.animate_bool_with_time(ui.make_persistent_id("track-alpha"), !ready, STATE_FADE);
    let controls_alpha = ctx.animate_bool_with_time(
        ui.make_persistent_id("controls-alpha"),
        pointer_over && !ready,
        CONTROLS_FADE,
    );
    let start_alpha =
        ctx.animate_bool_with_time(ui.make_persistent_id("start-alpha"), ready, STATE_FADE);
    let label_alpha = ctx.animate_bool_with_time(
        ui.make_persistent_id("break-labels"),
        break_ready,
        STATE_FADE,
    );

    let paused_fade = 1.0 - 0.5 * paused_alpha;

    let breath_scale = state.exhale_at.map_or(1.0, |at| {
        breath(now.saturating_duration_since(at).as_secs_f32() / BREATH_FADE)
    });
    let body = if breath_scale != 1.0 {
        Rect::from_center_size(
            pill.center(),
            Vec2::new(pill.width() * breath_scale, pill.height()),
        )
    } else {
        pill
    };

    if let Some(until) = state.flash_until {
        let t = 1.0 - until.saturating_duration_since(now).as_secs_f32() / FLASH_FADE;
        let glow = flash_envelope(t);
        if glow > 0.0 {
            let alpha = (0.35 * glow * 255.0) as u8;
            painter.rect_filled(
                body.expand(7.0 * glow),
                36.0,
                Color32::from_rgba_unmultiplied(
                    flash_tint.r(),
                    flash_tint.g(),
                    flash_tint.b(),
                    alpha,
                ),
            );
        }
    }

    let underlight = if ready && snapshot.phase == Phase::Focus {
        None
    } else {
        let color = if snapshot.warn { CORAL } else { accent };
        let alpha = if paused {
            0.10
        } else if snapshot.warn {
            0.22
        } else {
            0.20
        };
        Some((color, alpha))
    };
    paint_glass(&painter, body, underlight);

    let dot = Pos2::new(pill.left() + 22.0, pill.center().y - 4.0);
    let dot_scale = state.dot_pulse_at.map_or(1.0, |at| {
        dot_pulse(now.saturating_duration_since(at).as_secs_f32() / DOT_PULSE_FADE)
    });

    let main_alpha = 1.0 - label_alpha;
    if main_alpha > 0.01 {
        if ready {
            painter.circle_stroke(dot, 4.0, Stroke::new(1.5, with_alpha(CREAM, main_alpha)));
        } else {
            painter.circle_filled(
                dot,
                5.0 * dot_scale,
                with_alpha(accent, main_alpha * paused_fade),
            );
        }

        let time_fade = main_alpha * (255.0 - 102.0 * paused_alpha) / 255.0;
        let time_color = if snapshot.warn { CORAL } else { CREAM };
        painter.text(
            Pos2::new(dot.x + 14.0, pill.center().y - 4.0),
            Align2::LEFT_CENTER,
            format(snapshot.remaining_secs),
            FontId::monospace(22.0),
            time_color.gamma_multiply(time_fade),
        );
    }

    if label_alpha > 0.01 {
        let rise = (1.0 - label_alpha) * 6.0;
        painter.circle_filled(dot, 5.0, with_alpha(LEAF, label_alpha));
        painter.text(
            Pos2::new(pill.left() + 40.0, pill.center().y - 9.0 + rise),
            Align2::LEFT_CENTER,
            "Break Time!",
            FontId::proportional(15.0),
            CREAM.gamma_multiply(label_alpha),
        );
        painter.text(
            Pos2::new(pill.left() + 40.0, pill.center().y + 10.0 + rise),
            Align2::LEFT_CENTER,
            format!("{} ready", format(snapshot.remaining_secs)),
            FontId::proportional(10.0),
            TEXT_DIM.gamma_multiply(label_alpha),
        );
    }

    let elapsed = if snapshot.total_secs == 0 {
        0.0
    } else {
        1.0 - snapshot.remaining_secs as f32 / snapshot.total_secs as f32
    };
    let fill_target = if ready { 0.0 } else { elapsed };
    let fill_progress =
        ctx.animate_value_with_time(ui.make_persistent_id("track-fill"), fill_target, WIDTH_FADE);
    let track = Rect::from_min_max(
        Pos2::new(pill.left() + 22.0, pill.bottom() - 10.0),
        Pos2::new(pill.right() - 22.0, pill.bottom() - 7.0),
    );
    if track_alpha > 0.01 {
        painter.rect_filled(track, 1.5, with_alpha(CREAM, 0.10 * track_alpha));
        if fill_progress > 0.01 {
            let fill = Rect::from_min_max(
                track.min,
                Pos2::new(track.left() + track.width() * fill_progress, track.bottom()),
            );
            painter.rect_filled(fill, 1.5, with_alpha(accent, track_alpha * paused_fade));
        }
    }

    let response = ui.interact(pill, ui.make_persistent_id("pill"), Sense::click_and_drag());
    if response.drag_started() {
        action = Some(Action::Drag);
    }
    // A double-click on the body expands the window. PL3 adds an Expand button.
    if response.clicked() {
        let time = ctx.input(|input| input.time);
        if ui::is_double_click(state.last_click, time) {
            state.last_click = None;
            action = Some(Action::Expand);
        } else {
            state.last_click = Some(time);
        }
    }
    let secondary_click =
        ctx.input(|input| input.pointer.button_clicked(egui::PointerButton::Secondary));
    if secondary_click
        && ctx
            .pointer_interact_pos()
            .is_some_and(|pos| pill.contains(pos))
    {
        action = Some(Action::Quit);
    }

    let start_rect = Rect::from_min_size(
        Pos2::new(pill.right() - 76.0, pill.center().y - 16.0),
        Vec2::new(60.0, 32.0),
    );
    let mut press_alpha = 0.0;
    let mut start_hover = 0.0;
    if ready {
        let start_response =
            ui.interact(start_rect, ui.make_persistent_id("start"), Sense::click());
        press_alpha = ctx.animate_bool_with_time(
            ui.make_persistent_id("start-press"),
            start_response.is_pointer_button_down_on(),
            MICRO,
        );
        start_hover = ctx.animate_bool_with_time(
            ui.make_persistent_id("start-hover"),
            start_response.hovered(),
            MICRO,
        );
        if start_response.hovered() {
            ctx.set_cursor_icon(CursorIcon::PointingHand);
        }
        if start_response.clicked() {
            action = Some(Action::Start);
        }
    }
    if start_alpha > 0.01 {
        let scale = (0.96 + 0.04 * start_alpha) * (1.0 - 0.04 * press_alpha);
        let start = Rect::from_center_size(start_rect.center(), start_rect.size() * scale);
        paint_pearl(&painter, start, start_alpha, start_hover);
        painter.text(
            start.center(),
            Align2::CENTER_CENTER,
            "Start",
            FontId::proportional(13.0),
            with_alpha(BERRY_DARK, start_alpha),
        );
    }

    if controls_alpha > 0.01 {
        let slide = (1.0 - controls_alpha) * 4.0;
        let size = 32.0;
        let gap = 6.0;
        let stop = Rect::from_min_size(
            Pos2::new(
                pill.right() - 14.0 - size + slide,
                pill.center().y - size / 2.0,
            ),
            Vec2::splat(size),
        );
        let main = Rect::from_min_size(
            Pos2::new(stop.left() - gap - size, stop.top()),
            Vec2::splat(size),
        );

        let armed = state.armed_until.is_some();
        let mut main_hover = false;
        let mut stop_hover = false;
        if !ready && pointer_over {
            let main_response = ui.interact(main, ui.make_persistent_id("main"), Sense::click());
            let stop_response = ui.interact(stop, ui.make_persistent_id("stop"), Sense::click());
            main_hover = main_response.hovered();
            stop_hover = stop_response.hovered();
            if main_hover || stop_hover {
                ctx.set_cursor_icon(CursorIcon::PointingHand);
            }

            if main_response.clicked() {
                action = Some(if paused {
                    Action::Resume
                } else {
                    Action::Pause
                });
            }

            if stop_response.clicked() {
                if snapshot.phase == Phase::Break {
                    action = Some(Action::Skip);
                } else if armed {
                    state.armed_until = None;
                    action = Some(Action::Stop);
                } else {
                    state.armed_until = Some(now + Duration::from_secs_f32(ARMED_SECS));
                }
            }
        }

        for (rect, hover) in [(main, main_hover), (stop, stop_hover)] {
            let fill = if hover { BG_RAISED_HOVER } else { BG_RAISED };
            painter.rect_filled(rect, 10.0, fill.gamma_multiply(controls_alpha));
        }

        let glyph = ctx.animate_bool_with_time(ui.make_persistent_id("main-glyph"), paused, MICRO);
        let c = main.center();
        if glyph > 0.01 {
            painter.add(egui::Shape::convex_polygon(
                vec![
                    Pos2::new(c.x - 3.5, c.y - 6.0),
                    Pos2::new(c.x - 3.5, c.y + 6.0),
                    Pos2::new(c.x + 6.0, c.y),
                ],
                CREAM.gamma_multiply(glyph * controls_alpha),
                Stroke::NONE,
            ));
        }
        if glyph < 0.99 {
            let icon = accent.gamma_multiply((1.0 - glyph) * controls_alpha);
            painter.rect_filled(
                Rect::from_center_size(Pos2::new(c.x - 3.0, c.y), Vec2::new(2.5, 12.0)),
                1.0,
                icon,
            );
            painter.rect_filled(
                Rect::from_center_size(Pos2::new(c.x + 3.0, c.y), Vec2::new(2.5, 12.0)),
                1.0,
                icon,
            );
        }

        if let Some(until) = state.armed_until {
            let remaining = armed_fraction(
                until.saturating_duration_since(now).as_secs_f32(),
                ARMED_SECS,
            );
            let x0 = stop.left() + 6.0;
            let x1 = x0 + (stop.width() - 12.0) * remaining;
            let y = stop.bottom() - 4.0;
            painter.line_segment(
                [Pos2::new(x0, y), Pos2::new(x1, y)],
                Stroke::new(2.0, BLUSH.gamma_multiply(controls_alpha)),
            );
        }

        let c = stop.center();
        if armed {
            painter.text(
                c,
                Align2::CENTER_CENTER,
                "Stop?",
                FontId::proportional(10.0),
                BLUSH.gamma_multiply(controls_alpha),
            );
        } else if snapshot.phase == Phase::Break {
            let glyph = CREAM.gamma_multiply(controls_alpha);
            painter.add(egui::Shape::convex_polygon(
                vec![
                    Pos2::new(c.x - 5.0, c.y - 6.0),
                    Pos2::new(c.x - 5.0, c.y + 6.0),
                    Pos2::new(c.x + 3.0, c.y),
                ],
                glyph,
                Stroke::NONE,
            ));
            painter.rect_filled(
                Rect::from_center_size(Pos2::new(c.x + 5.0, c.y), Vec2::new(2.0, 12.0)),
                1.0,
                glyph,
            );
        } else {
            painter.rect_filled(
                Rect::from_center_size(c, Vec2::splat(9.0)),
                2.0,
                CREAM.gamma_multiply(controls_alpha),
            );
        }
    }

    let animating = reveal < 1.0
        || state.flash_until.is_some()
        || state.armed_until.is_some()
        || state.dot_pulse_at.is_some()
        || state.exhale_at.is_some();
    if animating {
        ctx.request_repaint_after(Duration::from_millis(16));
    }

    action
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(
        ctx: &egui::Context,
        snapshot: &Snapshot,
        state: &mut PillState,
        time: f64,
        events: Vec<egui::Event>,
    ) -> Option<Action> {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(284.0, 106.0))),
            time: Some(time),
            events,
            ..Default::default()
        };

        let mut action = None;
        let mut output = ctx.run_ui(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                action = show(ui, snapshot, state);
            });
        });
        output.textures_delta.clear();
        action
    }

    #[test]
    fn start_button_emits_start() {
        let ctx = egui::Context::default();
        let snapshot = Snapshot {
            phase: Phase::Focus,
            status: Status::Ready,
            remaining_secs: 1500,
            total_secs: 1500,
            warn: false,
        };
        let mut state = PillState::default();

        for step in 0..20 {
            frame(
                &ctx,
                &snapshot,
                &mut state,
                f64::from(step) * 0.1,
                Vec::new(),
            );
        }

        let pos = Pos2::new(24.0 + state.width - 76.0 + 30.0, 53.0);
        let press = egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::default(),
        };
        let release = egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::default(),
        };

        let action = frame(
            &ctx,
            &snapshot,
            &mut state,
            2.5,
            vec![egui::Event::PointerMoved(pos), press, release],
        );

        assert_eq!(action, Some(Action::Start));
    }

    #[test]
    fn stop_button_arms_then_stops() {
        let ctx = egui::Context::default();
        let snapshot = Snapshot {
            phase: Phase::Focus,
            status: Status::Running,
            remaining_secs: 1500,
            total_secs: 1500,
            warn: false,
        };
        let mut state = PillState::default();
        let hover = Pos2::new(142.0, 53.0);

        for step in 0..20 {
            frame(
                &ctx,
                &snapshot,
                &mut state,
                f64::from(step) * 0.1,
                vec![egui::Event::PointerMoved(hover)],
            );
        }

        let stop = Pos2::new(24.0 + state.width - 14.0 - 16.0, 53.0);
        let click = |pressed| egui::Event::PointerButton {
            pos: stop,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::default(),
        };

        let action = frame(
            &ctx,
            &snapshot,
            &mut state,
            2.5,
            vec![egui::Event::PointerMoved(stop), click(true), click(false)],
        );
        assert_eq!(action, None);
        assert!(state.armed_until.is_some());

        let action = frame(
            &ctx,
            &snapshot,
            &mut state,
            2.6,
            vec![egui::Event::PointerMoved(stop), click(true), click(false)],
        );
        assert_eq!(action, Some(Action::Stop));
        assert!(state.armed_until.is_none());
    }

    #[test]
    fn phase_change_clears_armed_stop() {
        let ctx = egui::Context::default();
        let snapshot = Snapshot {
            phase: Phase::Break,
            status: Status::Ready,
            remaining_secs: 300,
            total_secs: 300,
            warn: false,
        };
        let mut state = PillState {
            armed_until: Some(Instant::now() + Duration::from_secs(2)),
            ..PillState::default()
        };

        frame(&ctx, &snapshot, &mut state, 0.1, Vec::new());

        assert!(state.armed_until.is_none());
    }

    #[test]
    fn right_click_quits() {
        let ctx = egui::Context::default();
        let snapshot = Snapshot {
            phase: Phase::Focus,
            status: Status::Ready,
            remaining_secs: 1500,
            total_secs: 1500,
            warn: false,
        };
        let mut state = PillState::default();
        let pos = Pos2::new(150.0, 53.0);

        let press = egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Secondary,
            pressed: true,
            modifiers: egui::Modifiers::default(),
        };
        let release = egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Secondary,
            pressed: false,
            modifiers: egui::Modifiers::default(),
        };

        let action = frame(
            &ctx,
            &snapshot,
            &mut state,
            0.5,
            vec![egui::Event::PointerMoved(pos), press, release],
        );
        assert_eq!(action, Some(Action::Quit));
    }

    #[test]
    fn drag_starts_emits_drag() {
        let ctx = egui::Context::default();
        let snapshot = Snapshot {
            phase: Phase::Focus,
            status: Status::Running,
            remaining_secs: 1500,
            total_secs: 1500,
            warn: false,
        };
        let mut state = PillState::default();
        let from = Pos2::new(120.0, 53.0);

        for step in 0..5 {
            frame(
                &ctx,
                &snapshot,
                &mut state,
                f64::from(step) * 0.1,
                vec![egui::Event::PointerMoved(from)],
            );
        }

        let press = egui::Event::PointerButton {
            pos: from,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::default(),
        };
        let pressed = frame(
            &ctx,
            &snapshot,
            &mut state,
            0.6,
            vec![egui::Event::PointerMoved(from), press],
        );

        let to = Pos2::new(from.x + 24.0, from.y);
        let dragged = frame(
            &ctx,
            &snapshot,
            &mut state,
            0.7,
            vec![egui::Event::PointerMoved(to)],
        );

        assert_eq!(pressed, None);
        assert_eq!(dragged, Some(Action::Drag));
    }
}
