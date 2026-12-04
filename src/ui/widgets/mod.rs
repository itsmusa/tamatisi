//! Reusable widgets (F2, F6). See docs/plans/redesign/epic-F-foundations.md.
//!
//! Every control follows the same rules:
//!
//! - colours and sizes come from [`crate::theme`]; the few design values that
//!   are not tokens are named constants at the top of the widget file;
//! - hand-drawn shapes come from [`crate::brush`] and are cached in a
//!   [`ShapeCache`] the caller owns, the same way [`crate::glass`] does it.
//!   A cache key names the shape (`kind`) and includes its colour, so one
//!   `kind` may be used with several colours;
//! - every control is focusable (`Sense::click()`), Tab moves focus in layout
//!   order, Space and Enter activate it (egui turns those into `clicked()`),
//!   and a 2 px `ACCENT_SOFT` ring is drawn 2 px outside the shape;
//! - widgets are solid `PAPER`, never glass: text on them has to stay legible.

pub mod chip;
pub mod countdown;
pub mod popover;
pub mod ring;
pub mod round_button;
pub mod slider;
pub mod stepper;
pub mod tabs;
pub mod task_row;
pub mod text_button;
pub mod text_input;
pub mod toggle;
pub mod tooltip;

#[cfg(debug_assertions)]
pub mod gallery;

use eframe::egui::{
    Color32, CursorIcon, Mesh, Painter, Pos2, Rect, Response, Stroke, StrokeKind, Ui, Vec2,
};

use crate::brush::{self, CacheKey, PenOpts, Rng, ShapeCache, StrokeOpts};
use crate::theme::{color, motion};

/// Hover feedback: a 6 % Ink overlay, as in the FigCraft hover states.
pub const HOVER_OVERLAY: f32 = 0.06;
/// Pressed controls shrink to 96 % for `motion::MICRO`.
pub const PRESS_SCALE: f32 = 0.96;
/// Smallest hit target for a control, even when it is drawn smaller.
pub const MIN_HIT: f32 = 32.0;
/// Focus ring: 2 px `ACCENT_SOFT`, 2 px outside the shape.
pub const FOCUS_RING_WIDTH: f32 = 2.0;
pub const FOCUS_RING_GAP: f32 = 2.0;
/// Editing outline: a 1.5 px `ACCENT` stroke on a focused input or row.
pub const EDIT_STROKE: f32 = 1.5;

/// Samples round a capsule before the blob smooths it.
const CAPSULE_POINTS: usize = 12;
/// Pen options for the hand-drawn rounded-rectangle outline (inputs, rows).
const RRECT_PEN: PenOpts = PenOpts {
    inset: 1.2,
    overshoot: 20.0,
    wobble: 0.5,
    start: 0.1,
};
/// Seeds for the shared shapes. Each shape adds its colour to the seed, so
/// the same seed never gives two colours the same cache entry.
const SEED_CAPSULE: u64 = 0xC0FF_EE10_0000_0001;
const SEED_DOT: u64 = 0xC0FF_EE10_0000_0002;
const SEED_ARC: u64 = 0xC0FF_EE10_0000_0003;
const SEED_RRECT: u64 = 0xC0FF_EE10_0000_0004;

/// `color` at `opacity`, keeping its hue.
pub(crate) fn with_alpha(color: Color32, opacity: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(
        color.r(),
        color.g(),
        color.b(),
        (color.a() as f32 * opacity.clamp(0.0, 1.0)).round() as u8,
    )
}

/// A mesh from the caller's cache, built by `make` on a miss.
pub(crate) fn cached(cache: &mut ShapeCache, key: CacheKey, make: impl FnOnce() -> Mesh) -> Mesh {
    cache.get_or_insert(key, make).clone()
}

/// Paint a mesh that was built around the origin, at `center`, scaled by `scale`.
pub(crate) fn paint_mesh(painter: &Painter, mesh: &Mesh, center: Pos2, scale: f32) {
    if mesh.vertices.is_empty() {
        return;
    }
    let mut mesh = mesh.clone();
    for vertex in &mut mesh.vertices {
        vertex.pos = center + vertex.pos.to_vec2() * scale;
    }
    painter.add(eframe::egui::Shape::mesh(mesh));
}

/// Adds `src` to `dst`, shifting its indices past `dst`'s vertices.
pub(crate) fn append_mesh(dst: &mut Mesh, src: Mesh) {
    let offset = dst.vertices.len() as u32;
    dst.vertices.extend(src.vertices);
    dst.indices
        .extend(src.indices.into_iter().map(|index| index + offset));
}

