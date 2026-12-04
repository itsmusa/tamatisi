//! Slider: a Paper track with a Primary fill and a 16 px Paper knob with a
//! Primary ring. The value is kept in `0..=1`.

use eframe::egui::{self, Pos2, Rect, Response, Sense, Ui, Vec2};

use crate::brush::ShapeCache;
use crate::theme::color;

use super::{arc_outline, capsule_fill, dot_fill, focus_ring, paint_mesh, ppp};

/// Height of the clickable strip. No token; it keeps the knob easy to hit.
pub const HIT_HEIGHT: f32 = super::MIN_HIT;
/// Track thickness. No token: the design draws the track at 4 px.
const TRACK_HEIGHT: f32 = 4.0;
/// Knob diameter. No token: the design draws the knob at 16 px.
const KNOB: f32 = 16.0;
/// Weight of the knob's Primary ring.
const KNOB_RING: f32 = 2.0;
/// Narrowest slider, so a small layout still has a grab area.
const MIN_WIDTH: f32 = 80.0;
/// One Left or Right arrow press, as a share of the track.
const KEY_STEP: f32 = 0.05;

/// Draw a slider for `value`, labelled `label` for assistive technology. The
/// value is clamped to `0..=1` first, then updated by pointer or by the arrow
/// keys while focused. Returns the response; `changed()` is true on the frame
/// the value moved.
pub fn slider(ui: &mut Ui, value: &mut f32, label: &str, cache: &mut ShapeCache) -> Response {
    *value = clamp_unit(*value);
    let width = ui.available_width().max(MIN_WIDTH);
    let (rect, mut response) =
        ui.allocate_exact_size(Vec2::new(width, HIT_HEIGHT), Sense::click_and_drag());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, label));

    // The knob's centre travels the whole width, from the left edge to the
    // right edge, as in FigCraft screen 19 (no half-knob inset).
    let left = rect.left();
    let track_width = rect.width().max(0.0);

    let pointer_pressed = response.is_pointer_button_down_on()
        || response.dragged()
        || response.clicked_by(egui::PointerButton::Primary);
    if pointer_pressed {
        if let Some(pos) = response.interact_pointer_pos() {
            let fraction = if track_width > 0.0 {
                clamp_unit((pos.x - left) / track_width)
            } else {
                0.0
            };
            if fraction != *value {
                *value = fraction;
                response.mark_changed();
            }
        }
    }

    if response.has_focus() {
        let (decrease, increase) = ui.input(|input| {
            (
                input.key_pressed(egui::Key::ArrowLeft),
                input.key_pressed(egui::Key::ArrowRight),
            )
        });
        let delta = (f32::from(u8::from(increase)) - f32::from(u8::from(decrease))) * KEY_STEP;
        if delta != 0.0 {
            *value = clamp_unit(*value + delta);
            response.mark_changed();
        }
    }

    draw(ui, rect, *value, left, track_width, cache);
    let knob = knob_center(rect, left, track_width, *value);
    let knob_rect = Rect::from_center_size(knob, Vec2::splat(KNOB));
    focus_ring(ui, &response, knob_rect, KNOB / 2.0);
    response
}

/// Clamps to `0..=1`; NaN becomes 0.
fn clamp_unit(value: f32) -> f32 {
    if value.is_nan() {
        0.0
    } else {
        value.clamp(0.0, 1.0)
    }
}

/// Where the knob centre sits for `value`.
fn knob_center(rect: Rect, left: f32, track_width: f32, value: f32) -> Pos2 {
    Pos2::new(left + track_width * value, rect.center().y)
}

