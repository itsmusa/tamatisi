//! Hand-drawn brush: seeded randomness, curves, outlines, blobs and meshes.
//!
//! Port of `design/tools/brush.py` and the `pen_capsule` / `pen_rrect` helpers
//! in the FigCraft generators. Pure logic only: no painting, no I/O. The only
//! egui types used are the geometry and `epaint::Mesh` values.

use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

use eframe::egui::{self, Color32, Mesh, Pos2, Rect, Vec2};

// ---------- constants (match design/tools/brush.py) ----------

/// Default stroke width in design units (brush.py `WIDTH`).
pub const WIDTH: f32 = 2.0;
/// Random offset applied to every control point, in design units.
pub const JITTER: f32 = 0.12;
/// Width at the very ends of a stroke, as a fraction of `WIDTH`.
pub const TAPER_MIN: f32 = 0.9;
/// The taper ramps from `TAPER_MIN` to 1.0 over this share of each end.
pub const TAPER_SPAN: f32 = 0.12;
/// Amplitude of the sinusoidal width wobble (7 %).
pub const WOBBLE: f32 = 0.07;
/// Range of the wobble frequency, in cycles per stroke.
pub const FREQ_MIN: f32 = 1.2;
pub const FREQ_MAX: f32 = 2.2;
/// Round caps are this much larger than the half-width (8 %).
pub const CAP_SCALE: f32 = 1.08;
/// Segments in each round cap (half circle).
pub const CAP_STEPS: usize = 8;

const CURVE_STEP: f32 = 0.2;
const CORNER_R: f32 = 0.6;
const BLOB_CORNER_R: f32 = 0.45;
const BLOB_STEP: f32 = 0.25;
const DOT_POINTS: usize = 48;
/// Shape cache holds at most this many meshes; it is cleared when full.
pub const MAX_CACHE_ENTRIES: usize = 256;

// ---------- Rng (xorshift64*) ----------

#[derive(Clone, Copy, Debug)]
pub struct Rng {
    state: u64,
}

impl Rng {
    pub fn new(seed: u64) -> Self {
        // xorshift never leaves state 0, so map seed 0 to a fixed non-zero value.
        let state = if seed == 0 {
            0x9e37_79b9_7f4a_7c15
        } else {
            seed
        };
        Self { state }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state ^= self.state >> 12;
        self.state ^= self.state << 25;
        self.state ^= self.state >> 27;
        self.state.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    /// Uniform in `[lo, hi)`.
    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        let u = self.next_u64();
        let f = (u >> 11) as f64 / (1u64 << 53) as f64;
        lo + (hi - lo) * f as f32
    }
}

// ---------- geometry helpers ----------

fn midpoint(a: Pos2, b: Pos2) -> Pos2 {
    Pos2::new((a.x + b.x) * 0.5, (a.y + b.y) * 0.5)
}

fn jitter_point(p: Pos2, rng: &mut Rng, jitter: f32) -> Pos2 {
    // x before y, as in brush.py, so a seed gives the same points everywhere.
    Pos2::new(
        p.x + rng.range(-jitter, jitter),
        p.y + rng.range(-jitter, jitter),
    )
}

/// Smooth open polyline through `points`, sampled about every `step` units.
pub fn catmull_rom(points: &[Pos2], step: f32) -> Vec<Pos2> {
    let step = if step > 0.0 { step } else { CURVE_STEP };
    if points.len() < 3 {
        if points.len() < 2 {
            return points.to_vec();
        }
        let p0 = points[0];
        let p1 = points[points.len() - 1];
        let n = ((p0.distance(p1) / step).max(2.0)) as usize;
        return (0..=n)
            .map(|i| {
                let t = i as f32 / n as f32;
                Pos2::new(p0.x + (p1.x - p0.x) * t, p0.y + (p1.y - p0.y) * t)
            })
            .collect();
    }
    // Repeat the end points so the curve starts and finishes on them.
    let mut pts: Vec<Pos2> = Vec::with_capacity(points.len() + 2);
    pts.push(points[0]);
    pts.extend_from_slice(points);
    pts.push(points[points.len() - 1]);

    let mut out: Vec<Pos2> = Vec::new();
    for i in 1..(pts.len() - 2) {
        let (p0, p1, p2, p3) = (pts[i - 1], pts[i], pts[i + 1], pts[i + 2]);
        let n = ((p1.distance(p2) / step).max(2.0)) as usize;
        for k in 0..n {
            let t = k as f32 / n as f32;
            let t2 = t * t;
            let t3 = t2 * t;
            let x = 0.5
                * (2.0 * p1.x
                    + (-p0.x + p2.x) * t
                    + (2.0 * p0.x - 5.0 * p1.x + 4.0 * p2.x - p3.x) * t2
                    + (-p0.x + 3.0 * p1.x - 3.0 * p2.x + p3.x) * t3);
            let y = 0.5
                * (2.0 * p1.y
                    + (-p0.y + p2.y) * t
                    + (2.0 * p0.y - 5.0 * p1.y + 4.0 * p2.y - p3.y) * t2
                    + (-p0.y + 3.0 * p1.y - 3.0 * p2.y + p3.y) * t3);
            out.push(Pos2::new(x, y));
        }
    }
    out.push(points[points.len() - 1]);
    out
}

