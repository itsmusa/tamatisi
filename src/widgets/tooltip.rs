//! Tooltip: a solid Paper box with a raised shadow and radius `S`, drawn just
//! below an anchor. The first line is Caption `INK`; the rest are Micro `TEXT_3`.
//!
//! Tooltips are never glass (see the module comment in `glass`).

use eframe::egui::{Painter, Pos2, Rect, Vec2};

use crate::theme::{color, radius, shadow, space, type_};

/// Gap between the anchor and the box's top edge. No token.
const GAP: f32 = 6.0;

/// The box for `content` (the text block's size), centred under `anchor`.
pub fn box_rect(anchor: Pos2, content: Vec2) -> Rect {
    let size = Vec2::new(content.x + space::M * 2.0, content.y + space::S * 2.0);
    Rect::from_min_size(Pos2::new(anchor.x - size.x / 2.0, anchor.y + GAP), size)
}

/// Paint a tooltip under `anchor`. Does nothing for an empty list of lines.
pub fn tooltip(painter: &Painter, anchor: Pos2, lines: &[&str]) {
    if lines.is_empty() {
        return;
    }
    let galleys: Vec<_> = lines
        .iter()
        .enumerate()
        .map(|(index, line)| {
            let (style, text_color) = if index == 0 {
                (&type_::CAPTION, color::INK)
            } else {
                (&type_::MICRO, color::TEXT_3)
            };
            (
                painter.layout_no_wrap((*line).to_owned(), style.font_id(), text_color),
                text_color,
            )
        })
        .collect();

    let width = galleys
        .iter()
        .map(|(galley, _)| galley.size().x)
        .fold(0.0_f32, f32::max);
    let height: f32 = galleys
        .iter()
        .map(|(galley, _)| galley.size().y)
        .sum::<f32>()
        + space::XS * (galleys.len() - 1) as f32;
    let rect = box_rect(anchor, Vec2::new(width, height));

    painter.add(shadow::RAISED.as_shape(rect, radius::S));
    painter.rect_filled(rect, radius::S, color::PAPER);

    let mut y = rect.top() + space::S;
    for (galley, text_color) in galleys {
        let line_height = galley.size().y;
        let x = rect.center().x - galley.size().x / 2.0;
        painter.galley(Pos2::new(x, y), galley, text_color);
        y += line_height + space::XS;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn box_is_centred_under_the_anchor() {
        let rect = box_rect(Pos2::new(100.0, 20.0), Vec2::new(60.0, 30.0));
        assert_eq!(rect.center().x, 100.0);
        assert_eq!(rect.top(), 20.0 + GAP);
        assert_eq!(
            rect.size(),
            Vec2::new(60.0 + space::M * 2.0, 30.0 + space::S * 2.0)
        );
    }

    #[test]
    fn box_never_sits_above_the_anchor() {
        let rect = box_rect(Pos2::new(0.0, 0.0), Vec2::ZERO);
        assert!(rect.top() > 0.0);
    }
}
