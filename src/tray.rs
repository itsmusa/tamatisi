use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, OnceLock};

use ksni::blocking::{Handle, TrayMethods};
use ksni::menu::{CheckmarkItem, StandardItem};
use ksni::{Icon, MenuItem, ToolTip, Tray};

use crate::events::AppEvent;
use crate::settings::Settings;

static HANDLE: OnceLock<Handle<TamatisiTray>> = OnceLock::new();
static ICON: OnceLock<Icon> = OnceLock::new();

struct TamatisiTray {
    settings: Arc<Mutex<Settings>>,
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
            include_bytes!("../assets/icons/tray.png"),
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
        ToolTip {
            title: "Tamatisi".into(),
            icon_pixmap: vec![icon().clone()],
            ..Default::default()
        }
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        let (sound, autostart, hide_in_fullscreen) = {
            let guard = self
                .settings
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            (guard.sound, guard.autostart, guard.hide_in_fullscreen)
        };

        let sound_tx = self.tx.clone();
        let autostart_tx = self.tx.clone();
        let hide_tx = self.tx.clone();

        vec![
            CheckmarkItem {
                label: "Sound".into(),
                checked: sound,
                activate: Box::new(move |_| send(&sound_tx, AppEvent::SetSound(!sound))),
                ..Default::default()
            }
            .into(),
            CheckmarkItem {
                label: "Start with Linux".into(),
                checked: autostart,
                activate: Box::new(move |_| {
                    send(&autostart_tx, AppEvent::SetAutostart(!autostart))
                }),
                ..Default::default()
            }
            .into(),
            CheckmarkItem {
                label: "Hide in fullscreen".into(),
                checked: hide_in_fullscreen,
                activate: Box::new(move |_| {
                    send(&hide_tx, AppEvent::SetHideFullscreen(!hide_in_fullscreen))
                }),
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            StandardItem {
                label: "Reset position".into(),
                activate: {
                    let tx = self.tx.clone();
                    Box::new(move |_| send(&tx, AppEvent::ResetPosition))
                },
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: "Open settings file".into(),
                activate: {
                    let tx = self.tx.clone();
                    Box::new(move |_| send(&tx, AppEvent::OpenSettings))
                },
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            StandardItem {
                label: "Quit".into(),
                activate: {
                    let tx = self.tx.clone();
                    Box::new(move |_| send(&tx, AppEvent::Quit))
                },
                ..Default::default()
            }
            .into(),
        ]
    }
}

pub fn spawn(settings: Arc<Mutex<Settings>>, tx: Sender<AppEvent>) -> Result<(), String> {
    let tray = TamatisiTray { settings, tx };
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
