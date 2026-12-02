//! Files the app writes under the user's data directory, and the one way it
//! replaces them (D6).

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

/// `$XDG_DATA_HOME/tamatisi`, usually `~/.local/share/tamatisi`.
pub fn data_dir() -> Result<PathBuf, String> {
    let base = dirs::data_dir().ok_or_else(|| "data directory unavailable".to_string())?;
    Ok(base.join("tamatisi"))
}

/// Replaces `path` with `bytes` in one step: the bytes go to `path.tmp`, are
/// flushed to disk, then renamed over `path`. A crash leaves the old file or
/// the new one, never a mix. The temporary file is removed on failure.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let parent = path
        .parent()
        .ok_or_else(|| format!("{} has no parent directory", path.display()))?;
    fs::create_dir_all(parent).map_err(|err| format!("create {}: {err}", parent.display()))?;

    let temp = temp_path(path);
    let result = write_then_rename(&temp, path, bytes);
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

fn write_then_rename(temp: &Path, path: &Path, bytes: &[u8]) -> Result<(), String> {
    let mut file =
        fs::File::create(temp).map_err(|err| format!("create {}: {err}", temp.display()))?;
    file.write_all(bytes)
        .map_err(|err| format!("write {}: {err}", temp.display()))?;
    file.sync_all()
        .map_err(|err| format!("sync {}: {err}", temp.display()))?;
    drop(file);
    fs::rename(temp, path).map_err(|err| format!("replace {}: {err}", path.display()))
}

/// `settings.json` becomes `settings.json.tmp`. The suffix is appended, not
/// substituted, so any file name works.
fn temp_path(path: &Path) -> PathBuf {
    let mut name = path
        .file_name()
        .map(|name| name.to_os_string())
        .unwrap_or_default();
    name.push(".tmp");
    path.with_file_name(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("tamatisi-test-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn write_atomic_creates_parents_replaces_content_and_leaves_no_temp_file() {
        let dir = temp_dir("write-atomic");
        let path = dir.join("nested").join("data.json");

        write_atomic(&path, b"first").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"first");

        write_atomic(&path, b"second").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"second");
        assert!(!dir.join("nested").join("data.json.tmp").exists());

        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn temp_path_appends_suffix() {
        assert_eq!(
            temp_path(Path::new("/x/tasks.json")),
            PathBuf::from("/x/tasks.json.tmp")
        );
    }

    #[test]
    fn data_dir_is_named_after_the_app() {
        let dir = data_dir().unwrap();
        assert!(dir.ends_with("tamatisi"));
    }
}
