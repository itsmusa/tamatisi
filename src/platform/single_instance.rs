use std::fs;
use std::io::{BufRead, BufReader, ErrorKind, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::thread;
use std::time::Duration;

use crate::events::AppEvent;

/// Longest socket path we hand to the kernel. `sockaddr_un.sun_path` holds 108
/// bytes on Linux, including the terminating NUL.
const MAX_SOCKET_PATH: usize = 100;

pub struct Guard {
    socket: PathBuf,
}

impl Drop for Guard {
    fn drop(&mut self) {
        if let Err(err) = fs::remove_file(&self.socket) {
            if err.kind() != ErrorKind::NotFound {
                eprintln!(
                    "failed to remove single-instance socket ({}): {err}",
                    self.socket.display()
                );
            }
        }
    }
}

/// Stable per-user tag so two users sharing `/tmp` do not fight over one socket.
fn user_tag() -> String {
    if let Ok(status) = fs::read_to_string("/proc/self/status") {
        for line in status.lines() {
            if let Some(rest) = line.strip_prefix("Uid:") {
                if let Some(uid) = rest.split_whitespace().next() {
                    if !uid.is_empty() && uid.chars().all(|c| c.is_ascii_digit()) {
                        return uid.to_string();
                    }
                }
            }
        }
    }

    let name = std::env::var("USER")
        .or_else(|_| std::env::var("LOGNAME"))
        .unwrap_or_default();
    let sanitized: String = name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    if sanitized.is_empty() {
        "default".to_string()
    } else {
        sanitized
    }
}

fn display_tag() -> String {
    display_tag_from(std::env::var("DISPLAY").as_deref().unwrap_or_default())
}

/// The display part of a socket name, with the screen suffix dropped.
///
/// `:0`, `:0.0` and `:0.1` all name the same X server; only the display number
/// (and the host, when one is given) differs between servers. Keeping the screen
/// out means two launches that spell the same display differently share one
/// socket instead of both becoming writers.
fn display_tag_from(display: &str) -> String {
    let base = match display.rsplit_once('.') {
        Some((head, screen))
            if !screen.is_empty() && screen.chars().all(|c| c.is_ascii_digit()) =>
        {
            head
        }
        _ => display,
    };
    let tag: String = base.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    if tag.is_empty() {
        "nodisplay".to_string()
    } else {
        tag
    }
}

fn socket_dir(name: &str) -> Result<PathBuf, String> {
    if let Some(dir) = dirs::runtime_dir() {
        if dir.is_dir() && dir.join(name).as_os_str().as_encoded_bytes().len() <= MAX_SOCKET_PATH {
            return Ok(dir);
        }
    }

    let dir = match dirs::cache_dir() {
        Some(cache) => cache.join("tamatisi"),
        None => std::env::temp_dir().join(format!("tamatisi-{}", user_tag())),
    };
    fs::create_dir_all(&dir).map_err(|err| {
        format!(
            "create single-instance directory ({}): {err}",
            dir.display()
        )
    })?;
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).map_err(|err| {
        format!(
            "secure single-instance directory ({}): {err}",
            dir.display()
        )
    })?;
    Ok(dir)
}

fn socket_path() -> Result<PathBuf, String> {
    let name = format!("tamatisi-{}-{}.sock", user_tag(), display_tag());
    let candidate = socket_dir(&name)?.join(&name);
    if candidate.as_os_str().as_encoded_bytes().len() <= MAX_SOCKET_PATH {
        Ok(candidate)
    } else {
        Err(format!(
            "no writable path short enough for the single-instance socket (tried {})",
            candidate.display()
        ))
    }
}

fn notify(path: &Path) -> std::io::Result<()> {
    let mut stream = UnixStream::connect(path)?;
    stream.set_write_timeout(Some(Duration::from_secs(2)))?;
    stream.write_all(b"show\n")?;
    stream.flush()
}

