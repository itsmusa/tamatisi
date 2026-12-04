//! Wallpaper decoding and placement, blur, and the textured mesh the glass
//! draws the backdrop with.

use super::wallpaper::Fit;
use super::*;

// ---------- layout (pure) ----------

/// Where the wallpaper sits on the canvas, in texels: width, height, x, y.
/// `None` when no image is drawn (`Solid`) or the image tiles.
pub fn placement(fit: Fit, src: (u32, u32), canvas: (u32, u32)) -> Option<(u32, u32, i64, i64)> {
    let (sw, sh) = (src.0.max(1) as f32, src.1.max(1) as f32);
    let (cw, ch) = (canvas.0.max(1) as f32, canvas.1.max(1) as f32);
    let (pw, ph) = match fit {
        Fit::Stretched => (cw, ch),
        Fit::Zoom | Fit::Spanned => {
            let s = (cw / sw).max(ch / sh);
            (sw * s, sh * s)
        }
        Fit::Scaled => {
            let s = (cw / sw).min(ch / sh);
            (sw * s, sh * s)
        }
        // Native size: one image pixel is one physical px, one texel is DOWNSCALE px.
        Fit::Centered => (sw / DOWNSCALE, sh / DOWNSCALE),
        Fit::Wallpaper | Fit::Solid => return None,
    };
    let (pw, ph) = (pw.round().max(1.0), ph.round().max(1.0));
    let x = ((cw - pw) / 2.0).round() as i64;
    let y = ((ch - ph) / 2.0).round() as i64;
    Some((pw as u32, ph as u32, x, y))
}

/// The canvas the backdrop is laid out on, in logical px. A spanned wallpaper
/// covers every monitor; otherwise it is the monitor the window sits on most.
pub fn canvas_for(monitors: &[Rect], window: Rect, spanned: bool) -> Option<Rect> {
    let first = *monitors.first()?;
    if spanned {
        return Some(monitors.iter().skip(1).fold(first, |all, m| all.union(*m)));
    }
    let overlap = |m: &Rect| {
        let shared = m.intersect(window);
        shared.width().max(0.0) * shared.height().max(0.0)
    };
    let mut best = first;
    let mut best_area = overlap(&first);
    for monitor in monitors.iter().skip(1) {
        let area = overlap(monitor);
        if area > best_area {
            best = *monitor;
            best_area = area;
        }
    }
    if best_area > 0.0 {
        return Some(best);
    }
    // Off every monitor: use the monitor that holds the window's centre, if any.
    let centre = window.center();
    Some(
        monitors
            .iter()
            .find(|m| m.contains(centre))
            .copied()
            .unwrap_or(first),
    )
}

/// Sigma in texels for a design blur radius at `scale`.
pub fn sigma_texels(radius: f32, scale: f32) -> f32 {
    radius / 2.0 * scale / DOWNSCALE
}

/// A normalised Gaussian kernel of radius 3 sigma.
fn gaussian_kernel(sigma: f32) -> Vec<f32> {
    let r = (3.0 * sigma).ceil() as isize;
    let mut kernel: Vec<f32> = (-r..=r)
        .map(|i| (-((i * i) as f32) / (2.0 * sigma * sigma)).exp())
        .collect();
    let sum: f32 = kernel.iter().sum();
    for weight in &mut kernel {
        *weight /= sum;
    }
    kernel
}

/// One separable pass over RGBA pixels, clamping at the edges.
fn blur_pass(input: &[f32], w: usize, h: usize, horizontal: bool, kernel: &[f32]) -> Vec<f32> {
    let r = (kernel.len() / 2) as isize;
    let mut out = vec![0.0; input.len()];
    for y in 0..h {
        for x in 0..w {
            let mut acc = [0.0f32; 4];
            for (k, weight) in kernel.iter().enumerate() {
                let offset = k as isize - r;
                let (sx, sy) = if horizontal {
                    ((x as isize + offset).clamp(0, w as isize - 1) as usize, y)
                } else {
                    (x, (y as isize + offset).clamp(0, h as isize - 1) as usize)
                };
                let i = (sy * w + sx) * 4;
                for (c, sum) in acc.iter_mut().enumerate() {
                    *sum += weight * input[i + c];
                }
            }
            let o = (y * w + x) * 4;
            out[o..o + 4].copy_from_slice(&acc);
        }
    }
    out
}

/// A separable Gaussian blur. Same input, same output: no randomness.
pub fn blur(src: &RgbaImage, sigma: f32) -> RgbaImage {
    if sigma.is_nan() || sigma < MIN_SIGMA {
        return src.clone();
    }
    let kernel = gaussian_kernel(sigma);
    let (w, h) = (src.width() as usize, src.height() as usize);
    let input: Vec<f32> = src.as_raw().iter().map(|&v| f32::from(v)).collect();
    let rows = blur_pass(&input, w, h, true, &kernel);
    let cols = blur_pass(&rows, w, h, false, &kernel);
    let bytes: Vec<u8> = cols
        .iter()
        .map(|v| v.round().clamp(0.0, 255.0) as u8)
        .collect();
    RgbaImage::from_raw(src.width(), src.height(), bytes).unwrap_or_else(|| src.clone())
}

