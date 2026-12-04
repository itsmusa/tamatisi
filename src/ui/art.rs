//! SVG rasterisation and a small LRU texture cache.

use std::collections::{HashMap, VecDeque};

use eframe::egui::{Color32, ColorImage, Context, TextureHandle, TextureOptions};

use crate::icons::Icon;

/// Icons are drawn on a 24 × 24 grid; the SVG viewBox is the same.
const ICON_GRID: f32 = 24.0;

/// How many rasterised icons the cache keeps before it evicts the least
/// recently used one.
pub const CACHE_CAPACITY: usize = 128;

/// Rasterises an icon SVG to `px × px` pixels.
///
/// Every `currentColor` in the file takes the RGB of `tint` (its alpha is
/// ignored; use the painter's tint for opacity). Explicit colours such as the
/// accent red keep the value written in the file. If the SVG cannot be read,
/// the error is logged and a transparent image is returned instead.
pub fn rasterise(svg: &[u8], px: u32, tint: Color32) -> ColorImage {
    try_rasterise(svg, px, tint).unwrap_or_else(|err| {
        eprintln!("tamatisi: icon failed to rasterise: {err}");
        ColorImage::filled([px as usize, px as usize], Color32::TRANSPARENT)
    })
}

fn try_rasterise(svg: &[u8], px: u32, tint: Color32) -> Result<ColorImage, String> {
    let text = std::str::from_utf8(svg).map_err(|err| err.to_string())?;
    let hex = format!("#{:02X}{:02X}{:02X}", tint.r(), tint.g(), tint.b());
    let source = text.replace("currentColor", &hex);
    let tree = resvg::usvg::Tree::from_data(source.as_bytes(), &resvg::usvg::Options::default())
        .map_err(|err| err.to_string())?;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(px, px)
        .ok_or_else(|| format!("cannot make a {px} × {px} pixmap"))?;
    let scale = px as f32 / ICON_GRID;
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    Ok(ColorImage::from_rgba_premultiplied(
        [px as usize, px as usize],
        pixmap.data(),
    ))
}

type Key = (Icon, u32, Color32);

/// Textures for rasterised icons, least recently used first in `order`.
#[derive(Clone)]
pub struct TextureCache {
    capacity: usize,
    order: VecDeque<Key>,
    map: HashMap<Key, TextureHandle>,
}

impl Default for TextureCache {
    fn default() -> Self {
        Self::new(CACHE_CAPACITY)
    }
}

impl TextureCache {
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity: capacity.max(1),
            order: VecDeque::new(),
            map: HashMap::new(),
        }
    }

    /// Returns the texture for `(icon, px, tint)`, rasterising and uploading
    /// it on a miss. Every call marks the entry as most recently used.
    pub fn get(&mut self, ctx: &Context, icon: Icon, px: u32, tint: Color32) -> TextureHandle {
        let key = (icon, px, tint);
        if let Some(handle) = self.map.get(&key).cloned() {
            self.touch(key);
            return handle;
        }
        while self.map.len() >= self.capacity {
            let Some(oldest) = self.order.pop_front() else {
                break;
            };
            self.map.remove(&oldest);
        }
        let image = rasterise(icon.svg(), px, tint);
        let handle = ctx.load_texture(
            format!("tamatisi-icon-{icon:?}-{px}px"),
            image,
            TextureOptions::default(),
        );
        self.map.insert(key, handle.clone());
        self.order.push_back(key);
        handle
    }

    fn touch(&mut self, key: Key) {
        if let Some(pos) = self.order.iter().position(|k| *k == key) {
            self.order.remove(pos);
        }
        self.order.push_back(key);
    }
}

/// The tomato timer dial on the Home screen: the design's own art, embedded
/// from `assets/art/dial.svg` (a copy of `design/illustrations/timer-dial/dial.svg`).
/// It is drawn as it is, not redrawn.
pub const DIAL_SVG: &[u8] = include_bytes!("../../assets/art/dial.svg");

/// Width of the dial SVG's viewBox in its own units. The viewBox is 280 × 260.
pub const DIAL_VIEW_W: f32 = 280.0;

