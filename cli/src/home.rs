//! The `~/.whlah` home folder and the paths inside it.

use std::env;
use std::path::PathBuf;

/// Name of the variable that moves the home folder.
pub const HOME_VAR: &str = "WHLAH_HOME";

/// Home folder of whlah: `$WHLAH_HOME` when set and not empty, else `~/.whlah`.
pub fn home() -> Result<PathBuf, String> {
    resolve(env::var_os(HOME_VAR), env::var_os("HOME"))
}

fn resolve(
    whlah_home: Option<std::ffi::OsString>,
    user_home: Option<std::ffi::OsString>,
) -> Result<PathBuf, String> {
    if let Some(path) = whlah_home.filter(|p| !p.is_empty()) {
        return Ok(PathBuf::from(path));
    }
    match user_home.filter(|p| !p.is_empty()) {
        Some(user) => Ok(PathBuf::from(user).join(".whlah")),
        None => Err(format!("cannot find the home folder: set {HOME_VAR}")),
    }
}

/// Marker file that `fetch` writes in the home folder; `clean` and `reset`
/// delete nothing in a folder that lacks it.
pub const MARKER: &str = ".whlah-home";

/// Creates the home folder if needed and writes the marker in it.
///
/// Refuses a folder that is not empty and has no marker: it may be someone
/// else's, and the marker is what lets `clean` and `reset` delete in it.
pub fn mark(home: &std::path::Path) -> Result<(), String> {
    if !home.join(MARKER).exists() {
        let occupied = match std::fs::read_dir(home) {
            Ok(mut entries) => entries.next().is_some(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => false,
            Err(e) => return Err(format!("cannot read {}: {e}", home.display())),
        };
        if occupied {
            return Err(format!(
                "{} is not empty and is not a whlah home; set {HOME_VAR} to an empty or new folder",
                home.display()
            ));
        }
    }
    std::fs::create_dir_all(home)
        .and_then(|()| std::fs::write(home.join(MARKER), "whlah home\n"))
        .map_err(|e| format!("cannot write the marker in {}: {e}", home.display()))
}

/// Folder holding the built problems and `index.json`.
pub fn data_dir() -> Result<PathBuf, String> {
    Ok(home()?.join("data"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whlah_home_overrides_the_default() {
        let path = resolve(Some("/tmp/x".into()), Some("/home/u".into())).unwrap();
        assert_eq!(path, PathBuf::from("/tmp/x"));
    }

    #[test]
    fn default_is_dot_whlah_in_the_user_home() {
        let path = resolve(None, Some("/home/u".into())).unwrap();
        assert_eq!(path, PathBuf::from("/home/u/.whlah"));
    }

    #[test]
    fn empty_whlah_home_is_ignored() {
        let path = resolve(Some("".into()), Some("/home/u".into())).unwrap();
        assert_eq!(path, PathBuf::from("/home/u/.whlah"));
    }

    #[test]
    fn no_home_at_all_is_an_error() {
        assert!(resolve(None, None).is_err());
    }

    fn scratch(tag: &str) -> PathBuf {
        let dir = env::temp_dir().join(format!("whlah-home-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn marks_a_missing_or_empty_folder() {
        let missing = scratch("missing");
        mark(&missing).unwrap();
        assert!(missing.join(MARKER).is_file());
        let empty = scratch("empty");
        std::fs::create_dir_all(&empty).unwrap();
        mark(&empty).unwrap();
        assert!(empty.join(MARKER).is_file());
        std::fs::remove_dir_all(missing).unwrap();
        std::fs::remove_dir_all(empty).unwrap();
    }

    #[test]
    fn marks_again_a_marked_folder_with_content() {
        let dir = scratch("marked");
        mark(&dir).unwrap();
        std::fs::write(dir.join("stats.json"), "{}").unwrap();
        mark(&dir).unwrap();
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn refuses_a_non_empty_unmarked_folder_and_writes_nothing() {
        let dir = scratch("busy");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("mine.txt"), "x").unwrap();
        let err = mark(&dir).unwrap_err();
        assert!(err.contains(HOME_VAR), "{err}");
        assert!(!dir.join(MARKER).exists());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