/// Keeps corners sharp-ish: adds a point just before and after each interior vertex.
pub fn corner(points: &[Pos2], r: f32) -> Vec<Pos2> {
    if points.len() < 3 {
        return points.to_vec();
    }
    let r = if r > 0.0 { r } else { CORNER_R };
    let mut out: Vec<Pos2> = vec![points[0]];
    for w in points.windows(3) {
        let (a, b, c) = (w[0], w[1], w[2]);
        let da = a.distance(b).max(1e-6);
        out.push(Pos2::new(
            b.x + (a.x - b.x) / da * r,
            b.y + (a.y - b.y) / da * r,
        ));
        out.push(b);
        let dc = c.distance(b).max(1e-6);
        out.push(Pos2::new(
            b.x + (c.x - b.x) / dc * r,
            b.y + (c.y - b.y) / dc * r,
        ));
    }
    out.push(points[points.len() - 1]);
    out
}

// ---------- strokes ----------

#[derive(Clone, Copy, Debug)]
pub struct StrokeOpts {
    pub width: f32,
    pub jitter: f32,
    pub sharp: bool,
}

impl Default for StrokeOpts {
    fn default() -> Self {
        Self {
            width: WIDTH,
            jitter: JITTER,
            sharp: false,
        }
    }
}

/// A stroke as two edges, one each side of the centreline.
#[derive(Clone, Debug, Default)]
pub struct Outline {
    pub left: Vec<Pos2>,
    pub right: Vec<Pos2>,
}

/// Port of `stroke_outline` in brush.py, split into left and right edges.
pub fn stroke(points: &[Pos2], rng: &mut Rng, opts: StrokeOpts) -> Outline {
    let jittered: Vec<Pos2> = points
        .iter()
        .map(|p| jitter_point(*p, rng, opts.jitter))
        .collect();
    let pts = if opts.sharp {
        corner(&jittered, CORNER_R)
    } else {
        jittered
    };
    let c = catmull_rom(&pts, CURVE_STEP);
    let n = c.len();
    if n == 0 {
        return Outline::default();
    }
    let phase = rng.range(0.0, TAU);
    let freq = rng.range(FREQ_MIN, FREQ_MAX);

    let mut left = Vec::with_capacity(n);
    let mut right = Vec::with_capacity(n);
    for (i, &p) in c.iter().enumerate() {
        let a = c[i.saturating_sub(1)];
        let b = c[(i + 1).min(n - 1)];
        let (tx, ty) = (b.x - a.x, b.y - a.y);
        let d = (tx * tx + ty * ty).sqrt().max(1e-6);
        let (nx, ny) = (-ty / d, tx / d);
        let t = if n > 1 {
            i as f32 / (n - 1) as f32
        } else {
            0.0
        };
        let ends = (t / TAPER_SPAN).min((1.0 - t) / TAPER_SPAN).min(1.0);
        let taper = TAPER_MIN + (1.0 - TAPER_MIN) * ends;
        let w = opts.width * taper * (1.0 + WOBBLE * (TAU * freq * t + phase).sin()) / 2.0;
        left.push(Pos2::new(p.x + nx * w, p.y + ny * w));
        right.push(Pos2::new(p.x - nx * w, p.y - ny * w));
    }
    Outline { left, right }
}

// ---------- filled shapes ----------

/// Filled hand-drawn shape through `points` (a closed ring), softly rounded.
pub fn blob(points: &[Pos2], rng: &mut Rng, jitter: f32) -> Vec<Pos2> {
    if points.is_empty() {
        return Vec::new();
    }
    let mut closed: Vec<Pos2> = points
        .iter()
        .map(|p| jitter_point(*p, rng, jitter))
        .collect();
    closed.push(closed[0]);
    // brush.py: corner(pts + [pts[0]], r=0.45)[:-1]
    let mut ring = corner(&closed, BLOB_CORNER_R);
    ring.pop();

    let mut loop_pts = ring.clone();
    loop_pts.extend_from_slice(&ring[..ring.len().min(3)]);
    let mut out = catmull_rom(&loop_pts, BLOB_STEP);

    // Keep only as many samples as one trip round the closed ring produces.
    let mut closed_ring = ring.clone();
    closed_ring.push(ring[0]);
    out.truncate(catmull_rom(&closed_ring, BLOB_STEP).len());
    out
}

/// Filled hand-drawn dot: smooth, slightly out of round.
pub fn dot(center: Pos2, r: f32, rng: &mut Rng) -> Vec<Pos2> {
    let p1 = rng.range(0.0, TAU);
    let p2 = rng.range(0.0, TAU);
    (0..DOT_POINTS)
        .map(|k| {
            let a = TAU * k as f32 / DOT_POINTS as f32;
            let rr = r * (1.0 + 0.035 * (2.0 * a + p1).sin() + 0.02 * (3.0 * a + p2).sin());
            Pos2::new(center.x + rr * a.cos(), center.y + rr * a.sin())
        })
        .collect()
}

/// Points round a horizontal capsule: right cap first, then left cap.
pub fn capsule_points(rect: Rect, n: usize) -> Vec<Pos2> {
    let n = if n == 0 { 6 } else { n };
    let r = rect.height() / 2.0;
    let cy = rect.min.y + r;
    let (x0, x1) = (rect.min.x, rect.max.x);
    let arc = |centre_x: f32, start: f32| {
        (0..=n).map(move |i| {
            let a = start + PI * i as f32 / n as f32;
            Pos2::new(centre_x + r * a.cos(), cy + r * a.sin())
        })
    };
    let mut pts: Vec<Pos2> = arc(x1 - r, -FRAC_PI_2).collect();
    pts.extend(arc(x0 + r, FRAC_PI_2));
    pts
}