/// The colour's bytes as a number, mixed into cache seeds.
pub(crate) fn colour_bits(color: Color32) -> u64 {
    u64::from(u32::from_le_bytes(color.to_array()))
}

/// A hand-drawn filled capsule `size` wide, centred on the origin.
pub(crate) fn capsule_fill(
    cache: &mut ShapeCache,
    kind: &'static str,
    size: Vec2,
    ppp: f32,
    color: Color32,
) -> Mesh {
    let seed = SEED_CAPSULE ^ colour_bits(color);
    let key = CacheKey::new(kind, seed, size, ppp);
    cached(cache, key, || {
        let mut rng = Rng::new(seed);
        let capsule =
            brush::capsule_points(Rect::from_center_size(Pos2::ZERO, size), CAPSULE_POINTS);
        let ring = brush::blob(&capsule, &mut rng, brush::JITTER);
        brush::fan_mesh(&ring, Pos2::ZERO, color)
    })
}

/// A hand-drawn filled disc `diameter` across, centred on the origin.
pub(crate) fn dot_fill(
    cache: &mut ShapeCache,
    kind: &'static str,
    diameter: f32,
    ppp: f32,
    color: Color32,
) -> Mesh {
    let seed = SEED_DOT ^ colour_bits(color);
    let key = CacheKey::new(kind, seed, Vec2::splat(diameter), ppp);
    cached(cache, key, || {
        let mut rng = Rng::new(seed);
        let ring = brush::dot(Pos2::ZERO, diameter / 2.0, &mut rng);
        brush::fan_mesh(&ring, Pos2::ZERO, color)
    })
}

/// A hand-drawn arc of `width` px, from 12 o'clock clockwise through `sweep`
/// degrees, on a circle `diameter` across, centred on the origin.
/// A full ring is `sweep = 360`.
pub(crate) fn arc_outline(
    cache: &mut ShapeCache,
    kind: &'static str,
    diameter: f32,
    width: f32,
    sweep: f32,
    ppp: f32,
    color: Color32,
) -> Mesh {
    // Sweeps are keyed to a tenth of a degree, so a progress ring that moves
    // a little each frame still keys cleanly.
    let sweep_key = (sweep * 10.0).round().max(0.0) as u64;
    let seed = SEED_ARC ^ colour_bits(color) ^ (sweep_key << 32);
    let key = CacheKey::new(kind, seed, Vec2::splat(diameter), ppp);
    cached(cache, key, || {
        let radius = (diameter - width) / 2.0;
        let points = brush::arc_points(Pos2::ZERO, radius, -90.0, sweep);
        let mut rng = Rng::new(seed);
        let outline = brush::stroke(
            &points,
            &mut rng,
            StrokeOpts {
                width,
                jitter: brush::JITTER,
                sharp: false,
            },
        );
        brush::strip_mesh_feathered(&outline, color, ppp)
    })
}

/// A hand-drawn rounded-rectangle outline `width` px thick, centred on the origin.
pub(crate) fn rrect_outline(
    cache: &mut ShapeCache,
    kind: &'static str,
    size: Vec2,
    corner: f32,
    width: f32,
    ppp: f32,
    color: Color32,
) -> Mesh {
    let seed = SEED_RRECT ^ colour_bits(color);
    let key = CacheKey::new(kind, seed, size, ppp);
    cached(cache, key, || {
        let mut rng = Rng::new(seed);
        let mut points = brush::pen_rrect(size, corner, &mut rng, RRECT_PEN);
        for point in &mut points {
            *point -= size / 2.0;
        }
        let outline = brush::stroke(
            &points,
            &mut rng,
            StrokeOpts {
                width,
                jitter: brush::JITTER,
                sharp: false,
            },
        );
        brush::strip_mesh_feathered(&outline, color, ppp)
    })
}

/// The scale a control is drawn at this frame: `PRESS_SCALE` while held.
pub(crate) fn press_scale(ui: &Ui, response: &Response) -> f32 {
    let held = ui.ctx().animate_bool_with_time(
        response.id.with("press"),
        response.is_pointer_button_down_on(),
        motion::MICRO,
    );
    PRESS_SCALE + (1.0 - PRESS_SCALE) * (1.0 - held)
}

/// Pointing-hand cursor while the control is hovered.
pub(crate) fn point_cursor(ui: &Ui, response: &Response) {
    if response.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
}

