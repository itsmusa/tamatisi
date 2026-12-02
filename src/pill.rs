//! The pill (Pill mode): a frosted glass capsule with the progress ring, the
//! time, a small state line and the state's controls. No task name ever
//! appears here.
//!
//! [`pill_layout`] is pure: a state, the hover flag and the measured text
//! widths give every rectangle. [`show`] measures the text with the brand
//! fonts, glides the width and the ring, and turns clicks into [`Action`]s.
//!
//! Rectangles are in window coordinates. The pill window is [`widest_pill`]
//! plus 48 px wide and 104 px high, and the pill sits at [`ORIGIN`].

use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align2, Color32, Pos2, Rect, Response, Sense, Stroke, StrokeKind, UiBuilder, Vec2,
};

use crate::brush::{self, ShapeCache};
use crate::engine::{Phase, Snapshot, Status};
use crate::glass::{self, GlassCache, Look};
use crate::icons::Icon;
use crate::motion::flash_envelope;
use crate::theme::{color, icon, motion, radius, shadow, size, space, type_};
use crate::ui::{self, Action, Screen};
use crate::widgets::countdown;
use crate::widgets::round_button::{self, Kind as Round};
use crate::widgets::{
    capsule_fill, focus_ring, paint_mesh, point_cursor, ppp, ring, with_alpha, HOVER_OVERLAY,
};

/// The pill's top left corner in its window. The window adds `space::XL` on
/// each side for the shadow.
const ORIGIN: Pos2 = Pos2::new(space::XL, space::XL);
/// Padding on the left, before the ring.
const PAD_LEFT: f32 = space::S;
/// Gap between two controls.
const CONTROL_GAP: f32 = space::XS;
/// The FigCraft Controls frame pads 2 px before its first button. It sits after
/// the text column's `size::PILL_GAP`.
const CONTROLS_INSET: f32 = 2.0;
/// The "Start break" button: a fixed 96 px wide capsule, `size::ROUND` high.
const START_BREAK_W: f32 = 96.0;
/// Glyph box of the round Play, Pause, Close and Skip buttons. FigCraft's
/// instances are 18 px (Expand uses `icon::M`). No token yet.
const GLYPH_BUTTON: f32 = 18.0;
/// How far controls slide while they fade in or out.
const SLIDE: f32 = space::XS;
/// Seed for the glass outline, so the pill keeps its hand-drawn shape.
const GLASS_SEED: u64 = 0x5049_4C4C_0000_0001;
/// How far the phase-end flash ring reaches past the body at its peak.
const FLASH_REACH: f32 = space::S;
/// The right-click menu sits this far right of the pill, top aligned with it
/// (FigCraft "Right-click menu": the popover starts 16 px after the pill).
const MENU_GAP: f32 = space::L;
/// Width of the menu panel. The FigCraft popover is 160 px. No token yet.
const MENU_W: f32 = 160.0;
/// Height of one menu row. The FigCraft rows are 36 px apart. No token yet.
const MENU_ROW: f32 = 36.0;
/// Space above the first row and below the last (FigCraft: 8 px each side).
const MENU_PAD: f32 = space::S;
/// Label inset from the menu's left edge (FigCraft: 16 px).
const MENU_LABEL_LEFT: f32 = space::L;
/// The menu panel's height: three rows and the padding around them.
const MENU_H: f32 = MENU_PAD * 2.0 + MENU_ROW * 3.0;

/// What the pill shows. [`pill_state`] picks it from the engine snapshot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PillState {
    /// Focus · Ready: play starts the block.
    Ready,
    /// Focus · Running, not hovered: just the time.
    Focus,
    /// Focus · Running, hovered: the controls slide in.
    FocusHover,
    /// Focus · Running or Paused with stop armed: the second click stops.
    Stop,
    /// Focus · Paused.
    Paused,
    /// Focus · Running in the last minute. The time stays red.
    AlmostDone,
    /// Break · Ready: a focus block just ended.
    TimeUp,
    /// Break · Running, not hovered.
    Break,
    /// Break · Running, hovered: pause and skip.
    BreakHover,
    /// Break · Paused.
    BreakPaused,
}

impl PillState {
    pub const ALL: [PillState; 10] = [
        PillState::Ready,
        PillState::Focus,
        PillState::FocusHover,
        PillState::Stop,
        PillState::Paused,
        PillState::AlmostDone,
        PillState::TimeUp,
        PillState::Break,
        PillState::BreakHover,
        PillState::BreakPaused,
    ];

    /// Whether the state has a small line under the time. Must agree with
    /// [`line_text`].
    pub fn has_line(self) -> bool {
        !matches!(self, PillState::Focus | PillState::FocusHover)
    }
}

/// A round control in the pill.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    /// Play, from Focus · Ready.
    Start,
    /// Pause while running, Play while paused.
    Toggle,
    /// First click arms the stop for `motion::ARMED`.
    Stop,
    /// The armed stop: the second click stops.
    StopArmed,
    /// Break skip: one click.
    Skip,
    /// Opens the window.
    Expand,
    /// "Start break", a text button in Time up.
    StartBreak,
}

/// Which controls a state shows. `hovered` matters only where the state's
/// look stays the same while the pointer is over it (AlmostDone keeps its red
/// time and gets the hover controls).
pub fn controls(state: PillState, hovered: bool) -> &'static [Control] {
    match state {
        PillState::Ready => &[Control::Start, Control::Expand],
        PillState::Focus | PillState::Break => &[],
        PillState::AlmostDone => {
            if hovered {
                &[Control::Toggle, Control::Stop, Control::Expand]
            } else {
                &[]
            }
        }
        PillState::FocusHover => &[Control::Toggle, Control::Stop, Control::Expand],
        PillState::Stop => &[Control::Toggle, Control::StopArmed, Control::Expand],
        PillState::Paused | PillState::BreakPaused => &[Control::Toggle, Control::Expand],
        PillState::TimeUp => &[Control::StartBreak, Control::Skip, Control::Expand],
        PillState::BreakHover => &[Control::Toggle, Control::Skip, Control::Expand],
    }
}

/// The state for this snapshot. `hovered` includes the 100 ms hold after the
/// pointer leaves; `armed` is the first click of the two-step stop.
pub fn pill_state(snapshot: &Snapshot, hovered: bool, armed: bool) -> PillState {
    match (snapshot.phase, snapshot.status) {
        (Phase::Focus, Status::Ready) => PillState::Ready,
        (Phase::Focus, Status::Paused) if armed => PillState::Stop,
        (Phase::Focus, Status::Paused) => PillState::Paused,
        (Phase::Focus, Status::Running) if armed => PillState::Stop,
        (Phase::Focus, Status::Running) if snapshot.warn => PillState::AlmostDone,
        (Phase::Focus, Status::Running) if hovered => PillState::FocusHover,
        (Phase::Focus, Status::Running) => PillState::Focus,
        (Phase::Break, Status::Ready) => PillState::TimeUp,
        (Phase::Break, Status::Running) if hovered => PillState::BreakHover,
        (Phase::Break, Status::Running) => PillState::Break,
        (Phase::Break, Status::Paused) => PillState::BreakPaused,
    }
}

/// Text widths the layout needs, measured with the loaded fonts (see
/// [`measure`]). Pure layout takes them as numbers so tests need no fonts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Widths {
    /// The time as it is shown now, in `type_::HEADLINE` with the font's natural
    /// digit spacing. Unused for "Time up!".
    pub time: f32,
    /// "Time up!" in `type_::HEADLINE`.
    pub headline: f32,
    /// The state's small line in `type_::MICRO`; 0 when there is none.
    pub line: f32,
}

/// The widest time the pill can show, in `type_::HEADLINE`: the widest `MM:SS`
/// the brand font gives for any second up to 120:00 (the longest focus block; see
/// `reference_widths_cover_the_brand_fonts`), rounded up to a whole pixel.
const REFERENCE_TIME: f32 = 84.0;

/// Widths the window is sized for: the brand fonts measured with egui (Montserrat
/// ExtraBold 24 for the time, Nunito Sans 11 for the line), each rounded up. The
/// test `reference_widths_cover_the_brand_fonts` checks them against egui's own
/// layout.
const REFERENCE: Widths = Widths {
    time: REFERENCE_TIME,
    headline: 120.0,
    line: 100.0,
};

/// Every rectangle of one pill state, in window coordinates.
#[derive(Clone, Debug, PartialEq)]
pub struct PillLayout {
    /// The glass body. Its height is `size::PILL_H`.
    pub body: Rect,
    /// The progress ring, `size::PILL_RING` square.
    pub ring: Rect,
    /// The big text: the time, or "Time up!".
    pub time: Rect,
    /// The small line under the time, when the state has one.
    pub line: Option<Rect>,
    /// One rectangle per control, left to right.
    pub controls: Vec<(Control, Rect)>,
}