// ---------- pen loops (the wobbly, overshooting outline of a shape) ----------

#[derive(Clone, Copy, Debug)]
pub struct PenOpts {
    /// Distance from the shape's edge to the pen centreline.
    pub inset: f32,
    /// Extra length drawn past the start, so the pen loop overlaps itself.
    pub overshoot: f32,
    /// Amplitude of the sinusoidal offset from the centreline.
    pub wobble: f32,
    /// Where on the loop the pen starts, as a fraction of its length.
    pub start: f32,
}

impl Default for PenOpts {
    fn default() -> Self {
        Self {
            inset: 1.6,
            overshoot: 26.0,
            wobble: 0.7,
            start: 0.08,
        }
    }
}

/// One piece of a rounded-rectangle loop: a straight run or a quarter arc.
#[derive(Clone, Copy)]
enum LoopSeg {
    Line {
        x: f32,
        y: f32,
        dx: f32,
        dy: f32,
        len: f32,
    },
    Arc {
        cx: f32,
        cy: f32,
        start: f32,
        r: f32,
        len: f32,
    },
}

impl LoopSeg {
    fn len(&self) -> f32 {
        match *self {
            LoopSeg::Line { len, .. } | LoopSeg::Arc { len, .. } => len,
        }
    }

    /// Point and outward normal `d` units into this segment.
    fn at(&self, d: f32) -> (Pos2, Vec2) {
        match *self {
            LoopSeg::Line { x, y, dx, dy, .. } => {
                (Pos2::new(x + dx * d, y + dy * d), Vec2::new(dy, -dx))
            }
            LoopSeg::Arc {
                cx, cy, start, r, ..
            } => {
                let a = start + d / r;
                (
                    Pos2::new(cx + r * a.cos(), cy + r * a.sin()),
                    Vec2::new(a.cos(), a.sin()),
                )
            }
        }
    }
}

/// Point and outward normal at distance `d` round a closed loop of length `per`.
fn point_on_loop(segs: &[LoopSeg], per: f32, d: f32) -> (Pos2, Vec2) {
    let mut d = d.rem_euclid(per);
    for seg in segs {
        let len = seg.len();
        if d <= len {
            return seg.at(d);
        }
        d -= len;
    }
    segs[0].at(0.0)
}

/// Centreline round a capsule, starting top-left and overshooting its start
/// like a pen loop. Port of `pen_capsule` in the FigCraft generator.
pub fn pen_capsule(size: Vec2, rng: &mut Rng, opts: PenOpts) -> Vec<Pos2> {
    let h = size.y;
    let w = size.x;
    // Clamp so degenerate sizes give a finite loop instead of NaN.
    let r = (h / 2.0 - opts.inset).max(0.1);
    let cy = h / 2.0;
    let x0 = h / 2.0;
    let x1 = (w - h / 2.0).max(x0);
    let straight = x1 - x0;
    let per = 2.0 * straight + 2.0 * PI * r;

    let phase = rng.range(0.0, TAU);
    let f = rng.range(1.5, 2.5);

    let steps = ((per + opts.overshoot) / 6.0).max(1.0) as usize;
    (0..=steps)
        .map(|i| {
            let d = (opts.start * per + i as f32 * (per + opts.overshoot) / steps as f32)
                .rem_euclid(per);
            let (mut x, mut y, nx, ny) = if d < straight {
                (x0 + d, cy - r, 0.0, -1.0)
            } else if d < straight + PI * r {
                let a = -FRAC_PI_2 + (d - straight) / r;
                (x1 + r * a.cos(), cy + r * a.sin(), a.cos(), a.sin())
            } else if d < 2.0 * straight + PI * r {
                (x1 - (d - straight - PI * r), cy + r, 0.0, 1.0)
            } else {
                let a = FRAC_PI_2 + (d - 2.0 * straight - PI * r) / r;
                (x0 + r * a.cos(), cy + r * a.sin(), a.cos(), a.sin())
            };
            // Drift outwards at the end so the overlap reads as a second pass.
            let t = i as f32 / steps as f32;
            let o = opts.wobble * (TAU * f * t + phase).sin()
                + if t > 0.9 { 1.2 * (t - 0.9) / 0.1 } else { 0.0 };
            x += nx * o;
            y += ny * o;
            Pos2::new(x, y)
        })
        .collect()
}

