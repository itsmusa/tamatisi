//! Glass surfaces: the window body, the panels on it and the mini pill.
//!
//! `Look::Backdrop` is real frosted glass: the desktop behind the window (a
//! blurred screen capture, or the blurred wallpaper), from [`backdrop`], shows
//! through the translucent fills (window 80 %, panels 55 %,
//! pill 50 %). `Look::Frost` is the compositor look without a backdrop:
//! translucent fills, a hand-drawn Ink edge, a Primary-soft echo and, on the
//! pill, a raised shadow. `Look::Solid` is the fallback when nothing composites:
//! the same shapes, opaque, with no shadow and no edge light.
//!
//! Callers ask for `Frost` and the surface decides what it becomes (see
//! [`resolve`]): Backdrop when a wallpaper crop is ready, Solid without a
//! compositor, Frost otherwise. `TAMATISI_GLASS` overrides that.
//!
//! Glass is for surfaces only. Focused inputs, hovered rows, popovers and
//! tooltips are always solid `PAPER`, never glass, so text on them stays
//! legible (widgets follow that rule from F6).
//!
//! The hand-drawn edges come from [`brush`] and are cached in a [`GlassCache`]
//! the caller owns, so a still frame rebuilds no meshes or paths.

use std::collections::HashMap;

use eframe::egui::{
    epaint::{Mesh, RectShape},
    Color32, Painter, Pos2, Rect, Shape, Stroke, Vec2,
};

use crate::backdrop::{self, Frame, Layer, Pref};
use crate::brush::{self, CacheKey, PenOpts, Rng, ShapeCache, StrokeOpts};
use crate::theme::{color, radius, shadow};

// ---------- design values ----------
//
// The edge widths, jitters, pen options and echo shares below are the values
// the FigCraft generators draw with (edit 14 for the window, edit 11 for the
// pill). They are not tokens; the look is what has to match.

const WINDOW_RADIUS: f32 = radius::WINDOW;

/// Ink pen outline, window and pill.
const OUTLINE_WIDTH: f32 = 1.9;
const OUTLINE_JITTER: f32 = 0.15;

/// Echo: a lighter second pass along the right side and bottom-right corner.
const ECHO_WIDTH: f32 = 1.2;
const ECHO_JITTER: f32 = 0.2;
const ECHO_OPACITY: f32 = 0.8;

/// Edge light: a 1 px Paper line at 40 % along the top inner edge.
const EDGE_LIGHT_WIDTH: f32 = 1.0;
const EDGE_LIGHT_OPACITY: f32 = 0.4;

/// Pen options for the window outline and its echo (edit 14).
const WINDOW_PEN: PenOpts = PenOpts {
    inset: 1.4,
    overshoot: 40.0,
    wobble: 0.8,
    start: 0.03,
};
const WINDOW_ECHO_PEN: PenOpts = PenOpts {
    inset: 3.6,
    overshoot: 0.0,
    wobble: 1.2,
    start: 0.27,
};
/// Share of the window echo loop that is drawn: right side and bottom-right.
const WINDOW_ECHO_SHARE: f32 = 0.30;

/// Pen options for the pill outline and its echo (edit 11).
const PILL_PEN: PenOpts = PenOpts {
    inset: 1.6,
    overshoot: 26.0,
    wobble: 0.7,
    start: 0.08,
};
const PILL_ECHO_PEN: PenOpts = PenOpts {
    inset: -0.6,
    overshoot: 0.0,
    wobble: 1.0,
    start: 0.42,
};
/// Share of the pill echo loop that is drawn: the bottom-right arc.
const PILL_ECHO_SHARE: f32 = 0.45;

/// Salt for the echo's random stream. The outline and its echo draw from
/// separate streams so that a cache hit on one cannot reshape the other.
const ECHO_SALT: u64 = 0x9E37_79B9_7F4A_7C15;

// ---------- look ----------

/// How the surfaces adapt to the desktop. Frost assumes a compositor; Solid
/// is the fallback when nothing composites (context.md, D5). Backdrop is the
/// real blurred desktop behind the translucent fills.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Look {
    Backdrop,
    #[default]
    Frost,
    Solid,
}