impl PillLayout {
    /// The same layout with the body `width` wide. The ring and the text stay
    /// put; the controls move with the right edge, so they stay inside the
    /// glass while the width glides.
    pub fn with_width(&self, width: f32) -> PillLayout {
        let right = ORIGIN.x + width;
        let shift = Vec2::new(right - self.body.right(), 0.0);
        let mut out = self.clone();
        out.body = Rect::from_min_max(ORIGIN, Pos2::new(right, self.body.bottom()));
        for (_, rect) in &mut out.controls {
            *rect = rect.translate(shift);
        }
        out
    }
}

/// The rows of the right-click menu, top to bottom.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MenuItem {
    Expand,
    Settings,
    Quit,
}

const MENU_ITEMS: [MenuItem; 3] = [MenuItem::Expand, MenuItem::Settings, MenuItem::Quit];

/// The right-click menu's panel and its rows, in window coordinates.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuLayout {
    pub panel: Rect,
    pub rows: [(MenuItem, Rect); 3],
}

/// The menu beside a pill whose body is `body`.
pub fn menu_layout(body: Rect) -> MenuLayout {
    let panel = Rect::from_min_size(
        Pos2::new(body.right() + MENU_GAP, body.top()),
        Vec2::new(MENU_W, MENU_H),
    );
    let row = |index: usize| {
        let top = panel.top() + MENU_PAD + MENU_ROW * index as f32;
        Rect::from_min_size(Pos2::new(panel.left(), top), Vec2::new(MENU_W, MENU_ROW))
    };
    MenuLayout {
        panel,
        rows: [
            (MENU_ITEMS[0], row(0)),
            (MENU_ITEMS[1], row(1)),
            (MENU_ITEMS[2], row(2)),
        ],
    }
}

/// The rectangles that take pointer input: the pill body, and the menu while
/// it is open. The x11 thread shapes the window to these.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InputRects {
    pub body: Rect,
    pub menu: Option<Rect>,
}

impl Default for InputRects {
    fn default() -> Self {
        Self {
            body: default_body(),
            menu: None,
        }
    }
}

/// Every rectangle of `state`. `hovered` decides the controls of states whose
/// look does not change under the pointer.
pub fn pill_layout(state: PillState, hovered: bool, widths: Widths) -> PillLayout {
    let mid = ORIGIN.y + size::PILL_H / 2.0;
    let has_line = state.has_line();

    let big_w = if state == PillState::TimeUp {
        widths.headline
    } else {
        widths.time
    };
    let line_w = if has_line { widths.line } else { 0.0 };
    let big_h = type_::HEADLINE.line_height;
    let line_h = if has_line {
        type_::MICRO.line_height
    } else {
        0.0
    };

    let ring_left = ORIGIN.x + PAD_LEFT;
    let ring = Rect::from_center_size(
        Pos2::new(ring_left + size::PILL_RING / 2.0, mid),
        Vec2::splat(size::PILL_RING),
    );

    let text_left = ring.right() + size::PILL_GAP;
    let column_top = mid - (big_h + line_h) / 2.0;
    let time = Rect::from_min_size(Pos2::new(text_left, column_top), Vec2::new(big_w, big_h));
    let line = has_line.then(|| {
        Rect::from_min_size(
            Pos2::new(text_left, column_top + big_h),
            Vec2::new(line_w, line_h),
        )
    });

    let text_w = big_w.max(line_w);
    let listed = controls(state, hovered);
    let mut x = text_left + text_w;
    if !listed.is_empty() {
        x += size::PILL_GAP + CONTROLS_INSET;
    }
    let mut placed = Vec::with_capacity(listed.len());
    for (index, &control) in listed.iter().enumerate() {
        if index > 0 {
            x += CONTROL_GAP;
        }
        let (w, h) = control_size(control);
        placed.push((
            control,
            Rect::from_min_size(Pos2::new(x, mid - h / 2.0), Vec2::new(w, h)),
        ));
        x += w;
    }

    let right = x + size::PILL_END;
    PillLayout {
        body: Rect::from_min_max(ORIGIN, Pos2::new(right, ORIGIN.y + size::PILL_H)),
        ring,
        time,
        line,
        controls: placed,
    }
}

/// Size of a control. Round controls are `size::ROUND` square; "Start break" is
/// the fixed capsule.
fn control_size(control: Control) -> (f32, f32) {
    match control {
        Control::StartBreak => (START_BREAK_W, size::ROUND),
        _ => (size::ROUND, size::ROUND),
    }
}

/// The widest pill: every state, hovered or not, at the reference widths. The
/// window is this plus 48 px (`ui::pill_window_size`).
pub fn widest_pill() -> f32 {
    PillState::ALL
        .iter()
        .flat_map(|&state| [false, true].map(|hovered| (state, hovered)))
        .map(|(state, hovered)| pill_layout(state, hovered, REFERENCE).body.width())
        .fold(0.0, f32::max)
}

/// The ring's progress, 0..=1. Ready is 0, Time up is full, otherwise the share
/// of the block that has run.
pub fn progress(snapshot: &Snapshot, state: PillState) -> f32 {
    match state {
        PillState::Ready => 0.0,
        PillState::TimeUp => 1.0,
        _ if snapshot.total_secs == 0 => 0.0,
        _ => (1.0 - snapshot.remaining_secs as f32 / snapshot.total_secs as f32).clamp(0.0, 1.0),
    }
}

/// The small line of `state`, if it has one. `focus_min` is the focus length.
fn line_text(state: PillState, focus_min: u32) -> Option<String> {
    let text = match state {
        PillState::Ready => "Ready to focus".to_owned(),
        PillState::Focus | PillState::FocusHover => return None,
        PillState::Stop => "Click again to stop".to_owned(),
        PillState::Paused => "Paused".to_owned(),
        PillState::AlmostDone => "Almost done".to_owned(),
        PillState::TimeUp => format!("{focus_min} min of focus"),
        PillState::Break | PillState::BreakHover => "Short break".to_owned(),
        PillState::BreakPaused => "Break paused".to_owned(),
    };
    Some(text)
}

/// Colours and glyph of a state (the Pill page's table).
struct Style {
    ring: Color32,
    glyph: Icon,
    time: Color32,
    line: Color32,
}

fn style(state: PillState) -> Style {
    let ring = match state {
        PillState::Ready
        | PillState::Focus
        | PillState::FocusHover
        | PillState::Stop
        | PillState::AlmostDone
        | PillState::TimeUp => color::ACCENT,
        PillState::Break | PillState::BreakHover => color::ACCENT_SOFT,
        PillState::Paused | PillState::BreakPaused => color::TEXT_DISABLED,
    };
    let glyph = match state {
        PillState::Break | PillState::BreakHover | PillState::BreakPaused => Icon::Tomato,
        _ => Icon::TomatoFilled,
    };
    let time = match state {
        PillState::AlmostDone => color::TEXT_ACCENT,
        PillState::Paused | PillState::BreakPaused => color::TEXT_3,
        _ => color::INK,
    };
    let line = match state {
        PillState::Stop => color::TEXT_ACCENT,
        _ => color::TEXT_2,
    };
    Style {
        ring,
        glyph,
        time,
        line,
    }
}

/// Ease-out cubic: fast start, soft landing. `t` is clamped to 0..=1.
pub fn ease_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

/// A value that glides to its target over `motion::WIDTH`, from wherever it
/// was. Times are egui's input seconds.
#[derive(Clone, Copy, Debug)]
struct Glide {
    from: f32,
    to: f32,
    started: f64,
}

impl Glide {
    fn at(value: f32) -> Self {
        Self {
            from: value,
            to: value,
            started: 0.0,
        }
    }

    /// Starts a glide to `to` from the current value. A target that has not
    /// changed leaves the glide alone.
    fn aim(&mut self, to: f32, now: f64) {
        if to != self.to {
            self.from = self.value(now);
            self.to = to;
            self.started = now;
        }
    }

    fn value(&self, now: f64) -> f32 {
        let t = ((now - self.started) / f64::from(motion::WIDTH)) as f32;
        self.from + (self.to - self.from) * ease_out(t)
    }

    fn settled(&self, now: f64) -> bool {
        now - self.started >= f64::from(motion::WIDTH)
    }
}

/// A control that is fading in (it is in the layout) or out (it has just left
/// it). `rect` is where it was last drawn; `since` is egui's input time.
#[derive(Clone, Copy, Debug)]
struct Fade {
    control: Control,
    rect: Rect,
    since: f64,
    entering: bool,
}

/// Opacity and rightward offset of a fading control at `time`. Both kinds move
/// `SLIDE` px to the right at the start: an entering control slides left into
/// place, a leaving one slides right out of it.
fn fade_state(fade: &Fade, time: f64) -> (f32, f32) {
    let t = ((time - fade.since) / f64::from(motion::CONTROLS)) as f32;
    let eased = ease_out(t);
    if fade.entering {
        (eased, SLIDE * (1.0 - eased))
    } else {
        (1.0 - eased, SLIDE * eased)
    }
}

