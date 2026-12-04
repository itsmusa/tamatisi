//! The countdown (F2): the time as one line of text in the brand font, with the
//! font's natural digit spacing, centred on an anchor.
//!
//! The design sets the digits this way ("04:12" has no gap after the 1), so
//! the time is one galley and its width is the width of that text. Layouts size
//! around [`text_width`]; the pill's width glides when the time changes width.

use eframe::egui::{Align2, Color32, Pos2, Rect, Ui};

use crate::theme::TextStyleSpec;

/// The natural width of `text` in `spec`'s font, measured with the loaded fonts.
pub fn text_width(ui: &Ui, text: &str, spec: &TextStyleSpec) -> f32 {
    ui.painter()
        .layout_no_wrap(text.to_owned(), spec.font_id(), Color32::WHITE)
        .size()
        .x
}

/// Paint `text` as one galley centred on `center`, in `spec`'s font and
/// `color`. Returns the rectangle the text was painted in.
pub fn countdown(
    ui: &mut Ui,
    text: &str,
    spec: &TextStyleSpec,
    color: Color32,
    center: Pos2,
) -> Rect {
    ui.painter()
        .text(center, Align2::CENTER_CENTER, text, spec.font_id(), color)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::type_;
    use crate::widgets::test_support;
    use eframe::egui::Vec2;

    #[test]
    fn countdown_text_is_centred_on_the_anchor() {
        let ctx = test_support::ctx();
        let anchor = Pos2::new(120.0, 60.0);
        let mut drawn = None;
        test_support::settle(&ctx, Vec2::new(300.0, 200.0), |ui| {
            drawn = Some(countdown(
                ui,
                "04:12",
                &type_::HEADLINE,
                Color32::BLACK,
                anchor,
            ));
        });
        let rect = drawn.expect("the frame ran");
        assert!(
            (rect.center() - anchor).length() < 0.01,
            "text centred at {:?}, anchor {anchor:?}",
            rect.center()
        );
    }

    #[test]
    fn countdown_width_is_the_natural_text_width() {
        let ctx = test_support::ctx();
        let mut checked = Vec::new();
        test_support::settle(&ctx, Vec2::new(300.0, 200.0), |ui| {
            checked.clear();
            for text in ["04:12", "11:11", "10:59", "25:00"] {
                let natural = text_width(ui, text, &type_::HEADLINE);
                let drawn = countdown(
                    ui,
                    text,
                    &type_::HEADLINE,
                    Color32::BLACK,
                    Pos2::new(150.0, 100.0),
                );
                checked.push((text, natural, drawn.width()));
            }
        });
        for (text, natural, drawn) in checked {
            assert!(
                (natural - drawn).abs() < 0.01,
                "{text}: measured {natural}, painted {drawn}"
            );
        }
    }
}