impl Look {
    fn window_fill(self) -> Color32 {
        match self {
            Self::Backdrop => color::WINDOW_BLUR,
            Self::Frost => color::WINDOW_FROST,
            Self::Solid => color::BG_WINDOW,
        }
    }

    fn panel_fill(self) -> Color32 {
        match self {
            Self::Backdrop => color::PANEL_BLUR,
            Self::Frost => color::PANEL_FROST,
            Self::Solid => color::PANEL_SOLID,
        }
    }

    fn pill_fill(self) -> Color32 {
        match self {
            Self::Backdrop => color::PILL_BLUR,
            Self::Frost => color::PILL_FROST,
            Self::Solid => color::PAPER,
        }
    }
}

/// Glassmorphism is paused (2026-12-03): with no `TAMATISI_GLASS` override every
/// surface draws the flat design fill. Set to `false` to bring back the
/// detection below (Backdrop, Frost or Solid by what the desktop allows).
const GLASS_PAUSED: bool = true;

/// The look a surface draws with. `requested` is what the caller passed; a
/// `Frost` request becomes Backdrop, Frost or Solid by what the desktop allows
/// and by `TAMATISI_GLASS`. `Solid` is always Solid. While `GLASS_PAUSED`, a
/// request without an override is Solid.
pub fn resolve(requested: Look, frame: &Frame) -> Look {
    let has_backdrop = frame.mapping.is_some();
    match requested {
        Look::Solid => Look::Solid,
        _ if frame.pref == Pref::Solid => Look::Solid,
        _ if frame.pref == Pref::Frost => Look::Frost,
        _ if GLASS_PAUSED && frame.pref == Pref::Auto => Look::Solid,
        _ => match (frame.pref, frame.compositor) {
            // Nothing composites: a translucent surface would show black.
            (Pref::Auto, Some(false)) => Look::Solid,
            _ if has_backdrop => Look::Backdrop,
            _ => Look::Frost,
        },
    }
}

// ---------- cache ----------

/// Cached geometry for the hand-drawn edges, kept between frames.
///
/// The caller owns one and passes it in; the cache is keyed by part, seed,
/// size and pixels-per-point, so a still frame rebuilds nothing.
#[derive(Default)]
pub struct GlassCache {
    shapes: ShapeCache,
    paths: HashMap<CacheKey, Vec<Pos2>>,
    builds: usize,
    hits: usize,
}

impl GlassCache {
    pub fn new() -> Self {
        Self::default()
    }

    /// How many outlines were built from scratch. A still frame adds none.
    pub fn builds(&self) -> usize {
        self.builds
    }

    /// How many outlines came from the cache. A still frame is all hits.
    pub fn hits(&self) -> usize {
        self.hits
    }

    /// The cached mesh for `key`, built by `make` on a miss.
    fn mesh(&mut self, key: CacheKey, make: impl FnOnce() -> Mesh) -> Mesh {
        if self.shapes.get(&key).is_none() {
            self.builds += 1;
        } else {
            self.hits += 1;
        }
        self.shapes.get_or_insert(key, make).clone()
    }

    /// The cached centreline for `key`, built by `make` on a miss. eframe strokes
    /// these with its antialiased path tessellator. The older mesh edge was two
    /// hard pixel rows; the design's pen renders soft at 1x. A path uses one
    /// width, but the pen's ±0.16 px width wobble is below a pixel anyway.
    fn path(&mut self, key: CacheKey, make: impl FnOnce() -> Vec<Pos2>) -> Vec<Pos2> {
        if let Some(points) = self.paths.get(&key) {
            self.hits += 1;
            return points.clone();
        }
        self.builds += 1;
        let points = make();
        if self.paths.len() >= brush::MAX_CACHE_ENTRIES {
            self.paths.clear();
        }
        self.paths.insert(key, points.clone());
        points
    }
}

// ---------- surfaces ----------

