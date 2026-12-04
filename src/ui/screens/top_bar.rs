//! The top bar of Window mode (FigCraft screen 1). Timer and Stats tabs on the
//! left; Settings and Mini round buttons on the right. Pressing and dragging
//! empty space in the bar moves the window through the usual drag path.

use eframe::egui::{Pos2, Rect, Response, Role, Sense, Ui, UiBuilder, Vec2, WidgetInfo};

use crate::brush::ShapeCache;
use crate::icons::{self, Icon};
use crate::theme::{color, icon, radius, space};
use crate::ui::{Action, Screen};
use crate::widgets::round_button::{round_button_with_glyph, Kind};
use crate::widgets::{focus_ring, point_cursor, MIN_HIT};

/// Bar height, logical px. Not a token yet; see the W1 report.
pub const HEIGHT: f32 = crate::theme::size::TOP_BAR_H;
/// Round button size on the right, logical px. Not a token yet.
const BUTTON: f32 = crate::theme::size::ROUND;
/// The Settings and Mini glyphs use `icon.size.m`: their ink matches screen 15.
const BUTTON_GLYPH: f32 = icon::M;
/// Gap between the Settings and Mini buttons.
const BUTTON_GAP: f32 = space::XS;
/// Gap from the bar's top and right edges to the buttons.
const EDGE: f32 = space::M;

/// Where each control sits, in window coordinates. The tab rectangles are the
/// 24 px icons; their click target is larger (see `tab_target`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TopBarLayout {
    pub timer: Rect,
    pub stats: Rect,
    pub settings: Rect,
    pub mini: Rect,
}

/// Pure layout of the bar at `bar`. Needs no egui context, so tests can place
/// clicks exactly.
pub fn layout(bar: Rect) -> TopBarLayout {
    let timer = Rect::from_min_size(
        Pos2::new(bar.left() + space::L, bar.top() + space::L),
        Vec2::splat(icon::L),
    );
    let stats = Rect::from_min_size(
        Pos2::new(timer.right() + space::M, timer.top()),
        Vec2::splat(icon::L),
    );
    let mini = Rect::from_min_size(
        Pos2::new(bar.right() - EDGE - BUTTON, bar.top() + EDGE),
        Vec2::splat(BUTTON),
    );
    let settings = Rect::from_min_size(
        Pos2::new(mini.left() - BUTTON_GAP - BUTTON, bar.top() + EDGE),
        Vec2::splat(BUTTON),
    );
    TopBarLayout {
        timer,
        stats,
        settings,
        mini,
    }
}

/// The icons for the two tabs (FigCraft screens 1, 7, 11 and 19). The timer
/// tab is the filled tomato everywhere except Stats, where it is the outline.
/// The chart is the active glyph only on Stats.
pub fn tab_icons(active: Screen) -> (Icon, Icon) {
    let timer = if active == Screen::Stats {
        Icon::Tomato
    } else {
        Icon::TomatoFilled
    };
    let stats = if active == Screen::Stats {
        Icon::ChartActive
    } else {
        Icon::Chart
    };
    (timer, stats)
}

/// Whether the Settings button draws as pressed: while Settings is the open
/// screen (FigCraft screen 19).
pub fn settings_pressed(active: Screen) -> bool {
    active == Screen::Settings
}

/// Corner radius of the pressed Settings square: `radius.s` (6 px) in FigCraft
/// screen 19. The square is the button's size and fill is `color::SURFACE`.
pub const PRESSED_RADIUS: f32 = radius::S;

/// The panel-coloured rounded square behind a pressed button (32 × 32, 6 px
/// corners).
fn pressed_square(ui: &Ui, rect: Rect) {
    ui.painter()
        .rect_filled(rect, PRESSED_RADIUS, color::SURFACE);
}

/// A tab's click target: 32 px, centred on its 24 px icon.
fn tab_target(icon_rect: Rect) -> Rect {
    Rect::from_center_size(icon_rect.center(), Vec2::splat(MIN_HIT))
}

