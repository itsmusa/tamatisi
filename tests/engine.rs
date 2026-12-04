//! Drives the public engine through a full sequence with explicit instants.
//! The engine never reads the clock itself, so every step is reproducible.

use std::time::{Duration, Instant};

use tamatisi::engine::{Config, Engine, Event, Phase, Status};

fn config(focus_secs: u64, break_secs: u64, idle_secs: u64) -> Config {
    Config {
        focus: Duration::from_secs(focus_secs),
        brk: Duration::from_secs(break_secs),
        idle_reset: Duration::from_secs(idle_secs),
    }
}

fn at(base: Instant, secs: u64) -> Instant {
    base + Duration::from_secs(secs)
}

#[test]
fn focus_pause_resume_end_break_and_skip() {
    let base = Instant::now();
    let mut engine = Engine::new(config(120, 30, 15 * 60));

    let start = engine.snapshot(base);
    assert_eq!((start.phase, start.status), (Phase::Focus, Status::Ready));
    assert_eq!((start.remaining_secs, start.total_secs), (120, 120));
    assert!(!start.warn);

    engine.start(base);
    let running = engine.snapshot(base);
    assert_eq!(running.status, Status::Running);
    assert_eq!(running.remaining_secs, 120);
    assert_eq!(running.total_secs, 120);
    assert!(!running.warn);

    engine.pause(at(base, 10));
    let paused = engine.snapshot(at(base, 10));
    assert_eq!(paused.status, Status::Paused);
    assert_eq!(paused.remaining_secs, 110);
    assert!(!paused.warn, "a paused focus block never warns");
    assert_eq!(
        engine.snapshot(at(base, 20)).remaining_secs,
        110,
        "a paused block does not count down"
    );

    engine.resume(at(base, 20));
    let resumed = engine.snapshot(at(base, 20));
    assert_eq!(resumed.status, Status::Running);
    assert_eq!(resumed.remaining_secs, 110);

    // One tick a second up to the deadline (a larger gap reads as a suspend).
    for sec in 21..130 {
        assert!(engine.tick(at(base, sec)).is_empty(), "second {sec}");
    }
    assert_eq!(engine.snapshot(at(base, 129)).remaining_secs, 1);

    assert_eq!(
        engine.tick(at(base, 130)),
        vec![Event::PhaseEnded(Phase::Focus)]
    );
    let break_ready = engine.snapshot(at(base, 130));
    assert_eq!(
        (break_ready.phase, break_ready.status),
        (Phase::Break, Status::Ready)
    );
    assert_eq!(
        (break_ready.remaining_secs, break_ready.total_secs),
        (30, 30)
    );
    assert!(!break_ready.warn, "a break never warns");

    engine.start(at(base, 130));
    let break_running = engine.snapshot(at(base, 130));
    assert_eq!(break_running.status, Status::Running);
    assert_eq!(break_running.remaining_secs, 30);
    for sec in 131..140 {
        assert!(engine.tick(at(base, sec)).is_empty(), "second {sec}");
    }
    assert_eq!(engine.snapshot(at(base, 140)).remaining_secs, 20);

    engine.skip();
    let skipped = engine.snapshot(at(base, 140));
    assert_eq!(
        (skipped.phase, skipped.status),
        (Phase::Focus, Status::Ready)
    );
    assert_eq!((skipped.remaining_secs, skipped.total_secs), (120, 120));
}

#[test]
fn stop_returns_to_focus_ready_from_a_break() {
    let base = Instant::now();
    let mut engine = Engine::new(config(10, 30, 15 * 60));
    engine.start(base);
    for sec in 1..=10 {
        engine.tick(at(base, sec));
    }
    assert_eq!(engine.snapshot(at(base, 10)).phase, Phase::Break);
    engine.start(at(base, 10));
    engine.stop();
    let snap = engine.snapshot(at(base, 10));
    assert_eq!((snap.phase, snap.status), (Phase::Focus, Status::Ready));
    assert_eq!((snap.remaining_secs, snap.total_secs), (10, 10));
}

#[test]
fn idle_break_pause_resets_to_focus_ready_after_the_timeout() {
    let base = Instant::now();
    let idle = Duration::from_secs(15 * 60);
    let mut engine = Engine::new(config(10, 30, 15 * 60));
    engine.start(base);
    for sec in 1..=10 {
        engine.tick(at(base, sec));
    }
    engine.start(at(base, 10));
    engine.pause(at(base, 11));
    assert_eq!(engine.snapshot(at(base, 11)).status, Status::Paused);

    assert!(engine
        .tick(at(base, 11) + idle - Duration::from_millis(1))
        .is_empty());
    assert_eq!(engine.tick(at(base, 11) + idle), vec![Event::Changed]);
    let snap = engine.snapshot(at(base, 11) + idle);
    assert_eq!((snap.phase, snap.status), (Phase::Focus, Status::Ready));
    assert_eq!((snap.remaining_secs, snap.total_secs), (10, 10));
}

#[test]
fn warn_flag_turns_on_for_the_last_minute_of_running_focus_only() {
    let base = Instant::now();
    let mut engine = Engine::new(config(120, 120, 15 * 60));
    engine.start(base);

    assert!(!engine.snapshot(at(base, 59)).warn, "61 s left");
    assert!(engine.snapshot(at(base, 60)).warn, "60 s left");
    assert!(engine.snapshot(at(base, 61)).warn, "59 s left");

    engine.pause(at(base, 70));
    assert!(!engine.snapshot(at(base, 70)).warn, "paused never warns");

    let mut engine = Engine::new(config(10, 120, 15 * 60));
    engine.start(base);
    for sec in 1..=10 {
        engine.tick(at(base, sec));
    }
    engine.start(at(base, 10));
    let snap = engine.snapshot(at(base, 70));
    assert_eq!((snap.phase, snap.status), (Phase::Break, Status::Running));
    assert_eq!(snap.remaining_secs, 60);
    assert!(!snap.warn, "a running break never warns");
}

#[test]
fn remaining_seconds_round_up_until_the_true_end() {
    let base = Instant::now();
    let mut engine = Engine::new(config(60, 30, 15 * 60));
    engine.start(base);

    assert_eq!(
        engine
            .snapshot(base + Duration::from_millis(900))
            .remaining_secs,
        60,
        "59.1 s left rounds up to 60"
    );
    assert_eq!(
        engine
            .snapshot(base + Duration::from_millis(59_800))
            .remaining_secs,
        1,
        "0.2 s left rounds up to 1"
    );
    assert_eq!(
        engine
            .snapshot(base + Duration::from_secs(60))
            .remaining_secs,
        0
    );
}
