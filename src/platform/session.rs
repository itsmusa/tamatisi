use std::sync::mpsc::Sender;
use std::thread;

use eframe::egui;
use zbus::blocking::proxy::SignalIterator;
use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::OwnedObjectPath;

use crate::runtime::RuntimeSignal;

const LOGIND_DEST: &str = "org.freedesktop.login1";
const LOGIND_MANAGER_PATH: &str = "/org/freedesktop/login1";
const LOGIND_MANAGER_IFACE: &str = "org.freedesktop.login1.Manager";
const LOGIND_SESSION_IFACE: &str = "org.freedesktop.login1.Session";

const SCREENSAVER_CANDIDATES: [(&str, &str, &str); 3] = [
    (
        "org.gnome.ScreenSaver",
        "/org/gnome/ScreenSaver",
        "org.gnome.ScreenSaver",
    ),
    (
        "org.freedesktop.ScreenSaver",
        "/ScreenSaver",
        "org.freedesktop.ScreenSaver",
    ),
    (
        "org.freedesktop.ScreenSaver",
        "/org/freedesktop/ScreenSaver",
        "org.freedesktop.ScreenSaver",
    ),
];

pub fn spawn(ctx: egui::Context, tx: Sender<RuntimeSignal>) -> Result<(), String> {
    let mut running = 0usize;
    let mut failures: Vec<String> = Vec::new();

    match Connection::system() {
        Ok(conn) => {
            match subscribe_prepare_for_sleep(&conn, &ctx, &tx) {
                Ok(()) => running += 1,
                Err(err) => {
                    eprintln!("session: suspend signal unavailable: {err}");
                    failures.push(format!("suspend: {err}"));
                }
            }
            match subscribe_session_lock(&conn, &ctx, &tx) {
                Ok(()) => running += 1,
                Err(err) => {
                    eprintln!("session: session lock signal unavailable: {err}");
                    failures.push(format!("lock: {err}"));
                }
            }
        }
        Err(err) => {
            eprintln!("session: cannot connect to the system bus: {err}");
            failures.push(format!("system bus: {err}"));
        }
    }

    match Connection::session() {
        Ok(conn) => {
            let mut subscribed = false;
            let mut errors = Vec::new();
            for (destination, path, interface) in SCREENSAVER_CANDIDATES {
                match subscribe_screen_saver(&conn, destination, path, interface, &ctx, &tx) {
                    Ok(()) => subscribed = true,
                    Err(err) => errors.push(err),
                }
            }
            if subscribed {
                running += 1;
            } else {
                let err = errors.join("; ");
                eprintln!("session: screen saver signal unavailable: {err}");
                failures.push(format!("screensaver: {err}"));
            }
        }
        Err(err) => {
            eprintln!("session: cannot connect to the session bus: {err}");
            failures.push(format!("session bus: {err}"));
        }
    }

    if running == 0 {
        return Err(format!(
            "no session event sources available ({})",
            failures.join("; ")
        ));
    }

    Ok(())
}

fn subscribe_prepare_for_sleep(
    conn: &Connection,
    ctx: &egui::Context,
    tx: &Sender<RuntimeSignal>,
) -> Result<(), String> {
    let proxy = Proxy::new(conn, LOGIND_DEST, LOGIND_MANAGER_PATH, LOGIND_MANAGER_IFACE)
        .map_err(|err| format!("cannot create logind manager proxy: {err}"))?;
    let signals = proxy
        .receive_signal("PrepareForSleep")
        .map_err(|err| format!("cannot subscribe to PrepareForSleep: {err}"))?;
    start_flag_loop("PrepareForSleep", signals, ctx.clone(), tx.clone(), true)
}

