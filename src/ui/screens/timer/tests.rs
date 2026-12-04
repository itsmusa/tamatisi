use super::*;
use crate::theme::size::TOP_BAR_H;
use crate::widgets::test_support::{self, click_events, key_events};
use eframe::egui::{self};

const WIDTH: f32 = 483.0;

/// The body below the top bar, for a window `height` tall.
fn body(height: f32) -> Rect {
    Rect::from_min_max(Pos2::new(0.0, TOP_BAR_H), Pos2::new(WIDTH, height))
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

fn home() -> Snapshot {
    snapshot(Phase::Focus, Status::Ready)
}

/// One frame of the screen at `height`. `time` drives egui's animations;
/// `now` is the screen's clock.
fn run(
    ctx: &egui::Context,
    height: f32,
    snap: &Snapshot,
    now: Instant,
    state: &mut TimerUiState,
    time: f64,
    events: Vec<egui::Event>,
) -> Option<Action> {
    run_with(
        ctx,
        height,
        snap,
        now,
        state,
        time,
        events,
        &TaskList::default(),
    )
}

/// `run` with a task list. The changes the card asks for are left in
/// `state.changes`; `ui.rs` applies them.
#[allow(clippy::too_many_arguments)]
fn run_with(
    ctx: &egui::Context,
    height: f32,
    snap: &Snapshot,
    now: Instant,
    state: &mut TimerUiState,
    time: f64,
    events: Vec<egui::Event>,
    list: &TaskList,
) -> Option<Action> {
    let settings = Settings::default();
    let mut action = None;
    test_support::frame(ctx, Vec2::new(WIDTH, height), time, events, |ui| {
        let ctx = TimerCtx {
            snapshot: snap,
            settings: &settings,
            look: Look::Frost,
            now,
            done_today: 0,
            task: Some(TASK),
            tasks: list,
            today: today(),
            current_task: None,
        };
        action = show(ui, body(height), &ctx, state);
    });
    action
}

fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, 2).unwrap()
}

/// A list of open tasks for today, with their pomodoros, in order.
fn list_of(rows: &[(&str, u32)]) -> TaskList {
    let mut list = TaskList::default();
    for (title, pomodoros) in rows {
        let id = list.add(title, today()).unwrap();
        for _ in 0..*pomodoros {
            list.add_pomodoro(id).unwrap();
        }
    }
    list
}

/// Twenty empty frames with `list`, so the card settles.
fn settle_with(ctx: &egui::Context, state: &mut TimerUiState, list: &TaskList) {
    for step in 0..20 {
        run_with(
            ctx,
            640.0,
            &home(),
            Instant::now(),
            state,
            f64::from(step) * 0.1,
            Vec::new(),
            list,
        );
    }
}

/// A row of the card: the rectangle a row of one line takes at 640 px.
fn row_rect(index: usize) -> Rect {
    let list = home_layout(body(640.0), CardBody::List(0.0)).list.unwrap();
    let top = list.top() + index as f32 * (ROW_HEIGHT + ROW_GAP);
    Rect::from_min_size(Pos2::new(list.left(), top), Vec2::new(ROW_W, ROW_HEIGHT))
}

/// One line of title: the height of a row that does not show its actions
/// (8 px pad + 16 px title + 2 px drop + 14 px meta + 8 px pad).
const ROW_HEIGHT: f32 = 48.0;

const TASK: &str = "Write the tests";

/// The running layout's third button (Stop or Skip) with a task line, at `height`.
fn running_third(height: f32) -> Rect {
    running_layout(body(height), true, type_::DISPLAY.line_height)
        .controls
        .third
}

/// Twenty empty frames, so the layout and fades settle.
fn settled(
    ctx: &egui::Context,
    height: f32,
    snap: &Snapshot,
    now: Instant,
    state: &mut TimerUiState,
) {
    for step in 0..20 {
        run(
            ctx,
            height,
            snap,
            now,
            state,
            f64::from(step) * 0.1,
            Vec::new(),
        );
    }
}

fn overlaps(a: Rect, b: Rect) -> bool {
    a.intersect(b).width() > 0.0 && a.intersect(b).height() > 0.0
}

