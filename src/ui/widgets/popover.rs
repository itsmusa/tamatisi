//! Popover: a solid Paper panel with a raised shadow and radius `L`, shown in
//! its own foreground layer at `anchor`. Its contents are ordinary widgets, so
//! they take part in the keyboard focus order like any other.
//!
//! Popovers are never glass (see the module comment in `glass`).

use eframe::egui::{self, Frame, Margin, Order, Pos2, Ui};

use crate::theme::{color, radius, shadow, space};

/// Show `add_contents` in a popover whose top-left corner is `anchor`.
pub fn popover<R>(ui: &Ui, anchor: Pos2, add_contents: impl FnOnce(&mut Ui) -> R) -> R {
    let id = ui.scope_id().with("popover");
    egui::Area::new(id)
        .order(Order::Foreground)
        .fixed_pos(anchor)
        .show(ui.ctx(), |ui| {
            Frame::NONE
                .fill(color::PAPER)
                .corner_radius(radius::L as u8)
                .shadow(shadow::RAISED)
                .inner_margin(Margin::same(space::M as i8))
                .show(ui, add_contents)
                .inner
        })
        .inner
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widgets::test_support::{self, key_events};
    use eframe::egui::Vec2;

    const SIZE: Vec2 = Vec2::new(320.0, 200.0);
    const LABELS: [&str; 3] = ["Expand", "Settings…", "Quit"];

    /// One frame: the popover with three buttons, returning the label that has
    /// keyboard focus, if any.
    fn frame(ctx: &egui::Context, time: f64, events: Vec<egui::Event>) -> Option<&'static str> {
        let mut focused = None;
        test_support::frame(ctx, SIZE, time, events, |ui| {
            popover(ui, Pos2::new(20.0, 20.0), |ui| {
                for label in LABELS {
                    if ui.button(label).has_focus() {
                        focused = Some(label);
                    }
                }
            });
        });
        focused
    }

    #[test]
    fn popover_contents_take_keyboard_focus_in_layout_order() {
        let ctx = test_support::ctx();
        frame(&ctx, 0.0, Vec::new());
        for _ in 0..19 {
            frame(&ctx, 0.1, Vec::new());
        }
        let mut order = Vec::new();
        for step in 0..3 {
            let time = 3.0 + f64::from(step) * 0.1;
            order.push(frame(&ctx, time, key_events(egui::Key::Tab)));
        }
        assert_eq!(order, LABELS.map(Some));
    }
}
