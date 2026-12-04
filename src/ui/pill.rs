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
    self, Align2, Color32, Pos2, Rect, Response, Role, Sense, Stroke, StrokeKind, UiBuilder, Vec2,
    WidgetInfo,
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
// ---------- child modules ----------

mod draw;
mod model;

use draw::{draw_faded, draw_menu, draw_text, measure, paint_flash};
pub use model::*;
use model::{fade_state, style, Fade, Glide};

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
    /// Length of the running flash: `motion::FLASH`, or `motion::MICRO` with
    /// Reduce motion on (P7).
    flash_duration: f32,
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
            flash_duration: motion::FLASH,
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
    /// Starts the phase-end flash for `phase`. The duration is `motion::FLASH`,
    /// or `motion::MICRO` with Reduce motion on, as the window's flash is.
    pub fn flash(&mut self, phase: Phase, reduce_motion: bool) {
        let duration = ui::flash_duration(reduce_motion);
        self.flash_until = Some(Instant::now() + Duration::from_secs_f32(duration));
        self.flash_duration = duration;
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

    /// Opens the menu for a test that needs it open without a right-click.
    #[cfg(test)]
    pub fn open_menu(&mut self) {
        self.menu = true;
    }

    /// Closes the right-click menu, if it is open.
    pub fn close_menu(&mut self) {
        self.menu = false;
    }
}

fn default_body() -> Rect {
    Rect::from_min_size(ORIGIN, Vec2::new(widest_pill(), size::PILL_H))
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
        // Not focusable: the pill body is a drag surface, not a control. Click
        // and drag still behave the same, and a double-click still expands.
        Sense::CLICK | Sense::DRAG,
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

#[cfg(test)]
mod tests;
