//! The Tamatisi mascot: the original art, drawn as it is.
//!
//! The five stills and their key poses are the SVGs in `assets/art/mascot/`,
//! embedded with `include_bytes!` and rasterised through resvg. Each SVG is
//! drawn on a 740 × 800 viewBox, shown at 260 / 740 of its size, so the whole
//! viewBox is the 260 × 281 box the Screens frames reserve for the figure.
//!
//! A key pose is rasterised once per (mood, key, physical size) and kept in a
//! small LRU. A pose between two key poses is a cross-fade of their pixels,
//! blended on the CPU and cached per quantised pose. Nothing here is redrawn
//! in code: the art is the file.

use std::collections::{HashMap, VecDeque};
use std::hash::Hash;
use std::sync::Arc;

use eframe::egui::{
    Color32, ColorImage, Context, Painter, Pos2, Rect, TextureHandle, TextureOptions, Vec2,
};

use crate::glass::Look;

// ---------- design values ----------
//
// Design units: 1 unit is 1 px at the Screens frame's scale (the 260 px box).
// The art itself is in SVG units; `VIEW_W` converts one to the other.

/// The Screens frame's figure box.
pub const BOX_W: f32 = 260.0;
pub const BOX_H: f32 = BOX_W * VIEW_H / VIEW_W;

/// The viewBox of every mascot SVG, in its own units.
const VIEW_W: f32 = 740.0;
const VIEW_H: f32 = 800.0;

/// Half-face on Home: the calm still in the FigCraft Home screen's "Home
/// mascot" frame, 563.04 px wide, which is the whole 260 × 281 box at this
/// scale. The frame sits `HALF_LEFT` px from the window's left edge and
/// `HALF_TOP` px from the top of the content area (`window_rect` in
/// `paint_half`; the content area starts 56 px below the window's top). It is
/// clipped to `window_rect`.
const HALF_SCALE: f32 = 563.04 / BOX_W;
const HALF_LEFT: f32 = -325.0;
const HALF_TOP: f32 = -32.0;

/// Key poses per mood, after the still (`Pose` 0.0).
const KEYS: usize = 4;
/// Pose steps per key-pose interval. The cache keys poses to 1/STEPS.
const STEPS: f32 = 64.0;

/// Rasterised key poses the cache keeps, and blended textures it keeps.
const FRAME_CAPACITY: usize = 20;
const TEXTURE_CAPACITY: usize = 48;

// ---------- public API ----------

/// The five moods. Each has its own face and props, all in the original art.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mood {
    /// Focus running: two dot eyes and a soft wavy mouth.
    Calm,
    /// Focus paused: a hand-drawn "?" in place of the face.
    Question,
    /// Last minute of a focus block: slanted brows, a small round mouth and sweat.
    Worried,
    /// Break ready: arched happy eyes, an open smile and two hearts.
    TimeUp,
    /// Break running: closed eyes, a small mouth and two music notes.
    Rest,
}

/// Which frame of a mood to show. `key` 0.0 is the still; 1.0 to 4.0 are the
/// mood's four key poses in file order (see `assets/art/mascot/animations`).
/// A fraction between two keys cross-fades them. M2 drives `key`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub key: f32,
}

impl Pose {
    /// The still figure.
    pub const REST: Pose = Pose { key: 0.0 };

    /// Key pose `index` (1 to 4) of the mood, or the still for 0.
    pub fn keyed(index: u8) -> Pose {
        Pose {
            key: f32::from(index.min(KEYS as u8)),
        }
    }
}

/// Paints `mood` in `rect`, scaled to fit and centred, keeping its aspect ratio.
///
/// `look` does not change the figure: the art is opaque in both looks
/// (M0 criterion 5). It is taken for a signature that matches `glass.rs`.
pub fn paint(
    painter: &Painter,
    rect: Rect,
    mood: Mood,
    pose: Pose,
    look: Look,
    cache: &mut MascotCache,
) {
    let _ = look;
    let (k, origin) = fit(rect);
    draw(painter, mood, pose, k, origin, cache);
}

/// The Home half-face: the calm still at its FigCraft Home position, placed from
/// the top-left of `window_rect` (the content area) and clipped to it. The
/// window's left edge crops the body.
pub fn paint_half(painter: &Painter, window_rect: Rect, look: Look, cache: &mut MascotCache) {
    let _ = look;
    let painter = painter.with_clip_rect(window_rect);
    draw(
        &painter,
        Mood::Calm,
        Pose::REST,
        HALF_SCALE,
        half_origin(window_rect),
        cache,
    );
}