/// The pill's state between frames: glides, hover hold, armed stop, flash, the
/// controls' fades and the last layout (for hit tests and tests).
pub struct PillView {
    width: Option<Glide>,
    ring: Option<Glide>,
    state: PillState,
    layout: Option<PillLayout>,
    hover_lost_at: Option<f64>,
    last_click: Option<f64>,
    armed_until: Option<Instant>,
    flash_until: Option<Instant>,
    flash_phase: Phase,
    /// The right-click menu is open.
    menu: bool,
    /// The controls drawn last frame, with their rectangles.
    shown: Vec<(Control, Rect)>,
    fades: Vec<Fade>,
    created_at: Instant,
    shapes: ShapeCache,
    glass: GlassCache,
}

impl Default for PillView {
    fn default() -> Self {
        Self {
            width: None,
            ring: None,
            state: PillState::Ready,
            layout: None,
            hover_lost_at: None,
            last_click: None,
            armed_until: None,
            flash_until: None,
            flash_phase: Phase::Focus,
            menu: forced_menu(),
            shown: Vec::new(),
            fades: Vec::new(),
            created_at: Instant::now(),
            shapes: ShapeCache::new(),
            glass: GlassCache::new(),
        }
    }
}

impl PillView {
    /// Starts the phase-end flash for `phase`.
    pub fn flash(&mut self, phase: Phase) {
        self.flash_until = Some(Instant::now() + Duration::from_secs_f32(motion::FLASH));
        self.flash_phase = phase;
    }

    /// The pill's rectangle in its window, logical px. The x11 thread uses it as
    /// the input shape in Pill mode.
    pub fn input_rect(&self) -> Rect {
        self.layout
            .as_ref()
            .map_or_else(default_body, |layout| layout.body)
    }

    /// The pill body and, while the menu is open, the menu panel. The x11 thread
    /// shapes the window to these rectangles.
    pub fn input_rects(&self) -> InputRects {
        let body = self.input_rect();
        InputRects {
            body,
            menu: self.menu.then(|| menu_layout(body).panel),
        }
    }

    /// The window size wanted in Pill mode: `pill` (the pill window) grown to
    /// hold the open menu, so the window never cuts the menu off.
    pub fn window_size(&self, pill: Vec2) -> Vec2 {
        if !self.menu {
            return pill;
        }
        let panel = menu_layout(self.input_rect()).panel;
        Vec2::new(
            pill.x.max(panel.right() + space::XL),
            pill.y.max(panel.bottom() + space::XL),
        )
    }

    /// Whether the right-click menu is open.
    #[cfg(test)]
    pub fn menu_open(&self) -> bool {
        self.menu
    }

    /// Closes the right-click menu, if it is open.
    pub fn close_menu(&mut self) {
        self.menu = false;
    }
}

fn default_body() -> Rect {
    Rect::from_min_size(ORIGIN, Vec2::new(widest_pill(), size::PILL_H))
}

/// Text widths measured with the fonts the frame has loaded. The time is the one
/// `draw_text` will paint, so the pill is exactly as wide as its text.
fn measure(ui: &mut egui::Ui, state: PillState, snapshot: &Snapshot, focus_min: u32) -> Widths {
    let time = if state == PillState::TimeUp {
        0.0
    } else {
        countdown::text_width(ui, &format_time(snapshot.remaining_secs), &type_::HEADLINE)
    };
    let headline = countdown::text_width(ui, "Time up!", &type_::HEADLINE);
    let line = line_text(state, focus_min)
        .map_or(0.0, |text| countdown::text_width(ui, &text, &type_::MICRO));
    Widths {
        time,
        headline,
        line,
    }
}

fn format_time(seconds: u32) -> String {
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

fn accent(phase: Phase) -> Color32 {
    match phase {
        Phase::Focus => color::ACCENT,
        Phase::Break => color::ACCENT_SOFT,
    }
}

/// Debug builds only: `TAMATISI_DEBUG_HOVER=1` makes the pill count as hovered,
/// so the hover states can be captured without a pointer. Release builds have
/// neither the variable nor the check.
#[cfg(debug_assertions)]
fn forced_hover() -> bool {
    std::env::var_os("TAMATISI_DEBUG_HOVER").is_some()
}

#[cfg(not(debug_assertions))]
fn forced_hover() -> bool {
    false
}

/// Debug builds only: `TAMATISI_DEBUG_ARMED=1` keeps the pill's stop armed, so
/// the "Stop?" state can be captured. The Timer screen's own debug arm does not
/// reach the pill.
#[cfg(debug_assertions)]
fn forced_armed() -> bool {
    std::env::var_os("TAMATISI_DEBUG_ARMED").is_some()
}

#[cfg(not(debug_assertions))]
fn forced_armed() -> bool {
    false
}

/// Debug builds only: `TAMATISI_DEBUG_MENU=1` starts with the right-click menu
/// open, so it can be captured for the design comparison. Clicks cannot be
/// driven on the maintainer's Wayland session.
#[cfg(debug_assertions)]
fn forced_menu() -> bool {
    std::env::var_os("TAMATISI_DEBUG_MENU").is_some()
}

#[cfg(not(debug_assertions))]
fn forced_menu() -> bool {
    false
}

/// Hover with the 100 ms hold: true while the pointer is over the body and
/// for `motion::HOVER_HOLD` after it leaves.
fn hovered(ctx: &egui::Context, view: &mut PillView, time: f64) -> bool {
    if forced_hover() {
        return true;
    }
    let over = ctx
        .pointer_hover_pos()
        .is_some_and(|pos| view.input_rect().contains(pos));
    if over {
        view.hover_lost_at = None;
    } else if view.hover_lost_at.is_none() {
        view.hover_lost_at = Some(time);
    }
    over || view
        .hover_lost_at
        .is_some_and(|at| time - at < f64::from(motion::HOVER_HOLD))
}

/// Draws the pill and returns the actions of this frame, in order. Most frames
/// have none; a menu row can emit two (Settings… expands, then opens Settings).
pub fn show(
    ui: &mut egui::Ui,
    snapshot: &Snapshot,
    focus_min: u32,
    view: &mut PillView,
) -> Vec<Action> {
    let ctx = ui.ctx().clone();
    let now = Instant::now();
    let time = ctx.input(|input| input.time);

    let reveal = (now.saturating_duration_since(view.created_at).as_secs_f32() / motion::REVEAL)
        .clamp(0.0, 1.0);
    // Multiplies, so the mode-switch fade (set by the caller) still applies.
    ui.multiply_opacity(reveal);
    expire(view, snapshot, now);

    let hover = hovered(&ctx, view, time);
    let armed = view.armed_until.is_some() || forced_armed();
    let state = pill_state(snapshot, hover, armed);
    view.state = state;
    let target = pill_layout(state, hover, measure(ui, state, snapshot, focus_min));
    let (layout, progress, settled) = glide(view, &target, progress(snapshot, state), time);
    view.layout = Some(layout.clone());
    track_controls(view, &layout, time);
    // Before this frame's input, so the right-click that opens the menu is not
    // itself a dismissal.
    if view.menu && menu_dismissed(&ctx, &layout) {
        view.menu = false;
    }

    let style = style(state);
    let painter = ui.painter().clone();
    paint_flash(&painter, layout.body, view, now);
    glass::pill(
        &painter,
        layout.body,
        GLASS_SEED,
        Look::Frost,
        &mut view.glass,
    );
    let _ = ring::ring(
        ui,
        layout.ring,
        progress,
        style.ring,
        style.glyph,
        &mut view.shapes,
    );
    draw_text(ui, &layout, state, snapshot, focus_min, &style);

    // The body is registered before the controls, so the controls win clicks
    // where they overlap it.
    let mut actions: Vec<Action> = body_input(&ctx, ui, &layout, view, time)
        .into_iter()
        .collect();
    for &(control, rect) in &layout.controls {
        let (alpha, dx) = view
            .fades
            .iter()
            .find(|fade| fade.entering && fade.control == control)
            .map_or((1.0, 0.0), |fade| fade_state(fade, time));
        let rect = rect.translate(Vec2::new(dx, 0.0));
        if let Some(clicked) = draw_faded(ui, view, control, rect, (alpha, true), snapshot, now) {
            actions.push(clicked);
        }
    }
    // A leaving control is drawn but cannot be clicked: it is on its way out.
    let leaving: Vec<Fade> = view
        .fades
        .iter()
        .copied()
        .filter(|fade| !fade.entering)
        .collect();
    for fade in leaving {
        let (alpha, dx) = fade_state(&fade, time);
        let rect = fade.rect.translate(Vec2::new(dx, 0.0));
        draw_faded(ui, view, fade.control, rect, (alpha, false), snapshot, now);
    }

    if view.menu {
        if let Some(item) = draw_menu(ui, layout.body) {
            actions.extend(menu_actions(item));
        }
    }
    // Any action ends the menu: it has done its job.
    if !actions.is_empty() {
        view.menu = false;
    }

    let holding = view
        .hover_lost_at
        .is_some_and(|at| time - at < f64::from(motion::HOVER_HOLD));
    let animating = reveal < 1.0
        || !settled
        || !view.fades.is_empty()
        || view.flash_until.is_some()
        || view.armed_until.is_some()
        || holding;
    if animating {
        ctx.request_repaint_after(Duration::from_millis(16));
    }

    actions
}

/// Whether this frame closes the open menu: Esc, or a press outside both the
/// body and the menu.
fn menu_dismissed(ctx: &egui::Context, layout: &PillLayout) -> bool {
    let panel = menu_layout(layout.body).panel;
    ctx.input(|input| {
        let escape = input.key_pressed(egui::Key::Escape);
        let pressed = input.pointer.button_pressed(egui::PointerButton::Primary)
            || input.pointer.button_pressed(egui::PointerButton::Secondary);
        let outside = input
            .pointer
            .interact_pos()
            .is_some_and(|pos| !layout.body.contains(pos) && !panel.contains(pos));
        escape || (pressed && outside)
    })
}

/// The actions a menu row emits. Settings… expands first, so the window is in
/// Window mode when the Settings screen opens.
fn menu_actions(item: MenuItem) -> Vec<Action> {
    match item {
        MenuItem::Expand => vec![Action::Expand],
        MenuItem::Settings => vec![Action::Expand, Action::Go(Screen::Settings)],
        MenuItem::Quit => vec![Action::Quit],
    }
}

fn menu_label(item: MenuItem) -> &'static str {
    match item {
        MenuItem::Expand => "Expand",
        MenuItem::Settings => "Settings…",
        MenuItem::Quit => "Quit",
    }
}