/// Draws the bar at `bar` and returns the action of this frame, if any.
pub fn show(ui: &mut Ui, bar: Rect, active: Screen, shapes: &mut ShapeCache) -> Option<Action> {
    let layout = layout(bar);
    let mut action = None;

    // Registered first: the tabs and buttons, added later, win their own clicks.
    // Not focusable: the bar is a drag surface, not a control, so Tab starts
    // at the Timer tab inside it. Click and drag still behave the same.
    let empty = ui.interact(
        bar,
        ui.make_persistent_id("top-bar"),
        Sense::CLICK | Sense::DRAG,
    );
    if empty.drag_started() {
        action = Some(Action::Drag);
    }

    let (timer_icon, stats_icon) = tab_icons(active);
    if tab(ui, layout.timer, timer_icon, "Timer", "top-bar-timer") {
        action = Some(Action::Go(Screen::Timer));
    }
    if tab(ui, layout.stats, stats_icon, "Stats", "top-bar-stats") {
        action = Some(Action::Go(Screen::Stats));
    }

    if settings_pressed(active) {
        pressed_square(ui, layout.settings);
    }
    if round_at(ui, layout.settings, "Settings", Icon::Settings, shapes).clicked() {
        action = Some(Action::Go(Screen::Settings));
    }
    if round_at(ui, layout.mini, "Shrink to pill", Icon::Mini, shapes).clicked() {
        action = Some(Action::ShrinkToPill);
    }

    action
}

/// One tab icon. Returns true when it was clicked.
fn tab(ui: &mut Ui, icon_rect: Rect, icon: Icon, label: &str, id: &'static str) -> bool {
    let response = ui.interact(
        tab_target(icon_rect),
        ui.make_persistent_id(id),
        Sense::click(),
    );
    point_cursor(ui, &response);
    focus_ring(ui, &response, icon_rect, radius::S);
    icons::paint(ui, icon, icon::L, color::ICON, icon_rect);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
    response.clicked()
}