#[test]
fn dial_box_snaps_to_the_physical_pixel_grid() {
    // At 1.5x the dial's left edge (242.5 pt) falls between pixels. Snapped,
    // every edge is on a whole physical pixel and the box is 261 × 198 px.
    let dial = Rect::from_min_size(Pos2::new(242.5, 56.0), Vec2::new(DIAL_W, DIAL_H));
    let snapped = snap_to_pixels(dial, 1.5);
    for v in [
        snapped.left(),
        snapped.top(),
        snapped.right(),
        snapped.bottom(),
    ] {
        let px = v * 1.5;
        assert!((px - px.round()).abs() < 1e-3, "{v} pt is off the grid");
    }
    let size = snapped.size() * 1.5;
    assert!((size.x - 261.0).abs() < 1e-3 && (size.y - 198.0).abs() < 1e-3);
    assert!((dial.center().x - snapped.center().x).abs() <= 1.0);
}

#[test]
fn home_layout_parts_do_not_overlap_and_stay_inside_at_640_and_520() {
    for height in [640.0, 520.0] {
        let body = body(height);
        let window = Rect::from_min_max(Pos2::ZERO, Pos2::new(WIDTH, height));
        let l = home_layout(body, CardBody::Empty);
        let parts = [
            ("mascot", l.mascot),
            ("dial", l.dial),
            ("input", l.input),
            ("card", l.card),
            ("music", l.controls.music),
            ("start", l.controls.main),
            ("stop", l.controls.third),
        ];
        for (name, rect) in parts {
            assert!(
                window.contains_rect(rect),
                "{name} at {height} leaves the window: {rect:?}"
            );
        }
        // The column parts, the mascot and the card's contents never overlap.
        let column = [
            l.dial,
            l.input,
            l.card,
            l.controls.music,
            l.controls.main,
            l.controls.third,
        ];
        for (i, a) in column.iter().enumerate() {
            for b in &column[i + 1..] {
                assert!(!overlaps(*a, *b), "{a:?} overlaps {b:?} at {height}");
            }
        }
        assert!(
            !overlaps(l.mascot, l.input),
            "the mascot stays left of the column"
        );
        assert!(l.card.contains_rect(l.tabs) && l.card.contains_rect(l.see_all));
        assert!(l.card.contains_rect(l.empty), "empty state inside the card");
    }
}

#[test]
fn home_layout_matches_screen_1_at_640() {
    let l = home_layout(body(640.0), CardBody::Empty);
    assert_eq!(l.dial.size(), Vec2::new(174.0, 132.0));
    assert_eq!(l.dial.left(), 242.5, "the dial is centred on the column");
    assert_eq!(l.input.left(), 200.0);
    assert_eq!(l.input.width(), 259.0);
    assert_eq!(l.card.left(), 200.0);
    assert_eq!(l.card.width(), 259.0);
    assert_eq!(l.controls.main.size(), Vec2::splat(64.0));
    assert_eq!(l.controls.music.size(), Vec2::splat(44.0));
    assert_eq!(
        l.card.height(),
        228.0,
        "the card hugs its content (screen 15)"
    );
    assert_eq!(l.card.bottom(), 480.0);
    assert_eq!(
        l.controls.main.center().y,
        524.0,
        "controls centre: 12 px under the card, on screen 15"
    );
    assert_eq!(
        l.controls.third.left() - l.controls.main.right(),
        28.0,
        "28 px between main and third"
    );
}

#[test]
fn the_main_glyph_is_the_designs_28_px() {
    // FigCraft's Play and Pause instances on the 64 px disc are 28 × 28
    // (15 × 16 px ink); the side buttons' glyphs are 24.
    assert_eq!(icon::XL, 28.0);
    assert_eq!(SIDE_GLYPH, 24.0);
}