/// `area` grown about its centre until each side is at least [`MIN_HIT`].
///
/// Controls that draw smaller than the minimum use this for their interactive
/// rectangle, so the art keeps its size and position while the hit target grows.
pub fn hit_rect(area: Rect) -> Rect {
    Rect::from_center_size(
        area.center(),
        Vec2::new(area.width().max(MIN_HIT), area.height().max(MIN_HIT)),
    )
}

/// The keyboard focus ring: 2 px `ACCENT_SOFT`, 2 px outside `shape`.
pub(crate) fn focus_ring(ui: &Ui, response: &Response, shape: Rect, corner: f32) {
    if response.has_focus() {
        let ring = shape.expand(FOCUS_RING_GAP);
        ui.painter().rect_stroke(
            ring,
            corner + FOCUS_RING_GAP,
            Stroke::new(FOCUS_RING_WIDTH, color::ACCENT_SOFT),
            StrokeKind::Middle,
        );
    }
}

/// The pixels-per-point bucket a cache key uses.
pub(crate) fn ppp(ui: &Ui) -> f32 {
    ui.ctx().pixels_per_point()
}

#[cfg(test)]
pub(crate) mod test_support {
    //! The UI harness from `docs/plans/redesign/conventions.md`.

    use eframe::egui::{self, Pos2, Rect, Vec2};

    /// A context with the brand fonts installed, so text lays out as in the app.
    pub fn ctx() -> egui::Context {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx);
        ctx
    }

    pub fn frame<R>(
        ctx: &egui::Context,
        size: Vec2,
        time: f64,
        events: Vec<egui::Event>,
        add: impl FnMut(&mut egui::Ui) -> R,
    ) -> R {
        frame_output(ctx, size, time, events, add).0
    }

    /// Like [`frame`], and also returns the frame's output, so a test can read
    /// the accessibility tree.
    pub fn frame_output<R>(
        ctx: &egui::Context,
        size: Vec2,
        time: f64,
        events: Vec<egui::Event>,
        add: impl FnMut(&mut egui::Ui) -> R,
    ) -> (R, egui::FullOutput) {
        frame_output_with_modifiers(ctx, size, time, events, egui::Modifiers::default(), add)
    }

    /// Like [`frame`], with the keyboard modifiers held down during the frame.
    pub fn frame_with_modifiers<R>(
        ctx: &egui::Context,
        size: Vec2,
        time: f64,
        events: Vec<egui::Event>,
        modifiers: egui::Modifiers,
        add: impl FnMut(&mut egui::Ui) -> R,
    ) -> R {
        frame_output_with_modifiers(ctx, size, time, events, modifiers, add).0
    }

    fn frame_output_with_modifiers<R>(
        ctx: &egui::Context,
        size: Vec2,
        time: f64,
        events: Vec<egui::Event>,
        modifiers: egui::Modifiers,
        mut add: impl FnMut(&mut egui::Ui) -> R,
    ) -> (R, egui::FullOutput) {
        // egui reads the held modifiers from `ModifiersChanged`, not from `RawInput`.
        let mut all = vec![egui::Event::ModifiersChanged(modifiers)];
        all.extend(events);
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            time: Some(time),
            events: all,
            ..Default::default()
        };
        let mut result = None;
        let mut output = ctx.run_ui(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                result = Some(add(ui));
            });
        });
        output.textures_delta.clear();
        (result.expect("the frame ran"), output)
    }

    /// Twenty empty frames so fades and layout settle.
    pub fn settle<R>(ctx: &egui::Context, size: Vec2, mut add: impl FnMut(&mut egui::Ui) -> R) {
        for step in 0..20 {
            frame(ctx, size, f64::from(step) * 0.1, Vec::new(), &mut add);
        }
    }

    /// The accessible names in a frame's accessibility tree.
    pub fn labels(output: &egui::FullOutput) -> Vec<String> {
        output
            .platform_output
            .accesskit_update
            .as_ref()
            .map(|update| {
                update
                    .nodes
                    .iter()
                    .filter_map(|(_, node)| node.label().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn click_events(pos: Pos2) -> Vec<egui::Event> {
        vec![
            egui::Event::PointerMoved(pos),
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::default(),
            },
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::default(),
            },
        ]
    }

    pub fn key_events(key: egui::Key) -> Vec<egui::Event> {
        vec![egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::default(),
        }]
    }

    pub fn key_events_with(key: egui::Key, modifiers: egui::Modifiers) -> Vec<egui::Event> {
        vec![egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }]
    }
}
