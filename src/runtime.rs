use chrono::{DateTime, Local};
use eframe::egui;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use crate::engine::{Engine, Event, Phase, Snapshot};
use crate::history::BlockRecord;
use crate::store::history::HistoryCommand;

const TICK_INTERVAL: Duration = Duration::from_millis(250);

#[derive(Clone, Copy, Debug)]
pub enum RuntimeSignal {
    Suspend,
    Toggle,
}

/// The history record for one phase-end event (H1, K5): a finished Focus block
/// becomes a record with the configured minutes and the current task id
/// (`0` means none); a Break makes none, so it never counts on a task.
pub fn block_record(
    phase: Phase,
    ended_at: DateTime<Local>,
    minutes: u32,
    current_task: u64,
) -> Option<BlockRecord> {
    (phase == Phase::Focus).then(|| BlockRecord {
        ended_at,
        minutes,
        task_id: (current_task != 0).then_some(current_task),
    })
}

pub fn spawn_tick_loop(
    ctx: egui::Context,
    engine: Arc<Mutex<Engine>>,
    flash: Arc<Mutex<Option<Phase>>>,
    signal_rx: Receiver<RuntimeSignal>,
    audio_tx: Sender<Phase>,
    block_tx: Sender<HistoryCommand>,
    current_task: Arc<AtomicU64>,
) {
    thread::spawn(move || {
        let mut last_snapshot: Option<Snapshot> = None;

        loop {
            let now = Instant::now();
            let (snapshot, events, focus_minutes) = {
                let mut guard = match engine.lock() {
                    Ok(guard) => guard,
                    Err(poisoned) => {
                        eprintln!("engine lock poisoned; recovering");
                        poisoned.into_inner()
                    }
                };
                while let Ok(signal) = signal_rx.try_recv() {
                    match signal {
                        RuntimeSignal::Suspend => guard.suspend(now),
                        RuntimeSignal::Toggle => guard.toggle(now),
                    }
                }
                let events = guard.tick(now);
                (guard.snapshot(now), events, guard.focus_minutes())
            };

            if last_snapshot.as_ref() != Some(&snapshot) {
                last_snapshot = Some(snapshot);
                ctx.request_repaint();
            }

            for event in events {
                if let Event::PhaseEnded(phase) = event {
                    if let Ok(mut slot) = flash.lock() {
                        *slot = Some(phase);
                    }
                    if let Err(err) = audio_tx.send(phase) {
                        eprintln!("audio channel is closed: {err}");
                    }
                    if phase == Phase::Focus {
                        // Sent after the engine lock is released (the lock is
                        // scoped above), so the writer never waits on the tick.
                        let task = current_task.load(Ordering::Relaxed);
                        if let Some(record) = block_record(phase, Local::now(), focus_minutes, task)
                        {
                            if let Err(err) = block_tx.send(HistoryCommand::Record(record)) {
                                eprintln!("history channel is closed: {err}");
                            }
                        }
                    }
                    ctx.request_repaint();
                }
            }

            ctx.request_repaint_after(TICK_INTERVAL);
            thread::sleep(TICK_INTERVAL);
        }
    });
}