/// Centreline round a rounded rectangle, pen-loop style. Port of `pen_rrect`
/// in the FigCraft generator.
pub fn pen_rrect(size: Vec2, radius: f32, rng: &mut Rng, opts: PenOpts) -> Vec<Pos2> {
    let (w, h) = (size.x, size.y);
    let r = (radius - opts.inset).max(0.1);
    let (x0, y0) = (opts.inset, opts.inset);
    let (x1, y1) = (w - opts.inset, h - opts.inset);
    let sw = (x1 - x0 - 2.0 * r).max(0.0);
    let sh = (y1 - y0 - 2.0 * r).max(0.0);
    let arc = PI * r / 2.0;

    let segs = [
        LoopSeg::Line {
            x: x0 + r,
            y: y0,
            dx: 1.0,
            dy: 0.0,
            len: sw,
        },
        LoopSeg::Arc {
            cx: x1 - r,
            cy: y0 + r,
            start: -FRAC_PI_2,
            r,
            len: arc,
        },
        LoopSeg::Line {
            x: x1,
            y: y0 + r,
            dx: 0.0,
            dy: 1.0,
            len: sh,
        },
        LoopSeg::Arc {
            cx: x1 - r,
            cy: y1 - r,
            start: 0.0,
            r,
            len: arc,
        },
        LoopSeg::Line {
            x: x1 - r,
            y: y1,
            dx: -1.0,
            dy: 0.0,
            len: sw,
        },
        LoopSeg::Arc {
            cx: x0 + r,
            cy: y1 - r,
            start: FRAC_PI_2,
            r,
            len: arc,
        },
        LoopSeg::Line {
            x: x0,
            y: y1 - r,
            dx: 0.0,
            dy: -1.0,
            len: sh,
        },
        LoopSeg::Arc {
            cx: x0 + r,
            cy: y0 + r,
            start: PI,
            r,
            len: arc,
        },
    ];
    // Always > 0 because r >= 0.1, so rem_euclid never divides by zero.
    let per: f32 = segs.iter().map(LoopSeg::len).sum();

    let phase = rng.range(0.0, TAU);
    let f = rng.range(3.0, 5.0);

    let steps = ((per + opts.overshoot) / 8.0).max(1.0) as usize;
    (0..=steps)
        .map(|i| {
            let t = i as f32 / steps as f32;
            let (p, n) = point_on_loop(&segs, per, opts.start * per + t * (per + opts.overshoot));
            let o = opts.wobble * (TAU * f * t + phase).sin()
                - if t > 0.95 {
                    1.4 * (t - 0.95) / 0.05
                } else {
                    0.0
                };
            p + n * o
        })
        .collect()
}

/// Points on a circular arc. Sampled about every 12 degrees, at least six steps.
pub fn arc_points(center: Pos2, r: f32, start_deg: f32, sweep_deg: f32) -> Vec<Pos2> {
    let n = ((sweep_deg.abs() / 12.0).max(6.0)) as usize;
    (0..=n)
        .map(|i| {
            let a = (start_deg + sweep_deg * i as f32 / n as f32).to_radians();
            Pos2::new(center.x + r * a.cos(), center.y + r * a.sin())
        })
        .collect()
}

// ---------- mesh builders ----------

fn vertex(pos: Pos2, color: Color32) -> egui::epaint::Vertex {
    egui::epaint::Vertex {
        pos,
        uv: egui::epaint::WHITE_UV,
        color,
    }
}

/// Round cap at one end of a stroke, drawn as a fan that bulges away from the
/// stroke. `outward` points from the stroke towards the cap.
fn push_cap(mesh: &mut Mesh, left: Pos2, right: Pos2, outward: Vec2, color: Color32) {
    let center = midpoint(left, right);
    let radius = left.distance(center) * CAP_SCALE;
    let a0 = (left.y - center.y).atan2(left.x - center.x);
    let a_out = outward.y.atan2(outward.x);
    // Sweep the half circle from `left` to `right` on the side that faces `outward`.
    let turn = (a_out - a0).rem_euclid(TAU);
    let sweep = if turn < PI { PI } else { -PI };

    let ci = mesh.vertices.len() as u32;
    mesh.vertices.push(vertex(center, color));
    for k in 0..=CAP_STEPS {
        let a = a0 + sweep * k as f32 / CAP_STEPS as f32;
        let p = Pos2::new(center.x + radius * a.cos(), center.y + radius * a.sin());
        mesh.vertices.push(vertex(p, color));
    }
    for k in 0..CAP_STEPS as u32 {
        mesh.indices
            .extend_from_slice(&[ci, ci + 1 + k, ci + 2 + k]);
    }
}

/// Triangle strip along an outline, with a round cap at each end.
///
/// Vertices: `2n` for the strip, then `CAP_STEPS + 2` per cap.
/// Indices: `6(n-1)` for the strip, then `3 * CAP_STEPS` per cap.
/// Outlines with fewer than two points give an empty mesh.
pub fn strip_mesh(outline: &Outline, color: Color32) -> Mesh {
    let n = outline.left.len().min(outline.right.len());
    let mut mesh = Mesh::default();
    if n < 2 {
        return mesh;
    }
    let left = &outline.left[..n];
    let right = &outline.right[..n];

    for (l, r) in left.iter().zip(right) {
        mesh.vertices.push(vertex(*l, color));
        mesh.vertices.push(vertex(*r, color));
    }
    for i in 0..n - 1 {
        let a = (2 * i) as u32;
        let b = a + 1;
        let c = a + 2;
        let d = a + 3;
        mesh.indices.extend_from_slice(&[a, b, c, b, d, c]);
    }

    let start_out = midpoint(left[0], right[0]) - midpoint(left[1], right[1]);
    let end_out = midpoint(left[n - 1], right[n - 1]) - midpoint(left[n - 2], right[n - 2]);
    push_cap(&mut mesh, left[0], right[0], start_out, color);
    push_cap(&mut mesh, left[n - 1], right[n - 1], end_out, color);
    mesh
}

