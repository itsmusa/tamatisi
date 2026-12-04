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

use zbus::blocking::MessageIterator;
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
/// How long one Screenshot portal call waits for the Response signal.
const PORTAL_TIMEOUT: Duration = Duration::from_secs(10);
/// Capture is given up for the session after this many portal timeouts.
const MAX_CAPTURE_TIMEOUTS: u32 = 3;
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

/// Whether the backdrop worker is worth starting for `pref`.
///
/// The worker reads the wallpaper, blurs it and captures the screen. None of
/// that is visible while the glass draws Solid: `Pref::Solid`, and `Pref::Auto`
/// while glass is paused. Asking [`glass::resolve`](crate::glass::resolve)
/// keeps that rule in one place, so enabling glass again brings the worker
/// back without a second switch to forget. An explicit
/// `TAMATISI_GLASS=backdrop` or `frost` still starts it.
pub fn wanted(pref: Pref) -> bool {
    let frame = Frame {
        pref,
        compositor: Some(true),
        mapping: None,
    };
    !matches!(
        crate::glass::resolve(crate::glass::Look::Frost, &frame),
        crate::glass::Look::Solid
    )
}

// ---------- child modules ----------

mod capture;
mod render;
mod wallpaper;
mod worker;

pub use capture::*;
pub use render::*;
pub use wallpaper::*;
use worker::{work, Job, Note};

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
    /// The frame with no service running: the app's own preference, no
    /// backdrop. `Auto` keeps the current look (Solid while glass is paused,
    /// Frost otherwise) instead of forcing a translucent surface with nothing
    /// behind it.
    pub fn none() -> Self {
        Self {
            pref: Pref::Auto,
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

/// Starts the worker. Call once, from the app's setup. Does nothing when
/// [`wanted`] says the backdrop cannot be shown, so a paused glass costs no
/// wallpaper read, blur or capture. Without a service the surfaces fall back
/// to Solid while glass is paused, and to Frost otherwise.
pub fn start(ctx: &egui::Context) {
    if ctx
        .data(|data| data.get_temp::<Arc<Mutex<Service>>>(service_id()))
        .is_some()
    {
        return;
    }
    let pref = Pref::from_env(std::env::var("TAMATISI_GLASS").ok().as_deref());
    if !wanted(pref) {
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
        pref,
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
mod tests;
