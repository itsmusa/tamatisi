use std::sync::atomic::{AtomicU16, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use eframe::egui;
use x11rb::connection::Connection;
use x11rb::protocol::randr::get_monitors;
use x11rb::protocol::shape::{ConnectionExt as _, SK, SO};
use x11rb::protocol::xproto::*;
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

use crate::events::AppEvent;
use crate::settings::Settings;

const WINDOW_WIDTH: i32 = 284;
const WINDOW_HEIGHT: i32 = 106;
const MARGIN: i32 = 16;

struct Monitor {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    primary: bool,
}

pub fn position_for(settings: &Settings, scale: f64) -> (i32, i32) {
    match RustConnection::connect(None) {
        Ok((conn, screen_num)) => {
            let root = conn.setup().roots[screen_num].root;
            match monitors(&conn, root, scale) {
                Ok(ms) if !ms.is_empty() => match settings.pos {
                    Some(pos) => clamp(pos.x, pos.y, &ms),
                    None => default_position(&ms),
                },
                _ => fallback(settings),
            }
        }
        Err(_) => fallback(settings),
    }
}

pub fn reset_position(ctx: &egui::Context) -> Result<(i32, i32), String> {
    let (conn, screen_num) = RustConnection::connect(None).map_err(|err| err.to_string())?;
    let root = conn.setup().roots[screen_num].root;
    let scale = f64::from(ctx.pixels_per_point());
    let ms = monitors(&conn, root, scale)?;
    if ms.is_empty() {
        return Err("no monitors reported by RandR".to_string());
    }
    let (x, y) = default_position(&ms);
    ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(
        x as f32, y as f32,
    )));
    Ok((x, y))
}

pub fn spawn(
    ctx: egui::Context,
    tx: Sender<AppEvent>,
    input_width: Arc<AtomicU16>,
    drag_tx: Sender<()>,
    drag_rx: Receiver<()>,
) -> Result<(), String> {
    thread::Builder::new()
        .name("x11-window".to_string())
        .spawn(move || {
            if let Err(err) = run(ctx, tx, input_width, drag_tx, drag_rx) {
                eprintln!("x11 window setup failed: {err}");
            }
        })
        .map(|_| ())
        .map_err(|err| err.to_string())
}

fn fallback(settings: &Settings) -> (i32, i32) {
    settings.pos.map(|p| (p.x, p.y)).unwrap_or((100, 100))
}