/// Paints the menu beside the pill (Paper, radius `radius::S`, the raised
/// shadow) and returns the row clicked this frame, if any.
fn draw_menu(ui: &mut egui::Ui, body: Rect) -> Option<MenuItem> {
    let layout = menu_layout(body);
    let painter = ui.painter().clone();
    painter.add(shadow::RAISED.as_shape(layout.panel, radius::S));
    painter.rect_filled(layout.panel, radius::S, color::PAPER);

    let mut clicked = None;
    for (item, rect) in layout.rows {
        let id = ui.make_persistent_id(("pill-menu", item));
        let response = ui.interact(rect, id, Sense::click());
        point_cursor(ui, &response);
        if response.hovered() {
            let tint = with_alpha(color::INK, HOVER_OVERLAY);
            painter.rect_filled(rect.shrink2(Vec2::new(space::XS, 0.0)), radius::S, tint);
        }
        painter.text(
            rect.left_center() + Vec2::new(MENU_LABEL_LEFT, 0.0),
            Align2::LEFT_CENTER,
            menu_label(item),
            type_::BODY.font_id(),
            color::INK,
        );
        if response.clicked() {
            clicked = Some(item);
        }
    }
    clicked
}

/// Clears the armed stop on Ready and in a break, and the timers that ran out.
fn expire(view: &mut PillView, snapshot: &Snapshot, now: Instant) {
    if snapshot.phase == Phase::Break || snapshot.status == Status::Ready {
        view.armed_until = None;
    }
    if view.armed_until.is_some_and(|until| now >= until) {
        view.armed_until = None;
    }
    if view.flash_until.is_some_and(|until| now >= until) {
        view.flash_until = None;
    }
}

/// Glides the body width and the ring towards this frame's targets. Returns the
/// layout at the glided width, the ring's progress and whether both have settled.
fn glide(
    view: &mut PillView,
    target: &PillLayout,
    progress_target: f32,
    time: f64,
) -> (PillLayout, f32, bool) {
    let width_glide = view
        .width
        .get_or_insert_with(|| Glide::at(target.body.width()));
    width_glide.aim(target.body.width(), time);
    let width = width_glide.value(time);
    let mut settled = width_glide.settled(time);

    let ring_glide = view.ring.get_or_insert_with(|| Glide::at(progress_target));
    ring_glide.aim(progress_target, time);
    let progress = ring_glide.value(time).clamp(0.0, 1.0);
    settled &= ring_glide.settled(time);

    (target.with_width(width), progress, settled)
}

/// The big text (the time, or "Time up!") and the small line, left aligned in
/// the text column.
fn draw_text(
    ui: &mut egui::Ui,
    layout: &PillLayout,
    state: PillState,
    snapshot: &Snapshot,
    focus_min: u32,
    style: &Style,
) {
    if state == PillState::TimeUp {
        ui.painter().text(
            layout.time.left_center(),
            Align2::LEFT_CENTER,
            "Time up!",
            type_::HEADLINE.font_id(),
            style.time,
        );
    } else {
        countdown::countdown(
            ui,
            &format_time(snapshot.remaining_secs),
            &type_::HEADLINE,
            style.time,
            layout.time.center(),
        );
    }
    if let (Some(rect), Some(text)) = (layout.line, line_text(state, focus_min)) {
        ui.painter().text(
            rect.left_center(),
            Align2::LEFT_CENTER,
            text,
            type_::MICRO.font_id(),
            style.line,
        );
    }
}

/// The body's own input: drag starts a move, two clicks expand, and right-click
/// opens the menu. A drag is never half of a double-click.
fn body_input(
    ctx: &egui::Context,
    ui: &egui::Ui,
    layout: &PillLayout,
    view: &mut PillView,
    time: f64,
) -> Option<Action> {
    let response = ui.interact(
        layout.body,
        ui.make_persistent_id("pill"),
        Sense::click_and_drag(),
    );
    let mut action = None;
    if response.drag_started() {
        view.last_click = None;
        action = Some(Action::Drag);
    }
    if response.clicked() {
        if ui::is_double_click(view.last_click, time) {
            view.last_click = None;
            action = Some(Action::Expand);
        } else {
            view.last_click = Some(time);
        }
    }
    let secondary = ctx.input(|input| input.pointer.button_clicked(egui::PointerButton::Secondary));
    if secondary
        && ctx
            .pointer_interact_pos()
            .is_some_and(|pos| layout.body.contains(pos))
    {
        view.menu = true;
    }
    action
}

/// The phase-end flash for `motion::FLASH`: a hand-drawn pen ring in the phase
/// colour that swells out from the body and fades, like the Echo line.
fn paint_flash(painter: &egui::Painter, body: Rect, view: &PillView, now: Instant) {
    let Some(until) = view.flash_until else {
        return;
    };
    let t = 1.0 - until.saturating_duration_since(now).as_secs_f32() / motion::FLASH;
    let glow = flash_envelope(t);
    if glow > 0.0 {
        let reach = FLASH_REACH * glow;
        painter.rect_stroke(
            body.expand(reach),
            body.height() / 2.0 + reach,
            Stroke::new(brush::WIDTH, with_alpha(accent(view.flash_phase), glow)),
            StrokeKind::Middle,
        );
    }
}

/// Keeps `view.shown` and the fades in step with the controls of this frame. A
/// control that appears starts a fade in; one that goes starts a fade out from
/// where it was drawn. Fades past `motion::CONTROLS` are dropped.
fn track_controls(view: &mut PillView, layout: &PillLayout, time: f64) {
    let previous = std::mem::take(&mut view.shown);
    for &(control, rect) in &previous {
        if !layout.controls.iter().any(|(c, _)| *c == control) {
            view.fades.retain(|fade| fade.control != control);
            view.fades.push(Fade {
                control,
                rect,
                since: time,
                entering: false,
            });
        }
    }
    for &(control, rect) in &layout.controls {
        if !previous.iter().any(|(c, _)| *c == control) {
            view.fades.retain(|fade| fade.control != control);
            view.fades.push(Fade {
                control,
                rect,
                since: time,
                entering: true,
            });
        }
    }
    view.shown.clone_from(&layout.controls);
    view.fades
        .retain(|fade| time - fade.since < f64::from(motion::CONTROLS));
}

/// Draws one control, faded to `alpha`, and returns the action its click makes.
/// A control that is not `live` (it is leaving) is drawn but takes no input.
fn draw_faded(
    ui: &mut egui::Ui,
    view: &mut PillView,
    control: Control,
    rect: Rect,
    (alpha, live): (f32, bool),
    snapshot: &Snapshot,
    now: Instant,
) -> Option<Action> {
    ui.scope(|ui| {
        if alpha < 1.0 {
            ui.multiply_opacity(alpha);
        }
        ui.add_enabled_ui(live, |ui| {
            draw_control(ui, view, control, rect, snapshot, now)
        })
        .inner
    })
    .inner
}

