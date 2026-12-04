use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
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
use crate::pill;
use crate::settings::{Mode, Position, Settings};
use crate::theme::size;
use crate::ui::pill_window_size;

const MARGIN: i32 = 16;
/// How often the thread re-applies pill hints and checks fullscreen and work area.
const POLL: Duration = Duration::from_secs(2);
/// While the pill's menu is open, how often the pointer is checked, so a quick
/// click outside is still seen.
const MENU_POLL: Duration = Duration::from_millis(20);

/// What the UI asks the x11 thread to do. Sent as it happens, so a mode switch
/// takes effect at once rather than on the next poll.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    /// Start an interactive move of the window (top bar, pill).
    Drag,
    /// The window changed mode: apply that mode's hints and input shape now.
    Mode(Mode),
}

/// A window size in logical px.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Geometry {
    pub width: i32,
    pub height: i32,
}

/// The size of the window in `mode`. Window mode gets the full height; the UI
/// may shrink it to the work area (P15). Pill mode gets the pill window (W2).
pub fn geometry(mode: Mode) -> Geometry {
    match mode {
        Mode::Window => Geometry {
            width: size::WINDOW_W as i32,
            height: size::WINDOW_H as i32,
        },
        Mode::Pill => {
            let size = pill_window_size(pill::widest_pill());
            Geometry {
                width: size.x.ceil() as i32,
                height: size.y.ceil() as i32,
            }
        }
    }
}

struct Monitor {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    primary: bool,
}

/// Where the window goes on launch: the saved position for `mode`, clamped
/// onto a monitor, or the default corner.
pub fn position_for(settings: &Settings, scale: f64, mode: Mode) -> (i32, i32) {
    match RustConnection::connect(None) {
        Ok((conn, screen_num)) => {
            let root = conn.setup().roots[screen_num].root;
            match monitors(&conn, root, scale) {
                Ok(ms) if !ms.is_empty() => place(settings, &ms, mode),
                _ => fallback(settings, mode),
            }
        }
        Err(_) => fallback(settings, mode),
    }
}

/// The pure part of `position_for`, given the monitors.
fn place(settings: &Settings, monitors: &[Monitor], mode: Mode) -> (i32, i32) {
    let geometry = geometry(mode);
    match saved(settings, mode) {
        Some(pos) => clamp(pos.x, pos.y, monitors, geometry),
        None => default_position(monitors, geometry),
    }
}

/// Window mode and pill mode keep separate positions.
fn saved(settings: &Settings, mode: Mode) -> Option<Position> {
    match mode {
        Mode::Window => settings.window_pos,
        Mode::Pill => settings.pos,
    }
}

pub fn reset_position(ctx: &egui::Context, mode: Mode) -> Result<(i32, i32), String> {
    let (conn, screen_num) = RustConnection::connect(None).map_err(|err| err.to_string())?;
    let root = conn.setup().roots[screen_num].root;
    let scale = f64::from(ctx.pixels_per_point());
    let ms = monitors(&conn, root, scale)?;
    if ms.is_empty() {
        return Err("no monitors reported by RandR".to_string());
    }
    let (x, y) = default_position(&ms, geometry(mode));
    ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(
        x as f32, y as f32,
    )));
    Ok((x, y))
}

/// The monitors as logical rects, for the wallpaper backdrop (G1).
pub fn monitor_rects(scale: f64) -> Result<Vec<egui::Rect>, String> {
    let (conn, screen_num) = RustConnection::connect(None).map_err(|err| err.to_string())?;
    let root = conn.setup().roots[screen_num].root;
    Ok(monitors(&conn, root, scale)?
        .iter()
        .map(|m| {
            egui::Rect::from_min_size(
                egui::pos2(m.x as f32, m.y as f32),
                egui::vec2(m.width as f32, m.height as f32),
            )
        })
        .collect())
}

