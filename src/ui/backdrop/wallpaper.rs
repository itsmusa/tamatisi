//! Wallpaper discovery for each desktop, and the parsing of the values it
//! reports.
//!
//! GNOME, Cinnamon, MATE, KDE, Xfce, feh and nitrogen are read in turn,
//! each with its own placement names and colour format.

use super::*;

/// How the wallpaper image is placed on a monitor. Names follow GNOME's
/// `picture-options`; the other desktops map onto them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fit {
    /// Cover the monitor and crop the overflow.
    Zoom,
    /// Fit inside the monitor and leave bars in the primary colour.
    Scaled,
    /// Native size, centred.
    Centered,
    /// Ignore the aspect ratio.
    Stretched,
    /// Tile at native size.
    Wallpaper,
    /// Cover the whole desktop (all monitors) and crop the overflow.
    Spanned,
    /// No image: the primary colour only.
    Solid,
}

/// The desktop's wallpaper: an image (if any), its placement and the
/// background colour that shows around it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wallpaper {
    pub path: Option<PathBuf>,
    pub fit: Fit,
    pub primary: [u8; 3],
}

/// The desktop families the wallpaper can be read from, in lookup order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    Gnome,
    Cinnamon,
    Mate,
    Kde,
    Xfce,
    Feh,
    Nitrogen,
}

/// The lookup order: the family named by `XDG_CURRENT_DESKTOP` first, then the
/// others in a fixed order.
pub fn order(desktop_hint: &str) -> Vec<Family> {
    let hint = desktop_hint.to_ascii_lowercase();
    let first = if ["gnome", "unity", "budgie", "pantheon"]
        .iter()
        .any(|name| hint.contains(name))
    {
        Some(Family::Gnome)
    } else if hint.contains("cinnamon") {
        Some(Family::Cinnamon)
    } else if hint.contains("mate") {
        Some(Family::Mate)
    } else if hint.contains("kde") {
        Some(Family::Kde)
    } else if hint.contains("xfce") {
        Some(Family::Xfce)
    } else {
        None
    };
    let mut all = vec![
        Family::Gnome,
        Family::Cinnamon,
        Family::Mate,
        Family::Kde,
        Family::Xfce,
        Family::Feh,
        Family::Nitrogen,
    ];
    if let Some(family) = first {
        all.retain(|f| *f != family);
        all.insert(0, family);
    }
    all
}

// ---------- parsing (pure) ----------

/// Runs a program and returns its trimmed stdout, or `None` on failure or
/// after the timeout. Used through [`Run`] so tests can supply answers.
pub type Run<'a> = &'a dyn Fn(&str, &[&str]) -> Option<String>;

/// Strips the quotes `gsettings get` puts around a string. `None` when empty.
pub fn unquote(output: &str) -> Option<String> {
    let s = output.trim();
    let inner = s
        .strip_prefix('\'')
        .and_then(|s| s.strip_suffix('\''))
        .or_else(|| s.strip_prefix('"').and_then(|s| s.strip_suffix('"')))
        .unwrap_or(s);
    (!inner.is_empty()).then(|| inner.to_string())
}

