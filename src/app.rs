//! The running application: state, event handling, mode switching and the
//! `eframe::App` implementation. `lib.rs::run` builds it.

use std::process::Command;
use std::sync::atomic::AtomicU64;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui;

use crate::autostart;
use crate::backdrop;
use crate::domain::history;
use crate::domain::settings::{Mode, Position, Settings};
use crate::domain::tasks;
use crate::engine::{Config, Engine, Phase};
use crate::events::AppEvent;
use crate::fonts;
use crate::hotkey;
use crate::pill;
use crate::runtime::RuntimeSignal;
use crate::screens::settings::{self as settings_screen, SaveQueue, SettingChange};
use crate::session;
use crate::single_instance;
use crate::store::fsutil;
use crate::store::settings;
use crate::theme::size;
use crate::tray;
use crate::ui::{self, Action, CloseOutcome, Screen, Switch};
use crate::x11;

pub(crate) struct TamatisiApp {
    engine: Arc<Mutex<Engine>>,
    settings: Arc<Mutex<Settings>>,
    flash: Arc<Mutex<Option<Phase>>>,
    event_rx: mpsc::Receiver<AppEvent>,
    x11_tx: mpsc::Sender<x11::Command>,
    /// The pill's rectangle, shared with the x11 thread for the input shape.
    pill_rect: Arc<Mutex<pill::InputRects>>,
    _instance: Option<single_instance::Guard>,
    pub(crate) ui: ui::UiState,
    /// Pill mode's drawing state: glides, hover hold, armed stop, flash.
    pill: pill::PillView,
    /// The window size last sent for Pill mode: the pill, or the pill with its
    /// menu open (PL3).
    pill_size: Option<egui::Vec2>,
    /// The mode the window is in now.
    mode: Mode,
    /// A mode switch in progress (fade out, change, fade in).
    switch: Option<Switch>,
    /// A mode requested while a switch was running; started when it ends.
    pending_mode: Option<Mode>,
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
    pub(crate) history: history::History,
    /// The history writer, kept so Quit can flush the last line (R3).
    pub(crate) history_writer: Option<crate::store::history::HistoryWriter>,
    /// Current task id for the tick thread's block records (0 = none). K2 sets it.
    pub(crate) current_task: Arc<AtomicU64>,
    /// Changes from the Settings screen that wait for their save (S3).
    save_queue: SaveQueue,
    /// Sends the focus-end sound for the volume preview (S3).
    pub(crate) preview_tx: Option<mpsc::Sender<Phase>>,
    /// Debug builds only: the frozen clock of `--debug-state` (see debug_state.rs).
    #[cfg(debug_assertions)]
    pub(crate) debug_clock: Option<Instant>,
    /// The tray tooltip text of the last frame; the tray refreshes when it
    /// changes (S4).
    last_tooltip: Option<String>,
}

/// The engine's durations, from the settings (S2).
pub(crate) fn engine_config(settings: &Settings) -> Config {
    Config {
        focus: Duration::from_secs(u64::from(settings.focus_min) * 60),
        brk: Duration::from_secs(u64::from(settings.break_min) * 60),
        idle_reset: Duration::from_secs(u64::from(settings.idle_reset_min) * 60),
    }
}

/// The window mode and screen an "open the window" request lands on (S4): the
/// window in Window mode, and the Settings screen when the tray's Settings item
/// asked for it. An open that names no screen keeps the screen in use.
fn open_from_tray(to_settings: bool) -> (Mode, Option<Screen>) {
    (Mode::Window, to_settings.then_some(Screen::Settings))
}

