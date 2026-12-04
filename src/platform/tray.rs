use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

use crate::engine::{Engine, Phase, Snapshot, Status};
use crate::events::AppEvent;
use crate::settings::Settings;
use ksni::blocking::{Handle, TrayMethods};
use ksni::menu::{CheckmarkItem, StandardItem};
use ksni::{Icon, MenuItem, ToolTip, Tray};

static HANDLE: OnceLock<Handle<TamatisiTray>> = OnceLock::new();
static ICON: OnceLock<Icon> = OnceLock::new();

struct TamatisiTray {
    settings: Arc<Mutex<Settings>>,
    /// The engine the tray reads the state it shows from (S4).
    engine: Arc<Mutex<Engine>>,
    tx: Sender<AppEvent>,
}

fn send(tx: &Sender<AppEvent>, event: AppEvent) {
    if let Err(err) = tx.send(event) {
        eprintln!("tray: failed to send {event:?}: {err}");
    }
}

fn icon() -> &'static Icon {
    ICON.get_or_init(|| {
        match image::load_from_memory_with_format(
            include_bytes!("../../assets/icons/tray.png"),
            image::ImageFormat::Png,
        ) {
            Ok(image) => {
                let width = image.width() as i32;
                let height = image.height() as i32;
                let mut data = image.into_rgba8().into_vec();
                for pixel in data.as_chunks_mut::<4>().0 {
                    pixel.rotate_right(1); // rgba -> argb
                }
                Icon {
                    width,
                    height,
                    data,
                }
            }
            Err(err) => {
                eprintln!("tray: failed to decode tray icon: {err}");
                Icon {
                    width: 1,
                    height: 1,
                    data: vec![0, 0, 0, 0],
                }
            }
        }
    })
}

/// One row of the tray menu, in display order. Pure data; the tray turns the
/// rows into menu items (S4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MenuEntry {
    /// Opens the window in Window mode (S4).
    OpenWindow,
    /// Opens the window in Window mode on the Settings screen (S4).
    OpenSettings,
    Separator,
    Sound {
        on: bool,
    },
    StartWithLinux {
        on: bool,
    },
    HideInFullscreen {
        on: bool,
    },
    ResetPillPosition,
    OpenSettingsFile,
    Quit,
}

impl MenuEntry {
    /// The row's label, in the tray menu; an empty string for a separator.
    fn label(&self) -> &'static str {
        match self {
            MenuEntry::OpenWindow => "Open Tamatisi",
            MenuEntry::OpenSettings => "Settings…",
            MenuEntry::Separator => "",
            MenuEntry::Sound { .. } => "Sound",
            MenuEntry::StartWithLinux { .. } => "Start with Linux",
            MenuEntry::HideInFullscreen { .. } => "Hide in fullscreen",
            MenuEntry::ResetPillPosition => "Reset pill position",
            MenuEntry::OpenSettingsFile => "Open settings file",
            MenuEntry::Quit => "Quit",
        }
    }
}

/// The tray menu rows for `settings`, in the order the design shows them (S4).
fn menu_model(settings: &Settings) -> Vec<MenuEntry> {
    vec![
        MenuEntry::OpenWindow,
        MenuEntry::OpenSettings,
        MenuEntry::Separator,
        MenuEntry::Sound { on: settings.sound },
        MenuEntry::StartWithLinux {
            on: settings.autostart,
        },
        MenuEntry::HideInFullscreen {
            on: settings.hide_in_fullscreen,
        },
        MenuEntry::ResetPillPosition,
        MenuEntry::OpenSettingsFile,
        MenuEntry::Separator,
        MenuEntry::Quit,
    ]
}

