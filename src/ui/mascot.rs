//! The Tamatisi mascot: the original art, drawn as it is.
//!
//! The five stills are the SVGs in `assets/art/mascot/`, embedded with
//! `include_bytes!` and rasterised through resvg. Each SVG is drawn on a
//! 740 × 800 viewBox, shown at 260 / 740 of its size, so the whole viewBox is
//! the 260 × 281 box the Screens frames reserve for the figure.
//!
//! A still is rasterised once per (mood, physical size) and kept as a texture
//! in a small LRU. Nothing here is redrawn in code and nothing moves: the art
//! is the file, shown in its still pose. The four key poses per mood stay under
//! `assets/art/mascot/animations/` as design material; the app does not embed
//! or draw them.

use std::collections::{HashMap, VecDeque};
use std::hash::Hash;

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

/// Still textures the cache keeps: the five moods at the current size, plus the
/// same five at an older size so a resize does not rebuild every mood at once.
const TEXTURE_CAPACITY: usize = 10;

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

/// Paints `mood`'s still in `rect`, scaled to fit and centred, keeping its
/// aspect ratio.
///
/// `look` does not change the figure: the art is opaque in both looks
/// (M0 criterion 5). It is taken for a signature that matches `glass.rs`.
pub fn paint(painter: &Painter, rect: Rect, mood: Mood, look: Look, cache: &mut MascotCache) {
    let _ = look;
    let (k, origin) = fit(rect);
    draw(painter, mood, k, origin, cache);
}