/// The antialiased version of [`strip_mesh`]: the same strip and caps, plus a
/// thin alpha ramp outside the edge, one physical pixel wide at `ppp`.
///
/// The core vertices are exactly [`strip_mesh`]'s, so the drawn centreline and
/// the hand-drawn wobble do not move; only an outer fringe of transparent
/// vertices is added. This mirrors egui's own tessellator
/// (`feathering_size_in_pixels = 1.0`).
pub fn strip_mesh_feathered(outline: &Outline, color: Color32, ppp: f32) -> Mesh {
    let n = outline.left.len().min(outline.right.len());
    let mut mesh = strip_mesh(outline, color);
    if n < 2 {
        return mesh;
    }
    let left = &outline.left[..n];
    let right = &outline.right[..n];
    let feather = 1.0 / ppp.max(0.001);

    push_side_feather(&mut mesh, left, right, color, feather);
    let start_out = midpoint(left[0], right[0]) - midpoint(left[1], right[1]);
    let end_out = midpoint(left[n - 1], right[n - 1]) - midpoint(left[n - 2], right[n - 2]);
    // `strip_mesh` put each cap's centre first, then its `CAP_STEPS + 1` inner
    // ring vertices. Reuse that ring as the opaque side of the cap's ramp.
    let start_inner = 2 * n as u32 + 1;
    let per_cap = CAP_STEPS as u32 + 1;
    let end_inner = start_inner + per_cap + 1;
    push_cap_fringe(
        &mut mesh,
        left[0],
        right[0],
        start_out,
        color,
        feather,
        start_inner,
    );
    push_cap_fringe(
        &mut mesh,
        left[n - 1],
        right[n - 1],
        end_out,
        color,
        feather,
        end_inner,
    );
    mesh
}

/// Adds a transparent ring one `feather` outside a cap. `inner` is the index
/// of the first vertex of the cap ring `push_cap` already added.
fn push_cap_fringe(
    mesh: &mut Mesh,
    left: Pos2,
    right: Pos2,
    outward: Vec2,
    color: Color32,
    feather: f32,
    inner: u32,
) {
    let center = midpoint(left, right);
    let radius = left.distance(center) * CAP_SCALE;
    let a0 = (left.y - center.y).atan2(left.x - center.x);
    let a_out = outward.y.atan2(outward.x);
    let turn = (a_out - a0).rem_euclid(TAU);
    let sweep = if turn < PI { PI } else { -PI };

    let outer = mesh.vertices.len() as u32;
    for k in 0..=CAP_STEPS {
        let a = a0 + sweep * k as f32 / CAP_STEPS as f32;
        let r = radius + feather;
        let p = Pos2::new(center.x + r * a.cos(), center.y + r * a.sin());
        mesh.vertices.push(vertex(p, faded(color)));
    }
    for k in 0..CAP_STEPS as u32 {
        let (i0, i1) = (inner + k, inner + k + 1);
        let (o0, o1) = (outer + k, outer + k + 1);
        mesh.indices.extend_from_slice(&[i0, o0, i1, i1, o0, o1]);
    }
}

/// The outward normal of one side of a stroke: from the opposite edge towards
/// `edge`. A zero-width station gives no direction, so the fringe stays on top
/// of it instead of inventing one.
fn outward_normal(edge: Pos2, opposite: Pos2) -> Vec2 {
    let across = edge - opposite;
    let length = across.length();
    if length > 1e-6 {
        across / length
    } else {
        Vec2::ZERO
    }
}

/// A transparent version of `color` for the outer edge of a feather band.
fn faded(color: Color32) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 0)
}

/// Adds a one-vertex-wide transparent fringe along both sides of the strip.
fn push_side_feather(mesh: &mut Mesh, left: &[Pos2], right: &[Pos2], color: Color32, feather: f32) {
    let n = left.len();
    let outer_left = mesh.vertices.len() as u32;
    for (l, r) in left.iter().zip(right) {
        let outward = outward_normal(*l, *r);
        mesh.vertices
            .push(vertex(*l + outward * feather, faded(color)));
    }
    let outer_right = mesh.vertices.len() as u32;
    for (l, r) in left.iter().zip(right) {
        let outward = outward_normal(*r, *l);
        mesh.vertices
            .push(vertex(*r + outward * feather, faded(color)));
    }
    for i in 0..n - 1 {
        let i = i as u32;
        let (l0, l1) = (2 * i, 2 * i + 2);
        let (r0, r1) = (l0 + 1, l1 + 1);
        let (ol0, ol1) = (outer_left + i, outer_left + i + 1);
        let (or0, or1) = (outer_right + i, outer_right + i + 1);
        mesh.indices.extend_from_slice(&[l0, ol0, l1, ol0, ol1, l1]);
        mesh.indices.extend_from_slice(&[r0, r1, or0, or0, r1, or1]);
    }
}

/// Triangle fan from `center` over a closed ring of points.
/// Gives `n + 1` vertices and `3n` indices for `n >= 3` ring points.
pub fn fan_mesh(ring: &[Pos2], center: Pos2, color: Color32) -> Mesh {
    let mut mesh = Mesh::default();
    mesh.vertices.push(vertex(center, color));
    mesh.vertices.extend(ring.iter().map(|p| vertex(*p, color)));
    let n = ring.len();
    if n < 3 {
        return mesh;
    }
    for i in 0..n {
        let next = (i + 1) % n;
        mesh.indices
            .extend_from_slice(&[0, (i + 1) as u32, (next + 1) as u32]);
    }
    mesh
}

