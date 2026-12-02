#[allow(dead_code)]
mod art;
mod audio;
mod autostart;
mod backdrop;
#[allow(dead_code)]
mod brush;
#[cfg(debug_assertions)]
mod debug_state;
mod engine;
mod events;
mod fonts;
#[allow(dead_code)]
mod fsutil;
#[allow(dead_code)]
mod glass;
#[allow(dead_code)]
mod history;
mod hotkey;
#[allow(dead_code)]
mod icons;
#[allow(dead_code)]
mod mascot;
mod motion;
mod pill;
mod pill_legacy;
mod runtime;
mod screens;
mod session;
mod settings;
mod single_instance;
#[allow(dead_code)]
mod tasks;
#[allow(dead_code)]
mod theme;
mod tray;
mod ui;
#[allow(dead_code)]
mod widgets;
mod x11;

use std::process::Command;
use std::sync::atomic::AtomicU64;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui;

use engine::{Config, Engine, Phase};
use events::AppEvent;
use runtime::RuntimeSignal;
use screens::settings::{self as settings_screen, SaveQueue, SettingChange};
use settings::{Mode, Position, Settings};
use theme::size;
use ui::{Action, CloseOutcome, Switch};

struct TamatisiApp {
    engine: Arc<Mutex<Engine>>,
    settings: Arc<Mutex<Settings>>,
    flash: Arc<Mutex<Option<Phase>>>,
    event_rx: mpsc::Receiver<AppEvent>,
    x11_tx: mpsc::Sender<x11::Command>,
    /// The pill's rectangle, shared with the x11 thread for the input shape.
    pill_rect: Arc<Mutex<pill::InputRects>>,
    _instance: Option<single_instance::Guard>,
    ui: ui::UiState,
    /// Pill mode's drawing state: glides, hover hold, armed stop, flash.
    pill: pill::PillView,
    /// The window size last sent for Pill mode: the pill, or the pill with its
    /// menu open (PL3).
    pill_size: Option<egui::Vec2>,
    /// The mode the window is in now.
    mode: Mode,
    /// A mode switch in progress (fade out, change, fade in).
    switch: Option<Switch>,
    /// Content opacity this frame: 1 unless a switch is fading.
    fade: f32,
    /// Set when the app itself closes the window (Quit), so the close goes
    /// through instead of shrinking to the pill.
    quitting: bool,
    /// Height of the window in Window mode, logical px (P15).
    window_height: f32,
    /// Usable height of the window's monitor, once the x11 thread reports it.
    work_area: Option<f32>,
    last_outer: Option<egui::Rect>,
    save_at: Option<Instant>,
    fullscreen_hidden: bool,
    last_fullscreen: bool,
    positioned: bool,
    /// The window has been made visible (after the first screen capture, G1).
    shown: bool,
    /// Finished focus blocks, newest last. Owned by the UI thread.
    history: history::History,
    /// Current task id for the tick thread's block records (0 = none). K2 sets it.
    current_task: Arc<AtomicU64>,
    /// Changes from the Settings screen that wait for their save (S3).
    save_queue: SaveQueue,
    /// Sends the focus-end sound for the volume preview (S3).
    preview_tx: Option<mpsc::Sender<Phase>>,
    /// Debug builds only: the frozen clock of `--debug-state` (see debug_state.rs).
    #[cfg(debug_assertions)]
    debug_clock: Option<Instant>,
}

/// The engine's durations, from the settings (S2).
fn engine_config(settings: &Settings) -> Config {
    Config {
        focus: Duration::from_secs(u64::from(settings.focus_min) * 60),
        brk: Duration::from_secs(u64::from(settings.break_min) * 60),
        idle_reset: Duration::from_secs(u64::from(settings.idle_reset_min) * 60),
    }
}