/// Rasterises the dial into a `px[0] × px[1]` image. `px_per_unit` is the
/// scale of the SVG's units in physical pixels. The viewBox's top-left corner
/// lands on the image's top-left corner, and the image clips the rest of the art.
pub fn rasterise_dial(svg: &[u8], px: [u32; 2], px_per_unit: f32) -> ColorImage {
    try_rasterise_dial(svg, px, px_per_unit).unwrap_or_else(|err| {
        eprintln!("tamatisi: dial failed to rasterise: {err}");
        ColorImage::filled([px[0] as usize, px[1] as usize], Color32::TRANSPARENT)
    })
}

fn try_rasterise_dial(svg: &[u8], px: [u32; 2], px_per_unit: f32) -> Result<ColorImage, String> {
    let tree = resvg::usvg::Tree::from_data(svg, &resvg::usvg::Options::default())
        .map_err(|err| err.to_string())?;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(px[0], px[1])
        .ok_or_else(|| format!("cannot make a {} × {} pixmap", px[0], px[1]))?;
    // usvg maps the viewBox onto the tree, so the tree's origin is the viewBox's
    // top-left corner and a plain scale is enough.
    let transform = resvg::tiny_skia::Transform::from_scale(px_per_unit, px_per_unit);
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    Ok(ColorImage::from_rgba_premultiplied(
        [px[0] as usize, px[1] as usize],
        pixmap.data(),
    ))
}

/// The dial's texture for the last size it was drawn at. A new pixel size or
/// scale (the window moved to a screen with another scale) rasterises it again;
/// otherwise the same handle is reused.
#[derive(Default)]
pub struct DialTexture {
    cached: Option<(([u32; 2], u32), TextureHandle)>,
}