#[test]
fn the_main_glyph_rasterises_at_the_designs_ink_size() {
    // The design's 28 px Play instance has a 15.45 × 16.33 px triangle; with
    // antialiasing its raster is 16 × 18 px. The old 24 px glyph rasterises
    // at 14 × 15 and the 32 px one at 18 × 21, outside these bounds, so the
    // test fails if the glyph size drifts.
    let px = icon::XL.round() as u32;
    let side = px as usize;
    let img = crate::art::rasterise(Icon::Play.svg(), px, color::ON_ACCENT);
    let (mut x0, mut y0, mut x1, mut y1) = (side, side, 0, 0);
    for y in 0..side {
        for x in 0..side {
            if img.pixels[y * side + x].a() > 0 {
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x + 1);
                y1 = y1.max(y + 1);
            }
        }
    }
    let (w, h) = (x1 - x0, y1 - y0);
    assert!((15..=17).contains(&w), "Play ink is {w} px wide");
    assert!((17..=19).contains(&h), "Play ink is {h} px tall");
}

#[test]
fn home_card_shrinks_first_at_520() {
    let short = home_layout(body(520.0), CardBody::Empty);
    let tall = home_layout(body(640.0), CardBody::Empty);
    assert_eq!(short.dial, tall.dial, "the dial does not move");
    assert_eq!(short.input, tall.input, "the input does not move");
    assert_eq!(
        short.card.height(),
        162.0,
        "228 at 640; the card gives up the 66 px the pinned controls need"
    );
    assert_eq!(
        short.controls.main.center().y,
        458.0,
        "pinned: the main button's bottom edge is 30 px above 520"
    );
}

#[test]
fn home_card_height_follows_the_content() {
    // Tabs, the two pads and the empty state; nothing else.
    let l = home_layout(body(640.0), CardBody::Empty);
    let content = CARD_PAD_TOP
        + tabs::row_height(&type_::CAPTION)
        + EMPTY_PAD_TOP
        + empty_block_height()
        + EMPTY_PAD_BOTTOM;
    assert_eq!(l.card.height(), content);
}

#[test]
fn a_list_card_matches_screen_16_at_640() {
    // Four one-line rows on screen 16: the card ends at 518 and the
    // controls follow it 12 px later (their centre at 562).
    let l = home_layout(body(640.0), CardBody::List(list_height(&[ROW_HEIGHT; 4])));
    assert_eq!(l.card.bottom(), 518.0);
    assert_eq!(l.controls.main.center().y, 562.0);
}

/// The input's centre, from the Home layout at 640 px.
fn input_centre() -> Pos2 {
    home_layout(body(640.0), CardBody::Empty).input.center()
}

#[test]
fn enter_adds_the_typed_title_and_keeps_focus() {
    let ctx = test_support::ctx();
    let mut state = TimerUiState::default();
    let list = TaskList::default();
    settle_with(&ctx, &mut state, &list);

    let click = click_events(input_centre());
    run_with(
        &ctx,
        640.0,
        &home(),
        Instant::now(),
        &mut state,
        3.0,
        click,
        &list,
    );
    let typed = vec![egui::Event::Text("Plan the week".into())];
    run_with(
        &ctx,
        640.0,
        &home(),
        Instant::now(),
        &mut state,
        3.1,
        typed,
        &list,
    );
    let enter = key_events(Key::Enter);
    run_with(
        &ctx,
        640.0,
        &home(),
        Instant::now(),
        &mut state,
        3.2,
        enter,
        &list,
    );

    assert_eq!(state.changes, vec![TaskChange::Add("Plan the week".into())]);
    assert_eq!(state.draft, "", "the draft clears after adding");

    // Focus is kept: the next text goes into the field.
    let next = vec![egui::Event::Text("Next".into())];
    run_with(
        &ctx,
        640.0,
        &home(),
        Instant::now(),
        &mut state,
        3.3,
        next,
        &list,
    );
    assert_eq!(state.draft, "Next");
}

#[test]
fn enter_on_a_blank_draft_adds_nothing() {
    let ctx = test_support::ctx();
    let mut state = TimerUiState::default();
    let list = TaskList::default();
    settle_with(&ctx, &mut state, &list);

    run_with(
        &ctx,
        640.0,
        &home(),
        Instant::now(),
        &mut state,
        3.0,
        click_events(input_centre()),
        &list,
    );
    let blank = vec![egui::Event::Text("   ".into())];
    run_with(
        &ctx,
        640.0,
        &home(),
        Instant::now(),
        &mut state,
        3.1,
        blank,
        &list,
    );
    run_with(
        &ctx,
        640.0,
        &home(),
        Instant::now(),
        &mut state,
        3.2,
        key_events(Key::Enter),
        &list,
    );

    assert!(state.changes.is_empty(), "a blank title is not a task");
}

