//! Two-tab selector: inactive `TEXT_2` (tabs sit on Surface panels; Text 3 fails AA there), active `TEXT_ACCENT`
//! with a Primary underline (FigCraft screen 15), separated by a slash.

use eframe::egui::{Pos2, Rect, Role, Sense, Ui, Vec2, WidgetInfo};

use crate::theme::{color, TextStyleSpec};

use super::{focus_ring, hit_rect, point_cursor};

/// The active tab's underline (criterion 4).
const UNDERLINE_WIDTH: f32 = 2.0;
/// Room between the text and the underline.
const UNDERLINE_GAP: f32 = 4.0;
/// Space from the first label to the "/" (screen 15: a 10 px ink gap).
const SEPARATOR_PAD_BEFORE: f32 = 9.0;
/// Space from the "/" to the second label.
const SEPARATOR_PAD_AFTER: f32 = 8.0;
/// The inactive label and the "/" sit this far below the active label's
/// line (screen 15 measures 3 px).
const INACTIVE_DROP: f32 = 3.0;

/// Layout of one tabs row, in paint order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TabsLayout {
    pub tabs: [Rect; 2],
    pub separator: Rect,
}

/// The height of a tabs row for `spec`.
pub fn row_height(spec: &TextStyleSpec) -> f32 {
    spec.line_height + UNDERLINE_GAP + UNDERLINE_WIDTH
}

/// The width of a tabs row.
pub fn row_width(widths: [f32; 2], separator_width: f32) -> f32 {
    widths[0] + SEPARATOR_PAD_BEFORE + separator_width + SEPARATOR_PAD_AFTER + widths[1]
}

/// Pure layout: where the two labels and the separator sit inside `rect`.
/// `show` drops the inactive label and the separator by `INACTIVE_DROP`.
pub fn layout(rect: Rect, widths: [f32; 2], separator_width: f32) -> TabsLayout {
    let height = rect.height();
    let tab0 = Rect::from_min_size(rect.min, Vec2::new(widths[0], height));
    let sep_left = tab0.right() + SEPARATOR_PAD_BEFORE;
    let separator = Rect::from_min_size(
        Pos2::new(sep_left, rect.top()),
        Vec2::new(separator_width, height),
    );
    let tab1 = Rect::from_min_size(
        Pos2::new(separator.right() + SEPARATOR_PAD_AFTER, rect.top()),
        Vec2::new(widths[1], height),
    );
    TabsLayout {
        tabs: [tab0, tab1],
        separator,
    }
}

/// Draw a two-tab selector. Returns the index that was activated, if any.
pub fn tabs(ui: &mut Ui, labels: [&str; 2], active: usize, spec: &TextStyleSpec) -> Option<usize> {
    let font_id = spec.font_id();
    let galleys: Vec<_> = labels
        .iter()
        .map(|label| {
            ui.painter()
                .layout_no_wrap((*label).to_owned(), font_id.clone(), color::INK)
        })
        .collect();
    let widths = [galleys[0].size().x, galleys[1].size().x];
    let slash = ui
        .painter()
        .layout_no_wrap("/".to_owned(), font_id, color::TEXT_2);

    let size = Vec2::new(row_width(widths, slash.size().x), row_height(spec));
    let (rect, container) = ui.allocate_exact_size(size, Sense::hover());
    let layout = layout(rect, widths, slash.size().x);
    let painter = ui.painter().clone();

    let mut clicked = None;
    for (index, tab) in layout.tabs.iter().enumerate() {
        let response = ui.interact(
            hit_rect(*tab),
            container.id.with(("tab", index)),
            Sense::click(),
        );
        point_cursor(ui, &response);
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, labels[index]));
        if response.clicked() {
            clicked = Some(index);
        }

        // Laid out in the label's own colour: a galley keeps the colour it was
        // laid out with, so the one measured above cannot be recoloured.
        let active_label = index == active;
        let label_color = if active_label {
            color::TEXT_ACCENT
        } else {
            color::TEXT_2
        };
        let label = painter.layout_no_wrap(labels[index].to_owned(), spec.font_id(), label_color);
        let text_y = tab.top() + spec.line_height / 2.0 + drop_for(active_label);
        painter.galley(
            Pos2::new(tab.left(), text_y - label.size().y / 2.0),
            label,
            label_color,
        );
        if index == active {
            painter.rect_filled(
                Rect::from_min_max(
                    Pos2::new(tab.left(), tab.bottom() - UNDERLINE_WIDTH),
                    Pos2::new(tab.right(), tab.bottom()),
                ),
                0.0,
                // Primary deep on screen 15 (#8C3F32), not Primary.
                color::TEXT_ACCENT,
            );
        }

        focus_ring(ui, &response, *tab, 0.0);
    }

    painter.galley(
        Pos2::new(
            layout.separator.left(),
            layout.separator.top() + spec.line_height / 2.0 - slash.size().y / 2.0
                + drop_for(false),
        ),
        slash,
        color::TEXT_2,
    );

    clicked
}