fn draw(ui: &Ui, rect: Rect, value: f32, left: f32, track_width: f32, cache: &mut ShapeCache) {
    let px = ppp(ui);
    let painter = ui.painter().clone();
    let cy = rect.center().y;

    let track_rect = Rect::from_min_max(
        Pos2::new(left, cy - TRACK_HEIGHT / 2.0),
        Pos2::new(left + track_width, cy + TRACK_HEIGHT / 2.0),
    );
    let track = capsule_fill(
        cache,
        "widget.slider.track",
        track_rect.size(),
        px,
        color::PAPER,
    );
    paint_mesh(&painter, &track, track_rect.center(), 1.0);

    let knob_x = left + track_width * value;
    if knob_x - left >= 1.0 {
        let fill_rect = Rect::from_min_max(
            Pos2::new(left, cy - TRACK_HEIGHT / 2.0),
            Pos2::new(knob_x, cy + TRACK_HEIGHT / 2.0),
        );
        let fill = capsule_fill(
            cache,
            "widget.slider.fill",
            fill_rect.size(),
            px,
            color::ACCENT,
        );
        paint_mesh(&painter, &fill, fill_rect.center(), 1.0);
    }

    let knob = Pos2::new(knob_x, cy);
    let knob_disc = dot_fill(cache, "widget.slider.knob", KNOB, px, color::PAPER);
    paint_mesh(&painter, &knob_disc, knob, 1.0);
    let ring = arc_outline(
        cache,
        "widget.slider.ring",
        KNOB,
        KNOB_RING,
        360.0,
        px,
        color::ACCENT,
    );
    paint_mesh(&painter, &ring, knob, 1.0);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widgets::test_support::{self, click_events, key_events, settle};
    use eframe::egui::{self, Rect, Vec2};

    const SIZE: Vec2 = Vec2::new(320.0, 120.0);

    /// One frame of the slider, returning its rectangle.
    fn frame(
        ctx: &egui::Context,
        cache: &mut ShapeCache,
        value: &mut f32,
        time: f64,
        events: Vec<egui::Event>,
    ) -> Rect {
        let mut rect = Rect::NOTHING;
        test_support::frame(ctx, SIZE, time, events, |ui| {
            rect = slider(ui, value, "Volume", cache).rect;
        });
        rect
    }

    #[test]
    fn hit_target_is_at_least_32_px() {
        let ctx = test_support::ctx();
        let mut cache = ShapeCache::new();
        let mut value = 0.5;
        let mut rect = Rect::NOTHING;
        settle(&ctx, SIZE, |ui| {
            rect = slider(ui, &mut value, "Volume", &mut cache).rect;
        });
        assert!(
            rect.width() >= crate::widgets::MIN_HIT && rect.height() >= crate::widgets::MIN_HIT
        );
    }

    #[test]
    fn slider_clamps_to_unit_range() {
        let ctx = test_support::ctx();
        let mut cache = ShapeCache::new();
        let mut value = 0.5;
        let mut rect = Rect::NOTHING;
        settle(&ctx, SIZE, |ui| {
            rect = slider(ui, &mut value, "Volume", &mut cache).rect;
        });

        // A press far past the right end clamps to 1.
        let past_end = Pos2::new(rect.right() - 1.0, rect.center().y);
        frame(&ctx, &mut cache, &mut value, 3.0, click_events(past_end));
        // The knob travels the full width, so one pixel short of the end is
        // about 1 - 1/width.
        assert!((value - 1.0).abs() < 0.02, "got {value}");

        // A press past the left end clamps to 0.
        let before_start = Pos2::new(rect.left() + 0.5, rect.center().y);
        frame(
            &ctx,
            &mut cache,
            &mut value,
            3.1,
            click_events(before_start),
        );
        assert!(value.abs() < 0.02, "got {value}");
    }

    #[test]
    fn out_of_range_start_value_is_clamped() {
        let ctx = test_support::ctx();
        let mut cache = ShapeCache::new();
        let mut value = 3.0;
        settle(&ctx, SIZE, |ui| {
            slider(ui, &mut value, "Volume", &mut cache);
        });
        assert_eq!(value, 1.0);
    }

    #[test]
    fn arrow_keys_move_the_focused_slider_within_range() {
        let ctx = test_support::ctx();
        let mut cache = ShapeCache::new();
        let mut value = 0.98;
        settle(&ctx, SIZE, |ui| {
            slider(ui, &mut value, "Volume", &mut cache);
        });
        frame(
            &ctx,
            &mut cache,
            &mut value,
            3.0,
            key_events(egui::Key::Tab),
        );
        frame(
            &ctx,
            &mut cache,
            &mut value,
            3.1,
            key_events(egui::Key::ArrowRight),
        );
        assert_eq!(value, 1.0, "Right stops at 1");
        frame(
            &ctx,
            &mut cache,
            &mut value,
            3.2,
            key_events(egui::Key::ArrowLeft),
        );
        assert!((value - 0.95).abs() < 1e-6, "Left steps back by 0.05");
    }
}