#[test]
fn escape_clears_the_draft_and_releases_focus() {
    let ctx = test_support::ctx();
    let mut state = TimerUiState::default();
    let list = TaskList::default();
    settle_with(&ctx, &mut state, &list);

    run_with(
        &ctx,
        640.0,
        &home(),
        Instant::now(),
        &mut state,
        3.0,
        click_events(input_centre()),
        &list,
    );
    let text = vec![egui::Event::Text("half a thought".into())];
    run_with(
        &ctx,
        640.0,
        &home(),
        Instant::now(),
        &mut state,
        3.1,
        text,
        &list,
    );
    run_with(
        &ctx,
        640.0,
        &home(),
        Instant::now(),
        &mut state,
        3.2,
        key_events(Key::Escape),
        &list,
    );
    assert_eq!(state.draft, "", "Esc clears the text");

    let later = vec![egui::Event::Text("x".into())];
    run_with(
        &ctx,
        640.0,
        &home(),
        Instant::now(),
        &mut state,
        3.3,
        later,
        &list,
    );
    assert_eq!(state.draft, "", "the field has lost focus");
    assert!(state.changes.is_empty());
}

#[test]
fn clicking_a_row_asks_to_select_it() {
    let ctx = test_support::ctx();
    let mut state = TimerUiState::default();
    let list = list_of(&[("Write the report", 2), ("Review notes", 1)]);
    settle_with(&ctx, &mut state, &list);

    let second = list.open_today(today())[1].id;
    let on_title = Pos2::new(row_rect(1).left() + 60.0, row_rect(1).center().y);
    run_with(
        &ctx,
        640.0,
        &home(),
        Instant::now(),
        &mut state,
        3.0,
        click_events(on_title),
        &list,
    );
    assert_eq!(state.changes, vec![TaskChange::Select(second)]);
}

#[test]
fn the_dot_asks_to_complete_and_delete_asks_to_delete() {
    let ctx = test_support::ctx();
    let mut state = TimerUiState::default();
    let list = list_of(&[("Write the report", 2), ("Review notes", 1)]);
    settle_with(&ctx, &mut state, &list);
    let first = list.open_today(today())[0].id;

    let dot = task_row::layout(row_rect(0), RowState::Normal).dot.center();
    run_with(
        &ctx,
        640.0,
        &home(),
        Instant::now(),
        &mut state,
        3.0,
        click_events(dot),
        &list,
    );
    assert_eq!(state.changes, vec![TaskChange::Complete(first)]);

    // Hover the row, then press its Delete.
    state.changes.clear();
    let hover = vec![egui::Event::PointerMoved(row_rect(0).center())];
    run_with(
        &ctx,
        640.0,
        &home(),
        Instant::now(),
        &mut state,
        3.1,
        hover,
        &list,
    );
    let delete = task_row::layout(row_rect(0), RowState::Hover)
        .delete
        .center();
    run_with(
        &ctx,
        640.0,
        &home(),
        Instant::now(),
        &mut state,
        3.2,
        click_events(delete),
        &list,
    );
    assert_eq!(state.changes, vec![TaskChange::Delete(first)]);
}

#[test]
fn edit_opens_the_tasks_screen_for_that_task() {
    let ctx = test_support::ctx();
    let mut state = TimerUiState::default();
    let list = list_of(&[("Write the report", 2)]);
    settle_with(&ctx, &mut state, &list);
    let id = list.open_today(today())[0].id;

    let hover = vec![egui::Event::PointerMoved(row_rect(0).center())];
    run_with(
        &ctx,
        640.0,
        &home(),
        Instant::now(),
        &mut state,
        3.0,
        hover,
        &list,
    );
    let edit = task_row::layout(row_rect(0), RowState::Hover)
        .edit
        .expect("edit is shown on hover")
        .center();
    let action = run_with(
        &ctx,
        640.0,
        &home(),
        Instant::now(),
        &mut state,
        3.1,
        click_events(edit),
        &list,
    );
    assert_eq!(
        action,
        Some(Action::Go(Screen::Tasks {
            tab: TaskTab::ToDo,
            editing: Some(id),
        }))
    );
}