/// Whether something composites windows, so a translucent window shows what is
/// behind it. X11 says so with a `_NET_WM_CM_S0` owner. Under Wayland, XWayland
/// windows are composited by the Wayland compositor, which sets no owner.
pub fn compositor_running() -> bool {
    if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        return true;
    }
    let Ok((conn, _)) = RustConnection::connect(None) else {
        return false;
    };
    let Ok(atom) = intern(&conn, b"_NET_WM_CM_S0") else {
        return false;
    };
    conn.get_selection_owner(atom)
        .ok()
        .and_then(|cookie| cookie.reply().ok())
        .is_some_and(|reply| reply.owner != x11rb::NONE)
}

/// Starts the thread. `pill_rect` holds the pill's rectangles inside its window,
/// logical px, kept up to date by the UI; they become the input shape in Pill mode.
pub fn spawn(
    ctx: egui::Context,
    tx: Sender<AppEvent>,
    pill_rect: Arc<Mutex<pill::InputRects>>,
    commands: Receiver<Command>,
    mode: Mode,
) -> Result<(), String> {
    thread::Builder::new()
        .name("x11-window".to_string())
        .spawn(move || {
            if let Err(err) = run(ctx, tx, pill_rect, commands, mode) {
                eprintln!("x11 window setup failed: {err}");
            }
        })
        .map(|_| ())
        .map_err(|err| err.to_string())
}

fn fallback(settings: &Settings, mode: Mode) -> (i32, i32) {
    saved(settings, mode)
        .map(|p| (p.x, p.y))
        .unwrap_or((100, 100))
}

/// The input shape the thread should have: the whole window in Window mode
/// (no shape), the pill's rectangle and, while open, the menu's, in Pill mode,
/// in physical px.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Input {
    Whole,
    Pill(InputRect, Option<InputRect>),
}

/// The pill's input rectangle in physical px, relative to the window. A local
/// type, since x11rb's `Rectangle` cannot be compared.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct InputRect {
    x: i16,
    y: i16,
    width: u16,
    height: u16,
}

impl InputRect {
    fn rectangle(self) -> Rectangle {
        Rectangle {
            x: self.x,
            y: self.y,
            width: self.width,
            height: self.height,
        }
    }
}

/// The pill rectangle (logical px, window-relative) as an X11 rectangle in
/// physical px. Clicks outside it reach the window underneath.
fn input_rectangle(rect: egui::Rect, scale: f32) -> InputRect {
    let px = |value: f32| (value * scale).round();
    InputRect {
        x: px(rect.min.x).clamp(0.0, f32::from(i16::MAX)) as i16,
        y: px(rect.min.y).clamp(0.0, f32::from(i16::MAX)) as i16,
        width: px(rect.width()).clamp(1.0, f32::from(u16::MAX)) as u16,
        height: px(rect.height()).clamp(1.0, f32::from(u16::MAX)) as u16,
    }
}

