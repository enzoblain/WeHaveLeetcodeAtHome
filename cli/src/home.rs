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
pub fn mark(home: &std::path::Path) -> Result<(), String> {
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
}
