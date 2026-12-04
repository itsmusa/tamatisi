//! Stepper: round −/+ buttons (24 px, Paper) around a value, such as
//! "4 blocks". Each press moves by one; Shift moves by five. The value stays
//! inside `min..=max`.

use eframe::egui::{Pos2, Response, Role, Sense, Ui, Vec2, WidgetInfo};

use crate::brush::ShapeCache;
use crate::theme::{color, size, space, type_};

use super::{dot_fill, focus_ring, hit_rect, paint_mesh, point_cursor, ppp};

/// How far Shift moves the value in one press (criterion 5).
pub const SHIFT_STEP: u32 = 5;

/// Half the length of a − or + arm. No token: 7 px across in FigCraft screen 19.
const SIGN_ARM: f32 = 3.5;
/// Weight of the sign strokes: 1 px in FigCraft screen 19.
const SIGN_WIDTH: f32 = 1.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sign {
    Minus,
    Plus,
}

/// Draw the stepper and return the new value if a button was pressed.
/// `Some(value)` is returned even when the press cannot move the value, so a
/// press at the top still reports `max`. The control is as wide as its label.
/// `label` is the row's label, used in the buttons' accessible names.
pub fn stepper(
    ui: &mut Ui,
    value: u32,
    range: (u32, u32),
    unit: &str,
    label: &str,
    cache: &mut ShapeCache,
) -> Option<u32> {
    stepper_with_width(ui, value, range, unit, label, None, cache)
}

/// Like [`stepper`], but `fixed_width` sets the whole control's width. With a
/// width shared by several rows, the − button stays in one column whatever the
/// label is, and the value is centred between the buttons (FigCraft screen 19).
pub fn stepper_with_width(
    ui: &mut Ui,
    value: u32,
    (min, max): (u32, u32),
    unit: &str,
    label: &str,
    fixed_width: Option<f32>,
    cache: &mut ShapeCache,
) -> Option<u32> {
    let value = value.clamp(min, max);
    let step = if ui.input(|input| input.modifiers.shift) {
        SHIFT_STEP
    } else {
        1
    };

    let value_text = ui.painter().layout_no_wrap(
        format!("{value} {unit}"),
        type_::SUBTITLE.font_id(),
        color::INK,
    );
    let width = fixed_width.unwrap_or(size::STEPPER * 2.0 + space::S * 2.0 + value_text.size().x);
    let (rect, container) = ui.allocate_exact_size(Vec2::new(width, size::STEPPER), Sense::hover());

    let minus_rect = eframe::egui::Rect::from_min_size(rect.min, Vec2::splat(size::STEPPER));
    let plus_rect = eframe::egui::Rect::from_min_size(
        Pos2::new(rect.right() - size::STEPPER, rect.top()),
        Vec2::splat(size::STEPPER),
    );
    let minus = button(
        ui,
        minus_rect,
        container.id.with("minus"),
        Sign::Minus,
        label,
        cache,
    );
    let plus = button(
        ui,
        plus_rect,
        container.id.with("plus"),
        Sign::Plus,
        label,
        cache,
    );

    ui.painter().galley(
        Pos2::new(
            rect.center().x - value_text.size().x / 2.0,
            rect.center().y - value_text.size().y / 2.0,
        ),
        value_text,
        color::INK,
    );

    let mut next = None;
    if minus.clicked() {
        next = Some(value.saturating_sub(step).max(min));
    }
    if plus.clicked() {
        next = Some(value.saturating_add(step).min(max));
    }
    next
}

fn button(
    ui: &mut Ui,
    rect: eframe::egui::Rect,
    id: eframe::egui::Id,
    sign: Sign,
    label: &str,
    cache: &mut ShapeCache,
) -> Response {
    let response = ui.interact(hit_rect(rect), id, Sense::click());
    point_cursor(ui, &response);
    response.widget_info(|| {
        WidgetInfo::labeled(
            Role::Button,
            true,
            match sign {
                Sign::Minus => format!("Decrease {label}"),
                Sign::Plus => format!("Increase {label}"),
            },
        )
    });
    let px = ppp(ui);
    let painter = ui.painter().clone();

    let disc = dot_fill(
        cache,
        "widget.stepper.disc",
        size::STEPPER,
        px,
        color::PAPER,
    );
    paint_mesh(&painter, &disc, rect.center(), 1.0);
    draw_sign(&painter, rect.center(), sign);

    focus_ring(ui, &response, rect, size::STEPPER / 2.0);
    response
}