/// The Home half-face: the calm still at its FigCraft Home position, placed
/// from the top-left of `window_rect` (the content area) and clipped to it. The
/// window's left edge crops the body.
pub fn paint_half(painter: &Painter, window_rect: Rect, look: Look, cache: &mut MascotCache) {
    let _ = look;
    let painter = painter.with_clip_rect(window_rect);
    draw(
        &painter,
        Mood::Calm,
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

/// The still SVG of `mood`, embedded.
fn still(mood: Mood) -> &'static [u8] {
    match mood {
        Mood::Calm => include_bytes!("../../assets/art/mascot/calm.svg"),
        Mood::Question => include_bytes!("../../assets/art/mascot/question.svg"),
        Mood::Worried => include_bytes!("../../assets/art/mascot/worried.svg"),
        Mood::TimeUp => include_bytes!("../../assets/art/mascot/time-up.svg"),
        Mood::Rest => include_bytes!("../../assets/art/mascot/rest.svg"),
    }
}

// ---------- rasterising ----------

/// Rasterises one SVG into a `px[0] × px[1]` image at `px[0] / BOX_W` pixels
/// per design unit, the whole viewBox. Errors log and give a transparent image,
/// as the icons do.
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

/// The still textures, kept between paints. The owner keeps one for as long as
/// the screen that paints the mascot.
pub struct MascotCache {
    textures: Lru<(Mood, [u32; 2]), TextureHandle>,
}

impl Default for MascotCache {
    fn default() -> Self {
        Self {
            textures: Lru::new(TEXTURE_CAPACITY),
        }
    }
}

impl MascotCache {
    /// The texture for `mood`'s still, `px` physical pixels. A new pixel size or
    /// mood rasterises again; a repeat reuses the handle.
    fn texture(&mut self, ctx: &Context, mood: Mood, px: [u32; 2]) -> TextureHandle {
        let Self { textures } = self;
        textures
            .get_or_insert_with((mood, px), || {
                let image = rasterise(still(mood), px);
                let name = format!("tamatisi-mascot-{mood:?}-{}x{}", px[0], px[1]);
                ctx.load_texture(name, image, TextureOptions::default())
            })
            .clone()
    }

    #[cfg(test)]
    fn textures_len(&self) -> usize {
        self.textures.len()
    }
}

// ---------- paint ----------

/// Draws `mood`'s still with the box's top-left at `origin` (points). `k` is
/// points per design unit.
fn draw(painter: &Painter, mood: Mood, k: f32, origin: Pos2, cache: &mut MascotCache) {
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
    let texture = cache.texture(&ctx, mood, px);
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

    /// The physical pixel size the app uses for `width` design px.
    fn px(width: u32) -> [u32; 2] {
        [width, (BOX_H * width as f32 / BOX_W).round() as u32]
    }

    /// The premultiplied RGBA bytes of `img`, as they are hashed.
    fn rgba(img: &ColorImage) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(img.pixels.len() * 4);
        for p in &img.pixels {
            bytes.extend_from_slice(&p.to_array());
        }
        bytes
    }

    #[test]
    fn every_mood_rasterises_at_260_and_112_px() {
        for mood in ALL {
            for width in [260_u32, 112] {
                let px = px(width);
                let img = rasterise(still(mood), px);
                assert_eq!(img.size, [px[0] as usize, px[1] as usize]);
                assert!(red_count(&img) > 0, "{mood:?} at {} px drew no ring", px[0]);
            }
        }
    }

    #[test]
    fn every_mood_still_matches_the_pre_removal_pixels() {
        // SHA-256 of the premultiplied RGBA the app drew before the animation
        // was removed, taken from the reduce-motion/still path on 2026-12-04.
        let expected = [
            (
                Mood::Calm,
                260,
                "1e152f0f7a64a9ee67694944445dcd6136cf97ef07e04a2bdceaef5f98b7099d",
            ),
            (
                Mood::Calm,
                112,
                "273e595699cd9fe3d5bb8a9de9d8b32e7ca03e1aa92740f48d8f5edfa42ba0bc",
            ),
            (
                Mood::Question,
                260,
                "5676914c49813ed2a1a77940346db6d0f69bdfe43f55831c015b984d278d7aaa",
            ),
            (
                Mood::Question,
                112,
                "afbe61ef366409567ab2328d8bc4fe1ae61238cd895db82715ef74bc6d56aeb0",
            ),
            (
                Mood::Worried,
                260,
                "d91d580ea78d46413eec743ca827e6d6bfe335402abefdd36f0d9e423515bae7",
            ),
            (
                Mood::Worried,
                112,
                "d73afdec6049fd8eec617d4d422b6421327cc13709503f03838236bf9828deff",
            ),
            (
                Mood::TimeUp,
                260,
                "cfe29537246cab19f060451fb517fd27cfbe984ddcbc424034bbd1e0fcd27e47",
            ),
            (
                Mood::TimeUp,
                112,
                "37fd2d45ddf5051c1fa8becade2b06f0f98247f184c30dd77315f1821ba7504c",
            ),
            (
                Mood::Rest,
                260,
                "d141f6199f87192cd9243fc939513d4c277fc4a4cf6c1a252dee1de52328efe7",
            ),
            (
                Mood::Rest,
                112,
                "5361c689b2502028a11c1a33a891d561a78380ae30c7e3c76ba3921ae747c536",
            ),
        ];
        for (mood, width, want) in expected {
            let img = rasterise(still(mood), px(width));
            assert_eq!(
                sha256_hex(&rgba(&img)),
                want,
                "{mood:?} differs from the still drawn before the animation was removed, at {width} px"
            );
        }
    }

    #[test]
    fn the_still_figure_fills_the_box_as_the_art_draws_it() {
        // Measured on the FigCraft render of calm.svg (740 × 800 px, ink
        // x 90–666, y 22–653): times 260 / 740 gives the box's figure extent.
        let img = rasterise(still(Mood::Calm), [260, 281]);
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
        // The stills sit inside the box with a margin.
        for mood in ALL {
            let img = rasterise(still(mood), [260, 281]);
            let [x0, y0, x1, y1] = ink_box(&img).expect("the art draws");
            assert!(
                x0 > 0 && y0 > 0 && x1 < 260 && y1 < 281,
                "{mood:?} still touches the box edge at {:?}",
                [x0, y0, x1, y1]
            );
        }
    }

    #[test]
    fn half_face_is_cropped_on_the_left_and_stops_at_the_content_column() {
        let window = Rect::from_min_size(Pos2::ZERO, Vec2::new(483.0, 640.0));
        let origin = half_origin(window);
        let img = rasterise(
            still(Mood::Calm),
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

        paint(&p, rect, Mood::Calm, Look::Frost, &mut cache);
        assert_eq!(cache.textures_len(), 1, "one texture for the still");
        let first = cache.texture(&ctx, Mood::Calm, [260, 281]).id();

        paint(&p, rect, Mood::Calm, Look::Frost, &mut cache);
        assert_eq!(cache.textures_len(), 1, "a still paint adds nothing");
        let second = cache.texture(&ctx, Mood::Calm, [260, 281]).id();
        assert_eq!(first, second, "the second paint reuses the texture");

        paint(&p, rect, Mood::Question, Look::Frost, &mut cache);
        assert_eq!(cache.textures_len(), 2, "a new mood is a new texture");

        let big = Rect::from_min_size(Pos2::ZERO, Vec2::new(520.0, 562.0));
        paint(&p, big, Mood::Calm, Look::Frost, &mut cache);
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
        let tex = cache.texture(&ctx, Mood::TimeUp, [260, 281]);
        assert_eq!(tex.size(), [260, 281]);
    }

    #[test]
    fn painting_requests_no_repaint() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::sync::Arc;

        let ctx = egui::Context::default();
        let calls = Arc::new(AtomicUsize::new(0));
        let seen = Arc::clone(&calls);
        ctx.set_repaint_observer(move |_| {
            seen.fetch_add(1, Ordering::SeqCst);
        });
        let p = painter(&ctx);
        let mut cache = MascotCache::default();

        let rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(260.0, 281.0));
        for mood in ALL {
            paint(&p, rect, mood, Look::Frost, &mut cache);
        }
        let window = Rect::from_min_size(Pos2::ZERO, Vec2::new(483.0, 640.0));
        paint_half(&p, window, Look::Frost, &mut cache);

        assert_eq!(
            calls.load(Ordering::SeqCst),
            0,
            "the still mascot must ask for no repaint, full or half"
        );
    }

    /// SHA-256 of `data` as lowercase hex. The golden test needs a stable hash
    /// without a new dependency.
    fn sha256_hex(data: &[u8]) -> String {
        const K: [u32; 64] = [
            0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
            0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
            0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
            0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
            0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
            0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
            0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
            0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
            0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
            0xc67178f2,
        ];
        let mut h: [u32; 8] = [
            0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
            0x5be0cd19,
        ];
        let bit_len = (data.len() as u64).wrapping_mul(8);
        let mut msg = data.to_vec();
        msg.push(0x80);
        while msg.len() % 64 != 56 {
            msg.push(0);
        }
        msg.extend_from_slice(&bit_len.to_be_bytes());

        for chunk in msg.as_chunks::<64>().0 {
            let mut w = [0_u32; 64];
            for (i, word) in w.iter_mut().take(16).enumerate() {
                let b = &chunk[i * 4..i * 4 + 4];
                *word = u32::from_be_bytes([b[0], b[1], b[2], b[3]]);
            }
            for i in 16..64 {
                let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
                let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
                w[i] = w[i - 16]
                    .wrapping_add(s0)
                    .wrapping_add(w[i - 7])
                    .wrapping_add(s1);
            }
            let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
            for i in 0..64 {
                let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
                let ch = (e & f) ^ (!e & g);
                let temp1 = hh
                    .wrapping_add(s1)
                    .wrapping_add(ch)
                    .wrapping_add(K[i])
                    .wrapping_add(w[i]);
                let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
                let maj = (a & b) ^ (a & c) ^ (b & c);
                let temp2 = s0.wrapping_add(maj);
                hh = g;
                g = f;
                f = e;
                e = d.wrapping_add(temp1);
                d = c;
                c = b;
                b = a;
                a = temp1.wrapping_add(temp2);
            }
            for (slot, value) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
                *slot = slot.wrapping_add(value);
            }
        }
        h.iter().map(|word| format!("{word:08x}")).collect()
    }
}