// ---------- layout ----------

/// Points per design unit, and the box's origin, that fit the box in `rect`
/// centred.
fn fit(rect: Rect) -> (f32, Pos2) {
    let k = (rect.width() / BOX_W).min(rect.height() / BOX_H);
    let origin = rect.min + (rect.size() - Vec2::new(BOX_W, BOX_H) * k) / 2.0;
    (k, origin)
}

/// Absolute origin of the box for the half-face in `window`.
fn half_origin(window: Rect) -> Pos2 {
    Pos2::new(window.left() + HALF_LEFT, window.top() + HALF_TOP)
}

// ---------- art ----------

/// The still and the key poses of one mood, as embedded SVG bytes.
struct Art {
    still: &'static [u8],
    keys: [&'static [u8]; KEYS],
}

fn art(mood: Mood) -> Art {
    match mood {
        Mood::Calm => Art {
            still: include_bytes!("../assets/art/mascot/calm.svg"),
            keys: [
                include_bytes!("../assets/art/mascot/animations/calm/1-rest.svg"),
                include_bytes!("../assets/art/mascot/animations/calm/2-breathe.svg"),
                include_bytes!("../assets/art/mascot/animations/calm/3-blink.svg"),
                include_bytes!("../assets/art/mascot/animations/calm/4-settle.svg"),
            ],
        },
        Mood::Question => Art {
            still: include_bytes!("../assets/art/mascot/question.svg"),
            keys: [
                include_bytes!("../assets/art/mascot/animations/question/1-rest.svg"),
                include_bytes!("../assets/art/mascot/animations/question/2-tilt-l.svg"),
                include_bytes!("../assets/art/mascot/animations/question/3-tilt-r.svg"),
                include_bytes!("../assets/art/mascot/animations/question/4-pop.svg"),
            ],
        },
        Mood::Worried => Art {
            still: include_bytes!("../assets/art/mascot/worried.svg"),
            keys: [
                include_bytes!("../assets/art/mascot/animations/worried/1-rest.svg"),
                include_bytes!("../assets/art/mascot/animations/worried/2-cringe.svg"),
                include_bytes!("../assets/art/mascot/animations/worried/3-shiver-l.svg"),
                include_bytes!("../assets/art/mascot/animations/worried/4-shiver-r.svg"),
            ],
        },
        Mood::TimeUp => Art {
            still: include_bytes!("../assets/art/mascot/time-up.svg"),
            keys: [
                include_bytes!("../assets/art/mascot/animations/time-up/1-rest.svg"),
                include_bytes!("../assets/art/mascot/animations/time-up/2-crouch.svg"),
                include_bytes!("../assets/art/mascot/animations/time-up/3-jump.svg"),
                include_bytes!("../assets/art/mascot/animations/time-up/4-land.svg"),
            ],
        },
        Mood::Rest => Art {
            still: include_bytes!("../assets/art/mascot/rest.svg"),
            keys: [
                include_bytes!("../assets/art/mascot/animations/rest/1-rest.svg"),
                include_bytes!("../assets/art/mascot/animations/rest/2-inhale.svg"),
                include_bytes!("../assets/art/mascot/animations/rest/3-hum.svg"),
                include_bytes!("../assets/art/mascot/animations/rest/4-settle.svg"),
            ],
        },
    }
}

impl Art {
    /// The SVG for key `index`: 0 is the still, 1 to 4 the key poses.
    fn frame(&self, index: u8) -> &'static [u8] {
        match index {
            0 => self.still,
            n => self.keys[usize::from(n - 1).min(KEYS - 1)],
        }
    }
}

// ---------- rasterising ----------

/// Rasterises one SVG frame into a `px[0] × px[1]` image at `px[0] / BOX_W`
/// pixels per design unit, the whole viewBox. Errors log and give a transparent
/// image, as the icons do.
fn rasterise(svg: &[u8], px: [u32; 2]) -> ColorImage {
    try_rasterise(svg, px).unwrap_or_else(|err| {
        eprintln!("tamatisi: mascot failed to rasterise: {err}");
        ColorImage::filled([px[0] as usize, px[1] as usize], Color32::TRANSPARENT)
    })
}

