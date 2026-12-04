//! Screen-capture rules and the Screenshot portal call.
//!
//! Pure timing and reply parsing stay testable; the portal call runs on
//! its own thread because it may wait for the user.

use super::render::load_image;
use super::wallpaper::file_path;
use super::*;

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
    /// The portal did not answer within [`PORTAL_TIMEOUT`]. Tried a bounded
    /// number of times.
    TimedOut,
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

/// Set while a portal call is in flight. A portal that never answers leaves its
/// helper thread blocked, so later calls fail at once instead of adding one
/// thread per retry.
static PORTAL_BUSY: AtomicBool = AtomicBool::new(false);

/// Asks the Screenshot portal for the desktop and reads the picture, waiting at
/// most [`PORTAL_TIMEOUT`] for the answer. Runs on its own thread, because the
/// portal may wait for the user. The file the portal writes is read and deleted
/// here, at once.
pub(super) fn take_screenshot() -> Result<RgbaImage, CaptureError> {
    run_bounded(&PORTAL_BUSY, PORTAL_TIMEOUT, take_screenshot_now)
}

/// Runs `work` on a helper thread and waits at most `timeout` for it.
///
/// `busy` stays set while the helper is still running, so a caller that gave up
/// on a hung portal does not start a second one. The helper clears it when the
/// portal finally answers.
pub(super) fn run_bounded<T, F>(
    busy: &'static AtomicBool,
    timeout: Duration,
    work: F,
) -> Result<T, CaptureError>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, CaptureError> + Send + 'static,
{
    if busy.swap(true, Ordering::AcqRel) {
        // An earlier portal call is still waiting. Report it as a timeout so the
        // worker's bounded retry count sees it too.
        return Err(CaptureError::TimedOut);
    }
    let (tx, rx) = mpsc::channel();
    let spawned = thread::Builder::new()
        .name("backdrop-portal".to_string())
        .spawn(move || {
            let result = work();
            let _ = tx.send(result);
            busy.store(false, Ordering::Release);
        });
    if let Err(err) = spawned {
        busy.store(false, Ordering::Release);
        return Err(CaptureError::Failed(format!("no portal thread: {err}")));
    }
    match rx.recv_timeout(timeout) {
        Ok(result) => result,
        Err(RecvTimeoutError::Timeout) => Err(CaptureError::TimedOut),
        Err(RecvTimeoutError::Disconnected) => Err(CaptureError::Failed(
            "the portal thread stopped without an answer".to_string(),
        )),
    }
}

/// The portal call itself. Only ever runs on the helper thread from
/// [`run_bounded`].
fn take_screenshot_now() -> Result<RgbaImage, CaptureError> {
    static TOKEN: AtomicU64 = AtomicU64::new(0);
    let failed = |err: zbus::Error| CaptureError::Failed(err.to_string());

    let conn = zbus::blocking::connection::Builder::session()
        .map_err(failed)?
        .method_timeout(PORTAL_TIMEOUT)
        .build()
        .map_err(failed)?;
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
