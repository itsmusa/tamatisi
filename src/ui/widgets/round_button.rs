//! Round buttons: the main (64), side (44) and pill/top-bar (32) controls.
//!
//! Filled and Armed controls are a clean Primary disc with a white glyph.
//! Outline is a thin Primary circle with an Ink glyph (FigCraft screen 15).
//! Ghost draws no shape and uses the muted `TEXT_2` glyph. Disabled draws the
//! Outline look and takes no clicks, hover or focus (Stop in Focus · Ready).
//! The hit target is never smaller than 32 × 32.

use eframe::egui::{Response, Role, Sense, Stroke, Ui, Vec2, WidgetInfo};

use crate::brush::ShapeCache;
use crate::icons::{self, Icon};
use crate::theme::{color, icon, radius};

use super::{focus_ring, point_cursor, press_scale, with_alpha, HOVER_OVERLAY};

/// Which look a round button has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Filled,
    Outline,
    Ghost,
    Armed,
    /// Shown but inert: the Outline look, no clicks, no hover, no focus.
    Disabled,
}

/// Outline width: about 1.5 px on screen 15, so the ring reads as a light line.
const OUTLINE_WIDTH: f32 = 1.5;
/// Glyph size as a share of the button size, clamped to the icon tokens.
const GLYPH_SHARE: f32 = 0.45;

impl Kind {
    fn glyph_color(self) -> eframe::egui::Color32 {
        match self {
            Self::Filled | Self::Armed => color::ON_ACCENT,
            Self::Outline | Self::Disabled => color::INK,
            Self::Ghost => color::TEXT_2,
        }
    }

    /// Whether the button takes clicks, hover and focus.
    fn enabled(self) -> bool {
        self != Self::Disabled
    }
}

/// Draw a round button and return its response. `label` is the accessible name,
/// required because the glyph alone does not say what the button does.
pub fn round_button(
    ui: &mut Ui,
    kind: Kind,
    label: &str,
    icon: Icon,
    size: f32,
    cache: &mut ShapeCache,
) -> Response {
    let glyph = (size * GLYPH_SHARE).clamp(icon::S, icon::L);
    round_button_with_glyph(ui, kind, label, icon, size, glyph, cache)
}