// ---------- ShapeCache ----------

/// Cache key. Sizes are rounded to the nearest 0.5 px; `ppp` to 0.01.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct CacheKey {
    pub kind: &'static str,
    pub seed: u64,
    /// Width and height in half pixels.
    pub size_x: i32,
    pub size_y: i32,
    /// Pixels per point times 100.
    pub ppp: i32,
}

impl CacheKey {
    pub fn new(kind: &'static str, seed: u64, size: Vec2, ppp: f32) -> Self {
        Self {
            kind,
            seed,
            size_x: (size.x * 2.0).round() as i32,
            size_y: (size.y * 2.0).round() as i32,
            ppp: (ppp * 100.0).round() as i32,
        }
    }
}

/// Keeps built meshes so a still frame rebuilds nothing.
#[derive(Default)]
pub struct ShapeCache {
    entries: HashMap<CacheKey, Mesh>,
}

impl ShapeCache {
    pub fn new() -> Self {
        Self::default()
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn get(&self, key: &CacheKey) -> Option<&Mesh> {
        self.entries.get(key)
    }

    /// Returns the cached mesh for `key`, calling `make` only on a miss.
    /// When a new entry would push the cache past `MAX_CACHE_ENTRIES`, the
    /// whole cache is dropped first.
    pub fn get_or_insert<F: FnOnce() -> Mesh>(&mut self, key: CacheKey, make: F) -> &Mesh {
        if self.entries.len() >= MAX_CACHE_ENTRIES && !self.entries.contains_key(&key) {
            self.entries.clear();
        }
        self.entries.entry(key).or_insert_with(make)
    }
}

// ---------- tests ----------

#[cfg(test)]
mod tests {
    use super::*;

    fn straight_outline(n: usize) -> Outline {
        // Left edge on +y, as `stroke` produces for a rightward stroke.
        let xs = (0..n).map(|i| i as f32 * 10.0);
        Outline {
            left: xs.clone().map(|x| Pos2::new(x, 1.0)).collect(),
            right: xs.map(|x| Pos2::new(x, -1.0)).collect(),
        }
    }

    fn finite(p: &Pos2) -> bool {
        p.x.is_finite() && p.y.is_finite()
    }

    /// Distance from `p` to the centreline of a `pen_rrect` of `size` and `radius`.
    fn distance_to_centreline(p: Pos2, size: Vec2, radius: f32, inset: f32) -> f32 {
        // Signed distance to a rounded rectangle, then take its magnitude.
        let c = Vec2::new(size.x / 2.0, size.y / 2.0);
        let rc = (radius - inset).max(0.1);
        let inner = Vec2::new(size.x / 2.0 - inset - rc, size.y / 2.0 - inset - rc);
        let d = Vec2::new((p.x - c.x).abs() - inner.x, (p.y - c.y).abs() - inner.y);
        let outside = Vec2::new(d.x.max(0.0), d.y.max(0.0)).length();
        (outside + d.x.max(d.y).min(0.0) - rc).abs()
    }

    #[test]
    fn rng_deterministic() {
        let mut a = Rng::new(42);
        let mut b = Rng::new(42);
        for _ in 0..100 {
            assert_eq!(a.next_u64(), b.next_u64());
        }
    }

    #[test]
    fn different_seeds_differ() {
        let mut a = Rng::new(1);
        let mut b = Rng::new(2);
        assert!((0..10).any(|_| a.next_u64() != b.next_u64()));
    }

    #[test]
    fn rng_range_stays_in_bounds() {
        let mut rng = Rng::new(9);
        for _ in 0..1000 {
            let v = rng.range(1.2, 2.2);
            assert!((1.2..2.2).contains(&v), "{v}");
        }
    }

    #[test]
    fn constants_match_brush_py() {
        assert_eq!(WIDTH, 2.0);
        assert_eq!(JITTER, 0.12);
        assert_eq!(TAPER_MIN, 0.9);
        assert_eq!(TAPER_SPAN, 0.12);
        assert_eq!(WOBBLE, 0.07);
        assert_eq!((FREQ_MIN, FREQ_MAX), (1.2, 2.2));
        assert_eq!(CAP_SCALE, 1.08);
    }

    #[test]
    fn same_seed_identical_points() {
        let pts = [
            Pos2::new(0.0, 0.0),
            Pos2::new(10.0, 5.0),
            Pos2::new(20.0, 0.0),
        ];
        let o1 = stroke(&pts, &mut Rng::new(7), StrokeOpts::default());
        let o2 = stroke(&pts, &mut Rng::new(7), StrokeOpts::default());
        assert_eq!(o1.left, o2.left);
        assert_eq!(o1.right, o2.right);
    }

    #[test]
    fn different_seed_different_points() {
        let pts = [
            Pos2::new(0.0, 0.0),
            Pos2::new(10.0, 5.0),
            Pos2::new(20.0, 0.0),
        ];
        let o1 = stroke(&pts, &mut Rng::new(1), StrokeOpts::default());
        let o2 = stroke(&pts, &mut Rng::new(2), StrokeOpts::default());
        assert_ne!(o1.left, o2.left);
    }

