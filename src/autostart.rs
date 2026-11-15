use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

const FILE_NAME: &str = "tamatisi.desktop";
const TEMP_NAME: &str = "tamatisi.desktop.tmp";
const MARKER: &str = "X-Tamatisi-Managed=true";

fn desktop_path() -> Result<PathBuf, String> {
    let base = dirs::config_dir().ok_or_else(|| "config directory unavailable".to_string())?;
    Ok(base.join("autostart").join(FILE_NAME))
}

/// Quote a path for the `Exec=` key of a desktop entry.
///
/// The XDG desktop entry spec treats the value as a command line, so paths with
/// spaces or other reserved characters must be double quoted, and `"`, `` ` ``,
/// `$` and `\` must be backslash escaped inside the quotes. A literal `%` is
/// written as `%%` so it is not mistaken for a field code.
fn quote_exec(path: &str) -> String {
    let mut quoted = String::with_capacity(path.len() + 2);
    quoted.push('"');
    for ch in path.chars() {
        match ch {
            '"' | '`' | '$' | '\\' => {
                quoted.push('\\');
                quoted.push(ch);
            }
            '%' => quoted.push_str("%%"),
            _ => quoted.push(ch),
        }
    }
    quoted.push('"');
    quoted
}

fn entry_contents() -> Result<String, String> {
    let exe = std::env::current_exe().map_err(|err| format!("locate current executable: {err}"))?;
    let exe = exe
        .to_str()
        .ok_or_else(|| "current executable path is not valid UTF-8".to_string())?;

    Ok(format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=Tamatisi\n\
         Exec={}\n\
         Terminal=false\n\
         X-Tamatisi-Managed=true\n\
         X-GNOME-Autostart-enabled=true\n",
        quote_exec(exe)
    ))
}

fn write_atomic(path: &Path, contents: &str) -> Result<(), String> {
    let dir = path
        .parent()
        .ok_or_else(|| format!("autostart path has no parent: {}", path.display()))?;
    fs::create_dir_all(dir)
        .map_err(|err| format!("create autostart directory ({}): {err}", dir.display()))?;

    let temp = dir.join(TEMP_NAME);
    let write = || -> std::io::Result<()> {
        let mut file: File = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&temp)?;
        file.set_permissions(fs::Permissions::from_mode(0o644))?;
        file.write_all(contents.as_bytes())?;
        file.flush()?;
        file.sync_all()
    };

    if let Err(err) = write() {
        let _ = fs::remove_file(&temp);
        return Err(format!(
            "write autostart temporary file ({}): {err}",
            temp.display()
        ));
    }

    if let Err(err) = fs::rename(&temp, path) {
        let _ = fs::remove_file(&temp);
        return Err(format!(
            "replace autostart file ({}): {err}",
            path.display()
        ));
    }

    Ok(())
}

pub fn sync(enabled: bool) -> Result<(), String> {
    let path = desktop_path()?;

    if enabled {
        let contents = entry_contents()?;
        // Rewrite even when the file exists so a moved binary refreshes Exec.
        write_atomic(&path, &contents)
    } else {
        match fs::read_to_string(&path) {
            Ok(text) if is_managed(&text) => match fs::remove_file(&path) {
                Ok(()) => Ok(()),
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
                Err(err) => Err(format!("remove autostart file ({}): {err}", path.display())),
            },
            Ok(_) => Ok(()),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(err) => Err(format!("read autostart file ({}): {err}", path.display())),
        }
    }
}

pub fn is_enabled() -> bool {
    let Ok(path) = desktop_path() else {
        return false;
    };
    fs::read_to_string(path)
        .map(|text| is_managed(&text))
        .unwrap_or(false)
}

fn is_managed(text: &str) -> bool {
    text.contains(MARKER)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quote_exec_escapes_reserved_characters() {
        assert_eq!(quote_exec("/usr/bin/tamatisi"), "\"/usr/bin/tamatisi\"");
        assert_eq!(quote_exec("/tmp/a b/app"), "\"/tmp/a b/app\"");
        assert_eq!(
            quote_exec("/tmp/we\"ird`$\\x%/app"),
            "\"/tmp/we\\\"ird\\`\\$\\\\x%%/app\""
        );
    }

    #[test]
    fn managed_marker_is_required() {
        assert!(is_managed("[Desktop Entry]\nX-Tamatisi-Managed=true\n"));
        assert!(!is_managed("[Desktop Entry]\nName=Tamatisi\n"));
    }
}
