//! Story Q1: keyboard reach, accessible names, focus rings and hit targets.
//!
//! These tests drive the real widgets through the UI harness in
//! `widgets::test_support`, so they cover the same drawing and focus code the
//! app runs.

use std::time::Instant;

use chrono::NaiveDate;
use eframe::egui::{self, Rect, Vec2};

use crate::brush::ShapeCache;
use crate::engine::{Phase, Snapshot, Status};
use crate::history::History;
use crate::icons::Icon;
use crate::settings::Settings;
use crate::theme::color;

use crate::ui::{TaskStore, UiState};
use crate::widgets::test_support::{self, key_events};
use crate::widgets::{
    round_button, slider, stepper, tabs, text_button, text_input, toggle, FOCUS_RING_WIDTH, MIN_HIT,
};

const SIZE: Vec2 = Vec2::new(483.0, 640.0);

/// A fixed local day, so the tests do not depend on the wall clock.
fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, 2).unwrap()
}

fn snapshot(phase: Phase, status: Status) -> Snapshot {
    Snapshot {
        phase,
        status,
        remaining_secs: 25 * 60,
        total_secs: 25 * 60,
        warn: false,
    }
}

/// The Home screen with two open tasks, so the tab walk covers task rows too.
fn home() -> (UiState, Snapshot) {
    let today = today();
    let mut list = crate::tasks::TaskList::default();
    list.add("Write the report", today)
        .expect("the first task is accepted");
    list.add("Read the notes", today)
        .expect("the second task is accepted");
    let mut state = UiState::default();
    state.set_tasks(TaskStore {
        list,
        writer: None,
        day: Some(today),
    });
    (state, snapshot(Phase::Focus, Status::Ready))
}

fn frame(
    ctx: &egui::Context,
    state: &mut UiState,
    snap: &Snapshot,
    settings: &Settings,
    time: f64,
    events: Vec<egui::Event>,
) -> egui::FullOutput {
    let history = History::default();
    test_support::frame_output(ctx, SIZE, time, events, |ui| {
        crate::ui::show(ui, snap, settings, &history, Instant::now(), today(), state);
    })
    .1
}

/// The focused widget's accessible name and bounds from a frame's tree.
fn focused_stop(output: &egui::FullOutput) -> (Option<String>, Rect) {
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
    (
        node.label().map(str::to_owned),
        Rect::from_min_max(
            egui::pos2(bounds.x0 as f32, bounds.y0 as f32),
            egui::pos2(bounds.x1 as f32, bounds.y1 as f32),
        ),
    )
}

/// Tabs through Home and returns every focus stop in order.
fn home_focus_stops() -> Vec<(Option<String>, Rect)> {
    let ctx = test_support::ctx();
    ctx.enable_accesskit();
    let (mut state, snap) = home();
    let settings = Settings::default();
    for step in 0..20 {
        frame(
            &ctx,
            &mut state,
            &snap,
            &settings,
            f64::from(step) * 0.1,
            Vec::new(),
        );
    }
    let mut stops = Vec::new();
    for step in 0..16 {
        let time = 3.0 + f64::from(step) * 0.1;
        let output = frame(
            &ctx,
            &mut state,
            &snap,
            &settings,
            time,
            key_events(egui::Key::Tab),
        );
        stops.push(focused_stop(&output));
    }
    stops
}

#[test]
fn home_tab_order_follows_visual_order() {
    let stops = home_focus_stops();
    let labels: Vec<Option<&str>> = stops.iter().map(|(label, _)| label.as_deref()).collect();
    assert_eq!(
        labels,
        [
            Some("Timer"),
            Some("Stats"),
            Some("Settings"),
            Some("Shrink to pill"),
            // The placeholder is the field's accessible name.
            Some("What do you want to do?"),
            Some("To-do"),
            Some("Completed"),
            Some("See all"),
            Some("Complete task"),
            Some("Edit task"),
            Some("Delete task"),
            Some("Complete task"),
            Some("Edit task"),
            Some("Delete task"),
            Some("Sound on"),
            Some("Start"),
        ],
        "Tab must reach the Home controls in visual order"
    );

    // The top bar's drag surface is not focusable, so Tab starts at its first
    // control. From the Timer tab onwards every stop runs left to right, then down.
    for pair in stops.windows(2) {
        let (_, previous) = pair[0];
        let (_, next) = pair[1];
        let same_row = (next.center().y - previous.center().y).abs() <= 1.0;
        if same_row {
            assert!(
                next.center().x >= previous.center().x - 0.5,
                "focus jumped left on one row: {previous:?} then {next:?}"
            );
        } else {
            assert!(
                next.center().y > previous.center().y,
                "focus jumped up the screen: {previous:?} then {next:?}"
            );
        }
    }
}