#[test]
fn card_rows_read_today_and_mark_the_current_task() {
    let mut list = list_of(&[("Slice", 0), ("Design", 1), ("Settings", 2)]);
    let ids: Vec<u64> = list.open_today(today()).iter().map(|t| t.id).collect();
    let rows = card_rows(&list, today(), Some(ids[1]), TaskTab::ToDo, None);
    let meta: Vec<&str> = rows.iter().map(|r| r.view.meta.as_str()).collect();
    assert_eq!(
        meta,
        vec![
            "No pomodoros yet",
            "Today · 1 pomodoro",
            "Today · 2 pomodoros"
        ]
    );
    let current: Vec<bool> = rows.iter().map(|r| r.view.current).collect();
    assert_eq!(current, vec![false, true, false]);

    // Completing a task moves it to the Completed tab.
    // A fixed time on the test's own "today": the real clock would put the
    // completion on whatever day the test happens to run.
    let now = today()
        .and_hms_opt(9, 40, 0)
        .unwrap()
        .and_local_timezone(chrono::Local)
        .unwrap();
    list.complete(ids[0], now).unwrap();
    let open = card_rows(&list, today(), None, TaskTab::ToDo, None);
    assert_eq!(open.len(), 2, "the done task leaves To-do");
    let done = card_rows(&list, today(), None, TaskTab::Completed, None);
    assert_eq!(done.len(), 1);
    assert_eq!(done[0].id, ids[0]);
    assert_eq!(done[0].state, RowState::Done);
    assert!(
        done[0].view.meta.starts_with("Done "),
        "{}",
        done[0].view.meta
    );
    assert!(done[0].view.meta.ends_with("No pomodoros yet"));
}

#[test]
fn card_is_empty_with_no_open_tasks_today() {
    let list = TaskList::default();
    assert!(card_rows(&list, today(), None, TaskTab::ToDo, None).is_empty());
    assert!(card_rows(&list, today(), None, TaskTab::Completed, None).is_empty());
}

#[test]
fn start_click_emits_start() {
    let ctx = test_support::ctx();
    let mut state = TimerUiState::default();
    let snap = home();
    let now = Instant::now();
    settled(&ctx, 640.0, &snap, now, &mut state);

    let main = home_layout(body(640.0), CardBody::Empty)
        .controls
        .main
        .center();
    let action = run(&ctx, 640.0, &snap, now, &mut state, 3.0, click_events(main));
    assert_eq!(action, Some(Action::Start));
}

#[test]
fn space_starts_when_no_field_has_focus() {
    let ctx = test_support::ctx();
    let mut state = TimerUiState::default();
    let snap = home();
    let now = Instant::now();
    settled(&ctx, 640.0, &snap, now, &mut state);

    let action = run(
        &ctx,
        640.0,
        &snap,
        now,
        &mut state,
        3.0,
        key_events(egui::Key::Space),
    );
    assert_eq!(action, Some(Action::Start));
}

#[test]
fn space_is_ignored_while_the_input_has_focus() {
    let ctx = test_support::ctx();
    let mut state = TimerUiState::default();
    let snap = home();
    let now = Instant::now();
    settled(&ctx, 640.0, &snap, now, &mut state);

    let input = home_layout(body(640.0), CardBody::Empty).input.center();
    let focus = run(
        &ctx,
        640.0,
        &snap,
        now,
        &mut state,
        3.0,
        click_events(input),
    );
    assert_eq!(focus, None, "clicking the field starts nothing");

    // Space types into the field; it does not start the timer.
    let typed = vec![
        egui::Event::Text(" ".to_owned()),
        egui::Event::Key {
            key: egui::Key::Space,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::default(),
        },
    ];
    let action = run(&ctx, 640.0, &snap, now, &mut state, 3.1, typed);
    assert_eq!(action, None, "Space in the field does not start");
    assert_eq!(state.draft, " ", "the space went into the field");
}