fn run(
    ctx: egui::Context,
    tx: Sender<AppEvent>,
    input_width: Arc<AtomicU16>,
    _drag_tx: Sender<()>,
    drag_rx: Receiver<()>,
) -> Result<(), String> {
    let (conn, screen_num) = RustConnection::connect(None).map_err(|err| err.to_string())?;
    let root = conn.setup().roots[screen_num].root;
    let pid = std::process::id();

    let mut window = None;
    for _ in 0..30 {
        if let Some(found) = find_window(&conn, root, pid)? {
            window = Some(found);
            break;
        }
        thread::sleep(Duration::from_millis(200));
    }

    let Some(window) = window else {
        return Err("Tamatisi window not found".to_string());
    };

    apply_hints(&conn, root, window)?;

    let mut shape_ok = true;
    let mut last_width = 0u16;
    let mut last_poll = Instant::now();
    let mut last_fullscreen = None;
    loop {
        let width = input_width.load(Ordering::Relaxed);
        if shape_ok && width != last_width {
            match set_input_region(&conn, window, width) {
                Ok(()) => last_width = width,
                Err(err) => {
                    eprintln!("x11 input shape failed: {err}");
                    shape_ok = false;
                }
            }
        }

        if last_poll.elapsed() >= Duration::from_secs(2) {
            last_poll = Instant::now();
            if let Err(err) = apply_hints(&conn, root, window) {
                eprintln!("x11 hints failed: {err}");
            }
            match active_fullscreen_overlaps_pill(&conn, root, window) {
                Ok(fullscreen) if Some(fullscreen) != last_fullscreen => {
                    last_fullscreen = Some(fullscreen);
                    let _ = tx.send(AppEvent::Fullscreen(fullscreen));
                    ctx.request_repaint();
                }
                Ok(_) => {}
                Err(err) => eprintln!("x11 fullscreen check failed: {err}"),
            }
        }

        match drag_rx.recv_timeout(Duration::from_millis(100)) {
            Ok(()) => {
                if let Err(err) = initiate_move(&conn, root, window) {
                    eprintln!("x11 drag failed: {err}");
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        }
    }
}

/// Starts an interactive window move. egui-winit skips `StartDrag` for windows
/// that cannot take focus, so the pill drives the WM itself.
fn initiate_move(conn: &RustConnection, root: Window, window: Window) -> Result<(), String> {
    let pointer = conn
        .query_pointer(root)
        .map_err(|err| err.to_string())?
        .reply()
        .map_err(|err| err.to_string())?;
    let moveresize = intern(conn, b"_NET_WM_MOVERESIZE")?;
    let message = ClientMessageEvent::new(
        32,
        window,
        moveresize,
        moveresize_data(pointer.root_x, pointer.root_y),
    );
    conn.send_event(
        false,
        root,
        EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
        message,
    )
    .map_err(|err| err.to_string())?;
    conn.flush().map_err(|err| err.to_string())
}

fn moveresize_data(root_x: i16, root_y: i16) -> [u32; 5] {
    // x, y, direction (_NET_WM_MOVERESIZE_MOVE), button 1, source application.
    [i32::from(root_x) as u32, i32::from(root_y) as u32, 8, 1, 1]
}

fn set_input_region(conn: &RustConnection, window: Window, width: u16) -> Result<(), String> {
    let rectangle = Rectangle {
        x: 24,
        y: 24,
        width: width.max(1),
        height: 58,
    };
    conn.shape_rectangles(
        SO::SET,
        SK::INPUT,
        ClipOrdering::UNSORTED,
        window,
        0,
        0,
        &[rectangle],
    )
    .map_err(|err| err.to_string())?
    .check()
    .map_err(|err| err.to_string())
}

fn apply_hints(conn: &RustConnection, root: Window, window: Window) -> Result<(), String> {
    let net_wm_state = intern(conn, b"_NET_WM_STATE")?;
    let above = intern(conn, b"_NET_WM_STATE_ABOVE")?;
    let sticky = intern(conn, b"_NET_WM_STATE_STICKY")?;
    let attention = intern(conn, b"_NET_WM_STATE_DEMANDS_ATTENTION")?;
    let net_wm_desktop = intern(conn, b"_NET_WM_DESKTOP")?;

    let remove_attention =
        ClientMessageEvent::new(32, window, net_wm_state, [0, attention, 0, 1, 0]);
    conn.send_event(
        false,
        root,
        EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
        remove_attention,
    )
    .map_err(|err| err.to_string())?;

    let add = ClientMessageEvent::new(32, window, net_wm_state, [1, above, sticky, 1, 0]);
    conn.send_event(
        false,
        root,
        EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
        add,
    )
    .map_err(|err| err.to_string())?;

    conn.change_property32(
        PropMode::REPLACE,
        window,
        net_wm_desktop,
        AtomEnum::CARDINAL,
        &[u32::MAX],
    )
    .map_err(|err| err.to_string())?;

    let hints: [u32; 9] = [1, 0, 0, 0, 0, 0, 0, 0, 0];
    conn.change_property32(
        PropMode::REPLACE,
        window,
        AtomEnum::WM_HINTS,
        AtomEnum::WM_HINTS,
        &hints,
    )
    .map_err(|err| err.to_string())?;

    conn.configure_window(
        window,
        &ConfigureWindowAux::new().stack_mode(StackMode::ABOVE),
    )
    .map_err(|err| err.to_string())?;

    Ok(())
}

fn active_fullscreen_overlaps_pill(
    conn: &RustConnection,
    root: Window,
    pill: Window,
) -> Result<bool, String> {
    let active_atom = intern(conn, b"_NET_ACTIVE_WINDOW")?;
    let state_atom = intern(conn, b"_NET_WM_STATE")?;
    let fullscreen_atom = intern(conn, b"_NET_WM_STATE_FULLSCREEN")?;

    let active = property_u32(conn, root, active_atom)
        .map(|values| values.first().copied().unwrap_or(0))
        .unwrap_or(0);
    if active == 0 || active == pill {
        return Ok(false);
    }
    if !property_u32(conn, active, state_atom)
        .unwrap_or_default()
        .contains(&fullscreen_atom)
    {
        return Ok(false);
    }

    let active_rect = window_rect(conn, root, active)?;
    let pill_rect = window_rect(conn, root, pill)?;
    let monitor = monitor_for_rect(conn, root, pill_rect)?;
    Ok(rects_overlap(active_rect, monitor))
}

fn window_rect(
    conn: &RustConnection,
    root: Window,
    window: Window,
) -> Result<(i32, i32, i32, i32), String> {
    let geometry = conn
        .get_geometry(window)
        .map_err(|err| err.to_string())?
        .reply()
        .map_err(|err| err.to_string())?;
    let translated = conn
        .translate_coordinates(window, root, 0, 0)
        .map_err(|err| err.to_string())?
        .reply()
        .map_err(|err| err.to_string())?;
    Ok((
        i32::from(translated.dst_x),
        i32::from(translated.dst_y),
        i32::from(geometry.width),
        i32::from(geometry.height),
    ))
}

fn monitor_for_rect(
    conn: &RustConnection,
    root: Window,
    rect: (i32, i32, i32, i32),
) -> Result<(i32, i32, i32, i32), String> {
    let ms = monitors(conn, root, 1.0)?;
    if ms.is_empty() {
        return Ok(rect);
    }
    let center_x = rect.0 + rect.2 / 2;
    let center_y = rect.1 + rect.3 / 2;
    let monitor = ms
        .iter()
        .find(|monitor| {
            center_x >= monitor.x
                && center_x < monitor.x + monitor.width
                && center_y >= monitor.y
                && center_y < monitor.y + monitor.height
        })
        .or_else(|| {
            ms.iter().min_by_key(|monitor| {
                let dx = i64::from(center_x) - i64::from(monitor.x + monitor.width / 2);
                let dy = i64::from(center_y) - i64::from(monitor.y + monitor.height / 2);
                i128::from(dx) * i128::from(dx) + i128::from(dy) * i128::from(dy)
            })
        })
        .unwrap_or(&ms[0]);
    Ok((monitor.x, monitor.y, monitor.width, monitor.height))
}

fn rects_overlap(a: (i32, i32, i32, i32), b: (i32, i32, i32, i32)) -> bool {
    a.0 < b.0 + b.2 && a.0 + a.2 > b.0 && a.1 < b.1 + b.3 && a.1 + a.3 > b.1
}

fn find_window(conn: &RustConnection, root: Window, pid: u32) -> Result<Option<Window>, String> {
    let tree = conn
        .query_tree(root)
        .map_err(|err| err.to_string())?
        .reply()
        .map_err(|err| err.to_string())?;
    for &child in &tree.children {
        if pid_of(conn, child)? == Some(pid) {
            return Ok(Some(child));
        }
    }
    for &child in &tree.children {
        let sub = match conn.query_tree(child) {
            Ok(cookie) => match cookie.reply() {
                Ok(reply) => reply,
                Err(_) => continue,
            },
            Err(_) => continue,
        };
        for grandchild in sub.children {
            if pid_of(conn, grandchild)? == Some(pid) {
                return Ok(Some(grandchild));
            }
        }
    }
    Ok(None)
}

fn pid_of(conn: &RustConnection, window: Window) -> Result<Option<u32>, String> {
    let atom = intern(conn, b"_NET_WM_PID")?;
    Ok(property_u32(conn, window, atom)
        .unwrap_or_default()
        .first()
        .copied())
}

fn property_u32(conn: &RustConnection, window: Window, atom: Atom) -> Result<Vec<u32>, String> {
    let reply = conn
        .get_property(false, window, atom, AtomEnum::ANY, 0, 1024)
        .map_err(|err| err.to_string())?
        .reply()
        .map_err(|err| err.to_string())?;
    Ok(reply
        .value32()
        .map(|values| values.collect())
        .unwrap_or_default())
}

fn intern(conn: &RustConnection, name: &[u8]) -> Result<Atom, String> {
    conn.intern_atom(false, name)
        .map_err(|err| err.to_string())?
        .reply()
        .map(|reply| reply.atom)
        .map_err(|err| err.to_string())
}

fn monitors(conn: &RustConnection, root: Window, scale: f64) -> Result<Vec<Monitor>, String> {
    let scale = if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    };
    let reply = get_monitors(conn, root, true)
        .map_err(|err| err.to_string())?
        .reply()
        .map_err(|err| err.to_string())?;
    Ok(reply
        .monitors
        .into_iter()
        .map(|monitor| Monitor {
            x: (f64::from(monitor.x) / scale).round() as i32,
            y: (f64::from(monitor.y) / scale).round() as i32,
            width: (f64::from(monitor.width) / scale).round() as i32,
            height: (f64::from(monitor.height) / scale).round() as i32,
            primary: monitor.primary,
        })
        .collect())
}

fn default_position(monitors: &[Monitor]) -> (i32, i32) {
    let monitor = monitors
        .iter()
        .find(|monitor| monitor.primary)
        .unwrap_or(&monitors[0]);
    (
        monitor.x + monitor.width - WINDOW_WIDTH - MARGIN,
        monitor.y + MARGIN,
    )
}

fn clamp(x: i32, y: i32, monitors: &[Monitor]) -> (i32, i32) {
    let center_x = i64::from(x) + i64::from(WINDOW_WIDTH / 2);
    let center_y = i64::from(y) + i64::from(WINDOW_HEIGHT / 2);
    let monitor = monitors
        .iter()
        .find(|monitor| {
            center_x >= i64::from(monitor.x)
                && center_x < i64::from(monitor.x + monitor.width)
                && center_y >= i64::from(monitor.y)
                && center_y < i64::from(monitor.y + monitor.height)
        })
        .or_else(|| {
            monitors.iter().min_by_key(|monitor| {
                let dx = center_x - i64::from(monitor.x + monitor.width / 2);
                let dy = center_y - i64::from(monitor.y + monitor.height / 2);
                i128::from(dx) * i128::from(dx) + i128::from(dy) * i128::from(dy)
            })
        })
        .unwrap_or(&monitors[0]);

    let min_x = monitor.x + MARGIN;
    let max_x = monitor.x + monitor.width - WINDOW_WIDTH - MARGIN;
    let min_y = monitor.y + MARGIN;
    let max_y = monitor.y + monitor.height - WINDOW_HEIGHT - MARGIN;

    (
        if max_x > min_x {
            x.clamp(min_x, max_x)
        } else {
            min_x
        },
        if max_y > min_y {
            y.clamp(min_y, max_y)
        } else {
            min_y
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dual_monitors() -> Vec<Monitor> {
        vec![
            Monitor {
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
                primary: true,
            },
            Monitor {
                x: 1920,
                y: 0,
                width: 2560,
                height: 1440,
                primary: false,
            },
        ]
    }

    #[test]
    fn default_position_is_top_right_of_primary() {
        assert_eq!(
            default_position(&dual_monitors()),
            (1920 - WINDOW_WIDTH - MARGIN, MARGIN)
        );
    }

    #[test]
    fn clamp_keeps_window_inside_its_monitor() {
        let monitors = dual_monitors();
        assert_eq!(clamp(5000, 2000, &monitors), (4180, 1318));
        assert_eq!(clamp(2000, 100, &monitors), (2000, 100));
        assert_eq!(clamp(-500, -500, &monitors), (MARGIN, MARGIN));
    }

    #[test]
    fn clamp_handles_extreme_saved_positions() {
        assert_eq!(clamp(i32::MAX, i32::MAX, &dual_monitors()), (4180, 1318));
    }

    #[test]
    fn moveresize_data_is_x_y_move_button1_application() {
        assert_eq!(moveresize_data(100, 200), [100, 200, 8, 1, 1]);
    }

    #[test]
    fn moveresize_data_sign_extends_negative_root_coordinates() {
        // Root coordinates left of / above the origin are signed and wrap to
        // the high u32 range, which a WM reads back as int32.
        assert_eq!(moveresize_data(-1, -1080), [u32::MAX, 0xFFFF_FBC8, 8, 1, 1]);
    }

    #[test]
    fn default_position_uses_logical_monitor_points() {
        // A 3840x2160 monitor at 2x is 1920x1080 points.
        let monitors = vec![Monitor {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
            primary: true,
        }];
        assert_eq!(
            default_position(&monitors),
            (1920 - WINDOW_WIDTH - MARGIN, MARGIN)
        );
    }
}
