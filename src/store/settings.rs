//! `settings.json`: its path, load and atomic save.

use std::fs;
use std::path::{Path, PathBuf};

use crate::domain::settings::{Position, Settings};

use super::fsutil;

pub fn path() -> Result<PathBuf, String> {
    let base = dirs::config_dir().ok_or_else(|| "config directory unavailable".to_string())?;
    Ok(base.join("tamatisi").join("settings.json"))
}

fn read(path: &Path) -> Result<Settings, String> {
    match fs::read_to_string(path) {
        Ok(text) => {
            let mut settings =
                serde_json::from_str::<Settings>(text.trim_start_matches('\u{feff}'))
                    .map_err(|err| format!("parse {}: {err}", path.display()))?;
            settings.sanitize();
            Ok(settings)
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(Settings::default()),
        Err(err) => Err(format!("read {}: {err}", path.display())),
    }
}

pub fn load() -> Settings {
    let path = match path() {
        Ok(path) => path,
        Err(err) => {
            eprintln!("cannot locate settings file: {err}");
            return Settings::default();
        }
    };

    match read(&path) {
        Ok(settings) => settings,
        Err(err) => {
            eprintln!("cannot read settings: {err}");
            Settings::default()
        }
    }
}

/// Loads the file for a read-modify-write update. Unlike `load`, a corrupt
/// file is an error so a save cannot replace recoverable data with defaults.
pub fn load_for_update() -> Result<Settings, String> {
    read(&path()?)
}

pub fn save(settings: &Settings) -> Result<(), String> {
    let path = path()?;

    let mut sanitized = settings.clone();
    sanitized.sanitize();

    let text = serde_json::to_string_pretty(&sanitized)
        .map_err(|err| format!("serialize settings: {err}"))?;
    fsutil::write_atomic(&path, text.as_bytes())
}

pub fn save_position(position: Position) -> Result<(), String> {
    let mut settings = load_for_update()?;
    settings.pos = Some(position);
    save(&settings)
}

pub fn ensure_file() -> Result<PathBuf, String> {
    let path = path()?;
    if !path.exists() {
        save(&Settings::default())?;
    }
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::settings::Mode;

    /// Today's default file, copied from the README settings example.
    const OLD_DEFAULT_FILE: &str = r#"{
  "focus_min": 25,
  "break_min": 5,
  "idle_reset_min": 15,
  "sound": true,
  "volume": 0.6,
  "autostart": false,
  "hide_in_fullscreen": false,
  "pos": null
}"#;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("tamatisi-test-{}-{name}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn old_file_without_new_fields_loads_defaults_and_is_not_rewritten() {
        let dir = temp_dir("old-file");
        let path = dir.join("settings.json");
        fs::write(&path, OLD_DEFAULT_FILE).unwrap();

        let settings = read(&path).unwrap();
        assert_eq!(settings.mode, Mode::Window);
        assert_eq!(settings.window_pos, None);
        assert_eq!(settings.daily_goal, 4);
        assert!(!settings.reduce_motion);
        assert_eq!(settings.focus_min, 25);
        assert_eq!(settings.pos, None);

        assert_eq!(fs::read_to_string(&path).unwrap(), OLD_DEFAULT_FILE);

        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn read_rejects_corrupt_json_and_defaults_a_missing_file() {
        let dir = temp_dir("read");

        let missing = dir.join("missing.json");
        assert_eq!(read(&missing).unwrap().focus_min, 25);

        let corrupt = dir.join("corrupt.json");
        fs::write(&corrupt, "not json").unwrap();
        assert!(read(&corrupt).is_err());

        fs::remove_dir_all(&dir).unwrap();
    }
}