/// The tray tooltip's text for a timer snapshot: the phase and the time left in
/// it, e.g. `Focus · 17:24` (S4). A phase that has not started yet reads its
/// state.
pub fn tooltip_text(snapshot: &Snapshot) -> String {
    let phase = match snapshot.phase {
        Phase::Focus => "Focus",
        Phase::Break => "Break",
    };
    match snapshot.status {
        Status::Ready => format!("{phase} · Ready"),
        Status::Running | Status::Paused => format!(
            "{phase} · {}",
            crate::screens::timer::clock(snapshot.remaining_secs)
        ),
    }
}

impl TamatisiTray {
    /// The timer's snapshot right now. The engine lock is taken and released
    /// here, so nothing holds it while sending or writing.
    fn snapshot(&self) -> Snapshot {
        let guard = self
            .engine
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.snapshot(Instant::now())
    }

    /// Builds the tray menu from the model, keeping the model's order and
    /// states (S4).
    fn build_menu(&self, entries: &[MenuEntry]) -> Vec<MenuItem<Self>> {
        let mut items = Vec::with_capacity(entries.len());
        for entry in entries.iter().copied() {
            let tx = self.tx.clone();
            let item: MenuItem<Self> = match entry {
                MenuEntry::Separator => MenuItem::Separator,
                MenuEntry::Sound { on } => MenuItem::Checkmark(CheckmarkItem {
                    label: entry.label().into(),
                    checked: on,
                    activate: Box::new(move |_| send(&tx, AppEvent::SetSound(!on))),
                    ..Default::default()
                }),
                MenuEntry::StartWithLinux { on } => MenuItem::Checkmark(CheckmarkItem {
                    label: entry.label().into(),
                    checked: on,
                    activate: Box::new(move |_| send(&tx, AppEvent::SetAutostart(!on))),
                    ..Default::default()
                }),
                MenuEntry::HideInFullscreen { on } => MenuItem::Checkmark(CheckmarkItem {
                    label: entry.label().into(),
                    checked: on,
                    activate: Box::new(move |_| send(&tx, AppEvent::SetHideFullscreen(!on))),
                    ..Default::default()
                }),
                MenuEntry::OpenWindow => MenuItem::Standard(StandardItem {
                    label: entry.label().into(),
                    activate: Box::new(move |_| send(&tx, AppEvent::OpenWindow)),
                    ..Default::default()
                }),
                MenuEntry::OpenSettings => MenuItem::Standard(StandardItem {
                    label: entry.label().into(),
                    activate: Box::new(move |_| send(&tx, AppEvent::OpenSettingsScreen)),
                    ..Default::default()
                }),
                MenuEntry::ResetPillPosition => MenuItem::Standard(StandardItem {
                    label: entry.label().into(),
                    activate: Box::new(move |_| send(&tx, AppEvent::ResetPosition)),
                    ..Default::default()
                }),
                MenuEntry::OpenSettingsFile => MenuItem::Standard(StandardItem {
                    label: entry.label().into(),
                    activate: Box::new(move |_| send(&tx, AppEvent::OpenSettings)),
                    ..Default::default()
                }),
                MenuEntry::Quit => MenuItem::Standard(StandardItem {
                    label: entry.label().into(),
                    activate: Box::new(move |_| send(&tx, AppEvent::Quit)),
                    ..Default::default()
                }),
            };
            items.push(item);
        }
        items
    }
}

impl Tray for TamatisiTray {
    fn id(&self) -> String {
        "tamatisi".into()
    }

    fn title(&self) -> String {
        "Tamatisi".into()
    }

    fn icon_pixmap(&self) -> Vec<Icon> {
        vec![icon().clone()]
    }

    fn tool_tip(&self) -> ToolTip {
        let snapshot = self.snapshot();
        ToolTip {
            title: tooltip_text(&snapshot),
            icon_pixmap: vec![icon().clone()],
            ..Default::default()
        }
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        let entries = {
            let guard = self
                .settings
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            menu_model(&guard)
        };
        self.build_menu(&entries)
    }
}

