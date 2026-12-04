//! Text buttons: a filled Primary capsule ("Start break") and an outlined
//! `TEXT_ACCENT` capsule ("Reset").

use eframe::egui::{Response, Role, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo};

use crate::brush::{self, CacheKey, PenOpts, Rng, ShapeCache};
use crate::theme::{color, radius, type_};

use super::{cached, focus_ring, hit_rect, paint_mesh, point_cursor, with_alpha, HOVER_OVERLAY};

/// Text buttons in the design have generous horizontal padding.
const PAD_X: f32 = 20.0;
const PAD_Y: f32 = 10.0;

/// Height of a text button with a one-line label. The pill lays out its text
/// button before drawing it, so it needs the height without a galley.
pub const HEIGHT: f32 = type_::CAPTION.line_height + PAD_Y * 2.0;

/// Width of a text button whose label is `label_width` wide.
pub fn width_for(label_width: f32) -> f32 {
    label_width + PAD_X * 2.0
}
/// The outlined capsule's pen width (criterion 2).
const OUTLINE_WIDTH: f32 = 1.5;
/// Samples round the capsule before the blob smooths it.
const CAPSULE_POINTS: usize = 12;

const SEED_FILLED: u64 = 0xC0FF_EE02_0000_0001;
const SEED_OUTLINE: u64 = 0xC0FF_EE02_0000_0002;

/// Pen options for the outlined capsule.
const OUTLINE_PEN: PenOpts = PenOpts {
    inset: 1.0,
    overshoot: 16.0,
    wobble: 0.5,
    start: 0.12,
};

/// Which look a text button has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Filled,
    Outline,
}

impl Kind {
    fn seed(self) -> u64 {
        match self {
            Self::Filled => SEED_FILLED,
            Self::Outline => SEED_OUTLINE,
        }
    }

    fn text_color(self) -> eframe::egui::Color32 {
        match self {
            Self::Filled => color::ON_ACCENT,
            Self::Outline => color::TEXT_ACCENT,
        }
    }
}

/// Draw a text button and return its response.
pub fn text_button(ui: &mut Ui, label: &str, kind: Kind, cache: &mut ShapeCache) -> Response {
    draw(ui, label, kind, None, cache)
}

/// Like [`text_button`], at a fixed `size` with the label centred in it. Screen 19
/// draws its Reset button at 58 × 28; the padded size would be wider and taller.
pub fn text_button_fixed(
    ui: &mut Ui,
    label: &str,
    kind: Kind,
    size: Vec2,
    cache: &mut ShapeCache,
) -> Response {
    draw(ui, label, kind, Some(size), cache)
}