/// Loads today's tasks, rolls unfinished ones over to today and starts the
/// tasks writer (K1). A roll-over, or a debug seed, is saved at once. Without a
/// data folder the tasks live in memory only.
fn open_tasks(today: chrono::NaiveDate) -> ui::TaskStore {
    let dir = match fsutil::data_dir() {
        Ok(dir) => dir,
        Err(err) => {
            eprintln!("tasks not saved: {err}");
            return ui::TaskStore {
                day: Some(today),
                ..Default::default()
            };
        }
    };
    let seeded = debug_sample_tasks(today);
    let is_seeded = seeded.is_some();
    let mut list = seeded.unwrap_or_else(|| tasks::load(&dir));
    let moved = list.roll_over(today);
    let store = ui::TaskStore {
        list,
        writer: Some(tasks::spawn_writer(dir)),
        day: Some(today),
    };
    if moved > 0 || is_seeded {
        store.save();
    }
    store
}

/// Debug builds only: `--debug-tasks sample` replaces the saved tasks with the
/// design's sample tasks (K2).
#[cfg(debug_assertions)]
fn debug_sample_tasks(today: chrono::NaiveDate) -> Option<tasks::TaskList> {
    debug_state::sample_requested(std::env::args()).then(|| debug_state::sample_tasks(today))
}

#[cfg(not(debug_assertions))]
fn debug_sample_tasks(_today: chrono::NaiveDate) -> Option<tasks::TaskList> {
    None
}