#[test]
fn music_click_asks_to_toggle_the_sound() {
    let ctx = test_support::ctx();
    let mut state = TimerUiState::default();
    let snap = home();
    let now = Instant::now();
    settled(&ctx, 640.0, &snap, now, &mut state);

    let music = home_layout(body(640.0), CardBody::Empty)
        .controls
        .music
        .center();
    let action = run(
        &ctx,
        640.0,
        &snap,
        now,
        &mut state,
        3.0,
        click_events(music),
    );
    assert_eq!(action, Some(Action::ToggleSound));
}

#[test]
fn music_icon_is_muted_when_sound_is_off() {
    assert_eq!(music_icon(true), Icon::Music);
    assert_eq!(music_icon(false), Icon::MusicMuted);
}

#[test]
fn stop_click_in_focus_ready_does_nothing() {
    let ctx = test_support::ctx();
    let mut state = TimerUiState::default();
    let snap = home();
    let now = Instant::now();
    settled(&ctx, 640.0, &snap, now, &mut state);

    let stop = home_layout(body(640.0), CardBody::Empty)
        .controls
        .third
        .center();
    for (step, time) in [3.0, 3.2, 3.4].into_iter().enumerate() {
        let action = run(
            &ctx,
            640.0,
            &snap,
            now,
            &mut state,
            time,
            click_events(stop),
        );
        assert_eq!(action, None, "click {step} on the disabled Stop");
    }
    assert_eq!(state.armed, None, "a disabled Stop never arms");
}

#[test]
fn stop_in_focus_takes_two_clicks_on_the_screen() {
    let ctx = test_support::ctx();
    let mut state = TimerUiState::default();
    let snap = snapshot(Phase::Focus, Status::Running);
    let t0 = Instant::now();
    settled(&ctx, 640.0, &snap, t0, &mut state);

    let stop = running_third(640.0).center();
    let first = run(&ctx, 640.0, &snap, t0, &mut state, 3.0, click_events(stop));
    assert_eq!(first, None, "the first click arms");

    let second = run(
        &ctx,
        640.0,
        &snap,
        t0 + Duration::from_millis(500),
        &mut state,
        3.1,
        click_events(stop),
    );
    assert_eq!(
        second,
        Some(Action::Stop),
        "a second click within 2 s stops"
    );
}

#[test]
fn skip_in_break_is_one_click() {
    let ctx = test_support::ctx();
    let mut state = TimerUiState::default();
    let snap = snapshot(Phase::Break, Status::Running);
    let now = Instant::now();
    settled(&ctx, 640.0, &snap, now, &mut state);

    let skip = running_third(640.0).center();
    let action = run(&ctx, 640.0, &snap, now, &mut state, 3.0, click_events(skip));
    assert_eq!(action, Some(Action::Skip));
}

#[test]
fn stop_arms_then_stops_on_a_second_click_within_two_seconds() {
    let t0 = Instant::now();
    let (armed, first) = stop_click(None, Phase::Focus, t0);
    assert_eq!(first, None);
    assert!(is_armed(
        armed,
        Phase::Focus,
        t0 + Duration::from_millis(1900)
    ));

    let (armed, second) = stop_click(armed, Phase::Focus, t0 + Duration::from_millis(1900));
    assert_eq!(second, Some(Action::Stop));
    assert_eq!(armed, None);
}

#[test]
fn armed_stop_expires_after_two_seconds() {
    let t0 = Instant::now();
    let (armed, _) = stop_click(None, Phase::Focus, t0);
    assert!(!is_armed(armed, Phase::Focus, t0 + Duration::from_secs(2)));

    let (armed, action) = stop_click(armed, Phase::Focus, t0 + Duration::from_secs(3));
    assert_eq!(action, None, "a click after the window arms again");
    assert!(armed.is_some());
}

#[test]
fn phase_change_clears_the_armed_stop() {
    let t0 = Instant::now();
    let (armed, _) = stop_click(None, Phase::Focus, t0);
    assert!(!is_armed(
        armed,
        Phase::Break,
        t0 + Duration::from_millis(500)
    ));
}