pub fn spawn(
    settings: Arc<Mutex<Settings>>,
    engine: Arc<Mutex<Engine>>,
    tx: Sender<AppEvent>,
) -> Result<(), String> {
    let tray = TamatisiTray {
        settings,
        engine,
        tx,
    };
    // The StatusNotifierWatcher may start after the app (session autostart race).
    // ksni then registers when the watcher appears instead of failing forever.
    let handle = tray
        .assume_sni_available(true)
        .spawn()
        .map_err(|err| format!("system tray unavailable: {err}"))?;

    if HANDLE.set(handle).is_err() {
        eprintln!("tray: already running; keeping the existing tray");
    }

    Ok(())
}

/// Rebuilds the menu after settings change. ksni builds the menu once; without
/// this the checkmarks and the `activate` closures keep the startup values.
pub fn refresh() {
    if let Some(handle) = HANDLE.get() {
        let _ = handle.update(|_| ());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::Config;
    use std::time::Duration;

    fn tray() -> TamatisiTray {
        TamatisiTray {
            settings: Arc::new(Mutex::new(Settings::default())),
            engine: Arc::new(Mutex::new(Engine::new(Config {
                focus: Duration::from_secs(25 * 60),
                brk: Duration::from_secs(5 * 60),
                idle_reset: Duration::from_secs(15 * 60),
            }))),
            tx: std::sync::mpsc::channel().0,
        }
    }

    fn item_label(item: &MenuItem<TamatisiTray>) -> &str {
        match item {
            MenuItem::Standard(item) => item.label.as_str(),
            MenuItem::Checkmark(item) => item.label.as_str(),
            MenuItem::Separator => "",
            _ => "",
        }
    }

    #[test]
    fn menu_model_lists_the_tray_rows_in_order() {
        let settings = Settings {
            sound: true,
            autostart: false,
            hide_in_fullscreen: true,
            ..Settings::default()
        };
        assert_eq!(
            menu_model(&settings),
            vec![
                MenuEntry::OpenWindow,
                MenuEntry::OpenSettings,
                MenuEntry::Separator,
                MenuEntry::Sound { on: true },
                MenuEntry::StartWithLinux { on: false },
                MenuEntry::HideInFullscreen { on: true },
                MenuEntry::ResetPillPosition,
                MenuEntry::OpenSettingsFile,
                MenuEntry::Separator,
                MenuEntry::Quit,
            ]
        );
    }

    #[test]
    fn menu_model_labels_match_the_design() {
        let entries = menu_model(&Settings::default());
        let labels = entries
            .iter()
            .map(|entry| entry.label())
            .collect::<Vec<_>>();
        assert_eq!(
            labels,
            vec![
                "Open Tamatisi",
                "Settings…",
                "",
                "Sound",
                "Start with Linux",
                "Hide in fullscreen",
                "Reset pill position",
                "Open settings file",
                "",
                "Quit",
            ]
        );
    }

    #[test]
    fn tray_menu_from_model_keeps_order_and_labels() {
        let tray = tray();
        let entries = menu_model(&Settings::default());
        let items = tray.build_menu(&entries);
        assert_eq!(items.len(), entries.len());
        for (item, entry) in items.iter().zip(entries.iter()) {
            assert_eq!(item_label(item), entry.label());
        }
    }

    #[test]
    fn tooltip_text_is_the_phase_and_the_time() {
        let running = Snapshot {
            phase: Phase::Focus,
            status: Status::Running,
            remaining_secs: 1044,
            total_secs: 1500,
            warn: false,
        };
        assert_eq!(tooltip_text(&running), "Focus · 17:24");

        let paused = Snapshot {
            phase: Phase::Break,
            status: Status::Paused,
            remaining_secs: 252,
            total_secs: 300,
            warn: false,
        };
        assert_eq!(tooltip_text(&paused), "Break · 04:12");

        let ready = Snapshot {
            phase: Phase::Focus,
            status: Status::Ready,
            remaining_secs: 1500,
            total_secs: 1500,
            warn: false,
        };
        assert_eq!(tooltip_text(&ready), "Focus · Ready");
    }
}
