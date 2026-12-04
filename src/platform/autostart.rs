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
         Icon=tamatisi\n\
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
    sync_path(&path, enabled)
}

/// Enable or disable autostart at `path`.
///
/// A file without [`MARKER`] belongs to the user (or another program), so it is
/// never overwritten or removed. Enabling reports an error instead, which the
/// Settings screen and the tray turn back into the previous toggle state.
fn sync_path(path: &Path, enabled: bool) -> Result<(), String> {
    if enabled {
        match fs::read_to_string(path) {
            Ok(text) if !is_managed(&text) => {
                return Err(format!(
                    "refusing to overwrite an unmanaged autostart file ({})",
                    path.display()
                ));
            }
            // Rewrite our own file even when it exists so a moved binary
            // refreshes Exec.
            Ok(_) => {}
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
            Err(err) => return Err(format!("read autostart file ({}): {err}", path.display())),
        }
        let contents = entry_contents()?;
        write_atomic(path, &contents)
    } else {
        match fs::read_to_string(path) {
            Ok(text) if is_managed(&text) => match fs::remove_file(path) {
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

    /// A fresh directory under the system temp directory, never the real home.
    fn temp_dir(name: &str) -> PathBuf {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("the clock is after the epoch")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "tamatisi-autostart-{}-{unique}-{name}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("create the test directory");
        dir
    }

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
    fn entry_names_the_tamatisi_icon() {
        let contents = entry_contents().expect("the current executable has a path");
        assert!(contents.contains("\nIcon=tamatisi\n"), "{contents}");
    }

    #[test]
    fn managed_marker_is_required() {
        assert!(is_managed("[Desktop Entry]\nX-Tamatisi-Managed=true\n"));
        assert!(!is_managed("[Desktop Entry]\nName=Tamatisi\n"));
    }

    #[test]
    fn enabling_writes_a_marked_file() {
        let dir = temp_dir("create");
        let path = dir.join(FILE_NAME);

        sync_path(&path, true).expect("a missing file may be created");

        let text = fs::read_to_string(&path).expect("the file was written");
        assert!(is_managed(&text), "the new file carries the marker: {text}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn enabling_never_overwrites_an_unmanaged_file() {
        let dir = temp_dir("unmanaged");
        let path = dir.join(FILE_NAME);
        let user_owned = "[Desktop Entry]\n\
             Type=Application\n\
             Name=Tamatisi\n\
             Exec=/usr/bin/tamatisi --user-wrapper\n\
             X-GNOME-Autostart-enabled=true\n";
        fs::write(&path, user_owned).expect("write the user file");

        let err = sync_path(&path, true).expect_err("an unmanaged file is not ours to replace");

        assert!(err.contains("unmanaged"), "{err}");
        assert_eq!(
            fs::read_to_string(&path).expect("the user file is still there"),
            user_owned,
            "the user file must be byte-for-byte unchanged"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn enabling_refreshes_a_managed_file() {
        let dir = temp_dir("refresh");
        let path = dir.join(FILE_NAME);
        let old = "[Desktop Entry]\n\
             Type=Application\n\
             Name=Tamatisi\n\
             Exec=/old/tamatisi\n\
             X-Tamatisi-Managed=true\n";
        fs::write(&path, old).expect("write the old managed file");

        sync_path(&path, true).expect("a managed file may be refreshed");

        assert_eq!(
            fs::read_to_string(&path).expect("the managed file was rewritten"),
            entry_contents().expect("the current executable has a path")
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn disabling_removes_a_managed_file_only() {
        let dir = temp_dir("disable");
        let managed = dir.join("managed.desktop");
        fs::write(&managed, format!("[Desktop Entry]\n{MARKER}\n"))
            .expect("write the managed file");
        sync_path(&managed, false).expect("a managed file is removed");
        assert!(!managed.exists(), "the managed file is gone");

        let unmanaged = dir.join("user.desktop");
        let user_owned = "[Desktop Entry]\nName=Tamatisi\n";
        fs::write(&unmanaged, user_owned).expect("write the user file");
        sync_path(&unmanaged, false).expect("an unmanaged file is left alone");
        assert_eq!(
            fs::read_to_string(&unmanaged).expect("the user file is still there"),
            user_owned
        );
        let _ = fs::remove_dir_all(&dir);
    }
}