#[test]
fn only_focus_ready_is_the_home_layout() {
    assert!(is_home(&home()));
    assert!(!is_home(&snapshot(Phase::Break, Status::Ready)));
    assert!(!is_home(&snapshot(Phase::Focus, Status::Running)));
    assert!(!is_home(&snapshot(Phase::Focus, Status::Paused)));
}

#[test]
fn running_controls_follow_context_section_2() {
    let rows = [
        (
            Phase::Focus,
            Status::Running,
            Icon::Pause,
            Action::Pause,
            Icon::Close,
        ),
        (
            Phase::Focus,
            Status::Paused,
            Icon::Play,
            Action::Resume,
            Icon::Close,
        ),
        (
            Phase::Break,
            Status::Ready,
            Icon::Play,
            Action::Start,
            Icon::Skip,
        ),
        (
            Phase::Break,
            Status::Running,
            Icon::Pause,
            Action::Pause,
            Icon::Skip,
        ),
        (
            Phase::Break,
            Status::Paused,
            Icon::Play,
            Action::Resume,
            Icon::Skip,
        ),
    ];
    for (phase, status, icon, action, third) in rows {
        let snap = snapshot(phase, status);
        assert_eq!(main_control(&snap), (icon, action), "{phase:?} {status:?}");
        assert_eq!(third_icon(phase), third, "third control in {phase:?}");
    }
}

#[test]
fn clock_is_mm_ss() {
    assert_eq!(clock(25 * 60), "25:00");
    assert_eq!(clock(59), "00:59");
    assert_eq!(clock(0), "00:00");
}

fn snap(phase: Phase, status: Status, warn: bool) -> Snapshot {
    Snapshot {
        warn,
        ..snapshot(phase, status)
    }
}

/// (chip, mood, time colour, line, main, third) of one running state.
type Row = (
    &'static str,
    Mood,
    Option<Color32>,
    Option<&'static str>,
    Action,
    Action,
);

#[test]
fn running_copy_follows_the_t2_table() {
    let stretch = Some("Stretch, drink some water");
    let cases: Vec<(Snapshot, Option<&str>, u32, Row)> = vec![
        (
            snap(Phase::Focus, Status::Running, false),
            Some(TASK),
            0,
            (
                "Focus · 1 of 4",
                Mood::Calm,
                Some(color::INK),
                Some(TASK),
                Action::Pause,
                Action::Stop,
            ),
        ),
        (
            snap(Phase::Focus, Status::Running, true),
            Some(TASK),
            0,
            (
                "Focus · last minute",
                Mood::Worried,
                Some(color::INK),
                Some(TASK),
                Action::Pause,
                Action::Stop,
            ),
        ),
        (
            snap(Phase::Focus, Status::Paused, false),
            Some(TASK),
            0,
            (
                "Paused",
                Mood::Question,
                Some(color::INK),
                Some(TASK),
                Action::Resume,
                Action::Stop,
            ),
        ),
        (
            snap(Phase::Break, Status::Ready, false),
            Some(TASK),
            0,
            (
                "Focus done",
                Mood::TimeUp,
                None,
                Some("Take a 5 min break"),
                Action::Start,
                Action::Skip,
            ),
        ),
        (
            snap(Phase::Break, Status::Running, false),
            None,
            0,
            (
                "Short break · 5 min",
                Mood::Rest,
                Some(color::INK),
                stretch,
                Action::Pause,
                Action::Skip,
            ),
        ),
        (
            snap(Phase::Break, Status::Paused, false),
            None,
            0,
            (
                "Break paused",
                Mood::Rest,
                Some(color::TEXT_3),
                stretch,
                Action::Resume,
                Action::Skip,
            ),
        ),
    ];
    for (snap, task, done, expected) in cases {
        let input = RunningInput {
            goal: 4,
            done_today: done,
            break_min: 5,
            task,
        };
        let copy = running_copy(&snap, &input);
        let got = (
            copy.chip.as_str(),
            copy.mood,
            copy.time_colour,
            copy.line.as_deref(),
            copy.main,
            copy.third,
        );
        assert_eq!(got, expected, "{snap:?}, task {task:?}, {done} done today");
    }
}