fn try_rasterise(svg: &[u8], px: [u32; 2]) -> Result<ColorImage, String> {
    let tree = resvg::usvg::Tree::from_data(svg, &resvg::usvg::Options::default())
        .map_err(|err| err.to_string())?;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(px[0], px[1])
        .ok_or_else(|| format!("cannot make a {} × {} pixmap", px[0], px[1]))?;
    // The tree's origin is the viewBox's top-left corner. One SVG unit is
    // `px[0] / VIEW_W` pixels, which is the same on both axes.
    let s = px[0] as f32 / VIEW_W;
    let transform = resvg::tiny_skia::Transform::from_scale(s, s);
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    Ok(ColorImage::from_rgba_premultiplied(
        [px[0] as usize, px[1] as usize],
        pixmap.data(),
    ))
}

/// A blend of two same-sized premultiplied images: `t` 0 gives `a`, 1 gives `b`.
fn blend(a: &ColorImage, b: &ColorImage, t: f32) -> ColorImage {
    let pixels = a
        .pixels
        .iter()
        .zip(&b.pixels)
        .map(|(p, q)| {
            let (p, q) = (p.to_array(), q.to_array());
            let mix = |i: usize| (f32::from(p[i]) * (1.0 - t) + f32::from(q[i]) * t).round() as u8;
            Color32::from_rgba_premultiplied(mix(0), mix(1), mix(2), mix(3))
        })
        .collect();
    ColorImage::new(a.size, pixels)
}

// ---------- cache ----------

/// A least-recently-used map. Lookups move the entry to the back; a full map
/// drops its front.
struct Lru<K, V> {
    capacity: usize,
    order: VecDeque<K>,
    map: HashMap<K, V>,
}

impl<K: Hash + Eq + Clone, V> Lru<K, V> {
    fn new(capacity: usize) -> Self {
        Self {
            capacity: capacity.max(1),
            order: VecDeque::new(),
            map: HashMap::new(),
        }
    }

    /// The value for `key`, made by `make` on a miss.
    fn get_or_insert_with(&mut self, key: K, make: impl FnOnce() -> V) -> &V {
        if self.map.contains_key(&key) {
            self.order.retain(|k| *k != key);
        } else {
            while self.map.len() >= self.capacity {
                let Some(oldest) = self.order.pop_front() else {
                    break;
                };
                self.map.remove(&oldest);
            }
            self.map.insert(key.clone(), make());
        }
        self.order.push_back(key.clone());
        &self.map[&key]
    }

    #[cfg(test)]
    fn len(&self) -> usize {
        self.map.len()
    }
}

/// Rasterised key poses and the textures made from them, kept between paints.
/// The owner keeps one for as long as the screen that paints the mascot.
pub struct MascotCache {
    frames: Lru<(Mood, u8, [u32; 2]), Arc<ColorImage>>,
    textures: Lru<(Mood, u16, [u32; 2]), TextureHandle>,
}

impl Default for MascotCache {
    fn default() -> Self {
        Self {
            frames: Lru::new(FRAME_CAPACITY),
            textures: Lru::new(TEXTURE_CAPACITY),
        }
    }
}

impl MascotCache {
    /// The texture for `mood` at `key`, `px` physical pixels. A new pixel size
    /// or pose rasterises again; a repeat reuses the handle.
    fn texture(&mut self, ctx: &Context, mood: Mood, key: f32, px: [u32; 2]) -> TextureHandle {
        let q = quantise(key);
        let Self { frames, textures } = self;
        textures
            .get_or_insert_with((mood, q, px), || {
                let image = pose_image(frames, mood, q, px);
                let name = format!("tamatisi-mascot-{mood:?}-{q}-{}x{}", px[0], px[1]);
                ctx.load_texture(name, image, TextureOptions::default())
            })
            .clone()
    }

    #[cfg(test)]
    fn textures_len(&self) -> usize {
        self.textures.len()
    }
}

/// The pose as a whole number of 1/`STEPS` steps.
fn quantise(key: f32) -> u16 {
    (key.clamp(0.0, KEYS as f32) * STEPS).round() as u16
}

/// The pixels of pose `q` (in 1/`STEPS`): key `q / STEPS`, cross-faded toward
/// the next key. The key frames come from `frames`, rasterised on a miss.
fn pose_image(
    frames: &mut Lru<(Mood, u8, [u32; 2]), Arc<ColorImage>>,
    mood: Mood,
    q: u16,
    px: [u32; 2],
) -> ColorImage {
    let steps = STEPS as u16;
    let lo = (q / steps) as u8;
    let hi = (lo + 1).min(KEYS as u8);
    let t = f32::from(q % steps) / STEPS;
    let mut frame = |index: u8| {
        frames
            .get_or_insert_with((mood, index, px), || {
                Arc::new(rasterise(art(mood).frame(index), px))
            })
            .clone()
    };
    let a = frame(lo);
    if t == 0.0 {
        return (*a).clone();
    }
    let b = frame(hi);
    blend(&a, &b, t)
}