/// Loads today's tasks, rolls unfinished ones over to today and starts the
/// tasks writer (K1). A roll-over, or a debug seed, is saved at once. Without a
/// data folder the tasks live in memory only.
pub(crate) fn open_tasks(today: chrono::NaiveDate) -> ui::TaskStore {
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
    let mut list = seeded.unwrap_or_else(|| crate::store::tasks::load(&dir));
    let moved = list.roll_over(today);
    let store = ui::TaskStore {
        list,
        writer: Some(crate::store::tasks::spawn_writer(dir)),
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
    crate::debug_state::sample_requested(std::env::args())
        .then(|| crate::debug_state::sample_tasks(today))
}

#[cfg(not(debug_assertions))]
fn debug_sample_tasks(_today: chrono::NaiveDate) -> Option<tasks::TaskList> {
    None
}

/// Loads the block history and starts its writer. The writer's callback hands
/// each record to the UI thread and wakes it. The writer is kept so Quit can
/// flush the last line (R3).
pub(crate) fn open_history(
    ctx: egui::Context,
    event_tx: mpsc::Sender<AppEvent>,
) -> (crate::store::history::HistoryWriter, history::History) {
    match fsutil::data_dir() {
        Ok(dir) => {
            let loaded = crate::store::history::load(&dir);
            let writer = crate::store::history::spawn_writer(dir, move |record| {
                let _ = event_tx.send(AppEvent::BlockFinished(record));
                ctx.request_repaint();
            });
            (writer, loaded)
        }
        Err(err) => {
            eprintln!("history not saved: {err}");
            (
                crate::store::history::HistoryWriter::disabled(),
                history::History::default(),
            )
        }
    }
}

/// Applies a finished block to the UI state (K5). The tick thread only records
/// focus blocks, so a break never reaches here; a block without a task changes
/// nothing. A save goes out only when a pomodoro was actually counted, so one
/// block sends exactly one snapshot.
fn apply_block(ui: &mut ui::UiState, record: history::BlockRecord) {
    let Some(id) = record.task_id else {
        return;
    };
    match ui.tasks.list.add_pomodoro(id) {
        Ok(()) => ui.tasks.save(),
        Err(err) => eprintln!("finished block for task {id} ignored: {err}"),
    }
}

/// The mode to start once the running switch ends: a request remembered by
/// `begin_switch`, unless the window is already there. `None` while a switch
/// still runs.
fn pending_switch(pending: Option<Mode>, mode: Mode, switch: Option<Switch>) -> Option<Mode> {
    if switch.is_some() {
        None
    } else {
        pending.filter(|to| *to != mode)
    }
}

impl TamatisiApp {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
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
        if let Err(err) = tray::spawn(Arc::clone(&settings), Arc::clone(&engine), event_tx.clone())
        {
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
            pending_mode: None,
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
            history_writer: None,
            current_task: Arc::new(AtomicU64::new(0)),
            save_queue: SaveQueue::default(),
            preview_tx: None,
            #[cfg(debug_assertions)]
            debug_clock: None,
            last_tooltip: None,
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
    /// A request that arrives while a switch runs is remembered and started
    /// when it ends, so a tray open is not lost to a fade already in flight.
    fn begin_switch(&mut self, now: Instant, to: Mode) {
        self.pill.close_menu();
        if self.switch.is_some() {
            self.pending_mode = Some(to);
            return;
        }
        if to == self.mode {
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
        // The pill's menu belongs to the pill; a mode change closes it.
        self.pill.close_menu();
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
            // A request for the mode we are already in cancels this switch
            // instead of completing it and switching back.
            if self.pending_mode == Some(self.mode) {
                self.pending_mode = None;
                self.switch = Some(Switch::FadeIn { started: now });
            } else {
                self.apply_switch(ctx, to);
            }
        }
        if let Some(to) = pending_switch(self.pending_mode, self.mode, self.switch) {
            self.pending_mode = None;
            self.begin_switch(now, to);
        } else if self.switch.is_none() {
            self.pending_mode = None;
        }
        self.fade = ui::switch_opacity(self.switch, now, duration);
        if self.switch.is_some() {
            ctx.request_repaint();
        }
    }

    /// Brings the window back for a tray open (S4): Window mode, shown, and
    /// focused once the window is on screen. The screen follows the request.
    fn open_at(&mut self, ctx: &egui::Context, now: Instant, to: Mode, screen: Option<Screen>) {
        self.pill.close_menu();
        // A switch already running may be taking the window the other way; let
        // `begin_switch` remember this request rather than dropping it.
        if self.mode != to || self.switch.is_some() {
            self.begin_switch(now, to);
        }
        if let Some(screen) = screen {
            self.ui.screen = screen;
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        // The request is for Window mode; focus it once it is there too.
        if to == Mode::Window {
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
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
            AppEvent::ResetPosition => {
                // The same change the Settings screen sends: clear the saved
                // pill position. Only a visible pill needs to move now.
                self.apply_setting(ctx, SettingChange::ResetPillPosition);
                if self.mode == Mode::Pill {
                    match x11::reset_position(ctx, Mode::Pill) {
                        Ok((x, y)) => {
                            let geometry = x11::geometry(Mode::Pill);
                            self.last_outer = Some(egui::Rect::from_min_size(
                                egui::pos2(x as f32, y as f32),
                                egui::vec2(geometry.width as f32, geometry.height as f32),
                            ));
                            self.save_at = Some(Instant::now());
                        }
                        Err(err) => eprintln!("failed to reset position: {err}"),
                    }
                }
            }
            AppEvent::OpenWindow => {
                let (to, screen) = open_from_tray(false);
                self.open_at(ctx, self.frame_clock(), to, screen);
            }
            AppEvent::OpenSettingsScreen => {
                let (to, screen) = open_from_tray(true);
                self.open_at(ctx, self.frame_clock(), to, screen);
            }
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
            AppEvent::BlockFinished(record) => {
                self.history.records.push(record);
                apply_block(&mut self.ui, record);
            }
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
                drop(slot);
                let reduce_motion = self.reduce_motion();
                self.pill.flash(phase, reduce_motion);
                if self.mode == Mode::Window {
                    self.ui.flash(now, reduce_motion);
                }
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
        // The tray tooltip follows the state and refreshes when it changes (S4).
        let tooltip = crate::tray::tooltip_text(&snapshot);
        if self.last_tooltip.as_deref() != Some(tooltip.as_str()) {
            self.last_tooltip = Some(tooltip);
            tray::refresh();
        }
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
                chrono::Local::now().date_naive(),
                &mut self.ui,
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
        // Close the task and history channels and wait, at most FLUSH_TIMEOUT,
        // for the writers so a change just before Quit is not lost (R3).
        if let Some(writer) = self.ui.tasks.writer.take() {
            if !writer.flush() {
                eprintln!("tasks writer did not finish before the timeout");
            }
        }
        if let Some(writer) = self.history_writer.take() {
            if !writer.flush() {
                eprintln!("history writer did not finish before the timeout");
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tray_open_targets_window_mode() {
        assert_eq!(open_from_tray(false), (Mode::Window, None));
    }

    #[test]
    fn tray_open_targets_the_settings_screen() {
        assert_eq!(open_from_tray(true), (Mode::Window, Some(Screen::Settings)));
    }

    /// A minimal app for the event-handler tests: real channels, no threads.
    fn test_app(mode: Mode) -> TamatisiApp {
        let (event_tx, event_rx) = mpsc::channel();
        let (x11_tx, _x11_rx) = mpsc::channel();
        let _ = event_tx;
        TamatisiApp {
            engine: Arc::new(Mutex::new(Engine::new(Config {
                focus: Duration::from_secs(25 * 60),
                brk: Duration::from_secs(5 * 60),
                idle_reset: Duration::from_secs(15 * 60),
            }))),
            settings: Arc::new(Mutex::new(Settings {
                mode,
                pos: Some(Position { x: 10, y: 20 }),
                ..Settings::default()
            })),
            flash: Arc::new(Mutex::new(None)),
            event_rx,
            x11_tx,
            pill_rect: Arc::new(Mutex::new(pill::InputRects::default())),
            _instance: None,
            ui: ui::UiState::default(),
            pill: pill::PillView::default(),
            pill_size: None,
            mode,
            switch: None,
            pending_mode: None,
            fade: 1.0,
            quitting: false,
            window_height: size::WINDOW_H,
            work_area: None,
            last_outer: None,
            save_at: None,
            fullscreen_hidden: false,
            last_fullscreen: false,
            positioned: true,
            shown: true,
            history: history::History::default(),
            history_writer: None,
            current_task: Arc::new(AtomicU64::new(0)),
            save_queue: SaveQueue::default(),
            preview_tx: None,
            #[cfg(debug_assertions)]
            debug_clock: None,
            last_tooltip: None,
        }
    }

    fn viewport_commands(ctx: &egui::Context) -> Vec<egui::ViewportCommand> {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(size::WINDOW_W, size::WINDOW_H),
            )),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |_| {});
        output.textures_delta.clear();
        output
            .viewport_output
            .values()
            .flat_map(|viewport| viewport.commands.clone())
            .collect()
    }

    #[test]
    fn tray_reset_clears_the_saved_pill_position() {
        let ctx = egui::Context::default();
        let mut app = test_app(Mode::Window);
        app.handle_event(&ctx, AppEvent::ResetPosition);
        assert_eq!(
            app.settings
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .pos,
            None,
            "the tray Reset uses the Settings screen's change"
        );
        assert!(
            app.last_outer.is_none(),
            "Window mode must not move the pill's window"
        );
        assert!(
            !app.save_queue.is_empty(),
            "the Settings screen's Reset change is queued for saving"
        );
    }

    #[test]
    fn a_mode_switch_closes_the_pill_menu() {
        let ctx = egui::Context::default();
        let now = Instant::now();
        let mut app = test_app(Mode::Pill);
        app.pill.open_menu();
        app.open_at(&ctx, now, Mode::Window, None);
        assert!(!app.pill.menu_open(), "a tray open closes the pill menu");

        app.pill.open_menu();
        app.begin_switch(now, Mode::Window);
        assert!(!app.pill.menu_open(), "a mode switch closes the pill menu");

        // Even when the requested mode is already current, the open closes it.
        let mut app = test_app(Mode::Window);
        app.pill.open_menu();
        app.open_at(&ctx, now, Mode::Window, None);
        assert!(!app.pill.menu_open(), "open_at closes the menu by itself");
    }

    #[test]
    fn tray_opens_from_pill_show_and_focus_the_window() {
        let ctx = egui::Context::default();
        let mut app = test_app(Mode::Pill);
        app.handle_event(&ctx, AppEvent::OpenWindow);
        assert_eq!(app.ui.screen, Screen::Timer);
        assert!(
            matches!(
                app.switch,
                Some(Switch::FadeOut {
                    to: Mode::Window,
                    ..
                })
            ),
            "OpenWindow starts a switch to the window"
        );
        let commands = viewport_commands(&ctx);
        assert!(commands.contains(&egui::ViewportCommand::Visible(true)));
        assert!(commands.contains(&egui::ViewportCommand::Focus));

        let mut app = test_app(Mode::Pill);
        app.handle_event(&ctx, AppEvent::OpenSettingsScreen);
        assert_eq!(app.ui.screen, Screen::Settings);
        assert!(
            matches!(
                app.switch,
                Some(Switch::FadeOut {
                    to: Mode::Window,
                    ..
                })
            ),
            "OpenSettingsScreen starts a switch to the window"
        );
        let queued = viewport_commands(&ctx);
        assert!(queued.contains(&egui::ViewportCommand::Visible(true)));
        assert!(queued.contains(&egui::ViewportCommand::Focus));

        // The pure switch helper confirms the fade ends in Window mode.
        let (_, change) = ui::advance_switch(
            app.switch,
            Instant::now() + Duration::from_secs(1),
            ui::fade_duration(false),
        );
        assert_eq!(change, Some(Mode::Window));
    }

    #[test]
    fn an_open_during_a_switch_starts_when_the_switch_ends() {
        let ctx = egui::Context::default();
        let now = Instant::now();
        let mut app = test_app(Mode::Pill);
        // The fade-in to Pill is still running when the tray asks for the window.
        app.switch = Some(Switch::FadeIn { started: now });
        app.open_at(&ctx, now, Mode::Window, None);
        assert_eq!(app.pending_mode, Some(Mode::Window));

        // The pure switch helper says the fade-in is over; the queued open
        // then starts its own switch instead of being dropped.
        let (next, change) = ui::advance_switch(app.switch, now + Duration::from_secs(1), 0.1);
        assert_eq!((next, change), (None, None));
        app.advance_switch(&ctx, now + Duration::from_secs(1));
        assert!(
            matches!(
                app.switch,
                Some(Switch::FadeOut {
                    to: Mode::Window,
                    ..
                })
            ),
            "the queued tray open starts when the running switch ends"
        );
        assert_eq!(app.pending_mode, None);
    }

    fn fixed_time() -> chrono::DateTime<chrono::Local> {
        use chrono::TimeZone;
        chrono::Local
            .with_ymd_and_hms(2026, 6, 15, 12, 0, 0)
            .single()
            .expect("a fixed local time")
    }

    /// A task store whose saves can be counted on the returned receiver.
    fn store_with_writer(
        list: tasks::TaskList,
    ) -> (ui::TaskStore, mpsc::Receiver<tasks::TaskList>) {
        let (tx, rx) = mpsc::channel();
        let store = ui::TaskStore {
            list,
            writer: Some(crate::store::tasks::TaskWriter::for_test(tx)),
            day: Some(chrono::Local::now().date_naive()),
        };
        (store, rx)
    }

    #[test]
    fn a_finished_focus_block_counts_on_its_task_and_saves_once() {
        let mut app = test_app(Mode::Window);
        let today = chrono::Local::now().date_naive();
        let mut list = tasks::TaskList::default();
        let id = list.add("Write report", today).expect("task added");
        let (store, snapshots) = store_with_writer(list);
        app.ui.tasks = store;

        let record = history::BlockRecord {
            ended_at: fixed_time(),
            minutes: 1,
            task_id: Some(id),
        };
        app.handle_event(&egui::Context::default(), AppEvent::BlockFinished(record));

        assert_eq!(
            app.ui.tasks.list.get(id).expect("task").pomodoros,
            1,
            "the block counts on the selected task"
        );
        assert_eq!(app.history.records, vec![record]);
        let saved = snapshots.try_recv().expect("one snapshot is sent");
        assert_eq!(saved.get(id).expect("task").pomodoros, 1);
        assert!(
            snapshots.try_recv().is_err(),
            "a block sends exactly one snapshot"
        );
    }

    #[test]
    fn a_finished_block_without_a_task_changes_nothing() {
        let mut app = test_app(Mode::Window);
        let today = chrono::Local::now().date_naive();
        let mut list = tasks::TaskList::default();
        let id = list.add("Write report", today).expect("task added");
        let (store, snapshots) = store_with_writer(list);
        app.ui.tasks = store;

        let record = history::BlockRecord {
            ended_at: fixed_time(),
            minutes: 1,
            task_id: None,
        };
        app.handle_event(&egui::Context::default(), AppEvent::BlockFinished(record));

        assert_eq!(app.ui.tasks.list.get(id).expect("task").pomodoros, 0);
        assert_eq!(app.history.records, vec![record]);
        assert!(snapshots.try_recv().is_err(), "no snapshot is sent");
    }

    #[test]
    fn engine_focus_end_counts_through_the_tick_record_and_the_handler() {
        let mut app = test_app(Mode::Window);
        let today = chrono::Local::now().date_naive();
        let mut list = tasks::TaskList::default();
        let id = list.add("Write report", today).expect("task added");
        let (store, snapshots) = store_with_writer(list);
        app.ui.tasks = store;

        let t0 = Instant::now();
        let mut engine = Engine::new(Config {
            focus: Duration::from_secs(60),
            brk: Duration::from_secs(60),
            idle_reset: Duration::from_secs(15 * 60),
        });
        engine.start(t0);
        let mut events = Vec::new();
        for sec in 1..=61 {
            events.extend(engine.tick(t0 + Duration::from_secs(sec)));
        }
        assert_eq!(events, vec![crate::engine::Event::PhaseEnded(Phase::Focus)]);

        let ended_at = fixed_time();
        let record =
            crate::runtime::block_record(Phase::Focus, ended_at, engine.focus_minutes(), id)
                .expect("a finished focus block makes a record");
        app.handle_event(&egui::Context::default(), AppEvent::BlockFinished(record));

        assert_eq!(app.ui.tasks.list.get(id).expect("task").pomodoros, 1);
        assert_eq!(
            snapshots
                .try_recv()
                .expect("one snapshot")
                .get(id)
                .expect("task")
                .pomodoros,
            1
        );

        // A break's phase end never makes a record, so it cannot count.
        assert!(
            crate::runtime::block_record(Phase::Break, ended_at, engine.focus_minutes(), id)
                .is_none(),
            "break blocks never count"
        );
    }

    #[test]
    fn quitting_flushes_the_pending_task_and_history_writes() {
        use eframe::App as _;

        let today = chrono::Local::now().date_naive();
        let tasks_dir =
            std::env::temp_dir().join(format!("tamatisi-test-{}-quit-tasks", std::process::id()));
        let history_dir =
            std::env::temp_dir().join(format!("tamatisi-test-{}-quit-history", std::process::id()));
        let _ = std::fs::remove_dir_all(&tasks_dir);
        let _ = std::fs::remove_dir_all(&history_dir);

        let mut list = tasks::TaskList::default();
        let id = list.add("Write report", today).expect("task added");
        list.add_pomodoro(id).expect("task exists");

        let mut app = test_app(Mode::Window);
        app.ui.tasks.list = list.clone();
        app.ui.tasks.writer = Some(crate::store::tasks::spawn_writer(tasks_dir.clone()));
        let history_writer = crate::store::history::spawn_writer(history_dir.clone(), |_| {});
        let record = history::BlockRecord {
            ended_at: fixed_time(),
            minutes: 1,
            task_id: Some(id),
        };
        assert!(history_writer.record(record));
        app.history_writer = Some(history_writer);

        // Both writes are still inside the writers when Quit runs.
        app.ui.tasks.save();
        app.on_exit(None);

        assert_eq!(
            crate::store::tasks::load(&tasks_dir),
            list,
            "the last task snapshot is on disk after Quit"
        );
        assert_eq!(
            crate::store::history::load(&history_dir).records,
            vec![record],
            "the last history line is on disk after Quit"
        );

        let _ = std::fs::remove_dir_all(&tasks_dir);
        let _ = std::fs::remove_dir_all(&history_dir);
    }
}
