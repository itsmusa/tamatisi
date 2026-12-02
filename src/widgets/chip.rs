//! Status chips: a small panel capsule with Caption `TEXT_2` text.

use eframe::egui::{Response, Sense, Ui, Vec2};

use crate::theme::{color, radius, type_};

use super::{focus_ring, point_cursor};

/// Chip padding: 4 px vertical, 12 px horizontal (criterion 3).
const PAD_Y: f32 = 4.0;
const PAD_X: f32 = 12.0;

/// Draw a chip and return its response.
pub fn chip(ui: &mut Ui, label: &str) -> Response {
    let font_id = type_::CAPTION.font_id();
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font_id, color::TEXT_2);
    let size = Vec2::new(
        galley.size().x + PAD_X * 2.0,
        galley.size().y.max(type_::CAPTION.line_height) + PAD_Y * 2.0,
    );

    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    point_cursor(ui, &response);

    ui.painter().rect_filled(rect, radius::FULL, color::SURFACE);
    ui.painter()
        .galley(rect.center() - galley.size() / 2.0, galley, color::TEXT_2);
    focus_ring(ui, &response, rect, radius::FULL);
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widgets::test_support::{self, key_events, settle};
    use eframe::egui::{self, Vec2};

    const SIZE: Vec2 = Vec2::new(320.0, 120.0);

    #[test]
    fn chip_is_focusable() {
        let ctx = test_support::ctx();
        settle(&ctx, SIZE, |ui| {
            chip(ui, "Focus · 1 of 4");
        });
        let mut focused = false;
        test_support::frame(&ctx, SIZE, 3.0, key_events(egui::Key::Tab), |ui| {
            focused = chip(ui, "Focus · 1 of 4").has_focus();
        });
        assert!(focused);
    }
}