#[test]
fn see_all_is_named_and_has_a_32_px_hit_target() {
    let stops = home_focus_stops();
    let (_, rect) = stops
        .iter()
        .find(|(label, _)| label.as_deref() == Some("See all"))
        .expect("Tab reaches the See all link");
    assert!(
        rect.width() >= MIN_HIT && rect.height() >= MIN_HIT,
        "See all hit target {rect:?} is smaller than {MIN_HIT} × {MIN_HIT}"
    );
}

#[test]
fn home_icon_controls_have_their_expected_names() {
    let ctx = test_support::ctx();
    ctx.enable_accesskit();
    let (mut state, snap) = home();
    let settings = Settings::default();
    let output = frame(&ctx, &mut state, &snap, &settings, 0.0, Vec::new());
    let labels = test_support::labels(&output);
    for expected in [
        "Timer",
        "Stats",
        "Settings",
        "Shrink to pill",
        "Start",
        "Stop",
        "Sound on",
        "Complete task",
        "Edit task",
        "Delete task",
    ] {
        assert!(
            labels.iter().any(|label| label == expected),
            "missing label {expected:?} in {labels:?}"
        );
    }
}

#[test]
fn running_controls_name_their_state() {
    let settings = Settings::default();
    for (phase, status, sound, sound_name, main_name, third_name) in [
        (
            Phase::Focus,
            Status::Running,
            true,
            "Sound on",
            "Pause",
            "Stop",
        ),
        (
            Phase::Focus,
            Status::Paused,
            true,
            "Sound on",
            "Resume",
            "Stop",
        ),
        (
            Phase::Break,
            Status::Running,
            false,
            "Sound off",
            "Pause",
            "Skip break",
        ),
    ] {
        let ctx = test_support::ctx();
        ctx.enable_accesskit();
        let (mut state, _) = home();
        let mut settings = settings.clone();
        settings.sound = sound;
        let snap = snapshot(phase, status);
        let mut output = frame(&ctx, &mut state, &snap, &settings, 0.0, Vec::new());
        for step in 1..20 {
            output = frame(
                &ctx,
                &mut state,
                &snap,
                &settings,
                f64::from(step) * 0.1,
                Vec::new(),
            );
        }
        let labels = test_support::labels(&output);
        for expected in [sound_name, main_name, third_name] {
            assert!(
                labels.iter().any(|label| label == expected),
                "{phase:?} · {status:?} is missing {expected:?} in {labels:?}"
            );
        }
    }
}

#[test]
fn input_and_padded_text_button_hit_targets_are_at_least_32_px() {
    let ctx = test_support::ctx();
    let mut cache = ShapeCache::new();
    let mut text = String::new();
    let mut input = Rect::NOTHING;
    test_support::settle(&ctx, SIZE, |ui| {
        input = text_input::text_input(ui, &mut text, "Task name", "Enter", false, &mut cache)
            .response
            .rect;
    });
    assert!(
        input.width() >= MIN_HIT && input.height() >= MIN_HIT,
        "text input hit target {input:?} is smaller than {MIN_HIT} × {MIN_HIT}"
    );

    let mut button = Rect::NOTHING;
    test_support::settle(&ctx, SIZE, |ui| {
        button =
            text_button::text_button(ui, "Start break", text_button::Kind::Filled, &mut cache).rect;
    });
    assert!(
        button.width() >= MIN_HIT && button.height() >= MIN_HIT,
        "text button hit target {button:?} is smaller than {MIN_HIT} × {MIN_HIT}"
    );
}