fn subscribe_session_lock(
    conn: &Connection,
    ctx: &egui::Context,
    tx: &Sender<RuntimeSignal>,
) -> Result<(), String> {
    let path = current_session_path(conn)?;
    let proxy = Proxy::new(conn, LOGIND_DEST, path.as_str(), LOGIND_SESSION_IFACE)
        .map_err(|err| format!("cannot create logind session proxy at {path}: {err}"))?;
    let signals = proxy
        .receive_signal("Lock")
        .map_err(|err| format!("cannot subscribe to Session.Lock: {err}"))?;
    start_flag_loop("Session.Lock", signals, ctx.clone(), tx.clone(), false)
}

fn subscribe_screen_saver(
    conn: &Connection,
    destination: &str,
    path: &str,
    interface: &str,
    ctx: &egui::Context,
    tx: &Sender<RuntimeSignal>,
) -> Result<(), String> {
    let proxy = Proxy::new(conn, destination, path, interface)
        .map_err(|err| format!("cannot create screensaver proxy for {destination}: {err}"))?;
    let signals = proxy
        .receive_signal("ActiveChanged")
        .map_err(|err| format!("cannot subscribe to ActiveChanged: {err}"))?;
    start_flag_loop("ActiveChanged", signals, ctx.clone(), tx.clone(), true)
}

/// Resolves the logind object path of the session this process belongs to.
fn current_session_path(conn: &Connection) -> Result<String, String> {
    let manager = Proxy::new(conn, LOGIND_DEST, LOGIND_MANAGER_PATH, LOGIND_MANAGER_IFACE)
        .map_err(|err| format!("cannot create logind manager proxy: {err}"))?;

    let pid = std::process::id();
    let path: Result<OwnedObjectPath, _> = manager.call("GetSessionByPID", &(pid,));
    if let Ok(path) = path {
        return Ok(path.to_string());
    }

    if let Ok(session_id) = std::env::var("XDG_SESSION_ID") {
        let session_id = session_id.trim();
        if !session_id.is_empty() {
            return Ok(format!(
                "/org/freedesktop/login1/session/{}",
                escape_bus_path(session_id)
            ));
        }
    }

    Err(format!(
        "cannot determine the current logind session for pid {pid}"
    ))
}

/// logind escapes object path components, notably a leading digit.
fn escape_bus_path(id: &str) -> String {
    let mut escaped = String::with_capacity(id.len() + 3);
    for (index, ch) in id.chars().enumerate() {
        let needs_escape = !ch.is_ascii_alphanumeric() || (index == 0 && ch.is_ascii_digit());
        if needs_escape {
            escaped.push('_');
            for byte in ch.to_string().bytes() {
                escaped.push_str(&format!("{byte:02x}"));
            }
        } else {
            escaped.push(ch);
        }
    }
    escaped
}

fn start_flag_loop(
    name: &'static str,
    signals: SignalIterator<'static>,
    ctx: egui::Context,
    tx: Sender<RuntimeSignal>,
    has_bool_payload: bool,
) -> Result<(), String> {
    thread::Builder::new()
        .name(format!("session-{name}"))
        .spawn(move || {
            for msg in signals {
                let suspended = if has_bool_payload {
                    match msg.body().deserialize::<bool>() {
                        Ok(value) => value,
                        Err(err) => {
                            eprintln!("session: {name}: cannot read signal payload: {err}");
                            continue;
                        }
                    }
                } else {
                    true
                };

                if !suspended {
                    continue;
                }
                if tx.send(RuntimeSignal::Suspend).is_err() {
                    eprintln!("session: {name}: event receiver is gone, stopping");
                    return;
                }
                ctx.request_repaint();
            }
            eprintln!("session: {name}: signal stream ended");
        })
        .map(|_| ())
        .map_err(|err| format!("cannot spawn {name} listener thread: {err}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escape_bus_path_matches_logind() {
        assert_eq!(escape_bus_path("2"), "_32");
        assert_eq!(escape_bus_path("a-b_c"), "a_2db_5fc");
        assert_eq!(escape_bus_path("c2"), "c2");
    }
}