/// The window body: a rounded rect with a pen edge and a soft echo.
pub fn window(painter: &Painter, rect: Rect, seed: u64, look: Look, cache: &mut GlassCache) {
    let frame = backdrop::frame(painter.ctx(), Layer::Window);
    let look = resolve(look, &frame);
    if let (Look::Backdrop, Some(map)) = (look, frame.mapping.as_ref()) {
        let ring = backdrop::rounded_ring(rect, WINDOW_RADIUS);
        painter.add(backdrop::textured(&ring, map));
    }
    painter.rect_filled(rect, WINDOW_RADIUS, look.window_fill());

    let size = rect.size();
    let offset = rect.min.to_vec2();
    let ppp = painter.ctx().pixels_per_point();

    let key = CacheKey::new("glass.window.outline", seed, size, ppp);
    let points = cache.path(key, || {
        let mut rng = Rng::new(seed);
        let loop_points = brush::pen_rrect(size, WINDOW_RADIUS, &mut rng, WINDOW_PEN);
        let outline = brush::stroke(
            &loop_points,
            &mut rng,
            StrokeOpts {
                width: OUTLINE_WIDTH,
                jitter: OUTLINE_JITTER,
                sharp: false,
            },
        );
        outline
            .left
            .iter()
            .zip(&outline.right)
            .map(|(left, right)| midpoint(*left, *right))
            .collect()
    });
    paint_path(painter, &points, offset, OUTLINE_WIDTH, color::INK);

    let key = CacheKey::new("glass.window.echo", seed, size, ppp);
    let points = cache.path(key, || {
        let mut rng = Rng::new(seed ^ ECHO_SALT);
        let mut loop_points = brush::pen_rrect(size, WINDOW_RADIUS, &mut rng, WINDOW_ECHO_PEN);
        keep_share(&mut loop_points, WINDOW_ECHO_SHARE);
        let outline = brush::stroke(
            &loop_points,
            &mut rng,
            StrokeOpts {
                width: ECHO_WIDTH,
                jitter: ECHO_JITTER,
                sharp: false,
            },
        );
        outline
            .left
            .iter()
            .zip(&outline.right)
            .map(|(left, right)| midpoint(*left, *right))
            .collect()
    });
    paint_path(
        painter,
        &points,
        offset,
        ECHO_WIDTH,
        with_opacity(color::ACCENT_SOFT, ECHO_OPACITY),
    );
}

/// The fill of a field that sits on the window (the task input): the panel fill
/// the Frost look resolves to, so a field matches the cards beside it.
pub fn field_fill(ctx: &eframe::egui::Context) -> Color32 {
    resolve(Look::Frost, &backdrop::frame(ctx, Layer::Window)).panel_fill()
}

/// A grouped panel on the window: a plain fill, no edge (edit 14 leaves the
/// panels flat so the window edge stays the only drawn line).
pub fn panel(painter: &Painter, rect: Rect, look: Look) {
    // The window beneath already shows the backdrop; the panel tints it.
    let look = resolve(look, &backdrop::frame(painter.ctx(), Layer::Window));
    painter.rect_filled(rect, radius::L, look.panel_fill());
}