/// Draws the − or + glyph: straight strokes, as the design sets them in Text 2.
/// The centre sits half a pixel left and down, so the 1 px strokes land on
/// whole pixels, as in the design.
fn draw_sign(painter: &eframe::egui::Painter, center: Pos2, sign: Sign) {
    let c = center + Vec2::new(-0.5, 0.5);
    let stroke = eframe::egui::Stroke::new(SIGN_WIDTH, color::TEXT_2);
    painter.line_segment(
        [
            Pos2::new(c.x - SIGN_ARM, c.y),
            Pos2::new(c.x + SIGN_ARM, c.y),
        ],
        stroke,
    );
    if sign == Sign::Plus {
        painter.line_segment(
            [
                Pos2::new(c.x, c.y - SIGN_ARM),
                Pos2::new(c.x, c.y + SIGN_ARM),
            ],
            stroke,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widgets::test_support::{self, key_events, key_events_with, settle};
    use crate::widgets::MIN_HIT;
    use eframe::egui::{self, Modifiers, Vec2};

    const SIZE: Vec2 = Vec2::new(320.0, 120.0);

    /// One frame of the stepper, with `modifiers` held.
    fn run(
        ctx: &egui::Context,
        cache: &mut ShapeCache,
        value: u32,
        time: f64,
        events: Vec<egui::Event>,
        modifiers: Modifiers,
    ) -> Option<u32> {
        let mut out = None;
        test_support::frame_with_modifiers(ctx, SIZE, time, events, modifiers, |ui| {
            out = stepper(ui, value, (0, 10), "blocks", "Daily goal", cache);
        });
        out
    }

    /// Settles the layout, then Tabs to the + button (the second focus stop).
    fn focus_plus(ctx: &egui::Context, cache: &mut ShapeCache) {
        settle(ctx, SIZE, |ui| {
            stepper(ui, 0, (0, 10), "blocks", "Daily goal", cache);
        });
        run(
            ctx,
            cache,
            0,
            3.0,
            key_events(egui::Key::Tab),
            Modifiers::default(),
        );
        run(
            ctx,
            cache,
            0,
            3.1,
            key_events(egui::Key::Tab),
            Modifiers::default(),
        );
    }

    #[test]
    fn button_hit_targets_are_at_least_32_px() {
        let ctx = test_support::ctx();
        let mut cache = ShapeCache::new();
        let mut rects = Vec::new();
        settle(&ctx, SIZE, |ui| {
            let disc = eframe::egui::Rect::from_min_size(
                eframe::egui::Pos2::ZERO,
                Vec2::splat(size::STEPPER),
            );
            let id = ui.make_persistent_id("stepper-hit-test");
            rects = vec![
                button(
                    ui,
                    disc,
                    id.with("minus"),
                    Sign::Minus,
                    "Daily goal",
                    &mut cache,
                )
                .rect,
                button(
                    ui,
                    disc,
                    id.with("plus"),
                    Sign::Plus,
                    "Daily goal",
                    &mut cache,
                )
                .rect,
            ];
        });
        for rect in rects {
            assert!(rect.width() >= MIN_HIT && rect.height() >= MIN_HIT);
        }
    }

    #[test]
    fn buttons_have_accessible_names() {
        let ctx = test_support::ctx();
        ctx.enable_accesskit();
        let mut cache = ShapeCache::new();
        let (_, output) = test_support::frame_output(&ctx, SIZE, 0.0, Vec::new(), |ui| {
            stepper(ui, 4, (0, 10), "blocks", "Daily goal", &mut cache);
        });
        let labels = test_support::labels(&output);
        for expected in ["Decrease Daily goal", "Increase Daily goal"] {
            assert!(
                labels.iter().any(|label| label == expected),
                "missing label {expected:?} in {labels:?}"
            );
        }
    }

    #[test]
    fn plus_steps_by_one() {
        let ctx = test_support::ctx();
        let mut cache = ShapeCache::new();
        focus_plus(&ctx, &mut cache);
        let out = run(
            &ctx,
            &mut cache,
            2,
            3.2,
            key_events(egui::Key::Enter),
            Modifiers::default(),
        );
        assert_eq!(out, Some(3));
    }

    #[test]
    fn plus_stops_at_max() {
        let ctx = test_support::ctx();
        let mut cache = ShapeCache::new();
        focus_plus(&ctx, &mut cache);
        let mut value = 9;
        for step in 0..4 {
            let time = 3.2 + f64::from(step) * 0.1;
            value = run(
                &ctx,
                &mut cache,
                value,
                time,
                key_events(egui::Key::Enter),
                Modifiers::default(),
            )
            .expect("a press reports a value");
            assert!(value <= 10, "value {value} went past max");
        }
        assert_eq!(value, 10, "the press at the top reports max");
    }

    #[test]
    fn minus_stops_at_min() {
        let ctx = test_support::ctx();
        let mut cache = ShapeCache::new();
        settle(&ctx, SIZE, |ui| {
            stepper(ui, 1, (0, 10), "blocks", "Daily goal", &mut cache);
        });
        run(
            &ctx,
            &mut cache,
            1,
            3.0,
            key_events(egui::Key::Tab),
            Modifiers::default(),
        );
        let mut value = 1;
        for step in 0..3 {
            let time = 3.1 + f64::from(step) * 0.1;
            value = run(
                &ctx,
                &mut cache,
                value,
                time,
                key_events(egui::Key::Enter),
                Modifiers::default(),
            )
            .expect("a press reports a value");
        }
        assert_eq!(value, 0);
    }

    #[test]
    fn shift_steps_by_five() {
        let ctx = test_support::ctx();
        let mut cache = ShapeCache::new();
        focus_plus(&ctx, &mut cache);
        let out = run(
            &ctx,
            &mut cache,
            2,
            3.2,
            key_events_with(egui::Key::Enter, Modifiers::SHIFT),
            Modifiers::SHIFT,
        );
        assert_eq!(out, Some(7));
    }

    #[test]
    fn shift_stops_at_max() {
        let ctx = test_support::ctx();
        let mut cache = ShapeCache::new();
        focus_plus(&ctx, &mut cache);
        let out = run(
            &ctx,
            &mut cache,
            8,
            3.2,
            key_events_with(egui::Key::Enter, Modifiers::SHIFT),
            Modifiers::SHIFT,
        );
        assert_eq!(out, Some(10));
    }
}
