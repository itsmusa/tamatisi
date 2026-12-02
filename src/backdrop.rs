//! Backdrop for the glass (G1): what is behind the window, blurred.
//!
//! Two sources, the same drawing path. The first is a screen capture (part B):
//! the Screenshot portal gives the whole desktop, the window's own rect is kept
//! from the previous capture, and the rest is blurred. It is the default when
//! the portal answers; `TAMATISI_BACKDROP=wallpaper` turns it off. The second is
//! the wallpaper (part A), used until the first capture and whenever the portal
//! is missing, refused or failing.
//!
//! The portal may ask the user to allow the capture; refusing keeps the
//! wallpaper. The portal's picture is read and deleted at once, and only a
//! blurred copy of the desktop reaches the glass: nothing is kept or sent.
//!
//! Real frosted glass needs the pixels behind the window. On GNOME the app
//! cannot read them back from the compositor (no X root capture, and the
//! Shell screenshot API refuses it; see G1 in
//! `docs/plans/redesign/epic-F-foundations.md`), so the app builds the backdrop
//! itself from the desktop wallpaper: it reads the
//! wallpaper setting, decodes the image, lays it out on the monitor the window
//! is on, blurs it at a quarter of the screen resolution and keeps the result
//! as a texture. The glass surfaces in [`glass`](crate::glass) draw the crop of
//! that texture under the window's current place, then the design's translucent
//! fills on top.
//!
//! Slow work stays off the UI thread. One worker thread reads the settings
//! (`gsettings` and friends, each with a short timeout), decodes the image and
//! renders the blurred layers. The UI thread only uploads finished textures and
//! sends the window's place when it moves. `engine.rs` is not involved.

use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use eframe::egui::{
    self,
    epaint::{Mesh, Vertex},
    Color32, ColorImage, Pos2, Rect, Shape, TextureHandle, TextureId, TextureOptions, Vec2,
};
use image::{
    imageops::{self, FilterType},
    Rgba, RgbaImage,
};

use zbus::blocking::{Connection, MessageIterator};
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};

use crate::x11;

// ---------- design values ----------
//
// The blur radii are the background blurs of the FigCraft glass: 40 px for the
// window (edit 14) and 12 px for the pill (edit 11). A Gaussian with sigma half
// the radius matches the usual design-tool convention. They are not tokens yet.

/// Background blur of the window glass, design px.
pub const WINDOW_BLUR_RADIUS: f32 = 40.0;
/// Background blur of the pill glass, design px.
pub const PILL_BLUR_RADIUS: f32 = 12.0;
/// Layers are blurred at this fraction of the screen size (one texel is this
/// many physical px). The GPU upscales the result, which is smooth at this blur.
pub const DOWNSCALE: f32 = 4.0;

/// How long one `gsettings` or `xfconf-query` call may run.
const COMMAND_TIMEOUT: Duration = Duration::from_millis(1500);
/// How long the worker keeps a monitor layout before reading it again.
const MONITOR_TTL: Duration = Duration::from_secs(2);
/// Sigmas below this leave the image unchanged.
const MIN_SIGMA: f32 = 0.3;
/// Segments per corner of a rounded outline.
const CORNER_STEPS: usize = 8;

// ---------- screen capture timing ----------

/// Settle time after the window stops moving, before a capture is asked for.
const SETTLE: Duration = Duration::from_millis(500);
/// While the window is on screen, at most one capture this often.
const REFRESH: Duration = Duration::from_secs(5);
/// The window counts as on screen if the glass was painted this recently.
const ALIVE_TTL: Duration = Duration::from_secs(3);
/// How often the UI tells the worker that the glass is being painted.
const ALIVE_EVERY: Duration = Duration::from_secs(1);
/// The window waits this long for its first capture, then shows anyway.
const HOLD_LIMIT: Duration = Duration::from_secs(3);
/// A capture the portal has not answered by then is given up on.
const CAPTURE_TIMEOUT: Duration = Duration::from_secs(15);
/// After a failed capture, the next one waits this long.
const RETRY_AFTER: Duration = Duration::from_secs(60);

const PORTAL_DEST: &str = "org.freedesktop.portal.Desktop";
const PORTAL_PATH: &str = "/org/freedesktop/portal/desktop";
const PORTAL_SHOT: &str = "org.freedesktop.portal.Screenshot";
const PORTAL_REQUEST: &str = "org.freedesktop.portal.Request";

// ---------- settings ----------

/// Which backdrop the glass uses. Read once from `TAMATISI_GLASS`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pref {
    /// Backdrop when it is available, else Frost, or Solid without a compositor.
    Auto,
    /// Backdrop when it is available, else Frost.
    Backdrop,
    /// Frost whatever the desktop offers.
    Frost,
    /// Solid whatever the desktop offers.
    Solid,
}

impl Pref {
    /// `TAMATISI_GLASS` value. Unknown or missing values mean `Auto`.
    pub fn from_env(value: Option<&str>) -> Self {
        match value.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
            Some("backdrop" | "blur") => Self::Backdrop,
            Some("frost") => Self::Frost,
            Some("solid") => Self::Solid,
            _ => Self::Auto,
        }
    }
}

/// How the wallpaper image is placed on a monitor. Names follow GNOME's
/// `picture-options`; the other desktops map onto them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fit {
    /// Cover the monitor and crop the overflow.
    Zoom,
    /// Fit inside the monitor and leave bars in the primary colour.
    Scaled,
    /// Native size, centred.
    Centered,
    /// Ignore the aspect ratio.
    Stretched,
    /// Tile at native size.
    Wallpaper,
    /// Cover the whole desktop (all monitors) and crop the overflow.
    Spanned,
    /// No image: the primary colour only.
    Solid,
}

/// The desktop's wallpaper: an image (if any), its placement and the
/// background colour that shows around it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wallpaper {
    pub path: Option<PathBuf>,
    pub fit: Fit,
    pub primary: [u8; 3],
}

/// The desktop families the wallpaper can be read from, in lookup order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    Gnome,
    Cinnamon,
    Mate,
    Kde,
    Xfce,
    Feh,
    Nitrogen,
}

/// The lookup order: the family named by `XDG_CURRENT_DESKTOP` first, then the
/// others in a fixed order.
pub fn order(desktop_hint: &str) -> Vec<Family> {
    let hint = desktop_hint.to_ascii_lowercase();
    let first = if ["gnome", "unity", "budgie", "pantheon"]
        .iter()
        .any(|name| hint.contains(name))
    {
        Some(Family::Gnome)
    } else if hint.contains("cinnamon") {
        Some(Family::Cinnamon)
    } else if hint.contains("mate") {
        Some(Family::Mate)
    } else if hint.contains("kde") {
        Some(Family::Kde)
    } else if hint.contains("xfce") {
        Some(Family::Xfce)
    } else {
        None
    };
    let mut all = vec![
        Family::Gnome,
        Family::Cinnamon,
        Family::Mate,
        Family::Kde,
        Family::Xfce,
        Family::Feh,
        Family::Nitrogen,
    ];
    if let Some(family) = first {
        all.retain(|f| *f != family);
        all.insert(0, family);
    }
    all
}

// ---------- parsing (pure) ----------

/// Runs a program and returns its trimmed stdout, or `None` on failure or
/// after the timeout. Used through [`Run`] so tests can supply answers.
pub type Run<'a> = &'a dyn Fn(&str, &[&str]) -> Option<String>;

/// Strips the quotes `gsettings get` puts around a string. `None` when empty.
pub fn unquote(output: &str) -> Option<String> {
    let s = output.trim();
    let inner = s
        .strip_prefix('\'')
        .and_then(|s| s.strip_suffix('\''))
        .or_else(|| s.strip_prefix('"').and_then(|s| s.strip_suffix('"')))
        .unwrap_or(s);
    (!inner.is_empty()).then(|| inner.to_string())
}

