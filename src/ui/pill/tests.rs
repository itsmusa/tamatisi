use super::model::{format_time, line_text, REFERENCE};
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

/// One frame's output, for the accessibility tree and the drawn shapes.
fn output_frame(
    ctx: &egui::Context,
    snapshot: &Snapshot,
    view: &mut PillView,
    time: f64,
    events: Vec<Event>,
) -> egui::FullOutput {
    let size = Vec2::new(
        widest_pill() + 48.0 + MENU_GAP + MENU_W,
        (ORIGIN.y + MENU_H + space::XL).max(size::PILL_H + 48.0),
    );
    test_support::frame_output(ctx, size, time, events, |ui| {
        show(ui, snapshot, 25, view);
    })
    .1
}

/// The focused node's accessible name.
fn focused_label(output: &egui::FullOutput) -> Option<String> {
    let update = output
        .platform_output
        .accesskit_update
        .as_ref()
        .expect("accesskit is enabled for this test");
    update
        .nodes
        .iter()
        .find(|(id, _)| *id == update.focus)
        .and_then(|(_, node)| node.label().map(str::to_owned))
}

/// The visible focus rings (2 px `ACCENT_SOFT` outlines) a frame drew.
fn focus_ring_rects(output: &egui::FullOutput) -> Vec<Rect> {
    fn collect(shape: &egui::Shape, out: &mut Vec<Rect>) {
        match shape {
            egui::Shape::Rect(rect)
                if rect.stroke.color == color::ACCENT_SOFT
                    && (rect.stroke.width - crate::widgets::FOCUS_RING_WIDTH).abs()
                        < f32::EPSILON =>
            {
                out.push(rect.rect);
            }
            egui::Shape::Vec(shapes) => {
                for shape in shapes {
                    collect(shape, out);
                }
            }
            _ => {}
        }
    }
    let mut rings = Vec::new();
    for clipped in &output.shapes {
        collect(&clipped.shape, &mut rings);
    }
    rings
}

/// The focused node's bounds.
fn focused_rect(output: &egui::FullOutput) -> Rect {
    let update = output
        .platform_output
        .accesskit_update
        .as_ref()
        .expect("accesskit is enabled for this test");
    let node = update
        .nodes
        .iter()
        .find(|(id, _)| *id == update.focus)
        .map(|(_, node)| node)
        .expect("the focused node is in the tree");
    let bounds = node.bounds().expect("the focused node has bounds");
    Rect::from_min_max(
        Pos2::new(bounds.x0 as f32, bounds.y0 as f32),
        Pos2::new(bounds.x1 as f32, bounds.y1 as f32),
    )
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
fn menu_rows_are_named_and_draw_a_focus_ring() {
    let ctx = test_support::ctx();
    ctx.enable_accesskit();
    let snapshot = snap(Phase::Focus, Status::Ready, 1500, 1500, false);
    let mut view = with_menu_open(&ctx, &snapshot);
    // Let the reveal fade finish, so the focus ring is drawn at full opacity.
    view.created_at = Instant::now() - Duration::from_secs(1);

    let output = output_frame(&ctx, &snapshot, &mut view, 2.2, Vec::new());
    let labels = test_support::labels(&output);
    for expected in ["Expand", "Settings…", "Quit"] {
        assert!(
            labels.iter().any(|label| label == expected),
            "missing label {expected:?} in {labels:?}"
        );
    }

    // Tab: Start, the Expand button, then the menu's Expand and Settings rows.
    let mut output = None;
    for step in 0..4 {
        output = Some(output_frame(
            &ctx,
            &snapshot,
            &mut view,
            2.3 + f64::from(step) * 0.1,
            test_support::key_events(egui::Key::Tab),
        ));
    }
    let output = output.expect("four frames ran");
    assert_eq!(focused_label(&output).as_deref(), Some("Settings…"));
    // egui draws the ring from the focus it held when the row was registered,
    // so one more frame shows it.
    let output = output_frame(&ctx, &snapshot, &mut view, 2.7, Vec::new());
    let ring_target = focused_rect(&output);
    let rings = focus_ring_rects(&output);
    assert!(
        rings.iter().any(|ring| ring.contains(ring_target.center())),
        "the focused menu row drew no focus ring around {ring_target:?}: {rings:?}"
    );
}

#[test]
fn the_pill_body_is_not_a_tab_stop() {
    let ctx = test_support::ctx();
    ctx.enable_accesskit();
    let snapshot = snap(Phase::Focus, Status::Ready, 1500, 1500, false);
    let mut view = PillView::default();
    settle(&ctx, &snapshot, &mut view);
    let output = output_frame(
        &ctx,
        &snapshot,
        &mut view,
        2.0,
        test_support::key_events(egui::Key::Tab),
    );
    assert_eq!(
        focused_label(&output).as_deref(),
        Some("Start"),
        "the first Tab stop is the Start button, not the unnamed body"
    );
}

#[test]
fn start_break_has_an_accessible_name() {
    let ctx = test_support::ctx();
    ctx.enable_accesskit();
    let snapshot = snap(Phase::Break, Status::Ready, 0, 1500, false);
    let mut view = PillView::default();
    settle(&ctx, &snapshot, &mut view);
    let output = output_frame(&ctx, &snapshot, &mut view, 2.0, Vec::new());
    let labels = test_support::labels(&output);
    assert!(
        labels.iter().any(|label| label == "Start break"),
        "missing label \"Start break\" in {labels:?}"
    );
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
    view.flash(Phase::Break, false);
    assert!(view.flash_until.is_some());
    assert_eq!(view.flash_duration, motion::FLASH);
    assert_eq!(view.flash_phase, Phase::Break);
}

#[test]
fn reduce_motion_shortens_the_pill_flash_to_micro() {
    let mut view = PillView::default();
    let before = Instant::now();
    view.flash(Phase::Break, true);
    let after = Instant::now();
    assert_eq!(view.flash_duration, motion::MICRO);
    let until = view.flash_until.expect("the flash is running");
    assert!(until >= before + Duration::from_secs_f32(motion::MICRO));
    assert!(until <= after + Duration::from_secs_f32(motion::MICRO));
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
