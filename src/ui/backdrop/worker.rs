//! The backdrop worker: wallpaper source, capture clock, layer rendering
//! and the job loop that keeps it all off the UI thread.

use super::capture::take_screenshot;
use super::*;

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
pub(super) fn texel_size(canvas: Rect, scale: f32) -> (u32, u32) {
    let w = (canvas.width() * scale / DOWNSCALE).round().max(1.0) as u32;
    let h = (canvas.height() * scale / DOWNSCALE).round().max(1.0) as u32;
    (w, h)
}

/// A request from the UI thread, or the answer of a capture thread.
pub(super) enum Job {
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
pub(super) enum Note {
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

/// Whether a timed-out capture may be tried again, or the session has used its
/// bounded tries.
pub(super) fn may_retry_after_timeout(timeouts: u32) -> bool {
    timeouts < MAX_CAPTURE_TIMEOUTS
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
    /// The capture thread in flight, if any. A second one never starts while it
    /// is still running.
    capture_thread: Option<thread::JoinHandle<()>>,
    /// Portal timeouts since the last successful capture.
    timeouts: u32,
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
            CaptureError::TimedOut => {
                self.timeouts += 1;
                if may_retry_after_timeout(self.timeouts) {
                    self.timing.retry_at = Some(now + RETRY_AFTER);
                    self.note("the portal did not answer in time");
                } else {
                    self.timing.enabled = false;
                    self.note("the portal did not answer; capture is off for this session");
                }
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
        // A portal that hangs keeps its thread blocked; wait for it to finish
        // rather than adding another on every retry.
        if self
            .capture_thread
            .as_ref()
            .is_some_and(|handle| !handle.is_finished())
        {
            self.timing.retry_at = Some(now + RETRY_AFTER);
            return;
        }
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
        match spawned {
            Ok(handle) => self.capture_thread = Some(handle),
            Err(err) => {
                self.timing.asked = None;
                self.failed(
                    now,
                    CaptureError::Failed(format!("no capture thread: {err}")),
                );
            }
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
        self.timeouts = 0;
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
            self.failed(now, CaptureError::TimedOut);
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
pub(super) fn work(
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
        capture_thread: None,
        timeouts: 0,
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
