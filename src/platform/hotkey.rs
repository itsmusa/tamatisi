use std::sync::mpsc::Sender;
use std::thread;
use std::time::Duration;

use eframe::egui;
use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};

use crate::runtime::RuntimeSignal;

const POLL_INTERVAL: Duration = Duration::from_millis(50);

pub fn spawn(ctx: egui::Context, tx: Sender<RuntimeSignal>) -> Result<(), String> {
    let manager = GlobalHotKeyManager::new()
        .map_err(|err| format!("cannot create the global hotkey manager: {err}"))?;

    let hotkey = HotKey::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyP);
    manager
        .register(hotkey)
        .map_err(|err| format!("cannot register Ctrl+Alt+P: {err}"))?;

    thread::Builder::new()
        .name("hotkey-events".to_string())
        .spawn(move || {
            // The manager must outlive the registration, so it lives in this thread
            // for the whole process lifetime.
            let _manager = manager;
            loop {
                let mut had_event = false;
                while let Ok(event) = GlobalHotKeyEvent::receiver().try_recv() {
                    had_event = true;
                    if event.state() != HotKeyState::Pressed {
                        continue;
                    }
                    if tx.send(RuntimeSignal::Toggle).is_err() {
                        eprintln!("hotkey: event receiver is gone, stopping");
                        return;
                    }
                    ctx.request_repaint();
                }
                if !had_event {
                    thread::sleep(POLL_INTERVAL);
                }
            }
        })
        .map_err(|err| format!("cannot spawn the hotkey listener thread: {err}"))?;

    Ok(())
}