    #[test]
    fn same_seed_identical_pen_loops() {
        let size = Vec2::new(60.0, 20.0);
        let a = pen_capsule(size, &mut Rng::new(3), PenOpts::default());
        let b = pen_capsule(size, &mut Rng::new(3), PenOpts::default());
        assert_eq!(a, b);
        let c = pen_rrect(size, 6.0, &mut Rng::new(3), PenOpts::default());
        let d = pen_rrect(size, 6.0, &mut Rng::new(3), PenOpts::default());
        assert_eq!(c, d);
    }

    #[test]
    fn strip_mesh_counts_match_spec() {
        for n in [2, 3, 10] {
            let outline = straight_outline(n);
            let mesh = strip_mesh(&outline, Color32::BLACK);
            let cap_vertices = CAP_STEPS + 2;
            let cap_indices = 3 * CAP_STEPS;
            assert_eq!(mesh.vertices.len(), 2 * n + 2 * cap_vertices, "n={n}");
            assert_eq!(mesh.indices.len(), 6 * (n - 1) + 2 * cap_indices, "n={n}");
        }
    }

    #[test]
    fn strip_mesh_indices_are_in_range() {
        let mesh = strip_mesh(&straight_outline(5), Color32::BLACK);
        let max = mesh.vertices.len() as u32;
        assert!(mesh.indices.iter().all(|&i| i < max));
    }

    #[test]
    fn feathered_strip_keeps_the_core_and_adds_a_transparent_fringe() {
        let outline = straight_outline(5);
        let core = strip_mesh(&outline, Color32::BLACK);
        let soft = strip_mesh_feathered(&outline, Color32::BLACK, 2.0);
        let n = outline.left.len();
        for (a, b) in core.vertices[..2 * n].iter().zip(&soft.vertices[..2 * n]) {
            assert_eq!(a.pos, b.pos);
            assert_eq!(a.color, b.color);
        }
        assert!(soft.vertices.len() > core.vertices.len());
        assert!(soft.indices.iter().all(|&i| i < soft.vertices.len() as u32));

        // One physical pixel at ppp 2 is half a point outside the left edge.
        let fringe = core.vertices.len();
        for (outer, left) in soft.vertices[fringe..fringe + n].iter().zip(&outline.left) {
            assert!(((outer.pos - *left).length() - 0.5).abs() < 1e-4);
            assert_eq!(outer.color.a(), 0);
        }
    }

    #[test]
    fn strip_caps_bulge_outward_at_both_ends() {
        // The start cap must bulge to x < 0, not back over the stroke.
        let mesh = strip_mesh(&straight_outline(3), Color32::BLACK);
        let min_x = mesh
            .vertices
            .iter()
            .map(|v| v.pos.x)
            .fold(f32::INFINITY, f32::min);
        let max_x = mesh
            .vertices
            .iter()
            .map(|v| v.pos.x)
            .fold(f32::NEG_INFINITY, f32::max);
        // Half-width 1.0 times CAP_SCALE, beyond the first and last points.
        assert!((min_x + CAP_SCALE).abs() < 1e-3, "min_x={min_x}");
        assert!((max_x - (20.0 + CAP_SCALE)).abs() < 1e-3, "max_x={max_x}");
    }

    #[test]
    fn fan_mesh_closes_the_ring() {
        let ring: Vec<Pos2> = (0..6)
            .map(|k| {
                let a = TAU * k as f32 / 6.0;
                Pos2::new(a.cos(), a.sin())
            })
            .collect();
        let mesh = fan_mesh(&ring, Pos2::ZERO, Color32::BLACK);
        assert_eq!(mesh.vertices.len(), ring.len() + 1);
        assert_eq!(mesh.indices.len(), 3 * ring.len());
        // The last triangle joins the last ring point back to the first.
        let last = &mesh.indices[mesh.indices.len() - 3..];
        assert_eq!(last, &[0, 6, 1]);
    }

    #[test]
    fn pen_capsule_within_wobble_of_true_capsule() {
        let size = Vec2::new(60.0, 20.0);
        let opts = PenOpts::default();
        let pts = pen_capsule(size, &mut Rng::new(3), opts);
        // The drift near the end adds at most 1.2, which is below WIDTH.
        let limit = opts.wobble + WIDTH;
        for p in &pts {
            assert!(finite(p));
            let d = distance_to_centreline(*p, size, size.y / 2.0, opts.inset);
            assert!(d <= limit, "point {p:?} is {d} from the capsule");
        }
    }

    #[test]
    fn pen_rrect_within_wobble_of_true_outline() {
        let size = Vec2::new(80.0, 40.0);
        let opts = PenOpts::default();
        let pts = pen_rrect(size, 8.0, &mut Rng::new(11), opts);
        let limit = opts.wobble + WIDTH;
        for p in &pts {
            let d = distance_to_centreline(*p, size, 8.0, opts.inset);
            assert!(d <= limit, "point {p:?} is {d} from the outline");
        }
    }