/// Source-over blend of `img` onto an opaque canvas at (`x0`, `y0`).
fn blit(canvas: &mut RgbaImage, img: &RgbaImage, x0: i64, y0: i64) {
    let (cw, ch) = (i64::from(canvas.width()), i64::from(canvas.height()));
    for (x, y, pixel) in img.enumerate_pixels() {
        let (cx, cy) = (x0 + i64::from(x), y0 + i64::from(y));
        if cx < 0 || cy < 0 || cx >= cw || cy >= ch {
            continue;
        }
        let alpha = f32::from(pixel[3]) / 255.0;
        let dst = canvas.get_pixel_mut(cx as u32, cy as u32);
        for c in 0..3 {
            let mixed = f32::from(pixel[c]) * alpha + f32::from(dst[c]) * (1.0 - alpha);
            dst[c] = mixed.round().clamp(0.0, 255.0) as u8;
        }
        dst[3] = 255;
    }
}

/// The wallpaper laid out on a `w` × `h` canvas over the primary colour.
pub fn compose(src: Option<&RgbaImage>, primary: [u8; 3], fit: Fit, w: u32, h: u32) -> RgbaImage {
    let mut canvas = RgbaImage::from_pixel(w, h, Rgba([primary[0], primary[1], primary[2], 255]));
    let Some(src) = src else {
        return canvas;
    };
    if fit == Fit::Wallpaper {
        let tile_w = ((src.width() as f32 / DOWNSCALE).round().max(1.0)) as u32;
        let tile_h = ((src.height() as f32 / DOWNSCALE).round().max(1.0)) as u32;
        let tile = imageops::resize(src, tile_w, tile_h, FilterType::Triangle);
        for ty in (0..h).step_by(tile_h as usize) {
            for tx in (0..w).step_by(tile_w as usize) {
                blit(&mut canvas, &tile, i64::from(tx), i64::from(ty));
            }
        }
        return canvas;
    }
    if let Some((pw, ph, x, y)) = placement(fit, src.dimensions(), (w, h)) {
        let img = imageops::resize(src, pw, ph, FilterType::Triangle);
        blit(&mut canvas, &img, x, y);
    }
    canvas
}

// ---------- outlines and mesh (pure) ----------

/// A closed outline of a rectangle with corners of `radius`, clockwise on
/// screen. Convex, so a fan from its centre covers it.
pub fn rounded_ring(rect: Rect, radius: f32) -> Vec<Pos2> {
    let r = radius.clamp(0.0, rect.width().min(rect.height()) / 2.0);
    let corners = [
        (rect.max.x - r, rect.min.y + r, -90.0_f32),
        (rect.max.x - r, rect.max.y - r, 0.0),
        (rect.min.x + r, rect.max.y - r, 90.0),
        (rect.min.x + r, rect.min.y + r, 180.0),
    ];
    let mut ring = Vec::with_capacity(4 * (CORNER_STEPS + 1));
    for (cx, cy, start) in corners {
        for step in 0..=CORNER_STEPS {
            let angle = (start + 90.0 * step as f32 / CORNER_STEPS as f32).to_radians();
            ring.push(Pos2::new(cx + r * angle.cos(), cy + r * angle.sin()));
        }
    }
    ring
}

/// The part of a wallpaper layer that a surface shows: maps a point of the
/// surface (window-local, logical px) to a texture coordinate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mapping {
    texture: TextureId,
    canvas: Rect,
    /// Where the window's top left sits on screen, logical px.
    origin: Pos2,
}

impl Mapping {
    pub fn new(texture: TextureId, canvas: Rect, origin: Pos2) -> Self {
        Self {
            texture,
            canvas,
            origin,
        }
    }

    /// Texture coordinate (0..1) of a window-local point.
    pub fn uv(&self, local: Pos2) -> Pos2 {
        let screen = self.origin + local.to_vec2();
        Pos2::new(
            (screen.x - self.canvas.min.x) / self.canvas.width(),
            (screen.y - self.canvas.min.y) / self.canvas.height(),
        )
    }
}

/// The backdrop crop inside a convex outline, as a textured mesh.
pub fn textured(ring: &[Pos2], map: &Mapping) -> Shape {
    let mut mesh = Mesh::with_texture(map.texture);
    if ring.len() < 3 {
        return Shape::mesh(mesh);
    }
    let centre = ring.iter().fold(Vec2::ZERO, |sum, p| sum + p.to_vec2()) / ring.len() as f32;
    let centre = centre.to_pos2();
    mesh.vertices.push(vertex(centre, map));
    mesh.vertices.extend(ring.iter().map(|p| vertex(*p, map)));
    let n = ring.len() as u32;
    for i in 0..n {
        mesh.indices.extend_from_slice(&[0, i + 1, (i + 1) % n + 1]);
    }
    Shape::mesh(mesh)
}

fn vertex(pos: Pos2, map: &Mapping) -> Vertex {
    Vertex {
        pos,
        uv: map.uv(pos),
        color: Color32::WHITE,
    }
}

pub(super) fn load_image(path: &Path) -> Result<RgbaImage, String> {
    image::ImageReader::open(path)
        .map_err(|err| err.to_string())?
        .with_guessed_format()
        .map_err(|err| err.to_string())?
        .decode()
        .map(|img| img.into_rgba8())
        .map_err(|err| err.to_string())
}
