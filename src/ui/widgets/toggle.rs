//! Toggle switch: a 36 × 20 track (Primary when on, Text inactive when off) with a
//! 16 px Paper knob that slides over `motion::MICRO`.
//!
//! The toggle does not own its state. It returns a `Response`; the caller flips
//! its value when `clicked()` is true.

use eframe::egui::{Pos2, Rect, Response, Role, Sense, Ui, Vec2, WidgetInfo};

use crate::brush::ShapeCache;
use crate::theme::{color, motion, size};

use super::{capsule_fill, dot_fill, focus_ring, hit_rect, paint_mesh, point_cursor, ppp};

/// Knob diameter. No token: the track token (`size.control.toggle-height`)
/// fixes the outside, and the knob is 4 px smaller than the track.
const KNOB: f32 = 16.0;
/// Space between the knob and the track's end.
const INSET: f32 = (size::TOGGLE_H - KNOB) / 2.0;

/// Draw a toggle showing `on`. `label` is the row's label, used as its
/// accessible name. Returns the response; flip the value on `clicked()`.
pub fn toggle(ui: &mut Ui, on: bool, label: &str, cache: &mut ShapeCache) -> Response {
    let (rect, slot) =
        ui.allocate_exact_size(Vec2::new(size::TOGGLE_W, size::TOGGLE_H), Sense::hover());
    let response = ui.interact(hit_rect(rect), slot.id.with("hit"), Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::CheckBox, true, on, label));
    point_cursor(ui, &response);
    let px = ppp(ui);
    let painter = ui.painter().clone();

    // Off is Text inactive (FigCraft screen 19), not Surface.
    let track_color = if on {
        color::ACCENT
    } else {
        color::TEXT_DISABLED
    };
    let track = capsule_fill(
        cache,
        "widget.toggle.track",
        Vec2::new(size::TOGGLE_W, size::TOGGLE_H),
        px,
        track_color,
    );
    paint_mesh(&painter, &track, rect.center(), 1.0);

    let t = ui
        .ctx()
        .animate_bool_with_time(response.id.with("knob"), on, motion::MICRO);
    let left = rect.left() + INSET + KNOB / 2.0;
    let right = rect.right() - INSET - KNOB / 2.0;
    let knob = Pos2::new(left + (right - left) * t, rect.center().y);
    let knob_mesh = dot_fill(cache, "widget.toggle.knob", KNOB, px, color::PAPER);
    paint_mesh(&painter, &knob_mesh, knob, 1.0);

    let ring = Rect::from_center_size(rect.center(), Vec2::new(size::TOGGLE_W, size::TOGGLE_H));
    focus_ring(ui, &response, ring, size::TOGGLE_H / 2.0);
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widgets::test_support::{self, click_events, key_events, settle};
    use crate::widgets::MIN_HIT;
    use eframe::egui::{self, Rect, Vec2};

    const SIZE: Vec2 = Vec2::new(320.0, 120.0);

    /// One frame of a caller that flips `on` whenever the toggle is clicked.
    fn frame(
        ctx: &egui::Context,
        cache: &mut ShapeCache,
        on: &mut bool,
        time: f64,
        events: Vec<egui::Event>,
    ) -> Rect {
        let mut rect = Rect::NOTHING;
        test_support::frame(ctx, SIZE, time, events, |ui| {
            let response = toggle(ui, *on, "Sound", cache);
            if response.clicked() {
                *on = !*on;
            }
            rect = response.rect;
        });
        rect
    }

    #[test]
    fn toggle_flips_on_click() {
        let ctx = test_support::ctx();
        let mut cache = ShapeCache::new();
        let mut on = false;
        let mut rect = Rect::NOTHING;
        settle(&ctx, SIZE, |ui| {
            rect = toggle(ui, on, "Sound", &mut cache).rect;
        });
        frame(&ctx, &mut cache, &mut on, 3.0, click_events(rect.center()));
        assert!(on, "one click turns the toggle on");
        frame(&ctx, &mut cache, &mut on, 3.1, click_events(rect.center()));
        assert!(!on, "a second click turns it off");
    }

    #[test]
    fn toggle_flips_with_space_when_focused() {
        let ctx = test_support::ctx();
        let mut cache = ShapeCache::new();
        let mut on = false;
        settle(&ctx, SIZE, |ui| {
            toggle(ui, on, "Sound", &mut cache);
        });
        frame(&ctx, &mut cache, &mut on, 3.0, key_events(egui::Key::Tab));
        frame(&ctx, &mut cache, &mut on, 3.1, key_events(egui::Key::Space));
        assert!(on);
    }

    #[test]
    fn hit_target_is_at_least_32_px() {
        let ctx = test_support::ctx();
        let mut cache = ShapeCache::new();
        let mut rect = Rect::NOTHING;
        settle(&ctx, SIZE, |ui| {
            rect = toggle(ui, false, "Sound", &mut cache).rect;
        });
        assert!(rect.width() >= MIN_HIT && rect.height() >= MIN_HIT);
    }

    #[test]
    fn toggle_draws_both_states() {
        let ctx = test_support::ctx();
        let mut cache = ShapeCache::new();
        for on in [false, true] {
            settle(&ctx, SIZE, |ui| {
                toggle(ui, on, "Sound", &mut cache);
            });
        }
        assert!(!cache.is_empty());
    }
}