/// Loads the block history and starts its writer. The writer's callback hands
/// each record to the UI thread and wakes it.
fn open_history(
    ctx: egui::Context,
    event_tx: mpsc::Sender<AppEvent>,
) -> (mpsc::Sender<history::BlockRecord>, history::History) {
    match fsutil::data_dir() {
        Ok(dir) => {
            let loaded = history::load(&dir);
            let tx = history::spawn_writer(dir, move |record| {
                let _ = event_tx.send(AppEvent::BlockFinished(record));
                ctx.request_repaint();
            });
            (tx, loaded)
        }
        Err(err) => {
            eprintln!("history not saved: {err}");
            (mpsc::channel().0, history::History::default())
        }
    }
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
        pill_rect: Arc<Mutex<pill::InputRects>>,
        x11_tx: mpsc::Sender<x11::Command>,
        x11_rx: mpsc::Receiver<x11::Command>,
    ) -> Self {
        fonts::install(&cc.egui_ctx);
        backdrop::start(&cc.egui_ctx);

        let mode = settings
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .mode;

        if let Err(err) = x11::spawn(
            cc.egui_ctx.clone(),
            event_tx.clone(),
            Arc::clone(&pill_rect),
            x11_rx,
            mode,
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
            x11_tx,
            pill_rect,
            _instance: instance,
            ui: ui::UiState::default(),
            pill: pill::PillView::default(),
            pill_size: None,
            mode,
            switch: None,
            fade: 1.0,
            quitting: false,
            window_height: size::WINDOW_H,
            work_area: None,
            last_outer: None,
            save_at: None,
            fullscreen_hidden: false,
            last_fullscreen: false,
            positioned: false,
            shown: false,
            history: history::History::default(),
            current_task: Arc::new(AtomicU64::new(0)),
            save_queue: SaveQueue::default(),
            preview_tx: None,
            #[cfg(debug_assertions)]
            debug_clock: None,
        }
    }

    /// The clock for this frame. A debug run with `--debug-state` reads its
    /// frozen clock, so the countdown holds the value the design shows.
    fn frame_clock(&self) -> Instant {
        #[cfg(debug_assertions)]
        {
            if let Some(clock) = self.debug_clock {
                return clock;
            }
        }
        Instant::now()
    }

    /// Hiding for full-screen windows is a Pill rule (W5). Window mode stays visible.
    fn apply_fullscreen(&mut self, ctx: &egui::Context) {
        let hide = self.mode == Mode::Pill
            && self.last_fullscreen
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
        match self.mode {
            Mode::Window => {
                self.update_settings(|settings| settings.window_pos = Some(position));
            }
            Mode::Pill => {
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
        }
    }

    fn update_settings(&mut self, change: impl FnOnce(&mut Settings)) -> bool {
        let mut current = match settings::load_for_update() {
            Ok(settings) => settings,
            Err(err) => {
                eprintln!("failed to read settings for update: {err}");
                return false;
            }
        };
        // Changes from the Settings screen still waiting for their save go into
        // this save too, so no other save can drop them (S3).
        for pending in self.save_queue.take() {
            pending.apply(&mut current);
        }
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

    /// Changes the shared copy that the screens and the audio thread read.
    fn update_shared(&self, change: impl FnOnce(&mut Settings)) {
        let mut guard = self
            .settings
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        change(&mut guard);
    }

    /// Hands the saved durations to the engine (S2). The settings lock is
    /// released before the engine lock is taken.
    fn sync_engine_config(&self) {
        let cfg = {
            let guard = self
                .settings
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            engine_config(&guard)
        };
        self.lock_engine().set_config(cfg);
    }

    /// Applies one change from the Settings screen (S3). The shared copy and the
    /// engine change at once. The file is saved after `SAVE_DELAY` of quiet.
    fn apply_setting(&mut self, ctx: &egui::Context, change: SettingChange) {
        // Start with Linux: a failed sync reverts the toggle, as the tray does.
        let change = settings_screen::settle_change(change, autostart::sync);
        self.update_shared(|settings| change.apply(settings));
        match change {
            SettingChange::Focus(_) | SettingChange::Break(_) | SettingChange::IdleReset(_) => {
                self.sync_engine_config();
            }
            SettingChange::Sound(_) | SettingChange::Autostart(_) => tray::refresh(),
            SettingChange::HideInFullscreen(_) => {
                self.apply_fullscreen(ctx);
                tray::refresh();
            }
            // After the shared copy holds the new volume: the audio thread reads it.
            SettingChange::Volume { preview: true, .. } => self.preview_volume(),
            SettingChange::Volume { preview: false, .. }
            | SettingChange::DailyGoal(_)
            | SettingChange::ReduceMotion(_)
            | SettingChange::ResetPillPosition => {}
        }
        // The real clock, not the frame's: a debug run may freeze the frame clock.
        self.save_queue.push(change, Instant::now());
        ctx.request_repaint_after(settings_screen::SAVE_DELAY);
    }

    /// Plays the focus-end sound once at the current volume. The audio thread
    /// skips it when sound is off.
    fn preview_volume(&self) {
        if let Some(tx) = &self.preview_tx {
            if tx.send(Phase::Focus).is_err() {
                eprintln!("audio channel is closed; no volume preview");
            }
        }
    }

    /// Grows the pill window to hold the right-click menu while it is open, and
    /// shrinks it back after (PL3). Pill mode only; the pill keeps its place
    /// because the window grows right and down from its top left corner.
    fn fit_pill_window(&mut self, ctx: &egui::Context) {
        let geometry = x11::geometry(Mode::Pill);
        let pill = egui::vec2(geometry.width as f32, geometry.height as f32);
        let wanted = self.pill.window_size(pill);
        if self.pill_size != Some(wanted) {
            self.pill_size = Some(wanted);
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(wanted));
        }
    }

    /// Applies the window height the work area allows (P15). Window mode only.
    fn fit_window_height(&mut self, ctx: &egui::Context) {
        if self.mode != Mode::Window {
            return;
        }
        let wanted = ui::window_height(self.work_area);
        if wanted != self.window_height {
            self.window_height = wanted;
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(
                size::WINDOW_W,
                wanted,
            )));
        }
    }

    /// Closes the window on purpose. The close must not shrink to the pill.
    fn quit(&mut self, ctx: &egui::Context) {
        self.quitting = true;
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    fn reduce_motion(&self) -> bool {
        self.settings
            .lock()
            .map(|settings| settings.reduce_motion)
            .unwrap_or(false)
    }

    /// Starts a switch to `to`, unless one is running or the window is there.
    fn begin_switch(&mut self, now: Instant, to: Mode) {
        if self.switch.is_some() || to == self.mode {
            return;
        }
        // A window move still waiting in the position debounce belongs to the
        // current mode, so save it before the mode changes.
        if self.save_at.take().is_some() {
            if let Some(rect) = self.last_outer {
                self.save_position(rect);
            }
        }
        self.switch = Some(Switch::FadeOut { to, started: now });
    }

    /// Runs when the fade-out has ended. The window takes the new mode's size,
    /// place and hints, and the mode is saved. The switch then fades in.
    fn apply_switch(&mut self, ctx: &egui::Context, to: Mode) {
        self.mode = to;

        let settings = self
            .settings
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone();
        let (x, y) = x11::position_for(&settings, f64::from(ctx.pixels_per_point()), to);
        let size = match to {
            Mode::Window => {
                self.window_height = ui::window_height(self.work_area);
                egui::vec2(size::WINDOW_W, self.window_height)
            }
            Mode::Pill => {
                let geometry = x11::geometry(Mode::Pill);
                egui::vec2(geometry.width as f32, geometry.height as f32)
            }
        };
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(
            x as f32, y as f32,
        )));

        // The x11 thread applies the hints and input shape of `to` at once.
        if self.x11_tx.send(x11::Command::Mode(to)).is_err() {
            eprintln!("x11 thread stopped; the window keeps its old hints");
        }
        self.apply_fullscreen(ctx);
        if to == Mode::Window {
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }

        self.update_settings(|settings| settings.mode = to);
        // The move and resize that follow are the switch's, not the user's.
        self.last_outer = None;
        ctx.request_repaint();
    }

    /// Moves the switch on. The window changes when the fade-out ends.
    fn advance_switch(&mut self, ctx: &egui::Context, now: Instant) {
        let duration = ui::fade_duration(self.reduce_motion());
        let (next, change) = ui::advance_switch(self.switch, now, duration);
        self.switch = next;
        if let Some(to) = change {
            self.apply_switch(ctx, to);
        }
        self.fade = ui::switch_opacity(self.switch, now, duration);
        if self.switch.is_some() {
            ctx.request_repaint();
        }
    }

    fn handle_event(&mut self, ctx: &egui::Context, event: AppEvent) {
        match event {
            AppEvent::Show => {
                if !self.fullscreen_hidden {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    if self.mode == Mode::Window {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                    }
                }
            }
            AppEvent::Quit => self.quit(ctx),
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
            AppEvent::ResetPosition => match x11::reset_position(ctx, self.mode) {
                Ok((x, y)) => {
                    let geometry = x11::geometry(self.mode);
                    self.last_outer = Some(egui::Rect::from_min_size(
                        egui::pos2(x as f32, y as f32),
                        egui::vec2(geometry.width as f32, geometry.height as f32),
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
            AppEvent::WorkArea(height) => {
                self.work_area = Some(f32::from(height));
                self.fit_window_height(ctx);
            }
            AppEvent::BlockFinished(record) => self.history.records.push(record),
            AppEvent::DismissPillMenu => self.pill.close_menu(),
        }
        ctx.request_repaint();
    }

    /// Runs one UI action. Engine changes lock the engine only for the call;
    /// nothing here holds a lock across I/O.
    fn apply_action(&mut self, ctx: &egui::Context, action: Action, now: Instant) {
        match action {
            Action::Start => self.lock_engine().start(now),
            Action::Pause => self.lock_engine().pause(now),
            Action::Resume => self.lock_engine().resume(now),
            Action::Stop => self.lock_engine().stop(),
            Action::Skip => self.lock_engine().skip(),
            Action::Drag => {
                let _ = self.x11_tx.send(x11::Command::Drag);
            }
            Action::Quit => self.quit(ctx),
            Action::Go(screen) => self.ui.screen = screen,
            // The Music button: flip the saved setting, then rebuild the tray menu.
            Action::ToggleSound => {
                self.update_settings(|settings| settings.sound = !settings.sound);
                tray::refresh();
            }
            Action::Setting(change) => self.apply_setting(ctx, change),
            // The screen is not touched: it is kept across the switch.
            Action::ShrinkToPill | Action::Expand => {
                if let Some(to) = ui::switch_target(self.mode, action) {
                    self.begin_switch(now, to);
                }
            }
        }
        ctx.request_repaint();
    }

    fn sync_position(&mut self, ctx: &egui::Context, now: Instant) {
        // While a switch runs, the window moves by itself. Those moves are not
        // the user's, so start the baseline again once it ends.
        if self.switch.is_some() {
            self.last_outer = None;
            return;
        }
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
            let (x, y) = x11::position_for(&settings, scale, self.mode);
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(
                x as f32, y as f32,
            )));
            self.positioned = true;
        }
        // The window shows after the first screen capture (G1), so it is not in it.
        if !self.shown && !backdrop::holds_window(ctx) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
            self.shown = true;
        }

        // Closing the window shrinks it to the pill (P14). A close the app asked
        // for (Quit) goes through.
        if ctx.input(|input| input.viewport().close_requested())
            && ui::on_close_request(self.mode, self.quitting) == CloseOutcome::ShrinkToPill
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.begin_switch(now, Mode::Pill);
        }

        if let Ok(mut slot) = self.flash.lock() {
            if let Some(phase) = slot.take() {
                self.pill.flash(phase);
            }
        }

        while let Ok(event) = self.event_rx.try_recv() {
            self.handle_event(ctx, event);
        }

        self.advance_switch(ctx, now);
        self.sync_position(ctx, now);
        if self.save_queue.due(now) {
            self.update_settings(|_| {});
        }
        ctx.request_repaint_after(Duration::from_millis(250));
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let now = self.frame_clock();
        // The mode-switch fade covers everything drawn this frame.
        ui.multiply_opacity(self.fade);
        let snapshot = self.lock_engine().snapshot(now);
        // A copy, so no lock is held while the screen draws.
        let settings = self
            .settings
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone();

        let actions: Vec<Action> = if self.mode == Mode::Pill {
            // Pill mode is drawn by pill.rs; the Window screens stay in ui.rs.
            let focus_min = self.lock_engine().focus_minutes();
            let actions = pill::show(ui, &snapshot, focus_min, &mut self.pill);
            *self
                .pill_rect
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()) = self.pill.input_rects();
            self.fit_pill_window(ui.ctx());
            actions
        } else {
            crate::ui::show(
                ui,
                &snapshot,
                &settings,
                &self.history,
                now,
                &mut self.ui,
                self.mode,
            )
            .into_iter()
            .collect()
        };

        // The tick thread reads this for each block it records (K5).
        self.current_task.store(
            self.ui.current_task.unwrap_or(0),
            std::sync::atomic::Ordering::Relaxed,
        );
        for action in actions {
            self.apply_action(ui.ctx(), action, now);
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        // Changes made less than SAVE_DELAY before the close still get saved.
        if !self.save_queue.is_empty() {
            self.update_settings(|_| {});
        }
        if self.save_at.is_some() {
            if let Some(rect) = self.last_outer {
                self.save_position(rect);
            }
        }
    }
}

fn main() -> eframe::Result {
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

    let loaded = settings::load();
    if let Err(err) = settings::ensure_file() {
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

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([window_size.width as f32, window_size.height as f32])
            .with_decorations(false)
            .with_transparent(true)
            .with_resizable(false)
            .with_visible(false)
            .with_window_type(egui::viewport::X11WindowType::Normal),
        ..Default::default()
    };

    eframe::run_native(
        "Tamatisi",
        options,
        Box::new(move |cc| {
            let (block_tx, history) = open_history(cc.egui_ctx.clone(), event_tx.clone());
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