/// Draws one control and returns the action its click makes. The two-step
/// stop arms on the first click and emits `Stop` on the second.
fn draw_control(
    ui: &mut egui::Ui,
    view: &mut PillView,
    control: Control,
    rect: Rect,
    snapshot: &Snapshot,
    now: Instant,
) -> Option<Action> {
    let paused = snapshot.status == Status::Paused;
    let shapes = &mut view.shapes;
    let mut round = |ui: &mut egui::Ui, kind: Round, symbol: Icon, glyph: f32| {
        ui.scope_builder(UiBuilder::new().max_rect(rect), |ui| {
            round_button::round_button_with_glyph(ui, kind, symbol, size::ROUND, glyph, shapes)
        })
        .inner
    };

    match control {
        Control::Start => round(ui, Round::Filled, Icon::Play, GLYPH_BUTTON)
            .clicked()
            .then_some(Action::Start),
        Control::Toggle => {
            let (symbol, action) = if paused {
                (Icon::Play, Action::Resume)
            } else {
                (Icon::Pause, Action::Pause)
            };
            round(ui, Round::Filled, symbol, GLYPH_BUTTON)
                .clicked()
                .then_some(action)
        }
        Control::Stop => {
            if round(ui, Round::Outline, Icon::Close, GLYPH_BUTTON).clicked() {
                view.armed_until = Some(now + Duration::from_secs_f32(motion::ARMED));
            }
            None
        }
        Control::StopArmed => {
            if round(ui, Round::Armed, Icon::Close, GLYPH_BUTTON).clicked() {
                view.armed_until = None;
                Some(Action::Stop)
            } else {
                None
            }
        }
        Control::Skip => round(ui, Round::Outline, Icon::Skip, GLYPH_BUTTON)
            .clicked()
            .then_some(Action::Skip),
        Control::Expand => round(ui, Round::Ghost, Icon::Expand, icon::M)
            .clicked()
            .then_some(Action::Expand),
        Control::StartBreak => {
            let clicked = ui
                .scope_builder(UiBuilder::new().max_rect(rect), |ui| {
                    start_break_button(ui, shapes)
                })
                .inner
                .clicked();
            clicked.then_some(Action::Start)
        }
    }
}