fn run(
    ctx: egui::Context,
    tx: Sender<AppEvent>,
    pill_rect: Arc<Mutex<pill::InputRects>>,
    commands: Receiver<Command>,
    mut mode: Mode,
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

    let mut applied: Option<Mode> = None;
    let mut input: Option<Input> = None;
    let mut shape_ok = true;
    let mut last_poll: Option<Instant> = None;
    let mut last_fullscreen = None;
    let mut last_work_area = None;
    let mut menu_press_seen = false;
    loop {
        if applied != Some(mode) {
            applied = Some(mode);
            if let Err(err) = apply_mode_hints(&conn, root, window, mode) {
                eprintln!("x11 hints failed: {err}");
            }
        }

        let rects = *pill_rect
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let scale = ctx.pixels_per_point();
        let menu_open = mode == Mode::Pill && rects.menu.is_some();
        // A press outside the pill and menu closes the menu. Such clicks never
        // reach egui, so the server is asked. Only the press edge counts.
        if menu_open {
            if let Ok(pressed) = pointer_pressed_outside(&conn, window, &rects, scale) {
                if pressed && !menu_press_seen {
                    let _ = tx.send(AppEvent::DismissPillMenu);
                    ctx.request_repaint();
                }
                menu_press_seen = pressed;
            }
        } else {
            menu_press_seen = false;
        }

        let wanted = match mode {
            Mode::Window => Input::Whole,
            Mode::Pill => Input::Pill(
                input_rectangle(rects.body, scale),
                rects.menu.map(|menu| input_rectangle(menu, scale)),
            ),
        };
        if shape_ok && input != Some(wanted) {
            match set_input(&conn, window, wanted) {
                Ok(()) => input = Some(wanted),
                Err(err) => {
                    eprintln!("x11 input shape failed: {err}");
                    shape_ok = false;
                }
            }
        }

        if last_poll.is_none_or(|at| at.elapsed() >= POLL) {
            last_poll = Some(Instant::now());
            if mode == Mode::Pill {
                if let Err(err) = apply_hints_pill(&conn, root, window) {
                    eprintln!("x11 hints failed: {err}");
                }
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
            match work_area_height(&conn, root, window, ctx.pixels_per_point()) {
                Ok(Some(height)) if Some(height) != last_work_area => {
                    last_work_area = Some(height);
                    let _ = tx.send(AppEvent::WorkArea(height));
                    ctx.request_repaint();
                }
                Ok(_) => {}
                Err(err) => eprintln!("x11 work area failed: {err}"),
            }
        }

        let timeout = if menu_open {
            MENU_POLL
        } else {
            Duration::from_millis(100)
        };
        match commands.recv_timeout(timeout) {
            Ok(Command::Drag) => {
                if let Err(err) = initiate_move(&conn, root, window) {
                    eprintln!("x11 drag failed: {err}");
                }
            }
            // The next pass applies the new mode's hints and input shape.
            Ok(Command::Mode(next)) => mode = next,
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        }
    }
}

fn apply_mode_hints(
    conn: &RustConnection,
    root: Window,
    window: Window,
    mode: Mode,
) -> Result<(), String> {
    match mode {
        Mode::Window => apply_hints_window(conn, root, window),
        Mode::Pill => apply_hints_pill(conn, root, window),
    }
}

/// The `_NET_WM_DESKTOP` value for `mode`. The pill lives on every desktop;
/// Window mode goes back to the current desktop, so leaving the pill is not
/// left sticky.
fn desktop_value(mode: Mode, current: u32) -> u32 {
    match mode {
        Mode::Window => current,
        Mode::Pill => u32::MAX,
    }
}

/// Starts an interactive window move. egui-winit skips `StartDrag` for windows
/// that cannot take focus, so the window drives the WM itself.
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

/// Whether a mouse button is down with the pointer outside the pill and its
/// menu. The pointer is read relative to the window, wherever it is.
fn pointer_pressed_outside(
    conn: &RustConnection,
    window: Window,
    rects: &pill::InputRects,
    scale: f32,
) -> Result<bool, String> {
    let reply = conn
        .query_pointer(window)
        .map_err(|err| err.to_string())?
        .reply()
        .map_err(|err| err.to_string())?;
    let buttons = KeyButMask::BUTTON1 | KeyButMask::BUTTON2 | KeyButMask::BUTTON3;
    let pressed = reply.mask.intersects(buttons);
    let pos = egui::pos2(
        f32::from(reply.win_x) / scale,
        f32::from(reply.win_y) / scale,
    );
    let inside = rects.body.contains(pos) || rects.menu.is_some_and(|menu| menu.contains(pos));
    Ok(pressed && !inside)
}

fn set_input(conn: &RustConnection, window: Window, input: Input) -> Result<(), String> {
    match input {
        Input::Whole => conn
            .shape_mask(SO::SET, SK::INPUT, window, 0, 0, x11rb::NONE)
            .map_err(|err| err.to_string())?
            .check()
            .map_err(|err| err.to_string()),
        Input::Pill(body, menu) => {
            let rectangles: Vec<Rectangle> = std::iter::once(body)
                .chain(menu)
                .map(InputRect::rectangle)
                .collect();
            set_input_region(conn, window, &rectangles)
        }
    }
}

fn set_input_region(
    conn: &RustConnection,
    window: Window,
    rectangles: &[Rectangle],
) -> Result<(), String> {
    conn.shape_rectangles(
        SO::SET,
        SK::INPUT,
        ClipOrdering::UNSORTED,
        window,
        0,
        0,
        rectangles,
    )
    .map_err(|err| err.to_string())?
    .check()
    .map_err(|err| err.to_string())
}

/// Window mode: an ordinary, focusable window. It takes out the pill's states
/// and lets the WM give it focus. It does not restack the window.
fn apply_hints_window(conn: &RustConnection, root: Window, window: Window) -> Result<(), String> {
    let net_wm_state = intern(conn, b"_NET_WM_STATE")?;
    let states: [&[u8]; 4] = [
        b"_NET_WM_STATE_ABOVE",
        b"_NET_WM_STATE_STICKY",
        b"_NET_WM_STATE_SKIP_TASKBAR",
        b"_NET_WM_STATE_SKIP_PAGER",
    ];
    for name in states {
        let state = intern(conn, name)?;
        let remove = ClientMessageEvent::new(32, window, net_wm_state, [0, state, 0, 1, 0]);
        conn.send_event(
            false,
            root,
            EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
            remove,
        )
        .map_err(|err| err.to_string())?;
    }

    // Leaving the pill must undo its all-desktops property. The WM's current
    // desktop is the one an ordinary window belongs on; 0 when it does not say.
    let net_current_desktop = intern(conn, b"_NET_CURRENT_DESKTOP")?;
    let current = property_u32(conn, root, net_current_desktop)?
        .first()
        .copied()
        .unwrap_or(0);
    let net_wm_desktop = intern(conn, b"_NET_WM_DESKTOP")?;
    conn.change_property32(
        PropMode::REPLACE,
        window,
        net_wm_desktop,
        AtomEnum::CARDINAL,
        &[desktop_value(Mode::Window, current)],
    )
    .map_err(|err| err.to_string())?;

    // WM_HINTS input = 1: the WM may give this window keyboard focus.
    let hints: [u32; 9] = [1, 1, 0, 0, 0, 0, 0, 0, 0];
    conn.change_property32(
        PropMode::REPLACE,
        window,
        AtomEnum::WM_HINTS,
        AtomEnum::WM_HINTS,
        &hints,
    )
    .map_err(|err| err.to_string())?;
    conn.flush().map_err(|err| err.to_string())
}

/// Pill mode: above every window, on all desktops, out of the taskbar and the
/// pager, no focus, restacked on top. Runs at start and every `POLL`. The
/// taskbar states matter since the window type became Normal (D7): Utility
/// used to keep the pill out of the taskbar.
fn apply_hints_pill(conn: &RustConnection, root: Window, window: Window) -> Result<(), String> {
    let net_wm_state = intern(conn, b"_NET_WM_STATE")?;
    let above = intern(conn, b"_NET_WM_STATE_ABOVE")?;
    let sticky = intern(conn, b"_NET_WM_STATE_STICKY")?;
    let skip_taskbar = intern(conn, b"_NET_WM_STATE_SKIP_TASKBAR")?;
    let skip_pager = intern(conn, b"_NET_WM_STATE_SKIP_PAGER")?;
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

    let skip = ClientMessageEvent::new(
        32,
        window,
        net_wm_state,
        [1, skip_taskbar, skip_pager, 1, 0],
    );
    conn.send_event(
        false,
        root,
        EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
        skip,
    )
    .map_err(|err| err.to_string())?;

    conn.change_property32(
        PropMode::REPLACE,
        window,
        net_wm_desktop,
        AtomEnum::CARDINAL,
        &[desktop_value(Mode::Pill, 0)],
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

/// Usable height, in logical px, of the monitor the window is on (P15). Uses
/// the current desktop's `_NET_WORKAREA`, which leaves out panels and docks.
/// `None` when the window is not on any monitor.
fn work_area_height(
    conn: &RustConnection,
    root: Window,
    window: Window,
    scale: f32,
) -> Result<Option<u16>, String> {
    let rect = window_rect(conn, root, window)?;
    let monitor = monitor_for_rect(conn, root, rect)?;
    let work = current_work_area(conn, root)?;
    let physical = usable_height(monitor, work);
    // Monitors and work areas are physical px; the UI works in logical px.
    let logical = (physical as f32 / scale.max(0.01)).round();
    Ok(Some(logical.clamp(0.0, f32::from(u16::MAX)) as u16))
}

/// The `_NET_WORKAREA` rectangle of the current desktop, if the WM sets one.
fn current_work_area(
    conn: &RustConnection,
    root: Window,
) -> Result<Option<(i32, i32, i32, i32)>, String> {
    let current = intern(conn, b"_NET_CURRENT_DESKTOP")?;
    let areas_atom = intern(conn, b"_NET_WORKAREA")?;
    let desktop = property_u32(conn, root, current)?
        .first()
        .copied()
        .unwrap_or(0) as usize;
    let areas = property_u32(conn, root, areas_atom)?;
    let start = desktop * 4;
    Ok(areas
        .get(start..start + 4)
        .map(|a| (a[0] as i32, a[1] as i32, a[2] as i32, a[3] as i32)))
}

/// Height of `monitor` less what the work area leaves out at its top and
/// bottom. Falls back to the monitor's height when there is no usable overlap.
fn usable_height(monitor: (i32, i32, i32, i32), work: Option<(i32, i32, i32, i32)>) -> i32 {
    let Some(work) = work else {
        return monitor.3;
    };
    let top = monitor.1.max(work.1);
    let bottom = (monitor.1 + monitor.3).min(work.1 + work.3);
    if bottom > top {
        bottom - top
    } else {
        monitor.3
    }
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

fn default_position(monitors: &[Monitor], geometry: Geometry) -> (i32, i32) {
    let monitor = monitors
        .iter()
        .find(|monitor| monitor.primary)
        .unwrap_or(&monitors[0]);
    (
        monitor.x + monitor.width - geometry.width - MARGIN,
        monitor.y + MARGIN,
    )
}

fn clamp(x: i32, y: i32, monitors: &[Monitor], geometry: Geometry) -> (i32, i32) {
    let center_x = i64::from(x) + i64::from(geometry.width / 2);
    let center_y = i64::from(y) + i64::from(geometry.height / 2);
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
    let max_x = monitor.x + monitor.width - geometry.width - MARGIN;
    let min_y = monitor.y + MARGIN;
    let max_y = monitor.y + monitor.height - geometry.height - MARGIN;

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

    fn pill() -> Geometry {
        geometry(Mode::Pill)
    }

    fn window() -> Geometry {
        geometry(Mode::Window)
    }

    #[test]
    fn default_position_is_top_right_of_primary() {
        assert_eq!(
            default_position(&dual_monitors(), pill()),
            (1920 - pill().width - MARGIN, MARGIN)
        );
    }

    #[test]
    fn clamp_keeps_window_inside_its_monitor() {
        // Monitor 2 spans x 1920..4480, y 0..1440. The pill window's size comes
        // from the layout, so the expected corner is worked out from it.
        let (right, bottom) = (4480 - pill().width - MARGIN, 1440 - pill().height - MARGIN);
        let monitors = dual_monitors();
        assert_eq!(clamp(5000, 2000, &monitors, pill()), (right, bottom));
        assert_eq!(clamp(2000, 100, &monitors, pill()), (2000, 100));
        assert_eq!(clamp(-500, -500, &monitors, pill()), (MARGIN, MARGIN));
    }

    #[test]
    fn clamp_handles_extreme_saved_positions() {
        let (right, bottom) = (4480 - pill().width - MARGIN, 1440 - pill().height - MARGIN);
        assert_eq!(
            clamp(i32::MAX, i32::MAX, &dual_monitors(), pill()),
            (right, bottom)
        );
    }

    #[test]
    fn geometry_per_mode() {
        assert_eq!(
            window(),
            Geometry {
                width: 483,
                height: 640
            }
        );
        // The widest pill plus 48 px of margin, and the 56 px pill plus 48 px.
        assert_eq!(
            pill(),
            Geometry {
                width: (pill::widest_pill() + 48.0).ceil() as i32,
                height: 104
            }
        );
    }

    #[test]
    fn input_rectangle_is_the_pill_in_physical_px() {
        let pill = egui::Rect::from_min_size(egui::pos2(24.0, 24.0), egui::vec2(172.0, 58.0));
        assert_eq!(
            input_rectangle(pill, 1.0),
            InputRect {
                x: 24,
                y: 24,
                width: 172,
                height: 58
            }
        );
        // At 150 % the window is 1.5 times as many physical px.
        assert_eq!(
            input_rectangle(pill, 1.5),
            InputRect {
                x: 36,
                y: 36,
                width: 258,
                height: 87
            }
        );
    }

    #[test]
    fn input_rectangle_never_has_zero_size() {
        let empty = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(0.0, 0.0));
        let rect = input_rectangle(empty, 1.0);
        assert_eq!((rect.width, rect.height), (1, 1));
    }

    #[test]
    fn window_mode_clamps_with_the_window_size() {
        // Right edge: 2560 + 1920 - 483 - 16 = 3981. Bottom: 1440 - 640 - 16 = 784.
        assert_eq!(
            clamp(i32::MAX, i32::MAX, &dual_monitors(), window()),
            (3981, 784)
        );
        assert_eq!(clamp(5000, 2000, &dual_monitors(), window()), (3981, 784));
    }

    #[test]
    fn window_mode_uses_window_pos_and_pill_mode_uses_pos() {
        let monitors = dual_monitors();
        let settings = Settings {
            pos: Some(Position { x: 100, y: 100 }),
            window_pos: Some(Position { x: 2000, y: 100 }),
            ..Settings::default()
        };
        assert_eq!(place(&settings, &monitors, Mode::Window), (2000, 100));
        assert_eq!(place(&settings, &monitors, Mode::Pill), (100, 100));
    }

    #[test]
    fn each_mode_defaults_to_its_own_top_right_corner() {
        let monitors = dual_monitors();
        let settings = Settings::default();
        // Primary monitor is the 1920 wide one.
        assert_eq!(place(&settings, &monitors, Mode::Window), (1421, MARGIN));
        assert_eq!(
            place(&settings, &monitors, Mode::Pill),
            (1920 - pill().width - MARGIN, MARGIN)
        );
    }

    #[test]
    fn fallback_without_monitors_uses_the_saved_position_of_the_mode() {
        let settings = Settings {
            pos: Some(Position { x: 7, y: 8 }),
            window_pos: Some(Position { x: 9, y: 10 }),
            ..Settings::default()
        };
        assert_eq!(fallback(&settings, Mode::Window), (9, 10));
        assert_eq!(fallback(&settings, Mode::Pill), (7, 8));
        assert_eq!(fallback(&Settings::default(), Mode::Window), (100, 100));
    }

    #[test]
    fn usable_height_is_the_monitor_less_the_work_area_edges() {
        let monitor = (0, 0, 1920, 1080);
        assert_eq!(usable_height(monitor, None), 1080, "no work area published");
        assert_eq!(
            usable_height(monitor, Some((0, 0, 1920, 1048))),
            1048,
            "a 32 px dock at the bottom"
        );
        assert_eq!(
            usable_height(monitor, Some((0, 30, 1920, 1050))),
            1050,
            "a top panel"
        );
        assert_eq!(
            usable_height(monitor, Some((0, 2000, 1920, 500))),
            1080,
            "no overlap falls back to the monitor"
        );
    }

    #[test]
    fn pill_mode_asks_for_every_desktop() {
        // EWMH: 0xFFFFFFFF means all desktops (sticky).
        assert_eq!(desktop_value(Mode::Pill, 0), u32::MAX);
        assert_eq!(desktop_value(Mode::Pill, 7), u32::MAX);
    }

    #[test]
    fn window_mode_returns_to_the_current_desktop() {
        // Leaving the pill must not leave the window on every desktop.
        assert_eq!(desktop_value(Mode::Window, 0), 0);
        assert_eq!(desktop_value(Mode::Window, 3), 3);
        assert_ne!(desktop_value(Mode::Window, 3), u32::MAX);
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
            default_position(&monitors, pill()),
            (1920 - pill().width - MARGIN, MARGIN)
        );
    }
}
