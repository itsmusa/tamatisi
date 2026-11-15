mod audio;
mod autostart;
mod engine;
mod events;
mod fonts;
mod hotkey;
mod motion;
mod runtime;
mod session;
mod settings;
mod single_instance;
mod tray;
mod ui;
mod x11;

use std::process::Command;
use std::sync::atomic::{AtomicU16, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui;

use engine::{Config, Engine, Phase};
use events::AppEvent;
use runtime::RuntimeSignal;
use settings::{Position, Settings};

struct TamatisiApp {
    engine: Arc<Mutex<Engine>>,
    settings: Arc<Mutex<Settings>>,
    flash: Arc<Mutex<Option<Phase>>>,
    event_rx: mpsc::Receiver<AppEvent>,
    drag_tx: mpsc::Sender<()>,
    _instance: Option<single_instance::Guard>,
    input_width: Arc<AtomicU16>,
    ui: ui::UiState,
    last_outer: Option<egui::Rect>,
    save_at: Option<Instant>,
    fullscreen_hidden: bool,
    last_fullscreen: bool,
    positioned: bool,
}

impl TamatisiApp {
    #[allow(clippy::too_many_arguments)]
    fn new(
        cc: &eframe::CreationContext<'_>,
        engine: Arc<Mutex<Engine>>,
        settings: Arc<Mutex<Settings>>,
        flash: Arc<Mutex<Option<Phase>>>,
        signal_tx: mpsc::Sender<RuntimeSignal>,
        event_tx: mpsc::Sender<AppEvent>,
        event_rx: mpsc::Receiver<AppEvent>,
        instance: Option<single_instance::Guard>,
        input_width: Arc<AtomicU16>,
        drag_tx: mpsc::Sender<()>,
        drag_rx: mpsc::Receiver<()>,
    ) -> Self {
        fonts::install(&cc.egui_ctx);

        if let Err(err) = x11::spawn(
            cc.egui_ctx.clone(),
            event_tx.clone(),
            Arc::clone(&input_width),
            drag_tx.clone(),
            drag_rx,
        ) {
            eprintln!("x11 setup failed: {err}");
        }
        if let Err(err) = tray::spawn(Arc::clone(&settings), event_tx.clone()) {
            eprintln!("tray setup failed: {err}");
        }
        if let Err(err) = hotkey::spawn(cc.egui_ctx.clone(), signal_tx.clone()) {
            eprintln!("hotkey setup failed: {err}");
        }
        if let Err(err) = session::spawn(cc.egui_ctx.clone(), signal_tx) {
            eprintln!("session events failed: {err}");
        }

        // The window starts hidden so the first logic pass can place it using
        // the real egui scale factor.
        cc.egui_ctx.request_repaint();

        Self {
            engine,
            settings,
            flash,
            event_rx,
            drag_tx,
            _instance: instance,
            input_width,
            ui: ui::UiState::default(),
            last_outer: None,
            save_at: None,
            fullscreen_hidden: false,
            last_fullscreen: false,
            positioned: false,
        }
    }

    fn apply_fullscreen(&mut self, ctx: &egui::Context) {
        let hide = self.last_fullscreen
            && self
                .settings
                .lock()
                .map(|settings| settings.hide_in_fullscreen)
                .unwrap_or(false);
        if hide && !self.fullscreen_hidden {
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            self.fullscreen_hidden = true;
        } else if !hide && self.fullscreen_hidden {
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
            self.fullscreen_hidden = false;
        }
    }

    fn lock_engine(&self) -> std::sync::MutexGuard<'_, Engine> {
        self.engine
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn save_position(&mut self, rect: egui::Rect) {
        let position = Position {
            x: rect.min.x.round() as i32,
            y: rect.min.y.round() as i32,
        };
        if let Err(err) = settings::save_position(position) {
            eprintln!("failed to save window position: {err}");
            return;
        }
        let mut guard = self
            .settings
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.pos = Some(position);
    }

    fn update_settings(&mut self, change: impl FnOnce(&mut Settings)) -> bool {
        let mut current = match settings::load_for_update() {
            Ok(settings) => settings,
            Err(err) => {
                eprintln!("failed to read settings for update: {err}");
                return false;
            }
        };
        change(&mut current);
        if let Err(err) = settings::save(&current) {
            eprintln!("failed to save settings: {err}");
            return false;
        }
        let mut guard = self
            .settings
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        *guard = current;
        true
    }

    fn handle_event(&mut self, ctx: &egui::Context, event: AppEvent) {
        match event {
            AppEvent::Show => {
                if !self.fullscreen_hidden {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                }
            }
            AppEvent::Quit => {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            AppEvent::SetSound(value) => {
                let _ = self.update_settings(|settings| settings.sound = value);
                tray::refresh();
            }
            AppEvent::SetAutostart(value) => {
                if self.update_settings(|settings| settings.autostart = value) {
                    if let Err(err) = autostart::sync(value) {
                        eprintln!("failed to update autostart: {err}");
                        self.update_settings(|settings| settings.autostart = !value);
                    }
                }
                tray::refresh();
            }
            AppEvent::SetHideFullscreen(value) => {
                if self.update_settings(|settings| settings.hide_in_fullscreen = value) {
                    self.apply_fullscreen(ctx);
                }
                tray::refresh();
            }
            AppEvent::ResetPosition => match x11::reset_position(ctx) {
                Ok((x, y)) => {
                    self.last_outer = Some(egui::Rect::from_min_size(
                        egui::pos2(x as f32, y as f32),
                        egui::vec2(284.0, 106.0),
                    ));
                    self.save_at = Some(Instant::now());
                }
                Err(err) => eprintln!("failed to reset position: {err}"),
            },
            AppEvent::OpenSettings => match settings::ensure_file() {
                Ok(path) => {
                    if let Err(err) = Command::new("xdg-open").arg(&path).spawn() {
                        eprintln!("failed to open settings file: {err}");
                    }
                }
                Err(err) => eprintln!("failed to create settings file: {err}"),
            },
            AppEvent::Fullscreen(fullscreen) => {
                self.last_fullscreen = fullscreen;
                self.apply_fullscreen(ctx);
            }
        }
        ctx.request_repaint();
    }

    fn sync_position(&mut self, ctx: &egui::Context, now: Instant) {
        let outer = ctx.input(|input| input.viewport().outer_rect);
        if self.last_outer.is_none() {
            self.last_outer = outer;
        } else if outer != self.last_outer {
            self.last_outer = outer;
            self.save_at = Some(now + Duration::from_millis(800));
        }
        if self.save_at.is_some_and(|at| now >= at) {
            self.save_at = None;
            if let Some(rect) = outer {
                self.save_position(rect);
            }
        }
    }
}

impl eframe::App for TamatisiApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let now = Instant::now();

        if !self.positioned {
            let settings = self
                .settings
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .clone();
            let scale = f64::from(ctx.pixels_per_point());
            let (x, y) = x11::position_for(&settings, scale);
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(
                x as f32, y as f32,
            )));
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
            self.positioned = true;
        }

        if let Ok(mut slot) = self.flash.lock() {
            if let Some(phase) = slot.take() {
                self.ui.flash(phase);
            }
        }

        while let Ok(event) = self.event_rx.try_recv() {
            self.handle_event(ctx, event);
        }

        self.sync_position(ctx, now);
        ctx.request_repaint_after(Duration::from_millis(250));
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let now = Instant::now();
        let snapshot = self.lock_engine().snapshot(now);

        let action = crate::ui::show(ui, &snapshot, &mut self.ui);
        self.input_width.store(
            self.ui.width().round().clamp(1.0, 284.0) as u16,
            Ordering::Relaxed,
        );

        if let Some(action) = action {
            let mut engine = self.lock_engine();
            match action {
                ui::Action::Start => engine.start(now),
                ui::Action::Pause => engine.pause(now),
                ui::Action::Resume => engine.resume(now),
                ui::Action::Stop => engine.stop(),
                ui::Action::Skip => engine.skip(),
                ui::Action::Drag => {
                    let _ = self.drag_tx.send(());
                }
                ui::Action::Quit => {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
            ui.ctx().request_repaint();
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if self.save_at.is_some() {
            if let Some(rect) = self.last_outer {
                self.save_position(rect);
            }
        }
    }
}

fn main() -> eframe::Result {
    let (event_tx, event_rx) = mpsc::channel();
    let instance = match single_instance::acquire(event_tx.clone()) {
        Ok(Some(guard)) => Some(guard),
        Ok(None) => return Ok(()),
        Err(err) => {
            eprintln!("single instance check failed: {err}");
            return Ok(());
        }
    };

    let loaded = settings::load();
    if let Err(err) = settings::ensure_file() {
        eprintln!("failed to create settings file: {err}");
    }
    let config = Config {
        focus: Duration::from_secs(u64::from(loaded.focus_min) * 60),
        brk: Duration::from_secs(u64::from(loaded.break_min) * 60),
        idle_reset: Duration::from_secs(u64::from(loaded.idle_reset_min) * 60),
    };

    if loaded.autostart {
        if let Err(err) = autostart::sync(true) {
            eprintln!("failed to sync autostart: {err}");
        }
    } else if autostart::is_enabled() {
        if let Err(err) = autostart::sync(false) {
            eprintln!("failed to sync autostart: {err}");
        }
    }

    let engine = Arc::new(Mutex::new(Engine::new(config)));
    let shared_settings = Arc::new(Mutex::new(loaded.clone()));
    let flash = Arc::new(Mutex::new(None));
    let (signal_tx, signal_rx) = mpsc::channel();
    let (drag_tx, drag_rx) = mpsc::channel();
    let audio_tx = audio::spawn(Arc::clone(&shared_settings));
    let input_width = Arc::new(AtomicU16::new(210));

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([284.0, 106.0])
            .with_decorations(false)
            .with_transparent(true)
            .with_resizable(false)
            .with_always_on_top()
            .with_visible(false)
            .with_window_type(egui::viewport::X11WindowType::Utility),
        ..Default::default()
    };

    eframe::run_native(
        "Tamatisi",
        options,
        Box::new(move |cc| {
            runtime::spawn_tick_loop(
                cc.egui_ctx.clone(),
                Arc::clone(&engine),
                Arc::clone(&flash),
                signal_rx,
                audio_tx,
            );
            Ok(Box::new(TamatisiApp::new(
                cc,
                engine,
                shared_settings,
                flash,
                signal_tx,
                event_tx,
                event_rx,
                instance,
                input_width,
                drag_tx,
                drag_rx,
            )))
        }),
    )
}