/// A `file://` URI or an absolute path, as a local path.
pub fn file_path(value: &str) -> Option<PathBuf> {
    let s = value.trim();
    if let Some(rest) = s.strip_prefix("file://") {
        return Some(PathBuf::from(percent_decode(rest)));
    }
    s.starts_with('/').then(|| PathBuf::from(s))
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let escaped = (bytes[i] == b'%' && i + 2 < bytes.len())
            .then(|| std::str::from_utf8(&bytes[i + 1..i + 3]).ok())
            .flatten()
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        match escaped {
            Some(byte) => {
                out.push(byte);
                i += 3;
            }
            None => {
                out.push(bytes[i]);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// GNOME, Cinnamon and MATE option names.
pub fn fit_from_name(name: &str) -> Fit {
    match name.trim() {
        "scaled" => Fit::Scaled,
        "centered" => Fit::Centered,
        "stretched" => Fit::Stretched,
        "wallpaper" => Fit::Wallpaper,
        "spanned" => Fit::Spanned,
        "none" => Fit::Solid,
        _ => Fit::Zoom,
    }
}

/// A colour as the settings store it: `#RRGGBB` (MATE) or `#RRRRGGGGBBBB`
/// (GNOME, 16 bits a channel; the high byte is kept).
pub fn colour(value: &str) -> Option<[u8; 3]> {
    let text = unquote(value)?;
    let hex = text.strip_prefix('#')?;
    if !hex.is_ascii() {
        return None;
    }
    let channel = |at: usize| u8::from_str_radix(hex.get(at..at + 2)?, 16).ok();
    match hex.len() {
        6 => Some([channel(0)?, channel(2)?, channel(4)?]),
        12 => Some([channel(0)?, channel(4)?, channel(8)?]),
        _ => None,
    }
}

/// `org.kde.image` FillMode values (Qt's Image fill modes).
pub fn kde_fit(mode: u8) -> Fit {
    match mode {
        0 => Fit::Stretched,
        1 => Fit::Scaled,
        2 => Fit::Zoom,
        3 => Fit::Wallpaper,
        6 => Fit::Centered,
        _ => Fit::Zoom,
    }
}

/// The wallpaper of the first Plasma desktop that names one, from
/// `plasma-org.kde.plasma.desktop-appletsrc`.
pub fn kde_wallpaper(text: &str) -> Option<(PathBuf, Fit)> {
    let mut in_image = false;
    let mut image: Option<PathBuf> = None;
    let mut mode: Option<u8> = None;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            // A new section. Stop when a section with an image is complete.
            if let Some(path) = image.take() {
                return Some((path, kde_fit(mode.unwrap_or(2))));
            }
            in_image = line.ends_with("[Wallpaper][org.kde.image][General]");
            mode = None;
            continue;
        }
        if !in_image {
            continue;
        }
        if let Some(value) = line.strip_prefix("Image=") {
            image = file_path(value);
        } else if let Some(value) = line.strip_prefix("FillMode=") {
            mode = value.trim().parse().ok();
        }
    }
    image.map(|path| (path, kde_fit(mode.unwrap_or(2))))
}

/// Xfce `image-style` codes.
pub fn xfce_fit(code: &str) -> Fit {
    match code.trim() {
        "0" => Fit::Solid,
        "1" => Fit::Centered,
        "2" => Fit::Wallpaper,
        "3" => Fit::Stretched,
        "4" => Fit::Scaled,
        _ => Fit::Zoom,
    }
}

/// The image in a `~/.fehbg` script, with its option as the fit.
pub fn fehbg(text: &str) -> Option<(PathBuf, Fit)> {
    let fit = if text.contains("--bg-center") {
        Fit::Centered
    } else if text.contains("--bg-tile") {
        Fit::Wallpaper
    } else if text.contains("--bg-max") || text.contains("--bg-scale") {
        Fit::Scaled
    } else {
        Fit::Zoom
    };
    let quoted = text.split('\'').skip(1).step_by(2).last();
    let path = quoted.or_else(|| text.split_whitespace().rev().find(|t| t.starts_with('/')))?;
    Some((file_path(path)?, fit))
}

/// The `file=` line of the nitrogen saved-background file.
pub fn nitrogen(text: &str) -> Option<(PathBuf, Fit)> {
    let value = text
        .lines()
        .find_map(|line| line.trim().strip_prefix("file="))?;
    Some((file_path(value)?, Fit::Zoom))
}

// ---------- discovery ----------

/// Reads the wallpaper from the first family that names one. `dark` picks
/// GNOME's dark-scheme image when the interface is in dark mode.
pub fn discover(desktop_hint: &str, run: Run, config: &Path, home: &Path) -> Option<Wallpaper> {
    let dark = run(
        "gsettings",
        &["get", "org.gnome.desktop.interface", "color-scheme"],
    )
    .is_some_and(|value| value.contains("prefer-dark"));
    order(desktop_hint)
        .into_iter()
        .find_map(|family| match family {
            Family::Gnome => gsettings_family(
                run,
                "org.gnome.desktop.background",
                dark.then_some("picture-uri-dark"),
                "picture-uri",
                "picture-options",
                "primary-color",
            ),
            Family::Cinnamon => gsettings_family(
                run,
                "org.cinnamon.desktop.background",
                None,
                "picture-uri",
                "picture-options",
                "primary-color",
            ),
            Family::Mate => gsettings_family(
                run,
                "org.mate.background",
                None,
                "picture-filename",
                "picture-options",
                "primary-color",
            ),
            Family::Kde => {
                let text =
                    fs::read_to_string(config.join("plasma-org.kde.plasma.desktop-appletsrc"))
                        .ok()?;
                kde_wallpaper(&text).map(|(path, fit)| Wallpaper {
                    path: Some(path),
                    fit,
                    primary: [0, 0, 0],
                })
            }
            Family::Xfce => {
                let base = "/backdrop/screen0/monitor0/workspace0";
                let path = run(
                    "xfconf-query",
                    &["-c", "xfce4-desktop", "-p", &format!("{base}/last-image")],
                )?;
                let style = run(
                    "xfconf-query",
                    &["-c", "xfce4-desktop", "-p", &format!("{base}/image-style")],
                );
                Some(Wallpaper {
                    path: file_path(&path),
                    fit: style.map_or(Fit::Zoom, |code| xfce_fit(&code)),
                    primary: [0, 0, 0],
                })
            }
            Family::Feh => {
                let text = fs::read_to_string(home.join(".fehbg")).ok()?;
                fehbg(&text).map(|(path, fit)| Wallpaper {
                    path: Some(path),
                    fit,
                    primary: [0, 0, 0],
                })
            }
            Family::Nitrogen => {
                let text = fs::read_to_string(config.join("nitrogen/bg-saved.cfg")).ok()?;
                nitrogen(&text).map(|(path, fit)| Wallpaper {
                    path: Some(path),
                    fit,
                    primary: [0, 0, 0],
                })
            }
        })
}

/// GNOME, Cinnamon and MATE keep the same keys under different schemas.
fn gsettings_family(
    run: Run,
    schema: &str,
    dark_uri_key: Option<&str>,
    uri_key: &str,
    fit_key: &str,
    colour_key: &str,
) -> Option<Wallpaper> {
    let get = |key: &str| run("gsettings", &["get", schema, key]);
    let uri = get(uri_key)?;
    let dark_uri = dark_uri_key.and_then(get).and_then(|v| unquote(&v));
    let path = dark_uri
        .or_else(|| unquote(&uri))
        .and_then(|value| file_path(&value));
    let fit = get(fit_key)
        .and_then(|v| unquote(&v))
        .map_or(Fit::Zoom, |name| fit_from_name(&name));
    let primary = get(colour_key)
        .and_then(|v| colour(&v))
        .unwrap_or([0, 0, 0]);
    Some(Wallpaper {
        path: if fit == Fit::Solid { None } else { path },
        fit,
        primary,
    })
}

/// Runs a program with a timeout. Its trimmed stdout, or `None`.
///
/// `gsettings` reads the user's dconf database from `XDG_CONFIG_HOME`. The app
/// may have that variable pointed elsewhere (its own settings folder), so the
/// child gets the desktop's `~/.config` instead.
pub fn run_command(program: &str, args: &[&str]) -> Option<String> {
    let mut command = Command::new(program);
    command.args(args);
    if let Some(home) = dirs::home_dir() {
        command.env("XDG_CONFIG_HOME", home.join(".config"));
    }
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let deadline = Instant::now() + COMMAND_TIMEOUT;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                if !status.success() {
                    return None;
                }
                let mut out = String::new();
                child.stdout.take()?.read_to_string(&mut out).ok()?;
                return Some(out.trim().to_string());
            }
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return None;
                }
                thread::sleep(Duration::from_millis(10));
            }
            Err(_) => return None,
        }
    }
}