// ---------- paint ----------

/// Draws the figure for `pose` with the box's top-left at `origin` (points).
/// `k` is points per design unit.
fn draw(painter: &Painter, mood: Mood, pose: Pose, k: f32, origin: Pos2, cache: &mut MascotCache) {
    if !(k.is_finite() && k > 0.0) {
        return;
    }
    let ctx = painter.ctx().clone();
    let ppp = ctx.pixels_per_point();
    let px = [
        (BOX_W * k * ppp).round() as u32,
        (BOX_H * k * ppp).round() as u32,
    ];
    if px[0] == 0 || px[1] == 0 {
        return;
    }
    // Snap to the physical pixel grid, so the art is drawn 1:1 with its raster.
    let origin = Pos2::new(
        (origin.x * ppp).round() / ppp,
        (origin.y * ppp).round() / ppp,
    );
    let texture = cache.texture(&ctx, mood, pose.key, px);
    let size = Vec2::new(px[0] as f32, px[1] as f32) / ppp;
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    painter.image(
        texture.id(),
        Rect::from_min_size(origin, size),
        uv,
        Color32::WHITE,
    );
}

// ---------- tests ----------

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui;

    const ALL: [Mood; 5] = [
        Mood::Calm,
        Mood::Question,
        Mood::Worried,
        Mood::TimeUp,
        Mood::Rest,
    ];

    fn painter(ctx: &egui::Context) -> Painter {
        ctx.layer_painter(egui::LayerId::new(
            egui::Order::Background,
            egui::Id::unique("mascot-test"),
        ))
    }

    /// Pixel box `[x0, y0, x1, y1)` of the pixels with any alpha in `img`.
    fn ink_box(img: &ColorImage) -> Option<[usize; 4]> {
        let [w, h] = img.size;
        let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
        for y in 0..h {
            for x in 0..w {
                if img.pixels[y * w + x].a() > 0 {
                    x0 = x0.min(x);
                    y0 = y0.min(y);
                    x1 = x1.max(x + 1);
                    y1 = y1.max(y + 1);
                }
            }
        }
        (x1 > x0).then_some([x0, y0, x1, y1])
    }

    /// Pixels that are the accent red, the ring's colour.
    fn red_count(img: &ColorImage) -> usize {
        img.pixels
            .iter()
            .filter(|p| p.a() == 255 && p.r() > 180 && p.g() < 120 && p.b() < 100)
            .count()
    }

    /// Every key of every mood, at the two sizes the app draws (260 and 112 px).
    #[test]
    fn every_mood_rasterises_at_260_and_112_px() {
        for mood in ALL {
            for index in 0..=KEYS as u8 {
                for width in [260_u32, 112] {
                    let px = [width, (BOX_H * width as f32 / BOX_W).round() as u32];
                    let img = rasterise(art(mood).frame(index), px);
                    assert_eq!(img.size, [px[0] as usize, px[1] as usize]);
                    assert!(
                        red_count(&img) > 0,
                        "{mood:?} key {index} at {} px drew no ring",
                        px[0]
                    );
                }
            }
        }
    }

    #[test]
    fn the_still_figure_fills_the_box_as_the_art_draws_it() {
        // Measured on the FigCraft render of calm.svg (740 × 800 px, ink
        // x 90–666, y 22–653): times 260 / 740 gives the box's figure extent.
        let img = rasterise(art(Mood::Calm).frame(0), [260, 281]);
        let [x0, y0, x1, y1] = ink_box(&img).expect("the calm still draws");
        let s = 260.0 / 740.0;
        for (got, want, edge) in [
            (x0 as f32, 90.0 * s, "left"),
            (y0 as f32, 22.0 * s, "top"),
            (x1 as f32, 666.0 * s, "right"),
            (y1 as f32, 653.0 * s, "bottom"),
        ] {
            assert!(
                (got - want).abs() <= 1.5,
                "calm still {edge} edge at {got}, want about {want:.1}"
            );
        }
    }

    #[test]
    fn every_still_keeps_clear_of_the_box_edge() {
        // The stills sit inside the box with a margin. A key pose may reach the
        // viewBox's edge (the Rest hum's notes do); the art clips there, as its
        // SVG does.
        for mood in ALL {
            let img = rasterise(art(mood).frame(0), [260, 281]);
            let [x0, y0, x1, y1] = ink_box(&img).expect("the art draws");
            assert!(
                x0 > 0 && y0 > 0 && x1 < 260 && y1 < 281,
                "{mood:?} still touches the box edge at {:?}",
                [x0, y0, x1, y1]
            );
        }
    }

    #[test]
    fn a_fraction_between_keys_is_the_blend_of_its_neighbours() {
        let px = [260, 281];
        let a = rasterise(art(Mood::Calm).frame(1), px);
        let b = rasterise(art(Mood::Calm).frame(2), px);
        let mut frames = Lru::new(FRAME_CAPACITY);
        let half = pose_image(&mut frames, Mood::Calm, quantise(1.5), px);
        let mid = blend(&a, &b, 0.5);
        assert_eq!(
            half.pixels, mid.pixels,
            "1.5 is the even blend of keys 1 and 2"
        );
        let key_one = pose_image(&mut frames, Mood::Calm, quantise(1.0), px);
        assert_eq!(key_one.pixels, a.pixels, "a whole key is that key's raster");
    }

    #[test]
    fn half_face_is_cropped_on_the_left_and_stops_at_the_content_column() {
        let window = Rect::from_min_size(Pos2::ZERO, Vec2::new(483.0, 640.0));
        let origin = half_origin(window);
        let img = rasterise(
            art(Mood::Calm).frame(0),
            [
                (BOX_W * HALF_SCALE).round() as u32,
                (BOX_H * HALF_SCALE).round() as u32,
            ],
        );
        let [_, _, x1, _] = ink_box(&img).expect("the half-face draws");
        let right = origin.x + x1 as f32;
        assert!(origin.x < window.left(), "the body is cut by the left edge");
        assert!(
            right <= 188.0,
            "the half-face reaches x {right:.1}, past the content column at 188"
        );
    }

    #[test]
    fn a_repeat_paint_reuses_the_texture() {
        let ctx = egui::Context::default();
        let p = painter(&ctx);
        let mut cache = MascotCache::default();
        let rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(260.0, 281.0));

        paint(&p, rect, Mood::Calm, Pose::REST, Look::Frost, &mut cache);
        assert_eq!(cache.textures_len(), 1, "one texture for the still");
        let first = cache.texture(&ctx, Mood::Calm, 0.0, [260, 281]).id();

        paint(&p, rect, Mood::Calm, Pose::REST, Look::Frost, &mut cache);
        assert_eq!(cache.textures_len(), 1, "a still paint adds nothing");
        let second = cache.texture(&ctx, Mood::Calm, 0.0, [260, 281]).id();
        assert_eq!(first, second, "the second paint reuses the texture");

        paint(
            &p,
            rect,
            Mood::Calm,
            Pose::keyed(2),
            Look::Frost,
            &mut cache,
        );
        assert_eq!(cache.textures_len(), 2, "a new pose is a new texture");

        let big = Rect::from_min_size(Pos2::ZERO, Vec2::new(520.0, 562.0));
        paint(&p, big, Mood::Calm, Pose::REST, Look::Frost, &mut cache);
        assert_eq!(
            cache.textures_len(),
            3,
            "a new physical size is a new texture"
        );
    }

    #[test]
    fn the_lru_drops_the_least_recently_used_entry() {
        let mut lru = Lru::new(2);
        lru.get_or_insert_with("a", || 1);
        lru.get_or_insert_with("b", || 2);
        // Touching "a" makes "b" the oldest.
        assert_eq!(
            *lru.get_or_insert_with("a", || 99),
            1,
            "a hit keeps the value"
        );
        lru.get_or_insert_with("c", || 3);
        assert_eq!(lru.len(), 2);
        assert_eq!(*lru.get_or_insert_with("a", || 99), 1, "a survived");
        assert_eq!(
            *lru.get_or_insert_with("b", || 20),
            20,
            "b was evicted and remade"
        );
    }

    #[test]
    fn the_textures_are_cut_to_the_frame_size() {
        let ctx = egui::Context::default();
        let mut cache = MascotCache::default();
        let tex = cache.texture(&ctx, Mood::TimeUp, 0.0, [260, 281]);
        assert_eq!(tex.size(), [260, 281]);
    }
}