/// A `file://` URI or an absolute path, as a local path.
pub fn file_path(value: &str) -> Option<PathBuf> {
    let s = value.trim();
    if let Some(rest) = s.strip_prefix("file://") {
        return Some(PathBuf::from(percent_decode(rest)));
    }
    s.starts_with('/').then(|| PathBuf::from(s))
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let escaped = (bytes[i] == b'%' && i + 2 < bytes.len())
            .then(|| std::str::from_utf8(&bytes[i + 1..i + 3]).ok())
            .flatten()
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        match escaped {
            Some(byte) => {
                out.push(byte);
                i += 3;
            }
            None => {
                out.push(bytes[i]);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// GNOME, Cinnamon and MATE option names.
pub fn fit_from_name(name: &str) -> Fit {
    match name.trim() {
        "scaled" => Fit::Scaled,
        "centered" => Fit::Centered,
        "stretched" => Fit::Stretched,
        "wallpaper" => Fit::Wallpaper,
        "spanned" => Fit::Spanned,
        "none" => Fit::Solid,
        _ => Fit::Zoom,
    }
}

/// A colour as the settings store it: `#RRGGBB` (MATE) or `#RRRRGGGGBBBB`
/// (GNOME, 16 bits a channel; the high byte is kept).
pub fn colour(value: &str) -> Option<[u8; 3]> {
    let text = unquote(value)?;
    let hex = text.strip_prefix('#')?;
    if !hex.is_ascii() {
        return None;
    }
    let channel = |at: usize| u8::from_str_radix(hex.get(at..at + 2)?, 16).ok();
    match hex.len() {
        6 => Some([channel(0)?, channel(2)?, channel(4)?]),
        12 => Some([channel(0)?, channel(4)?, channel(8)?]),
        _ => None,
    }
}

/// `org.kde.image` FillMode values (Qt's Image fill modes).
pub fn kde_fit(mode: u8) -> Fit {
    match mode {
        0 => Fit::Stretched,
        1 => Fit::Scaled,
        2 => Fit::Zoom,
        3 => Fit::Wallpaper,
        6 => Fit::Centered,
        _ => Fit::Zoom,
    }
}

/// The wallpaper of the first Plasma desktop that names one, from
/// `plasma-org.kde.plasma.desktop-appletsrc`.
pub fn kde_wallpaper(text: &str) -> Option<(PathBuf, Fit)> {
    let mut in_image = false;
    let mut image: Option<PathBuf> = None;
    let mut mode: Option<u8> = None;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            // A new section. Stop when a section with an image is complete.
            if let Some(path) = image.take() {
                return Some((path, kde_fit(mode.unwrap_or(2))));
            }
            in_image = line.ends_with("[Wallpaper][org.kde.image][General]");
            mode = None;
            continue;
        }
        if !in_image {
            continue;
        }
        if let Some(value) = line.strip_prefix("Image=") {
            image = file_path(value);
        } else if let Some(value) = line.strip_prefix("FillMode=") {
            mode = value.trim().parse().ok();
        }
    }
    image.map(|path| (path, kde_fit(mode.unwrap_or(2))))
}

/// Xfce `image-style` codes.
pub fn xfce_fit(code: &str) -> Fit {
    match code.trim() {
        "0" => Fit::Solid,
        "1" => Fit::Centered,
        "2" => Fit::Wallpaper,
        "3" => Fit::Stretched,
        "4" => Fit::Scaled,
        _ => Fit::Zoom,
    }
}

/// The image in a `~/.fehbg` script, with its option as the fit.
pub fn fehbg(text: &str) -> Option<(PathBuf, Fit)> {
    let fit = if text.contains("--bg-center") {
        Fit::Centered
    } else if text.contains("--bg-tile") {
        Fit::Wallpaper
    } else if text.contains("--bg-max") || text.contains("--bg-scale") {
        Fit::Scaled
    } else {
        Fit::Zoom
    };
    let quoted = text.split('\'').skip(1).step_by(2).last();
    let path = quoted.or_else(|| text.split_whitespace().rev().find(|t| t.starts_with('/')))?;
    Some((file_path(path)?, fit))
}

/// The `file=` line of the nitrogen saved-background file.
pub fn nitrogen(text: &str) -> Option<(PathBuf, Fit)> {
    let value = text
        .lines()
        .find_map(|line| line.trim().strip_prefix("file="))?;
    Some((file_path(value)?, Fit::Zoom))
}

// ---------- discovery ----------

/// Reads the wallpaper from the first family that names one. `dark` picks
/// GNOME's dark-scheme image when the interface is in dark mode.
pub fn discover(desktop_hint: &str, run: Run, config: &Path, home: &Path) -> Option<Wallpaper> {
    let dark = run(
        "gsettings",
        &["get", "org.gnome.desktop.interface", "color-scheme"],
    )
    .is_some_and(|value| value.contains("prefer-dark"));
    order(desktop_hint)
        .into_iter()
        .find_map(|family| match family {
            Family::Gnome => gsettings_family(
                run,
                "org.gnome.desktop.background",
                dark.then_some("picture-uri-dark"),
                "picture-uri",
                "picture-options",
                "primary-color",
            ),
            Family::Cinnamon => gsettings_family(
                run,
                "org.cinnamon.desktop.background",
                None,
                "picture-uri",
                "picture-options",
                "primary-color",
            ),
            Family::Mate => gsettings_family(
                run,
                "org.mate.background",
                None,
                "picture-filename",
                "picture-options",
                "primary-color",
            ),
            Family::Kde => {
                let text =
                    fs::read_to_string(config.join("plasma-org.kde.plasma.desktop-appletsrc"))
                        .ok()?;
                kde_wallpaper(&text).map(|(path, fit)| Wallpaper {
                    path: Some(path),
                    fit,
                    primary: [0, 0, 0],
                })
            }
            Family::Xfce => {
                let base = "/backdrop/screen0/monitor0/workspace0";
                let path = run(
                    "xfconf-query",
                    &["-c", "xfce4-desktop", "-p", &format!("{base}/last-image")],
                )?;
                let style = run(
                    "xfconf-query",
                    &["-c", "xfce4-desktop", "-p", &format!("{base}/image-style")],
                );
                Some(Wallpaper {
                    path: file_path(&path),
                    fit: style.map_or(Fit::Zoom, |code| xfce_fit(&code)),
                    primary: [0, 0, 0],
                })
            }
            Family::Feh => {
                let text = fs::read_to_string(home.join(".fehbg")).ok()?;
                fehbg(&text).map(|(path, fit)| Wallpaper {
                    path: Some(path),
                    fit,
                    primary: [0, 0, 0],
                })
            }
            Family::Nitrogen => {
                let text = fs::read_to_string(config.join("nitrogen/bg-saved.cfg")).ok()?;
                nitrogen(&text).map(|(path, fit)| Wallpaper {
                    path: Some(path),
                    fit,
                    primary: [0, 0, 0],
                })
            }
        })
}

/// GNOME, Cinnamon and MATE keep the same keys under different schemas.
fn gsettings_family(
    run: Run,
    schema: &str,
    dark_uri_key: Option<&str>,
    uri_key: &str,
    fit_key: &str,
    colour_key: &str,
) -> Option<Wallpaper> {
    let get = |key: &str| run("gsettings", &["get", schema, key]);
    let uri = get(uri_key)?;
    let dark_uri = dark_uri_key.and_then(get).and_then(|v| unquote(&v));
    let path = dark_uri
        .or_else(|| unquote(&uri))
        .and_then(|value| file_path(&value));
    let fit = get(fit_key)
        .and_then(|v| unquote(&v))
        .map_or(Fit::Zoom, |name| fit_from_name(&name));
    let primary = get(colour_key)
        .and_then(|v| colour(&v))
        .unwrap_or([0, 0, 0]);
    Some(Wallpaper {
        path: if fit == Fit::Solid { None } else { path },
        fit,
        primary,
    })
}

/// Runs a program with a timeout. Its trimmed stdout, or `None`.
///
/// `gsettings` reads the user's dconf database from `XDG_CONFIG_HOME`. The app
/// may have that variable pointed elsewhere (its own settings folder), so the
/// child gets the desktop's `~/.config` instead.
pub fn run_command(program: &str, args: &[&str]) -> Option<String> {
    let mut command = Command::new(program);
    command.args(args);
    if let Some(home) = dirs::home_dir() {
        command.env("XDG_CONFIG_HOME", home.join(".config"));
    }
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let deadline = Instant::now() + COMMAND_TIMEOUT;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                if !status.success() {
                    return None;
                }
                let mut out = String::new();
                child.stdout.take()?.read_to_string(&mut out).ok()?;
                return Some(out.trim().to_string());
            }
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return None;
                }
                thread::sleep(Duration::from_millis(10));
            }
            Err(_) => return None,
        }
    }
}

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