/// A Ghost round button placed exactly at `rect`.
fn round_at(ui: &mut Ui, rect: Rect, label: &str, icon: Icon, shapes: &mut ShapeCache) -> Response {
    ui.scope_builder(UiBuilder::new().max_rect(rect), |ui| {
        round_button_with_glyph(ui, Kind::Ghost, label, icon, BUTTON, BUTTON_GLYPH, shapes)
    })
    .inner
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widgets::test_support::{self, click_events, settle};
    use eframe::egui::{self, Pos2, Vec2};

    const WIDTH: f32 = 483.0;
    const SIZE: Vec2 = Vec2::new(WIDTH, 640.0);

    fn bar() -> Rect {
        Rect::from_min_size(Pos2::ZERO, Vec2::new(WIDTH, HEIGHT))
    }

    fn frame(
        ctx: &egui::Context,
        shapes: &mut ShapeCache,
        active: Screen,
        time: f64,
        events: Vec<egui::Event>,
    ) -> Option<Action> {
        let mut action = None;
        test_support::frame(ctx, SIZE, time, events, |ui| {
            action = show(ui, bar(), active, shapes);
        });
        action
    }

    /// Twenty empty frames so the layout settles, as the harness requires.
    fn settled(ctx: &egui::Context, shapes: &mut ShapeCache) {
        settle(ctx, SIZE, |ui| {
            show(ui, bar(), Screen::Timer, shapes);
        });
    }

    #[test]
    fn layout_places_tabs_and_buttons_for_483_wide() {
        let l = layout(bar());

        assert_eq!(
            l.timer,
            Rect::from_min_size(Pos2::new(16.0, 16.0), Vec2::splat(24.0))
        );
        assert_eq!(
            l.stats,
            Rect::from_min_size(Pos2::new(52.0, 16.0), Vec2::splat(24.0))
        );

        assert_eq!(
            l.mini,
            Rect::from_min_size(Pos2::new(439.0, 12.0), Vec2::splat(32.0))
        );
        assert_eq!(l.mini.right(), WIDTH - 12.0, "12 px from the right edge");
        assert_eq!(l.mini.top(), 12.0, "12 px from the top edge");

        assert_eq!(
            l.settings,
            Rect::from_min_size(Pos2::new(403.0, 12.0), Vec2::splat(32.0))
        );
        assert_eq!(
            l.mini.left() - l.settings.right(),
            4.0,
            "4 px between the buttons"
        );
    }

    #[test]
    fn every_control_hit_target_is_at_least_32_px() {
        let l = layout(bar());
        for rect in [tab_target(l.timer), tab_target(l.stats), l.settings, l.mini] {
            assert!(rect.width() >= MIN_HIT && rect.height() >= MIN_HIT);
        }
    }

    #[test]
    fn icon_controls_have_accessible_names() {
        let ctx = test_support::ctx();
        ctx.enable_accesskit();
        let mut shapes = ShapeCache::new();
        let (_, output) = test_support::frame_output(&ctx, SIZE, 0.0, Vec::new(), |ui| {
            show(ui, bar(), Screen::Timer, &mut shapes);
        });
        let labels = test_support::labels(&output);
        for expected in ["Timer", "Stats", "Settings", "Shrink to pill"] {
            assert!(
                labels.iter().any(|label| label == expected),
                "missing label {expected:?} in {labels:?}"
            );
        }
    }

    #[test]
    fn settings_and_mini_hit_targets_do_not_overlap() {
        let l = layout(bar());
        let settings_centre = l.settings.center();
        let mini_centre = l.mini.center();
        let empty = Pos2::new(240.0, 28.0);

        assert!(l.settings.contains(settings_centre));
        assert!(!l.mini.contains(settings_centre));
        assert!(l.mini.contains(mini_centre));
        assert!(!l.settings.contains(mini_centre));
        assert!(!l.settings.contains(empty) && !l.mini.contains(empty));
        assert!(bar().contains(empty), "empty space is inside the bar");
    }

    #[test]
    fn tab_icons_follow_the_active_screen() {
        // Filled tomato everywhere but Stats; the chart is active only on Stats.
        let tasks = Screen::Tasks {
            tab: crate::ui::TaskTab::ToDo,
            editing: None,
        };
        assert_eq!(tab_icons(Screen::Timer), (Icon::TomatoFilled, Icon::Chart));
        assert_eq!(tab_icons(tasks), (Icon::TomatoFilled, Icon::Chart));
        assert_eq!(
            tab_icons(Screen::Settings),
            (Icon::TomatoFilled, Icon::Chart)
        );
        assert_eq!(tab_icons(Screen::Stats), (Icon::Tomato, Icon::ChartActive));
    }

    #[test]
    fn pressed_settings_is_a_32_px_square_with_6_px_corners() {
        assert_eq!(PRESSED_RADIUS, radius::S);
        assert_eq!(PRESSED_RADIUS, 6.0);
        assert_eq!(layout(bar()).settings.size(), Vec2::splat(32.0));
    }

    #[test]
    fn settings_looks_pressed_only_on_the_settings_screen() {
        assert!(settings_pressed(Screen::Settings));
        assert!(!settings_pressed(Screen::Timer));
        assert!(!settings_pressed(Screen::Stats));
        assert!(!settings_pressed(Screen::Tasks {
            tab: crate::ui::TaskTab::ToDo,
            editing: None,
        }));
    }

    #[test]
    fn settings_click_emits_go_settings() {
        let ctx = test_support::ctx();
        let mut shapes = ShapeCache::new();
        settled(&ctx, &mut shapes);

        let at = layout(bar()).settings.center();
        let action = frame(&ctx, &mut shapes, Screen::Timer, 3.0, click_events(at));
        assert_eq!(action, Some(Action::Go(Screen::Settings)));
    }

    #[test]
    fn mini_click_emits_shrink_to_pill() {
        let ctx = test_support::ctx();
        let mut shapes = ShapeCache::new();
        settled(&ctx, &mut shapes);

        let at = layout(bar()).mini.center();
        let action = frame(&ctx, &mut shapes, Screen::Timer, 3.0, click_events(at));
        assert_eq!(action, Some(Action::ShrinkToPill));
    }

    #[test]
    fn tab_clicks_emit_go_to_their_screen() {
        let ctx = test_support::ctx();
        let mut shapes = ShapeCache::new();
        settled(&ctx, &mut shapes);

        let stats = frame(
            &ctx,
            &mut shapes,
            Screen::Timer,
            3.0,
            click_events(layout(bar()).stats.center()),
        );
        assert_eq!(stats, Some(Action::Go(Screen::Stats)));

        let timer = frame(
            &ctx,
            &mut shapes,
            Screen::Stats,
            3.1,
            click_events(layout(bar()).timer.center()),
        );
        assert_eq!(timer, Some(Action::Go(Screen::Timer)));
    }

    #[test]
    fn drag_from_empty_bar_space_emits_drag() {
        let ctx = test_support::ctx();
        let mut shapes = ShapeCache::new();
        settled(&ctx, &mut shapes);

        let from = Pos2::new(240.0, 28.0);
        let press = egui::Event::PointerButton {
            pos: from,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::default(),
        };
        let pressed = frame(
            &ctx,
            &mut shapes,
            Screen::Timer,
            3.0,
            vec![egui::Event::PointerMoved(from), press],
        );
        let dragged = frame(
            &ctx,
            &mut shapes,
            Screen::Timer,
            3.1,
            vec![egui::Event::PointerMoved(Pos2::new(from.x + 24.0, from.y))],
        );

        assert_eq!(pressed, None);
        assert_eq!(dragged, Some(Action::Drag));
    }
}