fn start(listener: UnixListener, path: PathBuf, tx: Sender<AppEvent>) -> Result<Guard, String> {
    let spawned = thread::Builder::new()
        .name("tamatisi-single-instance".to_string())
        .spawn(move || serve(listener, tx));

    match spawned {
        Ok(_) => Ok(Guard { socket: path }),
        Err(err) => {
            let _ = fs::remove_file(&path);
            Err(format!("spawn single-instance listener: {err}"))
        }
    }
}

fn serve(listener: UnixListener, tx: Sender<AppEvent>) {
    for stream in listener.incoming() {
        match stream {
            Ok(stream) => handle(stream, &tx),
            Err(err) => {
                if err.kind() == ErrorKind::Interrupted {
                    continue;
                }
                eprintln!("single-instance accept failed: {err}");
                // Avoid a spin loop if the error is persistent (for example
                // running out of file descriptors).
                thread::sleep(Duration::from_millis(50));
            }
        }
    }
}

fn handle(stream: UnixStream, tx: &Sender<AppEvent>) {
    if let Err(err) = stream.set_read_timeout(Some(Duration::from_secs(5))) {
        eprintln!("set single-instance read timeout: {err}");
    }

    for line in BufReader::new(stream).lines() {
        match line {
            Ok(line) => {
                if line.trim().eq_ignore_ascii_case("show") && tx.send(AppEvent::Show).is_err() {
                    // The application is shutting down; nothing left to notify.
                    return;
                }
            }
            Err(err) => {
                eprintln!("read single-instance request: {err}");
                return;
            }
        }
    }
}

pub fn acquire(tx: Sender<AppEvent>) -> Result<Option<Guard>, String> {
    let path = socket_path()?;

    match UnixListener::bind(&path) {
        Ok(listener) => return start(listener, path, tx).map(Some),
        Err(err) if err.kind() == ErrorKind::AddrInUse => {}
        Err(err) => {
            return Err(format!(
                "bind single-instance socket ({}): {err}",
                path.display()
            ))
        }
    }

    // Somebody is holding the address: ask the running instance to show itself.
    match notify(&path) {
        Ok(()) => Ok(None),
        Err(err) => {
            eprintln!(
                "single-instance socket looks stale ({}): {err}",
                path.display()
            );

            match fs::remove_file(&path) {
                Ok(()) => {}
                Err(err) if err.kind() == ErrorKind::NotFound => {}
                Err(err) => {
                    return Err(format!(
                        "remove stale single-instance socket ({}): {err}",
                        path.display()
                    ))
                }
            }

            match UnixListener::bind(&path) {
                Ok(listener) => start(listener, path, tx).map(Some),
                Err(err) => Err(format!(
                    "bind single-instance socket after cleanup ({}): {err}",
                    path.display()
                )),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_screen_suffix_does_not_change_the_display_tag() {
        // The same X server spelled with and without its screen, and with a
        // different screen number.
        assert_eq!(display_tag_from(":0"), "0");
        assert_eq!(display_tag_from(":0.0"), "0");
        assert_eq!(display_tag_from(":0.1"), "0");
        assert_eq!(display_tag_from(":0.9"), "0");
    }

    #[test]
    fn different_display_numbers_keep_different_tags() {
        assert_eq!(display_tag_from(":0"), "0");
        assert_eq!(display_tag_from(":1.0"), "1");
        assert_ne!(display_tag_from(":0.0"), display_tag_from(":1.0"));
    }

    #[test]
    fn a_host_is_kept_in_the_tag() {
        assert_eq!(display_tag_from("localhost:10.0"), "localhost10");
        assert_ne!(
            display_tag_from("localhost:10.0"),
            display_tag_from(":10.0")
        );
    }

    #[test]
    fn an_empty_or_missing_display_gets_a_stable_tag() {
        assert_eq!(display_tag_from(""), "nodisplay");
        assert_eq!(display_tag_from("   "), "nodisplay");
        // A trailing dot is not a screen suffix.
        assert_eq!(display_tag_from(":0."), "0");
    }
}