/// The visible focus rings (2 px `ACCENT_SOFT` outlines) a frame drew.
fn focus_ring_rects(output: &egui::FullOutput) -> Vec<Rect> {
    fn collect(shape: &egui::Shape, out: &mut Vec<Rect>) {
        match shape {
            egui::Shape::Rect(rect)
                if rect.stroke.color == color::ACCENT_SOFT
                    && (rect.stroke.width - FOCUS_RING_WIDTH).abs() < f32::EPSILON =>
            {
                out.push(rect.rect);
            }
            egui::Shape::Vec(shapes) => shapes.iter().for_each(|shape| collect(shape, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for clipped in &output.shapes {
        collect(&clipped.shape, &mut out);
    }
    out
}

/// Checks a widget family: no ring without focus, at least one with it.
macro_rules! assert_focus_ring {
    ($name:expr, $add:expr) => {{
        let ctx = test_support::ctx();
        let mut add = $add;
        test_support::settle(&ctx, SIZE, &mut add);
        let unfocused = test_support::frame_output(&ctx, SIZE, 3.0, Vec::new(), &mut add);
        assert!(
            focus_ring_rects(&unfocused.1).is_empty(),
            "{} drew a focus ring without focus",
            $name
        );
        let focused =
            test_support::frame_output(&ctx, SIZE, 3.1, key_events(egui::Key::Tab), &mut add);
        let id = ctx
            .memory(|memory| memory.focused())
            .expect("Tab focuses the widget");
        let rect = ctx
            .read_response(id)
            .expect("the focused widget has a response")
            .rect;
        let rings = focus_ring_rects(&focused.1);
        assert!(
            rings.iter().any(|ring| ring.contains(rect.center())),
            "{} drew no focus ring around the focused widget: {:?}",
            $name,
            rings
        );
    }};
}

#[test]
fn every_widget_family_draws_a_focus_ring() {
    let mut cache = ShapeCache::new();
    assert_focus_ring!("round button", |ui: &mut egui::Ui| {
        round_button::round_button(
            ui,
            round_button::Kind::Filled,
            "Start",
            Icon::Play,
            44.0,
            &mut cache,
        );
    });

    let mut cache = ShapeCache::new();
    assert_focus_ring!("text button", |ui: &mut egui::Ui| {
        text_button::text_button(ui, "Start break", text_button::Kind::Filled, &mut cache);
    });

    assert_focus_ring!("tabs", |ui: &mut egui::Ui| {
        tabs::tabs(ui, ["To-do", "Completed"], 0, &crate::theme::type_::CAPTION);
    });

    let mut cache = ShapeCache::new();
    assert_focus_ring!("toggle", |ui: &mut egui::Ui| {
        toggle::toggle(ui, false, "Sound", &mut cache);
    });

    let mut cache = ShapeCache::new();
    assert_focus_ring!("stepper", |ui: &mut egui::Ui| {
        stepper::stepper(ui, 4, (0, 10), "blocks", "Daily goal", &mut cache);
    });

    let mut cache = ShapeCache::new();
    let mut value = 0.5;
    assert_focus_ring!("slider", |ui: &mut egui::Ui| {
        slider::slider(ui, &mut value, "Volume", &mut cache);
    });

    let mut cache = ShapeCache::new();
    let mut text = String::new();
    assert_focus_ring!("text input", |ui: &mut egui::Ui| {
        text_input::text_input(ui, &mut text, "Task name", "Enter", false, &mut cache);
    });

    let mut cache = ShapeCache::new();
    let mut view = crate::widgets::task_row::TaskView {
        title: "Write the report".into(),
        meta: "Today · 2 pomodoros".into(),
        current: false,
    };
    assert_focus_ring!("task row", |ui: &mut egui::Ui| {
        crate::widgets::task_row::task_row(
            ui,
            &mut view,
            crate::widgets::task_row::RowState::Normal,
            &mut cache,
        );
    });
}