// ---------- screen capture (pure) ----------
//
// The capture shows what is behind the window: the Screenshot portal gives the
// whole desktop, the window's own rectangle is kept from the previous capture
// (see `splice`), and the rest is blurred like the wallpaper. Everything below
// is decided without I/O, so it is tested directly.

/// Where the backdrop comes from. `TAMATISI_BACKDROP` picks it; capture is the
/// default.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CapturePref {
    /// The screen capture once it works; the wallpaper until then and on failure.
    Capture,
    /// The blurred wallpaper only. The portal is never asked.
    Wallpaper,
}

impl CapturePref {
    /// `TAMATISI_BACKDROP` value. Unknown or missing values mean `Capture`.
    pub fn from_env(value: Option<&str>) -> Self {
        match value.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
            Some("wallpaper") => Self::Wallpaper,
            _ => Self::Capture,
        }
    }
}

/// Which layers the glass shows this moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Basis {
    Capture,
    Wallpaper,
}

/// The capture is shown only when it is wanted and the last one worked.
pub fn basis(pref: CapturePref, live: bool) -> Basis {
    match (pref, live) {
        (CapturePref::Capture, true) => Basis::Capture,
        _ => Basis::Wallpaper,
    }
}

/// Why a capture produced no image.
#[derive(Debug, PartialEq, Eq)]
pub enum CaptureError {
    /// The user refused the request. Capture is not asked again this session.
    Refused,
    /// Anything else: no portal, a portal error, a bad file. Tried again later.
    Failed(String),
}

/// The local file a portal reply names. The portal answers `0` with a `uri`
/// when it worked, `1` when the user refused and `2` on other errors.
pub fn reply_path(code: u32, uri: Option<&str>) -> Result<PathBuf, CaptureError> {
    match (code, uri.and_then(file_path)) {
        (0, Some(path)) => Ok(path),
        (1, _) => Err(CaptureError::Refused),
        (0, None) => Err(CaptureError::Failed("reply without a picture".to_string())),
        (other, _) => Err(CaptureError::Failed(format!("portal answered {other}"))),
    }
}

/// The object path of the Request a call gets: the caller's unique bus name
/// with its `:` dropped and its `.` made `_`, then the handle token.
pub fn request_path(unique_name: &str, token: &str) -> String {
    let sender = unique_name.trim_start_matches(':').replace('.', "_");
    format!("{PORTAL_PATH}/request/{sender}/{token}")
}

/// The whole desktop: every monitor's rect, joined.
pub fn desktop_rect(monitors: &[Rect]) -> Option<Rect> {
    let first = *monitors.first()?;
    Some(monitors.iter().skip(1).fold(first, |all, m| all.union(*m)))
}

/// `rect` joined with `acc` (or alone, when nothing is accumulated yet).
pub fn union_rect(acc: Option<Rect>, rect: Rect) -> Rect {
    acc.map_or(rect, |acc| acc.union(rect))
}

/// A window rect (logical px) as the texels it covers in a canvas that starts at
/// `canvas.min` (logical px) and is drawn at `scale`.
pub fn hole_in_texels(hole: Rect, canvas: Rect, scale: f32) -> Rect {
    let k = scale / DOWNSCALE;
    let min = (hole.min - canvas.min) * k;
    Rect::from_min_size(min.to_pos2(), hole.size() * k)
}

/// `fresh` everywhere except inside `holes`, where `old` is kept. The holes are
/// grown by a texel so their edge does not leave a seam of the window's pixels.
pub fn splice(old: &RgbaImage, fresh: &RgbaImage, holes: &[Rect]) -> RgbaImage {
    let mut out = fresh.clone();
    for (x, y, pixel) in out.enumerate_pixels_mut() {
        let centre = Pos2::new(x as f32 + 0.5, y as f32 + 0.5);
        if holes.iter().any(|hole| hole.expand(1.0).contains(centre)) {
            *pixel = *old.get_pixel(x, y);
        }
    }
    out
}

/// What the capture worker should do next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Due {
    Now,
    At(Instant),
    Never,
}

/// The capture clock. The worker keeps one and asks it when to capture; every
/// method takes `now`, so the rules are tested with made-up instants.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Timing {
    /// False when capture is not wanted, or was refused.
    pub enabled: bool,
    /// When the window last changed place.
    pub moved: Option<Instant>,
    /// When the last capture was asked for.
    pub captured: Option<Instant>,
    /// When the glass was last painted: the window is on screen.
    pub painted: Option<Instant>,
    /// A capture is waiting for the portal since this time.
    pub asked: Option<Instant>,
    /// No capture before this time (after a failure).
    pub retry_at: Option<Instant>,
}

impl Timing {
    /// The window is on screen: the glass was painted within `ALIVE_TTL`.
    pub fn visible(&self, now: Instant) -> bool {
        self.painted
            .is_some_and(|at| now.saturating_duration_since(at) < ALIVE_TTL)
    }

    /// When to capture next. Startup captures at once. After that: once the
    /// window has settled after a move (debounced), and every `REFRESH` while it
    /// is on screen. Never while a capture is still waiting, and never while the
    /// window is hidden.
    pub fn due(&self, now: Instant) -> Due {
        if !self.enabled || self.asked.is_some() {
            return Due::Never;
        }
        if let Some(at) = self.retry_at.filter(|at| now < *at) {
            return Due::At(at);
        }
        let Some(last) = self.captured else {
            return Due::Now;
        };
        let at = match self.moved.filter(|moved| *moved > last) {
            Some(moved) => moved + SETTLE,
            None if self.visible(now) => last + REFRESH,
            None => return Due::Never,
        };
        if now >= at {
            Due::Now
        } else {
            Due::At(at)
        }
    }

    /// Gives up on a capture that has waited for `CAPTURE_TIMEOUT`. True when it
    /// did, and then the next try waits `RETRY_AFTER`.
    pub fn expire(&mut self, now: Instant) -> bool {
        match self.asked {
            Some(at) if now.saturating_duration_since(at) >= CAPTURE_TIMEOUT => {
                self.asked = None;
                self.retry_at = Some(now + RETRY_AFTER);
                true
            }
            _ => false,
        }
    }
}

// ---------- screen capture (portal) ----------

/// Asks the Screenshot portal for the desktop and reads the picture. Runs on its
/// own thread, because the portal may wait for the user. The file the portal
/// writes is read and deleted here, at once.
fn take_screenshot() -> Result<RgbaImage, CaptureError> {
    static TOKEN: AtomicU64 = AtomicU64::new(0);
    let failed = |err: zbus::Error| CaptureError::Failed(err.to_string());

    let conn = Connection::session().map_err(failed)?;
    let unique = conn
        .unique_name()
        .map(|name| name.to_string())
        .unwrap_or_default();
    let token = format!("tamatisi{}", TOKEN.fetch_add(1, Ordering::Relaxed));
    let expected = request_path(&unique, &token);
    // Listen before asking, so a fast answer is not missed.
    let rule =
        format!("type='signal',interface='{PORTAL_REQUEST}',member='Response',path='{expected}'");
    let mut replies =
        MessageIterator::for_match_rule(rule.as_str(), &conn, Some(4)).map_err(failed)?;

    let options = HashMap::from([
        ("handle_token", Value::from(token.as_str())),
        ("interactive", Value::from(false)),
        ("modal", Value::from(false)),
    ]);
    // The parent window is empty: the portal then judges the caller alone.
    let answer = conn
        .call_method(
            Some(PORTAL_DEST),
            PORTAL_PATH,
            Some(PORTAL_SHOT),
            "Screenshot",
            &("", options),
        )
        .map_err(failed)?;
    let handle: OwnedObjectPath = answer.body().deserialize().map_err(failed)?;
    if handle.as_str() != expected {
        return Err(CaptureError::Failed("unexpected request path".to_string()));
    }

    let message = replies
        .next()
        .ok_or_else(|| CaptureError::Failed("no reply".to_string()))?
        .map_err(failed)?;
    let (code, results): (u32, HashMap<String, OwnedValue>) =
        message.body().deserialize().map_err(failed)?;
    let uri = results
        .get("uri")
        .and_then(|value| value.downcast_ref::<&str>().ok());
    let path = reply_path(code, uri)?;
    read_and_delete(&path)
}