impl DialTexture {
    pub fn get(&mut self, ctx: &Context, px: [u32; 2], px_per_unit: f32) -> TextureHandle {
        let key = (px, px_per_unit.to_bits());
        if let Some((cached, handle)) = &self.cached {
            if *cached == key {
                return handle.clone();
            }
        }
        let image = rasterise_dial(DIAL_SVG, px, px_per_unit);
        let handle = ctx.load_texture("tamatisi-art-dial", image, TextureOptions::default());
        self.cached = Some((key, handle.clone()));
        handle
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BLACK: Color32 = Color32::BLACK;

    /// Pixel box `[x0, y0, x1, y1)` of the pixels close to `rgb` in an image.
    fn colour_box(img: &ColorImage, rgb: [u8; 3]) -> Option<[f32; 4]> {
        let [w, h] = img.size;
        let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
        for y in 0..h {
            for x in 0..w {
                let p = img.pixels[y * w + x];
                let close = p.a() == 255
                    && [p.r(), p.g(), p.b()]
                        .iter()
                        .zip(rgb)
                        .all(|(a, b)| a.abs_diff(b) <= 40);
                if close {
                    x0 = x0.min(x);
                    y0 = y0.min(y);
                    x1 = x1.max(x + 1);
                    y1 = y1.max(y + 1);
                }
            }
        }
        (x1 > x0).then_some([x0 as f32, y0 as f32, x1 as f32, y1 as f32])
    }

    #[test]
    fn dial_rasterises_at_1x_and_1_5x() {
        for scale in [1.0_f32, 1.5] {
            let px = [
                (174.0 * scale).round() as u32,
                (132.0 * scale).round() as u32,
            ];
            let img = try_rasterise_dial(DIAL_SVG, px, scale * 174.0 / DIAL_VIEW_W)
                .unwrap_or_else(|err| panic!("dial at {scale}x: {err}"));
            assert_eq!(img.size, [px[0] as usize, px[1] as usize]);
            assert!(
                img.pixels.iter().any(|p| p.a() == 255),
                "dial at {scale}x drew nothing"
            );
        }
    }

    #[test]
    fn dial_body_sits_where_screen_1_has_it() {
        // Screen 1's body is #CF492F at x 29.92–144.15 and y 35.99–125.66 in
        // the 174 × 132 dial box (measured from the design's Timer dial group).
        let body = [0xCF, 0x49, 0x2F];
        for scale in [1.0_f32, 1.5] {
            let px = [
                (174.0 * scale).round() as u32,
                (132.0 * scale).round() as u32,
            ];
            let img = rasterise_dial(DIAL_SVG, px, scale * 174.0 / DIAL_VIEW_W);
            let [x0, y0, x1, y1] = colour_box(&img, body).expect("no body pixels");
            let want = [29.92, 35.99, 144.15, 125.66].map(|v| v * scale);
            for (got, want, edge) in [
                (x0, want[0], "left"),
                (y0, want[1], "top"),
                (x1, want[2], "right"),
                (y1, want[3], "bottom"),
            ] {
                assert!(
                    (got - want).abs() <= 1.5,
                    "{scale}x body {edge} edge at {got}, want {want:.2}"
                );
            }
        }
    }

    #[test]
    fn dial_texture_is_reused_for_the_same_size() {
        let ctx = Context::default();
        let mut dial = DialTexture::default();
        let a = dial.get(&ctx, [174, 132], 0.6214);
        let b = dial.get(&ctx, [174, 132], 0.6214);
        assert_eq!(a.id(), b.id(), "same size should reuse the texture");
        let c = dial.get(&ctx, [261, 198], 0.9321);
        assert_ne!(a.id(), c.id(), "a new size should rasterise again");
    }

    #[test]
    fn every_icon_rasterises_at_16_and_48() {
        for icon in Icon::ALL {
            for px in [16, 48] {
                let img = try_rasterise(icon.svg(), px, BLACK)
                    .unwrap_or_else(|err| panic!("{icon:?} at {px} px: {err}"));
                assert_eq!(img.size, [px as usize, px as usize]);
                assert!(
                    img.pixels.iter().any(|p| p.a() > 0),
                    "{icon:?} at {px} px drew nothing"
                );
            }
        }
    }

    #[test]
    fn tint_replaces_current_color() {
        // Music uses only currentColor, so every opaque pixel must take the tint.
        let tint = Color32::from_rgb(10, 20, 30);
        let img = rasterise(Icon::Music.svg(), 48, tint);
        let opaque: Vec<Color32> = img
            .pixels
            .iter()
            .copied()
            .filter(|p| p.a() == 255)
            .collect();
        assert!(!opaque.is_empty(), "no opaque ink pixels");
        assert!(
            opaque.iter().all(|p| *p == tint),
            "an ink pixel kept a colour other than the tint"
        );
    }

    #[test]
    fn accent_red_stays_red() {
        // Tomato has accent #C7462D (kept) and currentColor (tinted).
        let tint = Color32::from_rgb(10, 20, 30);
        let img = rasterise(Icon::Tomato.svg(), 48, tint);
        let accent = Color32::from_rgb(0xC7, 0x46, 0x2D);
        let opaque: Vec<Color32> = img
            .pixels
            .iter()
            .copied()
            .filter(|p| p.a() == 255)
            .collect();
        assert!(opaque.contains(&accent), "accent red not preserved");
        assert!(opaque.contains(&tint), "currentColor not tinted");
    }

    #[test]
    fn cache_evicts_lru_beyond_128() {
        let ctx = Context::default();
        let key = |px: u32| (Icon::Calendar, px, BLACK);
        let mut cache = TextureCache::new(CACHE_CAPACITY);
        for px in 1..=128 {
            let _ = cache.get(&ctx, Icon::Calendar, px, BLACK);
        }
        assert_eq!(cache.map.len(), 128);
        // Touch px 1 so px 2 becomes the least recently used entry.
        let _ = cache.get(&ctx, Icon::Calendar, 1, BLACK);
        let _ = cache.get(&ctx, Icon::Calendar, 129, BLACK);
        assert_eq!(cache.map.len(), 128);
        assert!(
            !cache.map.contains_key(&key(2)),
            "LRU entry should be evicted"
        );
        assert!(
            cache.map.contains_key(&key(1)),
            "recently used entry was evicted"
        );
        assert!(cache.map.contains_key(&key(3)));
        assert!(cache.map.contains_key(&key(129)));
    }
}