/// The mini pill: a capsule with a pen edge, a soft echo and, in Frost, the
/// raised shadow. Solid has no shadow: it fills the whole surface, so there is
/// no transparent margin for the shadow to fall into.
pub fn pill(painter: &Painter, rect: Rect, seed: u64, look: Look, cache: &mut GlassCache) {
    let capsule = rect.height() / 2.0;

    let frame = backdrop::frame(painter.ctx(), Layer::Pill);
    let look = resolve(look, &frame);
    if look == Look::Frost || look == Look::Backdrop {
        painter.add(pill_shadow(rect));
    }
    if let (Look::Backdrop, Some(map)) = (look, frame.mapping.as_ref()) {
        let ring = backdrop::rounded_ring(rect, capsule);
        painter.add(backdrop::textured(&ring, map));
    }
    painter.rect_filled(rect, capsule, look.pill_fill());

    let size = rect.size();
    let offset = rect.min.to_vec2();
    let ppp = painter.ctx().pixels_per_point();

    let key = CacheKey::new("glass.pill.outline", seed, size, ppp);
    let mesh = cache.mesh(key, || {
        let mut rng = Rng::new(seed);
        let points = brush::pen_capsule(size, &mut rng, PILL_PEN);
        outline_mesh(
            &points,
            &mut rng,
            OUTLINE_WIDTH,
            OUTLINE_JITTER,
            color::INK,
            ppp,
        )
    });
    paint(painter, &mesh, offset);

    let key = CacheKey::new("glass.pill.echo", seed, size, ppp);
    let mesh = cache.mesh(key, || {
        let mut rng = Rng::new(seed ^ ECHO_SALT);
        let mut points = brush::pen_capsule(size, &mut rng, PILL_ECHO_PEN);
        keep_share(&mut points, PILL_ECHO_SHARE);
        let color = with_opacity(color::ACCENT_SOFT, ECHO_OPACITY);
        outline_mesh(&points, &mut rng, ECHO_WIDTH, ECHO_JITTER, color, ppp)
    });
    paint(painter, &mesh, offset);
}

/// A 1 px Paper line at 40 % along the top inner edge of a frost surface.
/// Solid surfaces do not call it: a highlight needs something to shine over.
pub fn edge_light(painter: &Painter, rect: Rect) {
    let y = rect.top() + EDGE_LIGHT_WIDTH / 2.0;
    // Stop short of the rounded corners so the line never floats off the body.
    let (x0, x1) = (rect.left() + WINDOW_RADIUS, rect.right() - WINDOW_RADIUS);
    let color = with_opacity(color::PAPER, EDGE_LIGHT_OPACITY);
    painter.line_segment(
        [Pos2::new(x0, y), Pos2::new(x1, y)],
        Stroke::new(EDGE_LIGHT_WIDTH, color),
    );
}

// ---------- helpers ----------

/// The pill's raised shadow. Kept inside the pill's transparent margin: the
/// blur and offset reach less than 24 px past the capsule on every side.
fn pill_shadow(rect: Rect) -> RectShape {
    shadow::RAISED.as_shape(rect, rect.height() / 2.0)
}

fn midpoint(a: Pos2, b: Pos2) -> Pos2 {
    Pos2::new((a.x + b.x) * 0.5, (a.y + b.y) * 0.5)
}

/// Stroke a pen centreline with eframe's antialiased path tessellator and add
/// round caps, so the line has the design's soft edge rather than two hard
/// pixel rows.
fn paint_path(painter: &Painter, points: &[Pos2], offset: Vec2, width: f32, color: Color32) {
    if points.len() < 2 {
        return;
    }
    let shifted: Vec<Pos2> = points.iter().map(|p| *p + offset).collect();
    let cap = width * brush::CAP_SCALE / 2.0;
    let start = shifted[0];
    let end = shifted[shifted.len() - 1];
    painter.add(Shape::line(shifted, Stroke::new(width, color)));
    painter.circle_filled(start, cap, color);
    painter.circle_filled(end, cap, color);
}

/// Stroke a pen centreline and turn it into a filled mesh with a one-pixel
/// feathered edge, so it sits as softly on the glass as egui's own shapes.
fn outline_mesh(
    points: &[Pos2],
    rng: &mut Rng,
    width: f32,
    jitter: f32,
    color: Color32,
    ppp: f32,
) -> Mesh {
    let outline = brush::stroke(
        points,
        rng,
        StrokeOpts {
            width,
            jitter,
            sharp: false,
        },
    );
    brush::strip_mesh_feathered(&outline, color, ppp)
}

/// Drop all but the first `share` of the loop, so the echo covers the right
/// side and the bottom-right corner only.
fn keep_share(points: &mut Vec<Pos2>, share: f32) {
    let keep = (points.len() as f32 * share) as usize;
    if keep >= 2 {
        points.truncate(keep);
    }
}

/// Colour `c` at `opacity`, keeping its hue.
fn with_opacity(c: Color32, opacity: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (c.a() as f32 * opacity).round() as u8)
}