    #[test]
    fn zero_length_input_gives_no_nan() {
        let same = [Pos2::new(5.0, 5.0), Pos2::new(5.0, 5.0)];
        let outline = stroke(&same, &mut Rng::new(1), StrokeOpts::default());
        assert!(outline.left.iter().chain(&outline.right).all(finite));
        assert!(catmull_rom(&same, 0.2).iter().all(finite));
        assert!(corner(&same, 0.6).iter().all(finite));
        assert!(blob(&same, &mut Rng::new(4), JITTER).iter().all(finite));
        assert!(dot(Pos2::ZERO, 0.0, &mut Rng::new(2)).iter().all(finite));
        assert!(
            pen_capsule(Vec2::ZERO, &mut Rng::new(3), PenOpts::default())
                .iter()
                .all(finite)
        );
        assert!(
            pen_rrect(Vec2::ZERO, 0.0, &mut Rng::new(3), PenOpts::default())
                .iter()
                .all(finite)
        );
        let mesh = strip_mesh(&outline, Color32::BLACK);
        assert!(mesh.vertices.iter().all(|v| finite(&v.pos)));
        let mesh = strip_mesh_feathered(&outline, Color32::BLACK, 1.0);
        assert!(mesh.vertices.iter().all(|v| finite(&v.pos)));
    }

    #[test]
    fn empty_input_gives_empty_output() {
        let outline = stroke(&[], &mut Rng::new(1), StrokeOpts::default());
        assert!(outline.left.is_empty() && outline.right.is_empty());
        assert!(blob(&[], &mut Rng::new(1), JITTER).is_empty());
        assert!(strip_mesh(&outline, Color32::BLACK).vertices.is_empty());
        assert!(catmull_rom(&[], 0.2).is_empty());
    }

    #[test]
    fn cache_returns_same_mesh_without_rebuilding() {
        let mut cache = ShapeCache::new();
        let mut builds = 0;
        let key = CacheKey::new("capsule", 1, Vec2::new(10.0, 10.0), 1.0);
        cache.get_or_insert(key.clone(), || {
            builds += 1;
            Mesh::default()
        });
        cache.get_or_insert(key, || {
            builds += 1;
            Mesh::default()
        });
        assert_eq!(builds, 1);
        assert_eq!(cache.len(), 1);
    }

    #[test]
    fn cache_misses_when_size_changes_by_half_pixel() {
        let mut cache = ShapeCache::new();
        let base = CacheKey::new("capsule", 1, Vec2::new(10.0, 10.0), 1.0);
        cache.get_or_insert(base.clone(), Mesh::default);
        // 0.2 px is inside the same 0.5 px bucket: a hit.
        let near = CacheKey::new("capsule", 1, Vec2::new(10.2, 10.0), 1.0);
        assert_eq!(near, base);
        // 0.6 px changes the bucket: a miss.
        let far = CacheKey::new("capsule", 1, Vec2::new(10.6, 10.0), 1.0);
        assert_ne!(far, base);
        cache.get_or_insert(far, Mesh::default);
        assert_eq!(cache.len(), 2);
    }

    #[test]
    fn cache_misses_on_seed_kind_and_scale() {
        let base = CacheKey::new("capsule", 1, Vec2::new(10.0, 10.0), 1.0);
        assert_ne!(
            base,
            CacheKey::new("capsule", 2, Vec2::new(10.0, 10.0), 1.0)
        );
        assert_ne!(base, CacheKey::new("ring", 1, Vec2::new(10.0, 10.0), 1.0));
        assert_ne!(
            base,
            CacheKey::new("capsule", 1, Vec2::new(10.0, 10.0), 2.0)
        );
    }

    #[test]
    fn cache_clears_once_full() {
        let mut cache = ShapeCache::new();
        let key = |seed| CacheKey::new("t", seed, Vec2::splat(10.0), 1.0);
        for seed in 0..MAX_CACHE_ENTRIES as u64 {
            cache.get_or_insert(key(seed), Mesh::default);
        }
        assert_eq!(cache.len(), MAX_CACHE_ENTRIES);
        // A hit on a full cache keeps everything.
        cache.get_or_insert(key(0), Mesh::default);
        assert_eq!(cache.len(), MAX_CACHE_ENTRIES);
        // One more miss clears the cache and keeps only the new entry.
        cache.get_or_insert(key(9999), Mesh::default);
        assert_eq!(cache.len(), 1);
        assert!(cache.get(&key(9999)).is_some());
        assert!(!cache.is_empty());
    }

    #[test]
    #[ignore]
    fn write_svg_debug() {
        // Visual check: writes /tmp/brush_debug.svg. Run with --ignored.
        let mut rng = Rng::new(5);
        let pts = pen_capsule(Vec2::new(120.0, 32.0), &mut rng, PenOpts::default());
        let outline = stroke(&pts, &mut Rng::new(50), StrokeOpts::default());
        let mesh = strip_mesh(&outline, Color32::from_rgb(0x1A, 0x1A, 0x1A));
        let mut s = String::from("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 200 60'>\n");
        for tri in mesh.indices.chunks(3) {
            let a = mesh.vertices[tri[0] as usize].pos;
            let b = mesh.vertices[tri[1] as usize].pos;
            let c = mesh.vertices[tri[2] as usize].pos;
            s.push_str(&format!(
                "<polygon points='{},{} {},{} {},{}' fill='black' opacity='0.3'/>\n",
                a.x, a.y, b.x, b.y, c.x, c.y
            ));
        }
        std::fs::write("/tmp/brush_debug.svg", s).unwrap();
    }
}