/// How far a label sits below the row's line: the inactive one drops.
fn drop_for(active: bool) -> f32 {
    if active {
        0.0
    } else {
        INACTIVE_DROP
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::type_;
    use crate::widgets::test_support::{self, click_events, key_events, settle};
    use crate::widgets::MIN_HIT;
    use eframe::egui::{self, Rect, Vec2};

    const SIZE: Vec2 = Vec2::new(320.0, 120.0);
    const LABELS: [&str; 2] = ["To-do", "Completed"];

    /// Measure the row exactly as `tabs` does, inside a real frame.
    fn row(ctx: &egui::Context) -> Rect {
        let mut rect = Rect::NOTHING;
        test_support::frame(ctx, SIZE, 0.0, Vec::new(), |ui| {
            let font_id = type_::CAPTION.font_id();
            let widths = LABELS.map(|label| {
                ui.painter()
                    .layout_no_wrap(label.to_owned(), font_id.clone(), color::INK)
                    .size()
                    .x
            });
            let slash = ui
                .painter()
                .layout_no_wrap("/".to_owned(), font_id, color::TEXT_2)
                .size()
                .x;
            let origin = ui.next_widget_position();
            rect = Rect::from_min_size(
                origin,
                Vec2::new(row_width(widths, slash), row_height(&type_::CAPTION)),
            );
            tabs(ui, LABELS, 0, &type_::CAPTION);
        });
        rect
    }

    #[test]
    fn every_tab_hit_target_is_at_least_32_px() {
        let ctx = test_support::ctx();
        let rect = row(&ctx);
        let font_id = type_::CAPTION.font_id();
        let widths = LABELS.map(|label| {
            ctx.fonts_mut(|fonts| {
                fonts
                    .layout_no_wrap(label.to_owned(), font_id.clone(), color::INK)
                    .size()
                    .x
            })
        });
        let slash = ctx.fonts_mut(|fonts| {
            fonts
                .layout_no_wrap("/".to_owned(), font_id, color::TEXT_2)
                .size()
                .x
        });
        for tab in layout(rect, widths, slash).tabs {
            let hit = hit_rect(tab);
            assert!(hit.width() >= MIN_HIT && hit.height() >= MIN_HIT);
        }
    }

    #[test]
    fn clicking_the_second_tab_selects_it() {
        let ctx = test_support::ctx();
        settle(&ctx, SIZE, |ui| {
            tabs(ui, LABELS, 0, &type_::CAPTION);
        });
        let rect = row(&ctx);
        let font_id = type_::CAPTION.font_id();
        let widths = LABELS.map(|label| {
            ctx.fonts_mut(|fonts| {
                fonts
                    .layout_no_wrap(label.to_owned(), font_id.clone(), color::INK)
                    .size()
                    .x
            })
        });
        let slash = ctx.fonts_mut(|fonts| {
            fonts
                .layout_no_wrap("/".to_owned(), font_id, color::TEXT_2)
                .size()
                .x
        });
        let layout = layout(rect, widths, slash);

        let mut chosen = None;
        test_support::frame(
            &ctx,
            SIZE,
            3.1,
            click_events(layout.tabs[1].center()),
            |ui| {
                chosen = tabs(ui, LABELS, 0, &type_::CAPTION);
            },
        );
        assert_eq!(chosen, Some(1));
    }

    #[test]
    fn tab_activates_with_enter() {
        let ctx = test_support::ctx();
        settle(&ctx, SIZE, |ui| {
            tabs(ui, LABELS, 0, &type_::CAPTION);
        });
        test_support::frame(&ctx, SIZE, 3.0, key_events(egui::Key::Tab), |ui| {
            tabs(ui, LABELS, 0, &type_::CAPTION);
        });
        let mut chosen = None;
        test_support::frame(&ctx, SIZE, 3.1, key_events(egui::Key::Enter), |ui| {
            chosen = tabs(ui, LABELS, 0, &type_::CAPTION);
        });
        assert_eq!(chosen, Some(0));
    }
}
