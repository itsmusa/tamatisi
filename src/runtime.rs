use eframe::egui;
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use crate::engine::{Engine, Event, Phase, Snapshot};

const TICK_INTERVAL: Duration = Duration::from_millis(250);

#[derive(Clone, Copy, Debug)]
pub enum RuntimeSignal {
    Suspend,
    Toggle,
}

pub fn spawn_tick_loop(
    ctx: egui::Context,
    engine: Arc<Mutex<Engine>>,
    flash: Arc<Mutex<Option<Phase>>>,
    signal_rx: Receiver<RuntimeSignal>,
    audio_tx: Sender<Phase>,
) {
    thread::spawn(move || {
        let mut last_snapshot: Option<Snapshot> = None;

        loop {
            let now = Instant::now();
            let (snapshot, events) = {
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
                (guard.snapshot(now), events)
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
                    ctx.request_repaint();
                }
            }

            ctx.request_repaint_after(TICK_INTERVAL);
            thread::sleep(TICK_INTERVAL);
        }
    });
}
