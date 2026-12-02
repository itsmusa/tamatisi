//! Progress ring: a hand-drawn 3 px `SURFACE` track with a progress arc from
//! 12 o'clock, clockwise, and a 20 px glyph in the middle.
//!
//! The ring is a display, not a control, so it senses only hover. It is not in
//! the Tab order.

use eframe::egui::{Color32, Rect, Response, Sense, Ui, Vec2};

use crate::brush::ShapeCache;
use crate::icons::{self, Icon};
use crate::theme::{color, icon};

use super::{arc_outline, paint_mesh, ppp};

/// Ring stroke width. No token: the design draws every ring at 3 px.
pub const TRACK_WIDTH: f32 = 3.0;

/// Draw a ring filled to `progress` (clamped to `0..=1`) in `color`, with
/// `glyph` in the middle. `rect` is the ring's square.
pub fn ring(
    ui: &mut Ui,
    rect: Rect,
    progress: f32,
    color: Color32,
    glyph: Icon,
    cache: &mut ShapeCache,
) -> Response {
    let response = ui.allocate_rect(rect, Sense::hover());
    let px = ppp(ui);
    let painter = ui.painter().clone();
    let diameter = rect.width().min(rect.height());
    let center = rect.center();

    let track = arc_outline(
        cache,
        "widget.ring.track",
        diameter,
        TRACK_WIDTH,
        360.0,
        px,
        color::SURFACE,
    );
    paint_mesh(&painter, &track, center, 1.0);

    let sweep = 360.0 * progress.clamp(0.0, 1.0);
    if sweep > 0.0 {
        let arc = arc_outline(
            cache,
            "widget.ring.progress",
            diameter,
            TRACK_WIDTH,
            sweep,
            px,
            color,
        );
        paint_mesh(&painter, &arc, center, 1.0);
    }

    let glyph_rect = Rect::from_center_size(center, Vec2::splat(icon::M));
    icons::paint(ui, glyph, icon::M, color::ICON, glyph_rect);
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widgets::test_support::{self, settle};
    use eframe::egui::{self, Pos2};

    const SIZE: Vec2 = Vec2::new(320.0, 120.0);

    #[test]
    fn ring_draws_at_every_progress_including_out_of_range() {
        let ctx = test_support::ctx();
        let mut cache = ShapeCache::new();
        for progress in [-0.5, 0.0, 0.25, 1.0, 2.0] {
            settle(&ctx, SIZE, |ui| {
                let rect = Rect::from_min_size(Pos2::new(8.0, 8.0), Vec2::splat(40.0));
                ring(
                    ui,
                    rect,
                    progress,
                    color::ACCENT,
                    Icon::TomatoFilled,
                    &mut cache,
                );
            });
        }
        assert!(!cache.is_empty());
    }

    #[test]
    fn ring_is_not_focusable() {
        let ctx = test_support::ctx();
        let mut cache = ShapeCache::new();
        let mut focused = true;
        test_support::frame(
            &ctx,
            SIZE,
            0.0,
            test_support::key_events(egui::Key::Tab),
            |ui| {
                let rect = Rect::from_min_size(Pos2::new(8.0, 8.0), Vec2::splat(40.0));
                focused = ring(ui, rect, 0.5, color::ACCENT, Icon::Tomato, &mut cache).has_focus();
            },
        );
        assert!(!focused);
    }
}