/// Decodes the portal's picture, then deletes the file. The file goes even when
/// it does not decode: a screenshot is never kept on disk.
fn read_and_delete(path: &Path) -> Result<RgbaImage, CaptureError> {
    let decoded = load_image(path);
    if let Err(err) = fs::remove_file(path) {
        eprintln!("backdrop: could not delete the screenshot file: {err}");
    }
    decoded.map_err(|err| CaptureError::Failed(format!("cannot decode the picture: {err}")))
}

// ---------- worker ----------

/// The blurred layers for one canvas.
struct Layers {
    window: ColorImage,
    pill: ColorImage,
}

/// Render the layers for a canvas at `scale`.
fn render(base: &RgbaImage, scale: f32) -> Layers {
    Layers {
        window: to_colour_image(&blur(base, sigma_texels(WINDOW_BLUR_RADIUS, scale))),
        pill: to_colour_image(&blur(base, sigma_texels(PILL_BLUR_RADIUS, scale))),
    }
}

fn to_colour_image(img: &RgbaImage) -> ColorImage {
    ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw())
}

/// The base texel size of a canvas: logical size times scale, over DOWNSCALE.
fn texel_size(canvas: Rect, scale: f32) -> (u32, u32) {
    let w = (canvas.width() * scale / DOWNSCALE).round().max(1.0) as u32;
    let h = (canvas.height() * scale / DOWNSCALE).round().max(1.0) as u32;
    (w, h)
}

/// A request from the UI thread, or the answer of a capture thread.
enum Job {
    /// The window's outer rect (logical px) and the scale it is shown at.
    Place { window: Rect, scale: f32 },
    /// The glass was painted: the window is on screen.
    Alive,
    /// A capture finished. `generation` tells the current capture from one given up on.
    Captured {
        generation: u64,
        result: Result<RgbaImage, CaptureError>,
    },
}

/// A result for the UI thread.
enum Note {
    /// Whether something composites windows (X11 selection or Wayland).
    Compositor(bool),
    /// Blurred layers for `canvas`, shown at `scale`.
    Ready {
        canvas: Rect,
        window: ColorImage,
        pill: ColorImage,
    },
}

/// The wallpaper and its decoded image, held by the worker.
struct Source {
    fit: Fit,
    primary: [u8; 3],
    image: Option<RgbaImage>,
}

fn load_image(path: &Path) -> Result<RgbaImage, String> {
    image::ImageReader::open(path)
        .map_err(|err| err.to_string())?
        .with_guessed_format()
        .map_err(|err| err.to_string())?
        .decode()
        .map(|img| img.into_rgba8())
        .map_err(|err| err.to_string())
}

/// Reads the desktop settings and decodes the wallpaper, once. `None` when
/// there is no wallpaper to show (the glass then stays Frost).
fn load_source() -> Option<Source> {
    let started = Instant::now();
    let hint = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    let config = dirs::config_dir().unwrap_or_default();
    let home = dirs::home_dir().unwrap_or_default();
    let run = |program: &str, args: &[&str]| run_command(program, args);
    let wallpaper = discover(&hint, &run, &config, &home)?;
    let image = match &wallpaper.path {
        Some(path) => match load_image(path) {
            Ok(img) => Some(img),
            Err(err) => {
                eprintln!("backdrop: cannot decode {}: {err}", path.display());
                return None;
            }
        },
        None => None,
    };
    eprintln!(
        "backdrop: {:?} {:?} primary {:?}, ready in {:?}",
        wallpaper.path,
        wallpaper.fit,
        wallpaper.primary,
        started.elapsed()
    );
    Some(Source {
        fit: wallpaper.fit,
        primary: wallpaper.primary,
        image,
    })
}

/// The worker's state. Owned by the worker thread; the UI sees only notes.
struct Worker {
    ctx: egui::Context,
    /// The worker's own queue, for the capture threads to answer on.
    jobs: Sender<Job>,
    notes: Sender<Note>,
    /// Cleared once the window may show (see [`holds_window`]).
    hold: Arc<AtomicBool>,
    hold_until: Option<Instant>,
    pref: CapturePref,
    wallpaper: Option<Source>,
    timing: Timing,
    /// Bumped with each capture; an answer to an older one is ignored.
    generation: u64,
    /// Where the window has been since the capture was asked for. Those texels
    /// are not taken from the new capture (it shows the window there).
    hole: Option<Rect>,
    /// The desktop as last captured: its canvas and the image, without the window.
    clean: Option<(Rect, RgbaImage)>,
    /// Whether the last capture worked (see [`basis`]).
    live: bool,
    /// The window's place and scale as last reported.
    place: Option<(Rect, f32)>,
    monitors: Option<(Instant, f32, Vec<Rect>)>,
    /// The wallpaper canvas and scale on show, so the same layers are not redone.
    wallpaper_shown: Option<(Rect, f32)>,
    warned: bool,
}

impl Worker {
    fn monitor_rects(&mut self, scale: f32) -> Option<Vec<Rect>> {
        let fresh = self
            .monitors
            .as_ref()
            .is_some_and(|(at, s, _)| *s == scale && at.elapsed() < MONITOR_TTL);
        if !fresh {
            match x11::monitor_rects(f64::from(scale)) {
                Ok(rects) => self.monitors = Some((Instant::now(), scale, rects)),
                Err(err) => {
                    eprintln!("backdrop: monitors unknown: {err}");
                    return None;
                }
            }
        }
        self.monitors.as_ref().map(|(_, _, rects)| rects.clone())
    }

    fn show(&self, note: Note) {
        let _ = self.notes.send(note);
        self.ctx.request_repaint();
    }

    /// Shows the wallpaper for the window's monitor, unless a capture is live.
    fn sync_wallpaper(&mut self) {
        if basis(self.pref, self.live) == Basis::Capture || self.wallpaper.is_none() {
            return;
        }
        let Some((window, scale)) = self.place else {
            return;
        };
        let Some(rects) = self.monitor_rects(scale) else {
            return;
        };
        let Some(source) = self.wallpaper.as_ref() else {
            return;
        };
        let Some(canvas) = canvas_for(&rects, window, source.fit == Fit::Spanned) else {
            return;
        };
        if self.wallpaper_shown == Some((canvas, scale)) {
            return;
        }
        let (w, h) = texel_size(canvas, scale);
        let base = compose(source.image.as_ref(), source.primary, source.fit, w, h);
        let layers = render(&base, scale);
        self.wallpaper_shown = Some((canvas, scale));
        self.show(Note::Ready {
            canvas,
            window: layers.window,
            pill: layers.pill,
        });
    }

    /// The wallpaper over the whole desktop, for texels no capture has covered.
    /// Black when there is no wallpaper.
    fn base(&self, canvas: Rect, scale: f32) -> RgbaImage {
        let (w, h) = texel_size(canvas, scale);
        match self.wallpaper.as_ref() {
            Some(source) => compose(source.image.as_ref(), source.primary, source.fit, w, h),
            None => RgbaImage::from_pixel(w, h, Rgba([0, 0, 0, 255])),
        }
    }

