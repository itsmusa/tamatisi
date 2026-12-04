//! Pill states, their copy and style, the pure layout, and the width and
//! fade motion helpers.
//!
//! No drawing: `pill` re-exports the public items and keeps the view and
//! input code that uses these values.

use super::*;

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
pub(super) const REFERENCE: Widths = Widths {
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
pub(super) fn line_text(state: PillState, focus_min: u32) -> Option<String> {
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
pub(super) struct Style {
    pub(super) ring: Color32,
    pub(super) glyph: Icon,
    pub(super) time: Color32,
    pub(super) line: Color32,
}

pub(super) fn style(state: PillState) -> Style {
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
pub(super) struct Glide {
    from: f32,
    to: f32,
    pub(super) started: f64,
}

impl Glide {
    pub(super) fn at(value: f32) -> Self {
        Self {
            from: value,
            to: value,
            started: 0.0,
        }
    }

    /// Starts a glide to `to` from the current value. A target that has not
    /// changed leaves the glide alone.
    pub(super) fn aim(&mut self, to: f32, now: f64) {
        if to != self.to {
            self.from = self.value(now);
            self.to = to;
            self.started = now;
        }
    }

    pub(super) fn value(&self, now: f64) -> f32 {
        let t = ((now - self.started) / f64::from(motion::WIDTH)) as f32;
        self.from + (self.to - self.from) * ease_out(t)
    }

    pub(super) fn settled(&self, now: f64) -> bool {
        now - self.started >= f64::from(motion::WIDTH)
    }
}

/// A control that is fading in (it is in the layout) or out (it has just left
/// it). `rect` is where it was last drawn; `since` is egui's input time.
#[derive(Clone, Copy, Debug)]
pub(super) struct Fade {
    pub(super) control: Control,
    pub(super) rect: Rect,
    pub(super) since: f64,
    pub(super) entering: bool,
}

/// Opacity and rightward offset of a fading control at `time`. Both kinds move
/// `SLIDE` px to the right at the start: an entering control slides left into
/// place, a leaving one slides right out of it.
pub(super) fn fade_state(fade: &Fade, time: f64) -> (f32, f32) {
    let t = ((time - fade.since) / f64::from(motion::CONTROLS)) as f32;
    let eased = ease_out(t);
    if fade.entering {
        (eased, SLIDE * (1.0 - eased))
    } else {
        (1.0 - eased, SLIDE * eased)
    }
}

/// The countdown text, `MM:SS`.
pub(super) fn format_time(seconds: u32) -> String {
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}