/// Like [`round_button`], with the glyph's size set by the caller (for
/// screens that size their glyphs from a token, such as the top bar).
pub fn round_button_with_glyph(
    ui: &mut Ui,
    kind: Kind,
    label: &str,
    icon: Icon,
    size: f32,
    glyph: f32,
    // Kept so every caller keeps its shared cache; the look needs no mesh.
    _cache: &mut ShapeCache,
) -> Response {
    let hit = size.max(super::MIN_HIT);
    let sense = if kind.enabled() {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (slot, response) = ui.allocate_exact_size(Vec2::splat(hit), sense);
    let pressed = press_scale(ui, &response);
    let rect = eframe::egui::Rect::from_center_size(slot.center(), Vec2::splat(size));
    let shape = eframe::egui::Rect::from_center_size(slot.center(), Vec2::splat(size * pressed));
    let center = rect.center();
    let painter = ui.painter().clone();

    if kind.enabled() {
        point_cursor(ui, &response);
    }

    // Egui anti-aliases circles and strokes; it does not anti-alias meshes,
    // so the disc and the ring are drawn as shapes, not cached meshes.
    match kind {
        Kind::Filled | Kind::Armed => {
            painter.circle_filled(center, size / 2.0 * pressed, color::ACCENT);
        }
        Kind::Outline | Kind::Disabled => {
            // The stroke is centred half a width in, so its outer edge sits on
            // the button's radius.
            let radius_centre = (size - OUTLINE_WIDTH) / 2.0 * pressed;
            painter.circle_stroke(
                center,
                radius_centre,
                Stroke::new(OUTLINE_WIDTH, color::ACCENT),
            );
        }
        Kind::Ghost => {}
    }

    if kind.enabled() && response.hovered() {
        painter.circle_filled(
            center,
            size / 2.0 * pressed,
            with_alpha(color::INK, HOVER_OVERLAY),
        );
    }

    let glyph_rect = eframe::egui::Rect::from_center_size(center, Vec2::splat(glyph * pressed));
    icons::paint(ui, icon, glyph * pressed, kind.glyph_color(), glyph_rect);

    focus_ring(ui, &response, shape, radius::FULL);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, kind.enabled(), label));
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widgets::test_support::{self, click_events, key_events, settle};
    use eframe::egui::{self, Rect, Vec2};

    const SIZE: Vec2 = Vec2::new(320.0, 120.0);

    fn place(ctx: &egui::Context, cache: &mut ShapeCache, kind: Kind) -> Rect {
        let mut rect = Rect::NOTHING;
        settle(ctx, SIZE, |ui| {
            rect = round_button(ui, kind, "Start", Icon::Play, 44.0, cache).rect;
        });
        rect
    }

    #[test]
    fn every_kind_clicks_with_the_pointer() {
        for kind in [Kind::Filled, Kind::Outline, Kind::Ghost, Kind::Armed] {
            let ctx = test_support::ctx();
            let mut cache = ShapeCache::new();
            let rect = place(&ctx, &mut cache, kind);

            let mut hit = false;
            test_support::frame(&ctx, SIZE, 3.0, click_events(rect.center()), |ui| {
                hit = round_button(ui, kind, "Start", Icon::Play, 44.0, &mut cache).clicked();
            });
            assert!(hit, "{kind:?} did not click with the pointer");
        }
    }

    #[test]
    fn every_kind_clicks_with_space_and_enter() {
        for kind in [Kind::Filled, Kind::Outline, Kind::Ghost, Kind::Armed] {
            for key in [egui::Key::Space, egui::Key::Enter] {
                let ctx = test_support::ctx();
                let mut cache = ShapeCache::new();
                place(&ctx, &mut cache, kind);

                // Tab focuses the only focusable widget; then Space/Enter click it.
                test_support::frame(&ctx, SIZE, 3.0, key_events(egui::Key::Tab), |ui| {
                    round_button(ui, kind, "Start", Icon::Play, 44.0, &mut cache);
                });
                let mut hit = false;
                test_support::frame(&ctx, SIZE, 3.1, key_events(key), |ui| {
                    hit = round_button(ui, kind, "Start", Icon::Play, 44.0, &mut cache).clicked();
                });
                assert!(hit, "{kind:?} did not click with {key:?}");
            }
        }
    }

    #[test]
    fn hit_target_is_at_least_32_px() {
        let ctx = test_support::ctx();
        let mut cache = ShapeCache::new();
        let mut rect = Rect::NOTHING;
        settle(&ctx, SIZE, |ui| {
            rect = round_button(ui, Kind::Filled, "Start", Icon::Play, 20.0, &mut cache).rect;
        });
        assert!(rect.width() >= 32.0 && rect.height() >= 32.0);
    }

    #[test]
    fn label_reaches_the_accessibility_tree() {
        let ctx = test_support::ctx();
        ctx.enable_accesskit();
        let mut cache = ShapeCache::new();
        let (_, output) = test_support::frame_output(&ctx, SIZE, 0.0, Vec::new(), |ui| {
            round_button(ui, Kind::Filled, "Pause", Icon::Pause, 44.0, &mut cache);
        });
        assert!(
            test_support::labels(&output)
                .iter()
                .any(|label| label == "Pause"),
            "the button's label is in the tree"
        );
    }

    #[test]
    fn a_round_button_cannot_be_built_without_a_label() {
        // A compile-time guard: dropping `label` from either signature breaks this.
        let _: fn(&mut Ui, Kind, &str, Icon, f32, &mut ShapeCache) -> Response = round_button;
        let _: fn(&mut Ui, Kind, &str, Icon, f32, f32, &mut ShapeCache) -> Response =
            round_button_with_glyph;
    }

    #[test]
    fn tab_order_follows_layout_order() {
        let ctx = test_support::ctx();
        let mut cache = ShapeCache::new();

        // Three buttons in a row, in layout order.
        for step in 0..3 {
            let mut focused = [false; 3];
            test_support::frame(
                &ctx,
                SIZE,
                1.0 + step as f64,
                key_events(egui::Key::Tab),
                |ui| {
                    ui.horizontal(|ui| {
                        for state in &mut focused {
                            *state = round_button(
                                ui,
                                Kind::Filled,
                                "Start",
                                Icon::Play,
                                44.0,
                                &mut cache,
                            )
                            .has_focus();
                        }
                    });
                },
            );
            assert!(focused[step], "tab {step} did not focus button {step}");
            assert_eq!(
                focused.iter().filter(|value| **value).count(),
                1,
                "exactly one button has focus"
            );
        }
    }

    #[test]
    fn disabled_button_ignores_clicks_and_keys() {
        let ctx = test_support::ctx();
        let mut cache = ShapeCache::new();
        let rect = place(&ctx, &mut cache, Kind::Disabled);

        let mut clicked = false;
        test_support::frame(&ctx, SIZE, 3.0, click_events(rect.center()), |ui| {
            clicked =
                round_button(ui, Kind::Disabled, "Stop", Icon::Close, 44.0, &mut cache).clicked();
        });
        assert!(!clicked, "a disabled button does not click");

        let mut focused = true;
        test_support::frame(&ctx, SIZE, 3.1, key_events(egui::Key::Tab), |ui| {
            focused =
                round_button(ui, Kind::Disabled, "Stop", Icon::Close, 44.0, &mut cache).has_focus();
        });
        assert!(!focused, "a disabled button is not focusable");
    }

    #[test]
    fn every_kind_draws_without_panicking() {
        let ctx = test_support::ctx();
        let mut cache = ShapeCache::new();
        for kind in [
            Kind::Filled,
            Kind::Outline,
            Kind::Ghost,
            Kind::Armed,
            Kind::Disabled,
        ] {
            test_support::frame(&ctx, SIZE, 0.0, Vec::new(), |ui| {
                round_button(ui, kind, "Start", Icon::Play, 64.0, &mut cache);
            });
        }
    }
}