fn draw(
    ui: &mut Ui,
    label: &str,
    kind: Kind,
    fixed: Option<Vec2>,
    cache: &mut ShapeCache,
) -> Response {
    let font_id = type_::CAPTION.font_id();
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font_id, kind.text_color());
    let size = fixed.unwrap_or_else(|| {
        Vec2::new(
            galley.size().x + PAD_X * 2.0,
            galley.size().y.max(type_::CAPTION.line_height) + PAD_Y * 2.0,
        )
    });

    let (rect, slot) = ui.allocate_exact_size(size, Sense::hover());
    let response = ui.interact(hit_rect(rect), slot.id.with("hit"), Sense::click());
    let center = rect.center();
    let ppp = ui.ctx().pixels_per_point();
    let painter = ui.painter().clone();

    point_cursor(ui, &response);

    match kind {
        Kind::Filled => {
            let key = CacheKey::new("widget.text_button.filled", kind.seed(), rect.size(), ppp);
            let mesh = cached(cache, key, || {
                let mut rng = Rng::new(kind.seed());
                let capsule = brush::capsule_points(
                    eframe::egui::Rect::from_center_size(eframe::egui::Pos2::ZERO, size),
                    CAPSULE_POINTS,
                );
                let ring = brush::blob(&capsule, &mut rng, brush::JITTER);
                brush::fan_mesh(&ring, eframe::egui::Pos2::ZERO, color::ACCENT)
            });
            paint_mesh(&painter, &mesh, center, 1.0);
        }
        // A fixed-size outline (Reset on screen 19) is a plain rounded stroke, as
        // the design draws it; the brush outline has a notch at this size.
        Kind::Outline if fixed.is_some() => {
            painter.rect_stroke(
                rect,
                radius::FULL,
                Stroke::new(OUTLINE_WIDTH, color::TEXT_ACCENT),
                StrokeKind::Inside,
            );
        }
        Kind::Outline => {
            let key = CacheKey::new("widget.text_button.outline", kind.seed(), rect.size(), ppp);
            let mesh = cached(cache, key, || {
                let mut rng = Rng::new(kind.seed());
                let mut points = brush::pen_capsule(size, &mut rng, OUTLINE_PEN);
                let half = size / 2.0;
                for point in &mut points {
                    *point -= half;
                }
                let outline = brush::stroke(
                    &points,
                    &mut rng,
                    brush::StrokeOpts {
                        width: OUTLINE_WIDTH,
                        jitter: brush::JITTER,
                        sharp: false,
                    },
                );
                brush::strip_mesh_feathered(&outline, color::TEXT_ACCENT, ppp)
            });
            paint_mesh(&painter, &mesh, center, 1.0);
        }
    }

    if response.hovered() {
        painter.rect_filled(rect, radius::FULL, with_alpha(color::INK, HOVER_OVERLAY));
    }

    painter.galley(center - galley.size() / 2.0, galley, kind.text_color());

    focus_ring(ui, &response, rect, radius::FULL);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widgets::test_support::{self, click_events, key_events, settle};
    use crate::widgets::MIN_HIT;
    use eframe::egui::{self, Rect, Vec2};

    const SIZE: Vec2 = Vec2::new(320.0, 120.0);

    fn place(ctx: &egui::Context, cache: &mut ShapeCache, kind: Kind) -> Rect {
        let mut rect = Rect::NOTHING;
        settle(ctx, SIZE, |ui| {
            rect = text_button(ui, "Start break", kind, cache).rect;
        });
        rect
    }

    #[test]
    fn fixed_button_keeps_its_width_and_has_a_32_px_hit_target() {
        let ctx = test_support::ctx();
        let mut cache = ShapeCache::new();
        let mut rect = Rect::NOTHING;
        settle(&ctx, SIZE, |ui| {
            rect = text_button_fixed(
                ui,
                "Reset",
                Kind::Outline,
                Vec2::new(58.0, 28.0),
                &mut cache,
            )
            .rect;
        });
        // The capsule stays 58 × 28; only the hit target grows in height.
        assert_eq!(rect.width(), 58.0);
        assert!(rect.height() >= MIN_HIT);
    }

    #[test]
    fn both_kinds_click_with_the_pointer() {
        for kind in [Kind::Filled, Kind::Outline] {
            let ctx = test_support::ctx();
            let mut cache = ShapeCache::new();
            let rect = place(&ctx, &mut cache, kind);

            let mut hit = false;
            test_support::frame(&ctx, SIZE, 3.0, click_events(rect.center()), |ui| {
                hit = text_button(ui, "Start break", kind, &mut cache).clicked();
            });
            assert!(hit, "{kind:?} did not click with the pointer");
        }
    }

    #[test]
    fn both_kinds_click_with_space_and_enter() {
        for kind in [Kind::Filled, Kind::Outline] {
            for key in [egui::Key::Space, egui::Key::Enter] {
                let ctx = test_support::ctx();
                let mut cache = ShapeCache::new();
                place(&ctx, &mut cache, kind);

                test_support::frame(&ctx, SIZE, 3.0, key_events(egui::Key::Tab), |ui| {
                    text_button(ui, "Reset", kind, &mut cache);
                });
                let mut hit = false;
                test_support::frame(&ctx, SIZE, 3.1, key_events(key), |ui| {
                    hit = text_button(ui, "Reset", kind, &mut cache).clicked();
                });
                assert!(hit, "{kind:?} did not click with {key:?}");
            }
        }
    }
}
