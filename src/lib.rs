//! Tamatisi, a small Pomodoro timer for Linux.
//!
//! `run` starts the application; the code itself lives in `app`. The pure
//! core (`engine`, `settings`, `history`, `tasks`) is public so the integration
//! tests in `tests/` can drive it without a window.

mod app;
pub mod domain;
mod events;
mod platform;
mod runtime;
pub mod store;
mod ui;

pub use domain::{engine, history, settings, tasks};
pub(crate) use platform::{audio, autostart, hotkey, session, single_instance, tray, x11};
#[cfg(debug_assertions)]
pub(crate) use ui::debug_state;
pub(crate) use ui::{
    art, backdrop, brush, fonts, glass, icons, mascot, motion, pill, screens, theme, widgets,
    window_icon,
};

use std::sync::atomic::AtomicU64;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};

use eframe::egui;

use crate::app::{engine_config, open_history, open_tasks, TamatisiApp};
use crate::engine::Engine;

/// Starts the app: parses the debug flags, takes the single-instance socket,
/// loads the settings, starts the threads and opens the window.
pub fn run() -> eframe::Result {
    // Debug builds only: the widget gallery opens instead of the app, and
    // skips the single-instance check so it runs next to the real app.
    #[cfg(debug_assertions)]
    if std::env::args().any(|arg| arg == "--widget-gallery") {
        return widgets::gallery::run();
    }
    // `--debug-state <name>` starts the timer in one state (T2, for comparing with FigCraft).
    #[cfg(debug_assertions)]
    let debug_scenario = debug_state::Scenario::from_args(std::env::args());

    let (event_tx, event_rx) = mpsc::channel();
    let instance = match single_instance::acquire(event_tx.clone()) {
        Ok(Some(guard)) => Some(guard),
        Ok(None) => return Ok(()),
        Err(err) => {
            eprintln!("single instance check failed: {err}");
            return Ok(());
        }
    };

    let loaded = store::settings::load();
    if let Err(err) = store::settings::ensure_file() {
        eprintln!("failed to create settings file: {err}");
    }
    let config = engine_config(&loaded);

    if loaded.autostart {
        if let Err(err) = autostart::sync(true) {
            eprintln!("failed to sync autostart: {err}");
        }
    } else if autostart::is_enabled() {
        if let Err(err) = autostart::sync(false) {
            eprintln!("failed to sync autostart: {err}");
        }
    }

    let engine = Engine::new(config);
    #[cfg(debug_assertions)]
    let (engine, debug_start) = debug_state::start(debug_scenario, engine, config);
    let engine = Arc::new(Mutex::new(engine));
    let window_size = x11::geometry(loaded.mode);
    let shared_settings = Arc::new(Mutex::new(loaded.clone()));
    let flash = Arc::new(Mutex::new(None));
    let (signal_tx, signal_rx) = mpsc::channel();
    let (x11_tx, x11_rx) = mpsc::channel();
    let audio_tx = audio::spawn(Arc::clone(&shared_settings));
    let preview_tx = audio_tx.clone();
    let pill_rect = Arc::new(Mutex::new(pill::InputRects::default()));

    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([window_size.width as f32, window_size.height as f32])
        .with_decorations(false)
        .with_transparent(true)
        .with_resizable(false)
        .with_visible(false)
        .with_app_id("tamatisi")
        .with_window_type(egui::viewport::X11WindowType::Normal);
    // The taskbar and Alt-Tab icon: the tray's tomato art, decoded once.
    if let Some(icon) = window_icon::get() {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        event_loop_builder: Some(Box::new(force_x11_event_loop)),
        ..Default::default()
    };

    eframe::run_native(
        "Tamatisi",
        options,
        Box::new(move |cc| {
            let (history_writer, history) = open_history(cc.egui_ctx.clone(), event_tx.clone());
            let block_tx = history_writer.sender();
            let current_task = Arc::new(AtomicU64::new(0));
            runtime::spawn_tick_loop(
                cc.egui_ctx.clone(),
                Arc::clone(&engine),
                Arc::clone(&flash),
                signal_rx,
                audio_tx,
                block_tx,
                Arc::clone(&current_task),
            );
            let mut app = TamatisiApp::new(
                cc,
                engine,
                shared_settings,
                flash,
                signal_tx,
                event_tx,
                event_rx,
                instance,
                pill_rect,
                x11_tx,
                x11_rx,
            );
            app.history = history;
            app.history_writer = Some(history_writer);
            app.current_task = current_task;
            app.preview_tx = Some(preview_tx);
            let today = chrono::Local::now().date_naive();
            app.ui.set_tasks(open_tasks(today));
            #[cfg(debug_assertions)]
            debug_state::pin_hover(&mut app.ui, std::env::args(), today);
            #[cfg(debug_assertions)]
            {
                let second = app
                    .ui
                    .tasks
                    .list
                    .open_today(today)
                    .get(1)
                    .map(|task| task.id);
                if let Some(screen) = debug_state::screen_requested(std::env::args(), second) {
                    app.ui.screen = screen;
                }
            }
            #[cfg(debug_assertions)]
            if let Some(start) = debug_start {
                debug_state::install(start, &mut app);
            }
            Ok(Box::new(app))
        }),
    )
}

/// Forces winit's X11 backend for both entry points. Tamatisi is an X11 app
/// (XWayland on a Wayland session); `accesskit` also turns on winit's Wayland
/// backend, which would otherwise be picked there and fail at start-up.
fn force_x11_event_loop(builder: &mut eframe::EventLoopBuilder<eframe::UserEvent>) {
    use winit::platform::x11::EventLoopBuilderExtX11;
    builder.with_x11();
}