/// The "Start break" capsule: the hand-drawn Primary blob the text buttons use,
/// at the fixed size, with the label centred in Paper.
fn start_break_button(ui: &mut egui::Ui, cache: &mut ShapeCache) -> Response {
    let size = Vec2::new(START_BREAK_W, size::ROUND);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    point_cursor(ui, &response);
    let pixels = ppp(ui);
    let painter = ui.painter().clone();
    let blob = capsule_fill(cache, "pill.start-break", size, pixels, color::ACCENT);
    paint_mesh(&painter, &blob, rect.center(), 1.0);
    if response.hovered() {
        let overlay = with_alpha(color::INK, HOVER_OVERLAY);
        let tint = capsule_fill(cache, "pill.start-break.hover", size, pixels, overlay);
        paint_mesh(&painter, &tint, rect.center(), 1.0);
    }
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        "Start break",
        type_::CAPTION.font_id(),
        color::ON_ACCENT,
    );
    focus_ring(ui, &response, rect, radius::FULL);
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widgets::test_support;
    use eframe::egui::Event;

    /// The widths the measured fonts give (see `REFERENCE`): a time of about
    /// 4 digits and a colon, and the other texts.
    fn measured() -> Widths {
        Widths {
            time: 74.0,
            headline: 110.9,
            line: 90.6,
        }
    }

    fn snap(phase: Phase, status: Status, remaining: u32, total: u32, warn: bool) -> Snapshot {
        Snapshot {
            phase,
            status,
            remaining_secs: remaining,
            total_secs: total,
            warn,
        }
    }

    fn focus_running() -> Snapshot {
        snap(Phase::Focus, Status::Running, 1044, 1500, false)
    }

    #[test]
    fn widths_are_stable_across_calls_for_every_state() {
        for state in PillState::ALL {
            for hovered in [false, true] {
                let first = pill_layout(state, hovered, measured());
                let second = pill_layout(state, hovered, measured());
                assert_eq!(first, second, "{state:?} hovered={hovered}");
                assert_eq!(first.body.width(), second.body.width());
            }
        }
    }

    #[test]
    fn progress_clamps_to_the_unit_range() {
        // More time left than the block has: the ring is empty, not negative.
        assert_eq!(
            progress(
                &snap(Phase::Focus, Status::Running, 2000, 1500, false),
                PillState::Focus
            ),
            0.0
        );
        // Nothing left: full.
        assert_eq!(
            progress(
                &snap(Phase::Focus, Status::Running, 0, 1500, false),
                PillState::Focus
            ),
            1.0
        );
        // A zero-length block must not divide by zero.
        assert_eq!(
            progress(
                &snap(Phase::Focus, Status::Running, 0, 0, false),
                PillState::Focus
            ),
            0.0
        );
        // Ready is empty whatever the snapshot says; Time up is full.
        assert_eq!(progress(&focus_running(), PillState::Ready), 0.0);
        assert_eq!(
            progress(
                &snap(Phase::Break, Status::Ready, 300, 300, false),
                PillState::TimeUp
            ),
            1.0
        );
        let half = progress(
            &snap(Phase::Focus, Status::Running, 750, 1500, false),
            PillState::Focus,
        );
        assert!((half - 0.5).abs() < 1e-6);
    }

    #[test]
    fn widest_pill_is_at_least_every_state_width() {
        let widest = widest_pill();
        for widths in [REFERENCE, measured()] {
            for state in PillState::ALL {
                for hovered in [false, true] {
                    let width = pill_layout(state, hovered, widths).body.width();
                    assert!(
                        widest >= width,
                        "{state:?} hovered={hovered} is {width} wide, widest is {widest}"
                    );
                }
            }
        }
    }

    #[test]
    fn reference_widths_cover_the_brand_fonts() {
        // The window is sized from REFERENCE, so the fonts egui lays out with
        // must fit inside it. Every second up to 120:00 (the longest focus block)
        // is measured, so every time the pill can show is covered.
        let ctx = test_support::ctx();
        let mut widest_time = 0.0_f32;
        let mut states = Vec::new();
        test_support::frame(&ctx, Vec2::new(900.0, 200.0), 0.0, Vec::new(), |ui| {
            widest_time = (0..=120 * 60)
                .map(|seconds| countdown::text_width(ui, &format_time(seconds), &type_::HEADLINE))
                .fold(0.0, f32::max);
            states = PillState::ALL
                .iter()
                .map(|&state| {
                    measure(
                        ui,
                        state,
                        &snap(Phase::Focus, Status::Running, 1044, 1500, false),
                        25,
                    )
                })
                .collect();
        });
        assert!(
            REFERENCE.time >= widest_time,
            "the widest time is {widest_time}, REFERENCE.time is {}",
            REFERENCE.time
        );
        assert!(
            REFERENCE.time < widest_time + 1.0,
            "REFERENCE.time {} is not a whole-pixel round-up of {widest_time}",
            REFERENCE.time
        );
        for widths in states {
            assert!(REFERENCE.headline >= widths.headline, "{widths:?}");
            assert!(REFERENCE.line >= widths.line, "{widths:?}");
        }
    }

    #[test]
    fn pill_state_table() {
        let s = |phase, status, warn| snap(phase, status, 600, 1500, warn);
        let run = |warn| s(Phase::Focus, Status::Running, warn);
        assert_eq!(
            pill_state(&s(Phase::Focus, Status::Ready, false), false, false),
            PillState::Ready
        );
        assert_eq!(pill_state(&run(false), false, false), PillState::Focus);
        assert_eq!(pill_state(&run(false), true, false), PillState::FocusHover);
        assert_eq!(pill_state(&run(true), false, false), PillState::AlmostDone);
        assert_eq!(pill_state(&run(true), true, false), PillState::AlmostDone);
        assert_eq!(pill_state(&run(false), false, true), PillState::Stop);
        assert_eq!(
            pill_state(&s(Phase::Focus, Status::Paused, false), false, false),
            PillState::Paused
        );
        assert_eq!(
            pill_state(&s(Phase::Focus, Status::Paused, false), false, true),
            PillState::Stop
        );
        assert_eq!(
            pill_state(&s(Phase::Break, Status::Ready, false), false, false),
            PillState::TimeUp
        );
        assert_eq!(
            pill_state(&s(Phase::Break, Status::Running, false), false, false),
            PillState::Break
        );
        assert_eq!(
            pill_state(&s(Phase::Break, Status::Running, false), true, false),
            PillState::BreakHover
        );
        assert_eq!(
            pill_state(&s(Phase::Break, Status::Paused, false), false, false),
            PillState::BreakPaused
        );
    }

    #[test]
    fn controls_follow_the_table() {
        use Control::*;
        assert_eq!(controls(PillState::Ready, false), &[Start, Expand]);
        assert_eq!(controls(PillState::Focus, true), &[] as &[Control]);
        assert_eq!(
            controls(PillState::FocusHover, false),
            &[Toggle, Stop, Expand]
        );
        assert_eq!(
            controls(PillState::Stop, false),
            &[Toggle, StopArmed, Expand]
        );
        assert_eq!(controls(PillState::Paused, false), &[Toggle, Expand]);
        assert_eq!(controls(PillState::AlmostDone, false), &[] as &[Control]);
        assert_eq!(
            controls(PillState::AlmostDone, true),
            &[Toggle, Stop, Expand]
        );
        assert_eq!(
            controls(PillState::TimeUp, false),
            &[StartBreak, Skip, Expand]
        );
        assert_eq!(controls(PillState::Break, false), &[] as &[Control]);
        assert_eq!(
            controls(PillState::BreakHover, false),
            &[Toggle, Skip, Expand]
        );
        assert_eq!(controls(PillState::BreakPaused, false), &[Toggle, Expand]);
    }

    #[test]
    fn line_exists_exactly_where_the_text_says_so() {
        for state in PillState::ALL {
            assert_eq!(
                state.has_line(),
                line_text(state, 25).is_some(),
                "{state:?}"
            );
        }
        assert_eq!(
            line_text(PillState::TimeUp, 25).as_deref(),
            Some("25 min of focus")
        );
    }

    #[test]
    fn body_sits_at_the_origin_at_pill_height() {
        for state in PillState::ALL {
            let body = pill_layout(state, true, measured()).body;
            assert_eq!(body.min, Pos2::new(24.0, 24.0), "{state:?}");
            assert_eq!(body.height(), size::PILL_H, "{state:?}");
        }
    }

    #[test]
    fn width_hugs_the_content() {
        // The time is 80 wide and the small line "Ready to focus" 72.7, so the
        // time sets the text column.
        let widths = Widths {
            time: 80.0,
            headline: 120.0,
            line: 72.7,
        };
        // Ready: 8 pad, 40 ring, 10 gap, 80 text, 10 gap, 2 inset, Play and
        // Expand (32 + 4 + 32), 14 pad.
        let ready = pill_layout(PillState::Ready, false, widths);
        assert_eq!(
            ready.body.width(),
            8.0 + 40.0 + 10.0 + 80.0 + 10.0 + 2.0 + 68.0 + 14.0
        );
        // Focus has no controls, so the right pad follows the text directly.
        let focus = pill_layout(PillState::Focus, false, widths);
        assert_eq!(focus.body.width(), 8.0 + 40.0 + 10.0 + 80.0 + 14.0);
        // A narrower time (say "04:12" against "88:88") narrows the body.
        let narrower = Widths {
            time: 70.0,
            ..widths
        };
        assert_eq!(
            pill_layout(PillState::Focus, false, narrower).body.width(),
            focus.body.width() - 10.0
        );
        assert!(focus.body.width() < ready.body.width());
        assert!(ready.line.is_some() && focus.line.is_none());
    }

    #[test]
    fn contents_stay_inside_the_body_and_keep_their_padding() {
        for state in PillState::ALL {
            let layout = pill_layout(state, true, measured());
            let body = layout.body;
            assert_eq!(layout.ring.left(), body.left() + PAD_LEFT, "{state:?}");
            assert!(layout.time.left() >= layout.ring.right(), "{state:?}");
            if let Some((_, last)) = layout.controls.last() {
                assert!(
                    (body.right() - last.right() - size::PILL_END).abs() < 1e-3,
                    "{state:?}"
                );
                assert!(last.right() <= body.right(), "{state:?}");
            }
        }
    }

    #[test]
    fn with_width_keeps_the_text_and_moves_the_controls() {
        let layout = pill_layout(PillState::FocusHover, true, measured());
        let wider = layout.with_width(layout.body.width() + 20.0);
        assert_eq!(wider.ring, layout.ring);
        assert_eq!(wider.time, layout.time);
        assert_eq!(wider.body.width(), layout.body.width() + 20.0);
        for ((_, a), (_, b)) in layout.controls.iter().zip(&wider.controls) {
            assert!((b.left() - a.left() - 20.0).abs() < 1e-3);
        }
    }

    #[test]
    fn glide_eases_out_over_the_width_duration() {
        let mut glide = Glide::at(100.0);
        glide.aim(200.0, 1.0);
        let duration = f64::from(motion::WIDTH);
        assert_eq!(glide.value(1.0), 100.0);
        // Past the midpoint of the time, ease-out has covered more than half.
        let half = glide.value(1.0 + duration / 2.0) - 100.0;
        assert!(
            half > 50.0,
            "ease-out is ahead of linear at the midpoint: {half}"
        );
        // Past the end the value is the target (the clamp absorbs float error).
        assert_eq!(glide.value(1.0 + duration + 0.1), 200.0);
        assert!(glide.settled(1.0 + duration + 0.1));
        assert!(!glide.settled(1.0 + duration / 2.0));
        // Aiming at the same target again restarts nothing.
        glide.aim(200.0, 1.1);
        assert_eq!(glide.started, 1.0);
        assert_eq!(ease_out(0.0), 0.0);
        assert_eq!(ease_out(1.0), 1.0);
    }

    // ----- drawing and interaction (the UI harness) -----

    /// One frame; the action it emitted, which must be at most one.
    fn frame(
        ctx: &egui::Context,
        snapshot: &Snapshot,
        view: &mut PillView,
        time: f64,
        events: Vec<Event>,
    ) -> Option<Action> {
        let mut actions = frame_all(ctx, snapshot, view, time, events);
        assert!(actions.len() <= 1, "more than one action: {actions:?}");
        actions.pop()
    }

    /// One frame; every action it emitted, in order.
    fn frame_all(
        ctx: &egui::Context,
        snapshot: &Snapshot,
        view: &mut PillView,
        time: f64,
        events: Vec<Event>,
    ) -> Vec<Action> {
        // Wide and tall enough for the widest pill with the menu open beside it.
        let size = Vec2::new(
            widest_pill() + 48.0 + MENU_GAP + MENU_W,
            (ORIGIN.y + MENU_H + space::XL).max(size::PILL_H + 48.0),
        );
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            time: Some(time),
            events,
            ..Default::default()
        };
        let mut actions = Vec::new();
        let mut output = ctx.run_ui(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                actions = show(ui, snapshot, 25, view);
            });
        });
        output.textures_delta.clear();
        actions
    }

    fn settle(ctx: &egui::Context, snapshot: &Snapshot, view: &mut PillView) {
        for step in 0..20 {
            frame(ctx, snapshot, view, f64::from(step) * 0.1, Vec::new());
        }
    }

    fn control_at(view: &PillView, control: Control) -> Rect {
        let layout = view.layout.as_ref().expect("a frame ran");
        layout
            .controls
            .iter()
            .find(|(c, _)| *c == control)
            .unwrap_or_else(|| panic!("no {control:?} in {:?}", view.state))
            .1
    }

    fn click(pos: Pos2, pressed: bool) -> Event {
        Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::default(),
        }
    }

    fn click_events(pos: Pos2) -> Vec<Event> {
        vec![
            Event::PointerMoved(pos),
            click(pos, true),
            click(pos, false),
        ]
    }

    #[test]
    fn start_button_emits_start() {
        let ctx = test_support::ctx();
        let snapshot = snap(Phase::Focus, Status::Ready, 1500, 1500, false);
        let mut view = PillView::default();
        settle(&ctx, &snapshot, &mut view);
        assert_eq!(view.state, PillState::Ready);

        let pos = control_at(&view, Control::Start).center();
        let action = frame(&ctx, &snapshot, &mut view, 2.5, click_events(pos));
        assert_eq!(action, Some(Action::Start));
    }

    #[test]
    fn skip_in_a_break_emits_skip_at_once() {
        let ctx = test_support::ctx();
        let snapshot = snap(Phase::Break, Status::Running, 240, 300, false);
        let mut view = PillView::default();
        let hover = Pos2::new(60.0, 52.0);
        for step in 0..20 {
            frame(
                &ctx,
                &snapshot,
                &mut view,
                f64::from(step) * 0.1,
                vec![Event::PointerMoved(hover)],
            );
        }
        assert_eq!(view.state, PillState::BreakHover);

        let pos = control_at(&view, Control::Skip).center();
        let action = frame(&ctx, &snapshot, &mut view, 2.5, click_events(pos));
        assert_eq!(action, Some(Action::Skip));
    }

    #[test]
    fn stop_button_arms_then_stops() {
        let ctx = test_support::ctx();
        let snapshot = focus_running();
        let mut view = PillView::default();
        let hover = Pos2::new(60.0, 52.0);
        for step in 0..20 {
            frame(
                &ctx,
                &snapshot,
                &mut view,
                f64::from(step) * 0.1,
                vec![Event::PointerMoved(hover)],
            );
        }
        assert_eq!(view.state, PillState::FocusHover);

        let stop = control_at(&view, Control::Stop).center();
        let action = frame(&ctx, &snapshot, &mut view, 2.5, click_events(stop));
        assert_eq!(action, None);
        assert!(view.armed_until.is_some());

        // The armed state is drawn on the next frame. Its wider line glides the
        // controls, so let the glide settle before the second click.
        for step in 0..8 {
            frame(
                &ctx,
                &snapshot,
                &mut view,
                2.6 + f64::from(step) * 0.05,
                vec![Event::PointerMoved(stop)],
            );
        }
        assert_eq!(view.state, PillState::Stop);

        let stop = control_at(&view, Control::StopArmed).center();
        let action = frame(&ctx, &snapshot, &mut view, 3.5, click_events(stop));
        assert_eq!(action, Some(Action::Stop));
        assert!(view.armed_until.is_none());
    }

    #[test]
    fn phase_change_clears_armed_stop() {
        let ctx = test_support::ctx();
        let snapshot = snap(Phase::Break, Status::Ready, 300, 300, false);
        let mut view = PillView {
            armed_until: Some(Instant::now() + Duration::from_secs(2)),
            ..PillView::default()
        };
        frame(&ctx, &snapshot, &mut view, 0.1, Vec::new());
        assert!(view.armed_until.is_none());
    }

    fn secondary_click(pos: Pos2) -> Vec<Event> {
        let press = |pressed| Event::PointerButton {
            pos,
            button: egui::PointerButton::Secondary,
            pressed,
            modifiers: egui::Modifiers::default(),
        };
        vec![Event::PointerMoved(pos), press(true), press(false)]
    }

    /// Centre of a menu row, in window coordinates.
    fn row_centre(view: &PillView, item: MenuItem) -> Pos2 {
        let layout = view.layout.as_ref().expect("a frame ran");
        menu_layout(layout.body)
            .rows
            .iter()
            .find(|(row, _)| *row == item)
            .expect("every item has a row")
            .1
            .center()
    }

    /// A quiet pill with the menu open: the right-click has been drawn.
    fn with_menu_open(ctx: &egui::Context, snapshot: &Snapshot) -> PillView {
        let mut view = PillView::default();
        settle(ctx, snapshot, &mut view);
        let on_body = view.layout.as_ref().expect("a frame ran").ring.center();
        let opened = frame_all(ctx, snapshot, &mut view, 2.0, secondary_click(on_body));
        assert!(
            opened.is_empty(),
            "opening the menu emits nothing: {opened:?}"
        );
        assert!(view.menu_open());
        // One more frame so the menu is drawn and its rows are known.
        frame_all(ctx, snapshot, &mut view, 2.1, Vec::new());
        view
    }

    #[test]
    fn right_click_opens_the_menu_and_quit_item_emits_quit() {
        let ctx = test_support::ctx();
        let snapshot = snap(Phase::Focus, Status::Ready, 1500, 1500, false);
        let mut view = with_menu_open(&ctx, &snapshot);
        let quit = row_centre(&view, MenuItem::Quit);
        let actions = frame_all(&ctx, &snapshot, &mut view, 2.5, click_events(quit));
        assert_eq!(actions, vec![Action::Quit]);
        assert!(!view.menu_open(), "a menu action closes the menu");
    }

    #[test]
    fn expand_item_emits_expand() {
        let ctx = test_support::ctx();
        let snapshot = snap(Phase::Focus, Status::Ready, 1500, 1500, false);
        let mut view = with_menu_open(&ctx, &snapshot);
        let expand = row_centre(&view, MenuItem::Expand);
        let actions = frame_all(&ctx, &snapshot, &mut view, 2.5, click_events(expand));
        assert_eq!(actions, vec![Action::Expand]);
    }

    #[test]
    fn settings_item_expands_then_opens_settings() {
        let ctx = test_support::ctx();
        let snapshot = snap(Phase::Focus, Status::Ready, 1500, 1500, false);
        let mut view = with_menu_open(&ctx, &snapshot);
        let settings = row_centre(&view, MenuItem::Settings);
        let actions = frame_all(&ctx, &snapshot, &mut view, 2.5, click_events(settings));
        assert_eq!(actions, vec![Action::Expand, Action::Go(Screen::Settings)]);
    }

    #[test]
    fn escape_closes_the_menu_without_an_action() {
        let ctx = test_support::ctx();
        let snapshot = snap(Phase::Focus, Status::Ready, 1500, 1500, false);
        let mut view = with_menu_open(&ctx, &snapshot);
        let actions = frame_all(
            &ctx,
            &snapshot,
            &mut view,
            2.5,
            key_press(egui::Key::Escape),
        );
        assert!(actions.is_empty());
        assert!(!view.menu_open());
    }

    #[test]
    fn a_press_outside_the_pill_and_menu_closes_the_menu() {
        let ctx = test_support::ctx();
        let snapshot = snap(Phase::Focus, Status::Ready, 1500, 1500, false);
        let mut view = with_menu_open(&ctx, &snapshot);
        let outside = Pos2::new(300.0, 160.0);
        let actions = frame_all(&ctx, &snapshot, &mut view, 2.5, click_events(outside));
        assert!(actions.is_empty());
        assert!(!view.menu_open());
    }

    #[test]
    fn menu_hangs_beside_the_pill_at_the_figcraft_position() {
        // FigCraft "Pill and menu": the pill is 135 px, the popover starts 16 px
        // after it, top aligned, 160 × 124, rows 36 px apart from 8 px down.
        let body = Rect::from_min_size(ORIGIN, Vec2::new(135.0, size::PILL_H));
        let menu = menu_layout(body);
        assert_eq!(menu.panel.min, Pos2::new(ORIGIN.x + 135.0 + 16.0, ORIGIN.y));
        assert_eq!(menu.panel.size(), Vec2::new(160.0, 124.0));
        let tops: Vec<f32> = menu
            .rows
            .iter()
            .map(|(_, rect)| rect.top() - ORIGIN.y)
            .collect();
        assert_eq!(tops, vec![8.0, 44.0, 80.0]);
        assert!(menu
            .rows
            .iter()
            .all(|(_, rect)| menu.panel.contains_rect(*rect)));
    }

    #[test]
    fn input_includes_the_menu_only_while_it_is_open() {
        let ctx = test_support::ctx();
        let snapshot = snap(Phase::Focus, Status::Ready, 1500, 1500, false);
        let mut view = PillView::default();
        settle(&ctx, &snapshot, &mut view);
        assert_eq!(view.input_rects().menu, None);
        let window = view.window_size(Vec2::new(300.0, 104.0));
        assert_eq!(window, Vec2::new(300.0, 104.0));

        let mut open = with_menu_open(&ctx, &snapshot);
        let rects = open.input_rects();
        assert!(rects.menu.is_some_and(|panel| panel.height() == 124.0));
        let window = open.window_size(Vec2::new(300.0, 104.0));
        assert!(window.y >= ORIGIN.y + 124.0 + space::XL);
        open.close_menu();
        assert_eq!(
            open.window_size(Vec2::new(300.0, 104.0)),
            Vec2::new(300.0, 104.0)
        );
    }

    /// A key press (down and up) for `key`.
    fn key_press(key: egui::Key) -> Vec<Event> {
        let key_event = |pressed| Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: egui::Modifiers::default(),
        };
        vec![key_event(true), key_event(false)]
    }

    #[test]
    fn drag_starts_emits_drag() {
        let ctx = test_support::ctx();
        let snapshot = focus_running();
        let mut view = PillView::default();
        let from = Pos2::new(60.0, 52.0);
        for step in 0..5 {
            frame(
                &ctx,
                &snapshot,
                &mut view,
                f64::from(step) * 0.1,
                vec![Event::PointerMoved(from)],
            );
        }
        let pressed = frame(
            &ctx,
            &snapshot,
            &mut view,
            0.6,
            vec![Event::PointerMoved(from), click(from, true)],
        );
        let to = Pos2::new(from.x + 24.0, from.y);
        let dragged = frame(
            &ctx,
            &snapshot,
            &mut view,
            0.7,
            vec![Event::PointerMoved(to)],
        );
        assert_eq!(pressed, None);
        assert_eq!(dragged, Some(Action::Drag));
    }

    #[test]
    fn two_clicks_on_the_body_expand() {
        let ctx = test_support::ctx();
        let snapshot = snap(Phase::Focus, Status::Ready, 1500, 1500, false);
        let mut view = PillView::default();
        settle(&ctx, &snapshot, &mut view);
        // On the ring, which is body but not a control.
        let spot = view.layout.as_ref().expect("a frame ran").ring.center();

        let first = frame(&ctx, &snapshot, &mut view, 2.0, click_events(spot));
        let second = frame(&ctx, &snapshot, &mut view, 2.3, click_events(spot));
        assert_eq!(first, None);
        assert_eq!(second, Some(Action::Expand));
    }

    #[test]
    fn a_click_then_a_drag_is_not_a_double_click() {
        let ctx = test_support::ctx();
        let snapshot = snap(Phase::Focus, Status::Ready, 1500, 1500, false);
        let mut view = PillView::default();
        settle(&ctx, &snapshot, &mut view);
        let spot = view.layout.as_ref().expect("a frame ran").ring.center();
        let moved = spot + Vec2::new(24.0, 0.0);

        let click_once = frame(&ctx, &snapshot, &mut view, 2.0, click_events(spot));
        let press = frame(
            &ctx,
            &snapshot,
            &mut view,
            2.1,
            vec![Event::PointerMoved(spot), click(spot, true)],
        );
        let dragged = frame(
            &ctx,
            &snapshot,
            &mut view,
            2.2,
            vec![Event::PointerMoved(moved)],
        );
        let release = frame(
            &ctx,
            &snapshot,
            &mut view,
            2.25,
            vec![Event::PointerMoved(moved), click(moved, false)],
        );
        // Within 0.4 s of the first click, but the drag broke the pair.
        let after = frame(&ctx, &snapshot, &mut view, 2.35, click_events(spot));
        assert_eq!(click_once, None);
        assert_eq!(press, None);
        assert_eq!(dragged, Some(Action::Drag));
        assert_eq!(release, None);
        assert_eq!(after, None);
    }

    #[test]
    fn hover_hold_keeps_the_controls_for_100_ms() {
        let ctx = test_support::ctx();
        let snapshot = focus_running();
        let mut view = PillView::default();
        let inside = Pos2::new(60.0, 52.0);
        for step in 0..5 {
            frame(
                &ctx,
                &snapshot,
                &mut view,
                1.0 + f64::from(step) * 0.1,
                vec![Event::PointerMoved(inside)],
            );
        }
        assert_eq!(view.state, PillState::FocusHover);

        // The pointer leaves at t = 2.0.
        frame(&ctx, &snapshot, &mut view, 2.0, vec![Event::PointerGone]);
        frame(&ctx, &snapshot, &mut view, 2.05, Vec::new());
        assert_eq!(view.state, PillState::FocusHover, "still held at 50 ms");
        frame(&ctx, &snapshot, &mut view, 2.2, Vec::new());
        assert_eq!(view.state, PillState::Focus, "gone after the hold");
    }

    #[test]
    fn flash_is_on_until_its_time() {
        let mut view = PillView::default();
        view.flash(Phase::Break);
        assert!(view.flash_until.is_some());
        assert_eq!(view.flash_phase, Phase::Break);
    }

    /// The pointer over the body, then the frames that let the state settle.
    fn hover_settle(ctx: &egui::Context, snapshot: &Snapshot, view: &mut PillView, pos: Pos2) {
        for step in 0..20 {
            frame(
                ctx,
                snapshot,
                view,
                f64::from(step) * 0.1,
                vec![Event::PointerMoved(pos)],
            );
        }
    }

    #[test]
    fn widths_match_the_figcraft_frames() {
        // FigCraft's Pill frames: Ready is 227 wide ("Ready to focus" is 75 and
        // sets the text column), Stop 281 ("Click again to stop" is 93), Time up
        // 363 ("Time up!" is 111). The time ("25:00") is no wider than the line
        // with the brand fonts, so these frames are set by the line and headline.
        let with_line = |line: f32, headline: f32| Widths {
            time: 0.0,
            headline,
            line,
        };
        let ready = pill_layout(PillState::Ready, false, with_line(75.0, 0.0));
        assert_eq!(ready.body.width(), 227.0);
        let stop = pill_layout(PillState::Stop, false, with_line(93.0, 0.0));
        assert_eq!(stop.body.width(), 281.0);
        let time_up = pill_layout(PillState::TimeUp, false, with_line(78.0, 111.0));
        assert_eq!(time_up.body.width(), 363.0);
    }

    #[test]
    fn controls_sit_two_pixels_into_the_controls_frame() {
        // FigCraft: the Controls frame starts 10 px after the text and its
        // first button is 2 px further in.
        let layout = pill_layout(PillState::Paused, false, measured());
        let text_right = layout
            .time
            .right()
            .max(layout.line.map_or(0.0, |r| r.right()));
        let (control, first) = layout.controls[0];
        assert_eq!(control, Control::Toggle);
        assert!((first.left() - text_right - 12.0).abs() < 1e-3);
    }

    #[test]
    fn start_break_is_a_fixed_capsule() {
        for widths in [REFERENCE, measured()] {
            let layout = pill_layout(PillState::TimeUp, false, widths);
            let (_, rect) = layout
                .controls
                .iter()
                .find(|(c, _)| *c == Control::StartBreak)
                .expect("time up has Start break");
            assert_eq!(rect.size(), Vec2::new(96.0, size::ROUND));
        }
    }

    #[test]
    fn controls_fade_in_and_slide_over_motion_controls() {
        let mut view = PillView::default();
        let hovered = pill_layout(PillState::FocusHover, true, measured());
        track_controls(&mut view, &hovered, 1.0);
        assert_eq!(view.fades.len(), 3);
        let fade = view
            .fades
            .iter()
            .find(|fade| fade.control == Control::Toggle)
            .copied()
            .expect("Toggle fades in");
        assert!(fade.entering);
        // At the start: invisible, SLIDE px to the right of its place.
        assert_close(fade_state(&fade, 1.0), (0.0, SLIDE));
        // Halfway: ease-out has covered more than half of the fade.
        let (alpha, dx) = fade_state(&fade, 1.0 + f64::from(motion::CONTROLS) / 2.0);
        assert!(alpha > 0.5 && alpha < 1.0, "{alpha}");
        assert!(dx > 0.0 && dx < SLIDE, "{dx}");
        // At the end: fully there, in place.
        assert_close(
            fade_state(&fade, 1.0 + f64::from(motion::CONTROLS)),
            (1.0, 0.0),
        );
        // Once the fade is over, nothing is left to draw.
        track_controls(
            &mut view,
            &hovered,
            1.0 + f64::from(motion::CONTROLS) + 0.01,
        );
        assert!(view.fades.is_empty());
    }

    #[test]
    fn leaving_controls_fade_out_from_where_they_were() {
        let mut view = PillView::default();
        let hovered = pill_layout(PillState::FocusHover, true, measured());
        track_controls(&mut view, &hovered, 1.0);
        track_controls(
            &mut view,
            &hovered,
            1.0 + f64::from(motion::CONTROLS) + 0.01,
        );
        assert!(view.fades.is_empty());

        // The pointer leaves: the controls go, so each fades out where it was.
        let bare = pill_layout(PillState::Focus, false, measured());
        let leaving_at = 3.0;
        track_controls(&mut view, &bare, leaving_at);
        assert_eq!(view.fades.len(), 3);
        for fade in &view.fades {
            assert!(!fade.entering);
            let at = hovered
                .controls
                .iter()
                .find(|(c, _)| *c == fade.control)
                .map(|(_, r)| *r)
                .expect("the fade is for a hovered control");
            assert_eq!(fade.rect, at);
            assert_close(fade_state(fade, leaving_at), (1.0, 0.0));
            assert_close(
                fade_state(fade, leaving_at + f64::from(motion::CONTROLS)),
                (0.0, SLIDE),
            );
        }
    }

    /// Two (opacity, offset) pairs equal within float error.
    fn assert_close(actual: (f32, f32), expected: (f32, f32)) {
        assert!(
            (actual.0 - expected.0).abs() < 1e-4 && (actual.1 - expected.1).abs() < 1e-4,
            "{actual:?} is not {expected:?}"
        );
    }

    #[test]
    fn toggle_pauses_a_running_block_and_resumes_a_paused_one() {
        let ctx = test_support::ctx();
        let running = focus_running();
        let mut view = PillView::default();
        let pos = Pos2::new(60.0, 52.0);
        hover_settle(&ctx, &running, &mut view, pos);
        assert_eq!(view.state, PillState::FocusHover);
        let at = control_at(&view, Control::Toggle).center();
        let action = frame(&ctx, &running, &mut view, 3.0, click_events(at));
        assert_eq!(action, Some(Action::Pause));

        // A fresh context: egui does not accept input times that go backwards.
        let ctx = test_support::ctx();
        let paused = snap(Phase::Focus, Status::Paused, 1044, 1500, false);
        let mut view = PillView::default();
        settle(&ctx, &paused, &mut view);
        assert_eq!(view.state, PillState::Paused);
        let at = control_at(&view, Control::Toggle).center();
        let action = frame(&ctx, &paused, &mut view, 3.0, click_events(at));
        assert_eq!(action, Some(Action::Resume));
    }

    #[test]
    fn start_break_and_expand_emit_their_actions() {
        let ctx = test_support::ctx();
        let time_up = snap(Phase::Break, Status::Ready, 300, 300, false);
        let mut view = PillView::default();
        settle(&ctx, &time_up, &mut view);
        assert_eq!(view.state, PillState::TimeUp);
        let at = control_at(&view, Control::StartBreak).center();
        let action = frame(&ctx, &time_up, &mut view, 3.0, click_events(at));
        assert_eq!(action, Some(Action::Start));

        let ctx = test_support::ctx();
        let ready = snap(Phase::Focus, Status::Ready, 1500, 1500, false);
        let mut view = PillView::default();
        settle(&ctx, &ready, &mut view);
        let at = control_at(&view, Control::Expand).center();
        let action = frame(&ctx, &ready, &mut view, 3.0, click_events(at));
        assert_eq!(action, Some(Action::Expand));
    }
}