#[test]
fn focus_line_is_hidden_without_a_task_and_break_line_is_not() {
    let focus = snap(Phase::Focus, Status::Running, false);
    let copy = running_copy(
        &focus,
        &RunningInput {
            goal: 4,
            done_today: 0,
            break_min: 5,
            task: None,
        },
    );
    assert_eq!(copy.line, None, "no task, no line");

    let brk = snap(Phase::Break, Status::Running, false);
    let copy = running_copy(
        &brk,
        &RunningInput {
            goal: 4,
            done_today: 0,
            break_min: 5,
            task: None,
        },
    );
    assert_eq!(copy.line.as_deref(), Some("Stretch, drink some water"));
    assert!(!copy.dot, "break lines have no task dot");
}

#[test]
fn focus_chip_counts_today_and_reads_today_past_the_goal() {
    assert_eq!(focus_chip(0, 4), "Focus · 1 of 4", "the first block");
    assert_eq!(focus_chip(3, 4), "Focus · 4 of 4", "the goal's block");
    assert_eq!(focus_chip(4, 4), "Focus · 5 today", "past the goal");
    assert_eq!(focus_chip(0, 1), "Focus · 1 of 1");
    assert_eq!(focus_chip(1, 1), "Focus · 2 today");
}

#[test]
fn running_layout_matches_the_design_frames_at_640() {
    let l = running_layout(body(640.0), true, type_::DISPLAY.line_height);
    assert_eq!(l.chip.top(), 76.0, "chip 76–99 on screens 2–6");
    assert_eq!(l.chip.height(), 24.0);
    assert!(
        (l.mascot.top() - 112.0).abs() < 0.5,
        "mascot box 12 px under the chip"
    );
    assert_eq!(l.mascot.width(), 260.0);
    assert!(
        (l.time.center().y - 423.0).abs() < 1.0,
        "time glyphs 411–434"
    );
    let line = l.line.expect("a focus line");
    assert!((line.center().y - 462.0).abs() < 1.0, "line glyphs 457–468");
    assert!((l.controls.main.top() - 491.0).abs() < 0.5, "main 491–554");
    assert_eq!(l.controls.main.size(), Vec2::splat(64.0));
    assert!(
        (l.caption.top() - 567.0).abs() < 1.0,
        "caption under the controls"
    );

    // "Time up!" is 28 px tall, not 36, so the controls come up 8 px (screen 5).
    let up = running_layout(body(640.0), true, type_::HEADLINE.line_height);
    assert!((l.controls.main.top() - up.controls.main.top() - 8.0).abs() < 0.5);
}

#[test]
fn running_layout_parts_do_not_overlap_and_stay_inside_at_640_and_520() {
    let cases = [
        (true, type_::DISPLAY.line_height),
        (true, type_::HEADLINE.line_height),
        (false, type_::DISPLAY.line_height),
    ];
    for height in [640.0, 520.0] {
        let window = Rect::from_min_max(Pos2::ZERO, Pos2::new(WIDTH, height));
        for (has_line, time_h) in cases {
            let l = running_layout(body(height), has_line, time_h);
            let mut parts = vec![
                ("chip", l.chip),
                ("mascot", l.mascot),
                ("time", l.time),
                ("music", l.controls.music),
                ("main", l.controls.main),
                ("third", l.controls.third),
                ("caption", l.caption),
            ];
            if let Some(line) = l.line {
                parts.push(("line", line));
            }
            for (name, rect) in &parts {
                assert!(
                    window.contains_rect(*rect),
                    "{name} leaves the {height} px window: {rect:?}"
                );
            }
            for (i, (a, ra)) in parts.iter().enumerate() {
                for (b, rb) in &parts[i + 1..] {
                    assert!(
                        !overlaps(*ra, *rb),
                        "{a} overlaps {b} at {height} (line {has_line}): {ra:?} {rb:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn without_a_line_the_column_stays_centred() {
    let centre = |l: RunningLayout| (l.chip.top() + l.controls.main.bottom()) / 2.0;
    let with = running_layout(body(640.0), true, type_::DISPLAY.line_height);
    let without = running_layout(body(640.0), false, type_::DISPLAY.line_height);
    assert!((centre(with) - centre(without)).abs() < 0.01);
    assert_eq!(without.line, None);
    assert!(without.chip.top() > with.chip.top());
}