/// Paint a mesh built in surface-local coordinates at `offset`.
fn paint(painter: &Painter, mesh: &Mesh, offset: Vec2) {
    if mesh.vertices.is_empty() {
        return;
    }
    let mut mesh = mesh.clone();
    for vertex in &mut mesh.vertices {
        vertex.pos += offset;
    }
    painter.add(Shape::mesh(mesh));
}

// ---------- tests ----------

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui;

    fn painter(ctx: &egui::Context) -> Painter {
        ctx.layer_painter(egui::LayerId::new(
            egui::Order::Background,
            egui::Id::unique("glass-test"),
        ))
    }

    fn window_rect() -> Rect {
        Rect::from_min_size(Pos2::new(10.0, 10.0), Vec2::new(483.0, 640.0))
    }

    fn pill_rect() -> Rect {
        Rect::from_min_size(Pos2::new(10.0, 10.0), Vec2::new(220.0, 56.0))
    }

    #[test]
    fn solid_fills_are_fully_opaque() {
        for fill in [
            Look::Solid.window_fill(),
            Look::Solid.panel_fill(),
            Look::Solid.pill_fill(),
        ] {
            assert_eq!(fill.a(), 255, "{fill:?} must be opaque");
        }
        assert_eq!(Look::Solid.window_fill(), color::BG_WINDOW);
        assert_eq!(Look::Solid.panel_fill(), color::PANEL_SOLID);
        assert_eq!(Look::Solid.pill_fill(), color::PAPER);

        // Frost: window and pill are translucent; panels stay solid so the
        // captions on them pass AA (decision of 2026-12-01).
        for fill in [Look::Frost.window_fill(), Look::Frost.pill_fill()] {
            assert!(fill.a() < 255, "{fill:?} must be translucent");
        }
        assert_eq!(Look::Frost.panel_fill().a(), 255, "panels are solid");
    }

    #[test]
    fn solid_panel_is_panel_glass_composited_over_the_window() {
        // The flat look keeps the design's lighter panel: panel glass (55 %)
        // over the opaque window fill.
        let [r, g, b, a] = color::PANEL_BLUR.to_srgba_unmultiplied();
        let window = color::BG_WINDOW;
        let alpha = f32::from(a) / 255.0;
        let blend =
            |fg: u8, bg: u8| (f32::from(fg) * alpha + f32::from(bg) * (1.0 - alpha)).round() as u8;
        let expected = Color32::from_rgb(
            blend(r, window.r()),
            blend(g, window.g()),
            blend(b, window.b()),
        );
        assert_eq!(Look::Solid.panel_fill(), expected);
    }

    #[test]
    fn outlines_come_from_the_cache_on_the_second_call() {
        let ctx = egui::Context::default();
        let p = painter(&ctx);
        let mut cache = GlassCache::new();

        window(&p, window_rect(), 7, Look::Frost, &mut cache);
        let window_builds = cache.builds();
        assert_eq!(window_builds, 2, "window outline and echo");

        window(&p, window_rect(), 7, Look::Frost, &mut cache);
        assert_eq!(
            cache.builds(),
            window_builds,
            "a still window builds nothing"
        );
        assert_eq!(cache.hits(), 2, "both outlines came from the cache");

        pill(&p, pill_rect(), 3, Look::Frost, &mut cache);
        let both_builds = cache.builds();
        assert_eq!(both_builds, window_builds + 2, "pill outline and echo");

        pill(&p, pill_rect(), 3, Look::Frost, &mut cache);
        window(&p, window_rect(), 7, Look::Frost, &mut cache);
        assert_eq!(cache.builds(), both_builds, "a still frame builds nothing");
        assert_eq!(cache.hits(), 6, "six meshes served from the cache");

        // A different seed is a different shape, so it is built once more.
        pill(&p, pill_rect(), 4, Look::Frost, &mut cache);
        assert_eq!(cache.builds(), both_builds + 2);
    }

    #[test]
    fn pill_shadow_stays_inside_the_pill_expanded_by_24_px() {
        let rect = pill_rect();
        let shadow = pill_shadow(rect);
        let room = rect.expand(24.0);
        assert!(
            room.contains_rect(shadow.rect),
            "shadow {:?} leaves the 24 px margin {:?}",
            shadow.rect,
            room
        );
        // It is a soft shadow, not a hard edge.
        assert_eq!(shadow.blur_width, shadow::RAISED.blur as f32);
        assert_eq!(shadow.fill, shadow::RAISED.color);
    }

    fn frame(pref: Pref, compositor: Option<bool>, backdrop: bool) -> Frame {
        let canvas = Rect::from_min_size(Pos2::ZERO, Vec2::new(1920.0, 1080.0));
        Frame {
            pref,
            compositor,
            mapping: backdrop.then(|| {
                backdrop::Mapping::new(eframe::egui::TextureId::Managed(1), canvas, Pos2::ZERO)
            }),
        }
    }

    #[test]
    fn backdrop_fills_are_the_design_blur_alphas() {
        // Window 80 %, panels 55 %, pill 50 % (G1, edits 14 and 11).
        assert_eq!(Look::Backdrop.window_fill(), color::WINDOW_BLUR);
        assert_eq!(Look::Backdrop.panel_fill(), color::PANEL_BLUR);
        assert_eq!(Look::Backdrop.pill_fill(), color::PILL_BLUR);
        assert_eq!(color::WINDOW_BLUR.a(), 0xCC, "80 %");
        assert_eq!(color::PANEL_BLUR.a(), 0x8C, "55 %");
        assert_eq!(color::PILL_BLUR.a(), 0x80, "50 %");
    }

    #[test]
    fn frost_becomes_backdrop_when_a_crop_is_ready() {
        let auto = frame(Pref::Backdrop, Some(true), true);
        assert_eq!(resolve(Look::Frost, &auto), Look::Backdrop);
        assert_eq!(resolve(Look::Backdrop, &auto), Look::Backdrop);
        // No crop yet (wallpaper still loading, or no wallpaper): stays Frost.
        let waiting = frame(Pref::Backdrop, Some(true), false);
        assert_eq!(resolve(Look::Frost, &waiting), Look::Frost);
    }

    #[test]
    fn paused_glass_means_solid_on_auto() {
        for (compositor, crop) in [
            (Some(true), true),
            (Some(true), false),
            (Some(false), true),
            (None, false),
        ] {
            assert_eq!(
                resolve(Look::Frost, &frame(Pref::Auto, compositor, crop)),
                Look::Solid
            );
        }
    }

    #[test]
    fn env_override_wins_over_detection() {
        assert_eq!(
            resolve(Look::Frost, &frame(Pref::Frost, Some(true), true)),
            Look::Frost
        );
        assert_eq!(
            resolve(Look::Frost, &frame(Pref::Solid, Some(true), true)),
            Look::Solid
        );
        // Backdrop asked for, but no crop yet: Frost, not a black pane.
        assert_eq!(
            resolve(Look::Frost, &frame(Pref::Backdrop, Some(true), false)),
            Look::Frost
        );
        // Solid is always Solid.
        assert_eq!(
            resolve(Look::Solid, &frame(Pref::Auto, Some(true), true)),
            Look::Solid
        );
    }

    #[test]
    #[ignore]
    fn paints_into_a_headless_context() {
        let ctx = egui::Context::default();
        let mut cache = GlassCache::new();
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(483.0, 640.0))),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let p = ui.painter();
                let rect = ui.max_rect();
                window(p, rect, 1, Look::Frost, &mut cache);
                window(p, rect, 1, Look::Solid, &mut cache);
                panel(p, rect.shrink(16.0), Look::Frost);
                panel(p, rect.shrink(32.0), Look::Solid);
                edge_light(p, rect);
                pill(p, rect.shrink(24.0), 2, Look::Frost, &mut cache);
                pill(p, rect.shrink(32.0), 2, Look::Solid, &mut cache);
            });
        });
        output.textures_delta.clear();
    }
}