    /// Folds a new capture into the desktop image and blurs it into layers.
    fn integrate(&mut self, image: &RgbaImage, scale: f32) -> Option<Note> {
        let rects = self.monitor_rects(scale)?;
        let canvas = desktop_rect(&rects)?;
        let (w, h) = texel_size(canvas, scale);
        let fresh = imageops::resize(image, w, h, FilterType::Triangle);
        let old = match self.clean.take() {
            Some((prev, img)) if prev == canvas && img.dimensions() == (w, h) => img,
            _ => self.base(canvas, scale),
        };
        let holes: Vec<Rect> = self
            .hole
            .map(|hole| hole_in_texels(hole, canvas, scale))
            .into_iter()
            .collect();
        let merged = splice(&old, &fresh, &holes);
        let layers = render(&merged, scale);
        self.clean = Some((canvas, merged));
        self.hole = None;
        Some(Note::Ready {
            canvas,
            window: layers.window,
            pill: layers.pill,
        })
    }

    /// The window is on the screen: it has been shown (the hold is over) and
    /// the glass was painted lately. Painting alone is not enough: eframe paints
    /// the window before it is shown.
    fn on_screen(&self, now: Instant) -> bool {
        self.hold_until.is_none() && self.timing.visible(now)
    }

    fn release_hold(&mut self) {
        if self.hold_until.take().is_some() {
            self.hold.store(false, Ordering::Relaxed);
        }
    }

    fn note(&mut self, why: &str) {
        if !self.warned {
            self.warned = true;
            eprintln!("backdrop: screen capture unavailable, using the wallpaper: {why}");
        }
    }

    /// A capture failed or was refused: the wallpaper takes over.
    fn failed(&mut self, now: Instant, why: CaptureError) {
        self.live = false;
        match why {
            CaptureError::Refused => {
                self.timing.enabled = false;
                self.note("the request was refused");
            }
            CaptureError::Failed(text) => {
                self.timing.retry_at = Some(now + RETRY_AFTER);
                self.note(&text);
            }
        }
        self.release_hold();
        self.sync_wallpaper();
    }

    fn start_capture(&mut self, now: Instant) {
        self.generation += 1;
        let generation = self.generation;
        self.timing.asked = Some(now);
        self.timing.captured = Some(now);
        self.hole = self
            .place
            .filter(|_| self.on_screen(now))
            .map(|(rect, _)| rect);
        let jobs = self.jobs.clone();
        let ctx = self.ctx.clone();
        let spawned = thread::Builder::new()
            .name("backdrop-capture".to_string())
            .spawn(move || {
                let result = take_screenshot();
                let _ = jobs.send(Job::Captured { generation, result });
                ctx.request_repaint();
            });
        if let Err(err) = spawned {
            self.timing.asked = None;
            self.failed(
                now,
                CaptureError::Failed(format!("no capture thread: {err}")),
            );
        }
    }

    fn captured(&mut self, result: Result<RgbaImage, CaptureError>, now: Instant) {
        let asked = self.timing.asked.take();
        let image = match result {
            Ok(image) => image,
            Err(why) => return self.failed(now, why),
        };
        let scale = self.ctx.pixels_per_point();
        let Some(note) = self.integrate(&image, scale) else {
            return self.failed(
                now,
                CaptureError::Failed("the desktop size is unknown".to_string()),
            );
        };
        if cfg!(debug_assertions) {
            let took = asked.map(|at| now.saturating_duration_since(at));
            eprintln!(
                "backdrop: screen captured in {took:?}, {}x{}",
                image.width(),
                image.height()
            );
        }
        self.live = true;
        self.release_hold();
        self.wallpaper_shown = None;
        self.show(note);
    }

    fn placed(&mut self, window: Rect, scale: f32, now: Instant) {
        if self.place == Some((window, scale)) {
            return;
        }
        self.place = Some((window, scale));
        self.timing.moved = Some(now);
        if self.timing.asked.is_some() && self.on_screen(now) {
            self.hole = Some(union_rect(self.hole, window));
        }
        self.sync_wallpaper();
    }

    fn handle(&mut self, job: Job, now: Instant) {
        match job {
            Job::Place { window, scale } => self.placed(window, scale, now),
            Job::Alive => self.timing.painted = Some(now),
            Job::Captured { generation, result } => {
                if generation == self.generation {
                    self.captured(result, now);
                }
            }
        }
    }

    /// Runs the clock: gives up a stuck capture and lets the window show after
    /// `HOLD_LIMIT`.
    fn tick(&mut self, now: Instant) {
        if self.timing.expire(now) {
            self.generation += 1;
            self.failed(
                now,
                CaptureError::Failed("the portal did not answer in time".to_string()),
            );
        }
        if self.hold_until.is_some_and(|at| now >= at) {
            self.release_hold();
            self.sync_wallpaper();
        }
    }
}

/// The worker thread. It shows the wallpaper as soon as the window has a place,
/// and asks for captures on the clock in [`Timing`]. Waiting is `recv_timeout`,
/// so it sleeps until the next capture or the next job.
fn work(
    ctx: egui::Context,
    jobs_tx: Sender<Job>,
    jobs: Receiver<Job>,
    notes: Sender<Note>,
    hold: Arc<AtomicBool>,
    pref: CapturePref,
) {
    let _ = notes.send(Note::Compositor(x11::compositor_running()));
    let capture = pref == CapturePref::Capture;
    let mut w = Worker {
        ctx,
        jobs: jobs_tx,
        notes,
        hold,
        hold_until: capture.then(|| Instant::now() + HOLD_LIMIT),
        pref,
        wallpaper: load_source(),
        timing: Timing {
            enabled: capture,
            ..Timing::default()
        },
        generation: 0,
        hole: None,
        clean: None,
        live: false,
        place: None,
        monitors: None,
        wallpaper_shown: None,
        warned: false,
    };
    loop {
        let now = Instant::now();
        w.tick(now);
        let wait = match w.timing.due(now) {
            Due::Now => {
                w.start_capture(now);
                continue;
            }
            Due::At(at) => Some(at),
            Due::Never => None,
        };
        let wait = [wait, w.hold_until].into_iter().flatten().min();
        let received = match wait {
            Some(at) => jobs.recv_timeout(at.saturating_duration_since(now)),
            None => jobs.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        match received {
            Ok(job) => w.handle(job, Instant::now()),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

// ---------- UI side ----------

/// Which layer a surface draws from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    Window,
    Pill,
}

/// What a surface needs this frame.
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub pref: Pref,
    /// `None` until the worker has checked; `Some(false)` means no compositor.
    pub compositor: Option<bool>,
    /// The crop for this surface, when a backdrop is ready.
    pub mapping: Option<Mapping>,
}

impl Frame {
    /// The frame with no service running: Frost, no backdrop.
    pub fn none() -> Self {
        Self {
            pref: Pref::Frost,
            compositor: None,
            mapping: None,
        }
    }
}

/// The UI-side state, shared with the paint calls through egui's temp data.
struct Service {
    jobs: Sender<Job>,
    notes: Receiver<Note>,
    pref: Pref,
    compositor: Option<bool>,
    canvas: Option<Rect>,
    window: Option<TextureHandle>,
    pill: Option<TextureHandle>,
    /// The outer rect and scale last sent to the worker.
    sent: Option<(Rect, f32)>,
    /// True while the window waits for its first capture (see `holds_window`).
    hold: Arc<AtomicBool>,
    /// When the worker was last told the glass is painted.
    alive_sent: Option<Instant>,
}

impl Service {
    fn poll(&mut self, ctx: &egui::Context) {
        while let Ok(note) = self.notes.try_recv() {
            match note {
                Note::Compositor(yes) => self.compositor = Some(yes),
                Note::Ready {
                    canvas,
                    window,
                    pill,
                } => {
                    self.canvas = Some(canvas);
                    self.window = Some(ctx.load_texture(
                        "tamatisi-backdrop-window",
                        window,
                        TextureOptions::LINEAR,
                    ));
                    self.pill = Some(ctx.load_texture(
                        "tamatisi-backdrop-pill",
                        pill,
                        TextureOptions::LINEAR,
                    ));
                }
            }
        }
    }
}

fn service_id() -> egui::Id {
    // Deterministic: `Id::unique` hashes with fixed seeds.
    egui::Id::unique("tamatisi-backdrop-service")
}

/// Starts the worker. Call once, from the app's setup. Without a call the
/// glass stays Frost (and Solid when a test asks for it).
pub fn start(ctx: &egui::Context) {
    if ctx
        .data(|data| data.get_temp::<Arc<Mutex<Service>>>(service_id()))
        .is_some()
    {
        return;
    }
    let (jobs, job_rx) = mpsc::channel();
    let (note_tx, notes) = mpsc::channel();
    let capture = CapturePref::from_env(std::env::var("TAMATISI_BACKDROP").ok().as_deref());
    // The window waits for the first capture only when one is wanted.
    let hold = Arc::new(AtomicBool::new(capture == CapturePref::Capture));
    let worker_ctx = ctx.clone();
    let worker_jobs = jobs.clone();
    let worker_hold = Arc::clone(&hold);
    if let Err(err) = thread::Builder::new()
        .name("backdrop".to_string())
        .spawn(move || {
            work(
                worker_ctx,
                worker_jobs,
                job_rx,
                note_tx,
                worker_hold,
                capture,
            )
        })
    {
        eprintln!("backdrop thread failed: {err}");
        return;
    }
    let service = Service {
        jobs,
        notes,
        pref: Pref::from_env(std::env::var("TAMATISI_GLASS").ok().as_deref()),
        compositor: None,
        canvas: None,
        window: None,
        pill: None,
        sent: None,
        hold,
        alive_sent: None,
    };
    ctx.data_mut(|data| data.insert_temp(service_id(), Arc::new(Mutex::new(service))));
}

/// True while the window waits for its first screen capture (G1), so the capture
/// does not show the window itself. False once released, and always false when
/// the wallpaper is wanted instead (`TAMATISI_BACKDROP=wallpaper`).
pub fn holds_window(ctx: &egui::Context) -> bool {
    ctx.data(|data| data.get_temp::<Arc<Mutex<Service>>>(service_id()))
        .is_some_and(|service| {
            service
                .lock()
                .is_ok_and(|svc| svc.hold.load(Ordering::Relaxed))
        })
}

/// What a surface needs this frame. Sends the window's place to the worker
/// when it has moved, and loads any new layers.
pub fn frame(ctx: &egui::Context, layer: Layer) -> Frame {
    let Some(service) = ctx.data(|data| data.get_temp::<Arc<Mutex<Service>>>(service_id())) else {
        return Frame::none();
    };
    let mut svc = service
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    svc.poll(ctx);
    let scale = ctx.pixels_per_point();
    let outer = ctx.input(|input| input.viewport().outer_rect);
    if let Some(outer) = outer {
        if svc.sent != Some((outer, scale)) {
            svc.sent = Some((outer, scale));
            let _ = svc.jobs.send(Job::Place {
                window: outer,
                scale,
            });
        }
    }
    // The glass is painted, so the window is on screen. Told once a second.
    if svc.alive_sent.is_none_or(|at| at.elapsed() >= ALIVE_EVERY) {
        svc.alive_sent = Some(Instant::now());
        let _ = svc.jobs.send(Job::Alive);
    }
    let texture = match layer {
        Layer::Window => svc.window.as_ref(),
        Layer::Pill => svc.pill.as_ref(),
    };
    let mapping = match (outer, svc.canvas, texture) {
        (Some(outer), Some(canvas), Some(texture)) => {
            Some(Mapping::new(texture.id(), canvas, outer.min))
        }
        _ => None,
    };
    Frame {
        pref: svc.pref,
        compositor: svc.compositor,
        mapping,
    }
}

// ---------- tests ----------

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, h))
    }

    /// A fake `gsettings`/`xfconf-query`: answers from a table, `None` otherwise.
    fn fake(
        table: &'static [(&'static str, &'static str)],
    ) -> impl Fn(&str, &[&str]) -> Option<String> {
        move |program: &str, args: &[&str]| {
            let key = format!("{program} {}", args.join(" "));
            table
                .iter()
                .find(|(k, _)| key.ends_with(k))
                .map(|(_, v)| v.to_string())
        }
    }

    const GNOME: &[(&str, &str)] = &[
        ("picture-uri", "'file:///home/musa/.config/background'"),
        ("picture-options", "'zoom'"),
        ("primary-color", "'#000000000000'"),
        ("color-scheme", "'default'"),
    ];

    #[test]
    fn gnome_wallpaper_from_gsettings() {
        let run = fake(GNOME);
        let wallpaper = discover("ubuntu:GNOME", &run, Path::new("/nope"), Path::new("/nope"))
            .expect("gnome answers");
        assert_eq!(
            wallpaper,
            Wallpaper {
                path: Some(PathBuf::from("/home/musa/.config/background")),
                fit: Fit::Zoom,
                primary: [0, 0, 0],
            }
        );
    }

    #[test]
    fn gnome_dark_scheme_uses_the_dark_picture() {
        const DARK: &[(&str, &str)] = &[
            ("picture-uri-dark", "'file:///dark%20one.png'"),
            ("picture-uri", "'file:///light.png'"),
            ("picture-options", "'scaled'"),
            ("primary-color", "'#FFFF80000000'"),
            ("color-scheme", "'prefer-dark'"),
        ];
        let run = fake(DARK);
        let wallpaper = discover("GNOME", &run, Path::new("/nope"), Path::new("/nope")).unwrap();
        assert_eq!(wallpaper.path, Some(PathBuf::from("/dark one.png")));
        assert_eq!(wallpaper.fit, Fit::Scaled);
        assert_eq!(wallpaper.primary, [255, 128, 0]);
    }

    #[test]
    fn gnome_none_option_means_colour_only() {
        const NONE: &[(&str, &str)] = &[
            ("picture-uri", "''"),
            ("picture-options", "'none'"),
            ("primary-color", "'#336699000000'"),
        ];
        let run = fake(NONE);
        let wallpaper = discover("GNOME", &run, Path::new("/nope"), Path::new("/nope")).unwrap();
        assert_eq!(wallpaper.fit, Fit::Solid);
        assert_eq!(wallpaper.path, None);
        // Sixteen bits a channel: 3366 9900 0000, so the high bytes are 33 99 00.
        assert_eq!(wallpaper.primary, [0x33, 0x99, 0x00]);
    }

    #[test]
    fn no_settings_tool_means_no_wallpaper() {
        let run = |_: &str, _: &[&str]| None;
        assert_eq!(
            discover("GNOME", &run, Path::new("/nope"), Path::new("/nope")),
            None
        );
    }

    #[test]
    fn uri_and_path_parsing() {
        assert_eq!(
            file_path("file:///home/a%20b/x.png"),
            Some(PathBuf::from("/home/a b/x.png"))
        );
        assert_eq!(
            file_path("/usr/share/x.jpg"),
            Some(PathBuf::from("/usr/share/x.jpg"))
        );
        assert_eq!(file_path("relative.png"), None);
        assert_eq!(unquote("'file:///x'"), Some("file:///x".to_string()));
        assert_eq!(unquote("''"), None);
        assert_eq!(colour("'#FFFFFFFFFFFF'"), Some([255, 255, 255]));
        assert_eq!(colour("#0a0b0c"), Some([0x0a, 0x0b, 0x0c]));
        assert_eq!(colour("'nonsense'"), None);
    }

    #[test]
    fn fit_names_map_to_fits() {
        assert_eq!(fit_from_name("zoom"), Fit::Zoom);
        assert_eq!(fit_from_name("spanned"), Fit::Spanned);
        assert_eq!(fit_from_name("wallpaper"), Fit::Wallpaper);
        assert_eq!(fit_from_name("none"), Fit::Solid);
        assert_eq!(xfce_fit("5"), Fit::Zoom);
        assert_eq!(xfce_fit("4"), Fit::Scaled);
    }

    #[test]
    fn kde_and_script_wallpapers_are_read() {
        let kde = "[Containments][2][Wallpaper][org.kde.image][General]\n\
                   Image=file:///usr/share/wallpapers/Flow/contents/images/1920x1080.png\n\
                   FillMode=2\n\
                   [Containments][3]\n";
        assert_eq!(
            kde_wallpaper(kde),
            Some((
                PathBuf::from("/usr/share/wallpapers/Flow/contents/images/1920x1080.png"),
                Fit::Zoom
            ))
        );
        let feh = "#!/bin/sh\nfeh --no-fehbg --bg-fill '/home/u/a b.jpg'\n";
        assert_eq!(
            fehbg(feh),
            Some((PathBuf::from("/home/u/a b.jpg"), Fit::Zoom))
        );
        let nitro = "[xin_-0]\nfile=/home/u/n.png\nmode=4\n";
        assert_eq!(
            nitrogen(nitro),
            Some((PathBuf::from("/home/u/n.png"), Fit::Zoom))
        );
    }

    #[test]
    fn desktop_hint_orders_the_lookup() {
        assert_eq!(order("ubuntu:GNOME")[0], Family::Gnome);
        assert_eq!(order("X-Cinnamon")[0], Family::Cinnamon);
        assert_eq!(order("")[0], Family::Gnome);
        assert_eq!(order("XFCE").len(), 7);
    }

    #[test]
    fn env_override_values() {
        assert_eq!(Pref::from_env(Some("backdrop")), Pref::Backdrop);
        assert_eq!(Pref::from_env(Some(" Frost ")), Pref::Frost);
        assert_eq!(Pref::from_env(Some("solid")), Pref::Solid);
        assert_eq!(Pref::from_env(Some("nonsense")), Pref::Auto);
        assert_eq!(Pref::from_env(None), Pref::Auto);
    }

    #[test]
    fn blur_of_a_known_pixel() {
        // One white pixel on black, sigma 1. The centre keeps k0 * k0 of it,
        // with k0 = 0.39903 for this kernel, so 255 * k0^2 = 40.6, rounded to 41.
        let mut img = RgbaImage::from_pixel(5, 5, Rgba([0, 0, 0, 255]));
        img.put_pixel(2, 2, Rgba([255, 255, 255, 255]));
        let out = blur(&img, 1.0);
        assert_eq!(out.get_pixel(2, 2)[0], 41);
        // Symmetric: the four neighbours match.
        assert_eq!(out.get_pixel(1, 2), out.get_pixel(3, 2));
        assert_eq!(out.get_pixel(2, 1), out.get_pixel(2, 3));
        // Alpha is untouched by the blur of an opaque image.
        assert_eq!(out.get_pixel(0, 0)[3], 255);
    }

    #[test]
    fn blur_is_deterministic_and_keeps_flat_colour() {
        let mut img = RgbaImage::new(7, 6);
        for (x, y, p) in img.enumerate_pixels_mut() {
            *p = Rgba([(x * 37 + y * 11) as u8, (x * 5) as u8, (y * 40) as u8, 255]);
        }
        assert_eq!(blur(&img, 2.5), blur(&img, 2.5));

        let flat = RgbaImage::from_pixel(9, 9, Rgba([90, 120, 150, 255]));
        assert_eq!(blur(&flat, 4.0), flat, "a flat colour stays flat");
        assert_eq!(blur(&img, 0.0), img, "sigma 0 is the identity");
    }

    #[test]
    fn compose_places_the_image_by_fit() {
        // 4:3 image on a 16:9 canvas, texels: zoom crops the sides, scaled leaves bars.
        let src = (400, 300);
        assert_eq!(
            placement(Fit::Zoom, src, (480, 270)),
            Some((480, 360, 0, -45))
        );
        assert_eq!(
            placement(Fit::Scaled, src, (480, 270)),
            Some((360, 270, 60, 0))
        );
        assert_eq!(
            placement(Fit::Stretched, src, (480, 270)),
            Some((480, 270, 0, 0))
        );
        assert_eq!(placement(Fit::Solid, src, (480, 270)), None);
    }

    #[test]
    fn canvas_is_the_monitor_under_the_window() {
        let left = rect(0.0, 0.0, 1920.0, 1080.0);
        let right = rect(1920.0, 0.0, 1280.0, 1024.0);
        let monitors = [left, right];
        // Mostly on the right monitor.
        let window = rect(1800.0, 100.0, 483.0, 640.0);
        assert_eq!(canvas_for(&monitors, window, false), Some(right));
        // Spanned covers both.
        assert_eq!(
            canvas_for(&monitors, window, true),
            Some(rect(0.0, 0.0, 3200.0, 1080.0))
        );
        assert_eq!(canvas_for(&[], window, false), None);
    }

    #[test]
    fn crop_maths_at_scale_one() {
        // Window at (100, 50) on a 1920x1080 monitor, 1.0 scale. One texel is 4 px.
        let canvas = rect(0.0, 0.0, 1920.0, 1080.0);
        let window = Pos2::new(100.0, 50.0);
        let map = Mapping::new(TextureId::Managed(1), canvas, window);
        let texels = (1920.0 / DOWNSCALE, 1080.0 / DOWNSCALE);
        let origin = map.uv(Pos2::ZERO);
        assert!((origin.x * texels.0 - 25.0).abs() < 1e-4);
        assert!((origin.y * texels.1 - 12.5).abs() < 1e-4);
        // The window's far corner lands at 483 px, 640 px further on.
        let corner = map.uv(Pos2::new(483.0, 640.0));
        assert!((corner.x * texels.0 - (100.0 + 483.0) / DOWNSCALE).abs() < 1e-4);
        assert!((corner.y * texels.1 - (50.0 + 640.0) / DOWNSCALE).abs() < 1e-4);
    }

    #[test]
    fn crop_maths_at_scale_one_and_a_half() {
        // Physical 2880x1620 monitor. The texture is 720x405 texels at 1.5 scale.
        let canvas = rect(0.0, 0.0, 1920.0, 1080.0);
        let scale = 1.5;
        let texels = texel_size(canvas, scale);
        assert_eq!(texels, (720, 405));
        let map = Mapping::new(TextureId::Managed(1), canvas, Pos2::new(100.0, 50.0));
        // Window at physical (150, 75): texel (37.5, 18.75).
        let origin = map.uv(Pos2::ZERO);
        assert!((origin.x * 720.0 - 37.5).abs() < 1e-3);
        assert!((origin.y * 405.0 - 18.75).abs() < 1e-3);
    }

    #[test]
    fn crop_maths_on_a_second_monitor_at_one_and_a_half() {
        // The second monitor starts at logical (1920, 0). A window at (2000, 30)
        // sits 80 px into it. Texels are 720 wide for 1920 logical px.
        let right = rect(1920.0, 0.0, 1920.0, 1080.0);
        let map = Mapping::new(TextureId::Managed(1), right, Pos2::new(2000.0, 30.0));
        let origin = map.uv(Pos2::ZERO);
        assert!((origin.x * 720.0 - 30.0).abs() < 1e-3, "80 px at 1.5 scale");
        assert!((origin.y * 405.0 - 11.25).abs() < 1e-3);
    }

    #[test]
    fn rounded_outline_stays_inside_its_rect() {
        let window = rect(10.0, 20.0, 483.0, 640.0);
        let ring = rounded_ring(window, 12.0);
        assert_eq!(ring.len(), 4 * (CORNER_STEPS + 1));
        assert!(ring.iter().all(|p| window.expand(1e-3).contains(*p)));
        // A capsule: radius half the height.
        let pill = rect(0.0, 0.0, 220.0, 56.0);
        let ring = rounded_ring(pill, 28.0);
        assert!(ring.iter().all(|p| pill.expand(1e-3).contains(*p)));
    }

    #[test]
    fn sigma_follows_the_design_radius_and_scale() {
        // 40 px blur at 1.0: sigma 20 px, which is 5 texels.
        assert!((sigma_texels(WINDOW_BLUR_RADIUS, 1.0) - 5.0).abs() < 1e-6);
        // 12 px blur at 1.5: sigma 6 px, which is 9 physical px, or 2.25 texels.
        assert!((sigma_texels(PILL_BLUR_RADIUS, 1.5) - 2.25).abs() < 1e-6);
    }

    fn secs(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    #[test]
    fn capture_setting_defaults_to_capture() {
        assert_eq!(CapturePref::from_env(None), CapturePref::Capture);
        assert_eq!(CapturePref::from_env(Some("capture")), CapturePref::Capture);
        assert_eq!(
            CapturePref::from_env(Some("nonsense")),
            CapturePref::Capture
        );
        assert_eq!(
            CapturePref::from_env(Some(" Wallpaper ")),
            CapturePref::Wallpaper
        );
    }

    #[test]
    fn fallback_uses_the_capture_only_when_wanted_and_working() {
        // Working capture, wanted: the capture.
        assert_eq!(basis(CapturePref::Capture, true), Basis::Capture);
        // Not yet, refused or failing: the wallpaper.
        assert_eq!(basis(CapturePref::Capture, false), Basis::Wallpaper);
        // The user asked for the wallpaper: never the capture.
        assert_eq!(basis(CapturePref::Wallpaper, true), Basis::Wallpaper);
    }

    #[test]
    fn portal_replies_map_to_a_file_or_an_error() {
        assert_eq!(
            reply_path(0, Some("file:///run/user/1000/shot%20one.png")),
            Ok(PathBuf::from("/run/user/1000/shot one.png"))
        );
        // The user refused: no retry this session.
        assert_eq!(reply_path(1, None), Err(CaptureError::Refused));
        // Other codes, a success without a picture, or a non-file uri: retry later.
        assert!(matches!(reply_path(2, None), Err(CaptureError::Failed(_))));
        assert!(matches!(reply_path(0, None), Err(CaptureError::Failed(_))));
        assert!(matches!(
            reply_path(0, Some("https://example.org/x.png")),
            Err(CaptureError::Failed(_))
        ));
    }

    #[test]
    fn request_path_follows_the_portal_rule() {
        // The unique name ":1.2110" becomes "1_2110" in the path.
        assert_eq!(
            request_path(":1.2110", "tamatisi3"),
            "/org/freedesktop/portal/desktop/request/1_2110/tamatisi3"
        );
    }

    #[test]
    fn capture_canvas_is_the_whole_desktop_and_the_window_maps_into_it() {
        let left = rect(0.0, 0.0, 1920.0, 1080.0);
        let right = rect(1920.0, 0.0, 1280.0, 1024.0);
        let desk = desktop_rect(&[left, right]).unwrap();
        assert_eq!(desk, rect(0.0, 0.0, 3200.0, 1080.0));
        assert_eq!(desktop_rect(&[]), None);

        // The window sits 80 px into the second monitor at 1.5 scale: its texel
        // hole starts at (2000 - 1920) * 1.5 / 4 = 30 texels in x.
        let hole = rect(2000.0, 30.0, 483.0, 640.0);
        let canvas = rect(1920.0, 0.0, 1920.0, 1080.0);
        let texels = hole_in_texels(hole, canvas, 1.5);
        assert!((texels.min.x - 30.0).abs() < 1e-4);
        assert!((texels.min.y - 11.25).abs() < 1e-4);
        assert!((texels.width() - 483.0 * 1.5 / DOWNSCALE).abs() < 1e-4);
    }

    #[test]
    fn moves_accumulate_into_one_hole() {
        let a = rect(10.0, 10.0, 100.0, 100.0);
        let b = rect(300.0, 10.0, 100.0, 100.0);
        assert_eq!(union_rect(None, a), a);
        assert_eq!(union_rect(Some(a), b), a.union(b));
    }

    #[test]
    fn splice_keeps_old_pixels_only_inside_the_holes() {
        let old = RgbaImage::from_pixel(8, 8, Rgba([255, 0, 0, 255]));
        let fresh = RgbaImage::from_pixel(8, 8, Rgba([0, 0, 255, 255]));
        let out = splice(&old, &fresh, &[rect(2.0, 2.0, 2.0, 2.0)]);
        assert_eq!(out.get_pixel(2, 2), &Rgba([255, 0, 0, 255]), "inside");
        assert_eq!(out.get_pixel(0, 0), &Rgba([0, 0, 255, 255]), "outside");
        // The one-texel margin keeps the hole's edge from showing the window.
        assert_eq!(out.get_pixel(1, 1), &Rgba([255, 0, 0, 255]), "margin");
        assert_eq!(out.get_pixel(6, 6), &Rgba([0, 0, 255, 255]), "far away");
        assert_eq!(splice(&old, &fresh, &[]), fresh, "no hole: all fresh");
    }

    #[test]
    fn first_capture_is_immediate_and_nothing_runs_when_disabled() {
        let t0 = Instant::now();
        let timing = Timing {
            enabled: true,
            ..Timing::default()
        };
        assert_eq!(timing.due(t0), Due::Now);
        let off = Timing::default();
        assert_eq!(off.due(t0), Due::Never, "capture not wanted");
    }

    #[test]
    fn a_capture_in_flight_blocks_the_next() {
        let t0 = Instant::now();
        let timing = Timing {
            enabled: true,
            asked: Some(t0),
            captured: Some(t0),
            painted: Some(t0),
            ..Timing::default()
        };
        assert_eq!(timing.due(t0 + secs(6)), Due::Never);
    }

    #[test]
    fn a_moving_window_waits_until_it_settles() {
        let t0 = Instant::now();
        let mut timing = Timing {
            enabled: true,
            captured: Some(t0),
            painted: Some(t0 + secs(1)),
            ..Timing::default()
        };
        // Moved one second in; drag keeps it moving, so the debounce restarts.
        timing.moved = Some(t0 + secs(1));
        assert_eq!(timing.due(t0 + secs(1)), Due::At(t0 + secs(1) + SETTLE));
        timing.moved = Some(t0 + secs(1) + Duration::from_millis(300));
        assert_eq!(
            timing.due(t0 + secs(1) + SETTLE),
            Due::At(t0 + secs(1) + Duration::from_millis(800)),
            "still moving at the old settle time"
        );
        assert_eq!(
            timing.due(t0 + secs(1) + Duration::from_millis(800)),
            Due::Now,
            "settled 500 ms after the last move"
        );
    }

    #[test]
    fn refresh_runs_every_five_seconds_while_visible() {
        let t0 = Instant::now();
        let timing = Timing {
            enabled: true,
            captured: Some(t0),
            painted: Some(t0 + secs(4)),
            ..Timing::default()
        };
        assert_eq!(timing.due(t0 + secs(4)), Due::At(t0 + secs(5)));
        assert_eq!(timing.due(t0 + secs(5)), Due::Now);
    }

    #[test]
    fn a_hidden_window_is_not_captured_again() {
        let t0 = Instant::now();
        let timing = Timing {
            enabled: true,
            captured: Some(t0),
            painted: Some(t0),
            ..Timing::default()
        };
        // Not painted for more than ALIVE_TTL: the window is hidden.
        assert_eq!(timing.due(t0 + secs(10)), Due::Never);
        assert!(!timing.visible(t0 + secs(10)));
        assert!(timing.visible(t0 + Duration::from_secs(2)));
    }

    #[test]
    fn a_failure_waits_before_the_next_try() {
        let t0 = Instant::now();
        let timing = Timing {
            enabled: true,
            captured: Some(t0),
            painted: Some(t0 + secs(59)),
            retry_at: Some(t0 + secs(60)),
            ..Timing::default()
        };
        assert_eq!(timing.due(t0 + secs(59)), Due::At(t0 + secs(60)));
        assert_eq!(timing.due(t0 + secs(60)), Due::Now);
    }

    #[test]
    fn a_stuck_capture_is_given_up_after_the_timeout() {
        let t0 = Instant::now();
        let mut timing = Timing {
            enabled: true,
            asked: Some(t0),
            captured: Some(t0),
            ..Timing::default()
        };
        assert!(!timing.expire(t0 + secs(14)));
        assert!(timing.expire(t0 + CAPTURE_TIMEOUT));
        assert_eq!(timing.asked, None);
        assert_eq!(timing.retry_at, Some(t0 + CAPTURE_TIMEOUT + RETRY_AFTER));
    }

    #[test]
    fn a_refused_capture_is_disabled_for_the_session() {
        let t0 = Instant::now();
        let mut timing = Timing {
            enabled: true,
            captured: Some(t0),
            painted: Some(t0 + secs(100)),
            ..Timing::default()
        };
        // What the worker does on a refusal.
        timing.enabled = false;
        assert_eq!(timing.due(t0 + secs(100)), Due::Never);
        assert!(!timing.expire(t0 + secs(200)));
    }
}
