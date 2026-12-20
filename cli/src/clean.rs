//! `whlah clean` and `whlah reset`: removing what lives in the home folder.

use std::fs;
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};

use crate::home;

/// Folders that `clean` empties: build output and downloaded caches.
const DISPOSABLE: [&str; 2] = ["build", "cache"];

/// Folder that only `clean --all` also removes.
const DATA: &str = "data";

/// Word the user must type to confirm `reset`.
const CONFIRMATION: &str = "reset";

/// Refuses homes that are not a dedicated absolute folder, so a bad
/// `WHLAH_HOME` can never make us delete something else.
fn check_home(home: &Path) -> Result<(), String> {
    let normal = home
        .components()
        .filter(|c| matches!(c, std::path::Component::Normal(_)))
        .count();
    if !home.is_absolute() || normal < 2 || home.parent().is_none() {
        return Err(format!(
            "refusing to delete in {}: not a dedicated folder",
            home.display()
        ));
    }
    if let Some(user) = std::env::var_os("HOME") {
        if home == Path::new(&user) {
            return Err("refusing to delete in your home folder itself".to_string());
        }
    }
    Ok(())
}

/// Removes one entry; a symbolic link is unlinked, never followed.
fn remove_entry(path: &Path) -> Result<(), String> {
    let meta = match fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(format!("cannot read {}: {e}", path.display())),
    };
    let result = if meta.is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    };
    result.map_err(|e| format!("cannot remove {}: {e}", path.display()))
}

/// Removes the given folders of `home`, which is never removed itself.
fn remove_folders(home: &Path, names: &[&str]) -> Result<(), String> {
    check_home(home)?;
    for name in names {
        remove_entry(&home.join(name))?;
    }
    Ok(())
}

/// Empties build files and caches; with `all`, also the problem data.
pub fn clean_in(home: &Path, all: bool) -> Result<(), String> {
    let mut names = DISPOSABLE.to_vec();
    if all {
        names.push(DATA);
    }
    remove_folders(home, &names)
}

/// Deletes everything inside `home`, saved code, history and stats included.
pub fn reset_in(home: &Path) -> Result<(), String> {
    check_home(home)?;
    let entries = match fs::read_dir(home) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(format!("cannot read {}: {e}", home.display())),
    };
    for entry in entries {
        let entry = entry.map_err(|e| format!("cannot read {}: {e}", home.display()))?;
        remove_entry(&entry.path())?;
    }
    Ok(())
}

/// `whlah clean [--all]`.
pub fn clean(all: bool) -> Result<(), String> {
    let home = home::home()?;
    clean_in(&home, all)?;
    println!("cleaned {}", home.display());
    Ok(())
}

/// True when the line typed by the user is the confirmation word.
fn confirmed(input: &mut impl BufRead) -> bool {
    let mut line = String::new();
    input.read_line(&mut line).is_ok() && line.trim() == CONFIRMATION
}

/// `whlah reset [--yes]`: asks the user to type `reset` unless `yes` is set.
pub fn reset(yes: bool) -> Result<(), String> {
    let home: PathBuf = home::home()?;
    if !yes {
        check_home(&home)?;
        print!(
            "This deletes everything in {}, including your solutions, history and stats.\nType `{CONFIRMATION}` to continue: ",
            home.display()
        );
        io::stdout().flush().ok();
        if !confirmed(&mut io::stdin().lock()) {
            return Err("reset cancelled: nothing was deleted".to_string());
        }
    }
    reset_in(&home)?;
    println!("reset {}", home.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fake home with one file in each known folder.
    fn fake_home(tag: &str) -> PathBuf {
        let home = std::env::temp_dir().join(format!("whlah-clean-{}-{tag}", std::process::id()));
        let _ = fs::remove_dir_all(&home);
        for dir in ["build", "cache", "data", "solutions", "history"] {
            fs::create_dir_all(home.join(dir)).unwrap();
            fs::write(home.join(dir).join("f"), "x").unwrap();
        }
        fs::write(home.join("stats.json"), "{}").unwrap();
        home
    }

    fn exists(home: &Path, name: &str) -> bool {
        home.join(name).exists()
    }

    #[test]
    fn clean_keeps_data_solutions_and_history() {
        let home = fake_home("clean");
        clean_in(&home, false).unwrap();
        assert!(!exists(&home, "build") && !exists(&home, "cache"));
        for kept in ["data", "solutions", "history", "stats.json"] {
            assert!(exists(&home, kept), "{kept} was removed");
        }
        fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn clean_all_keeps_solutions_and_history() {
        let home = fake_home("all");
        clean_in(&home, true).unwrap();
        assert!(!exists(&home, "data") && !exists(&home, "build") && !exists(&home, "cache"));
        for kept in ["solutions", "history", "stats.json"] {
            assert!(exists(&home, kept), "{kept} was removed");
        }
        fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn clean_on_a_missing_home_is_fine() {
        let home = std::env::temp_dir().join(format!("whlah-clean-{}-none", std::process::id()));
        assert!(clean_in(&home, true).is_ok());
    }

    #[test]
    fn reset_empties_the_home_but_keeps_the_folder() {
        let home = fake_home("reset");
        reset_in(&home).unwrap();
        assert!(home.is_dir());
        assert_eq!(fs::read_dir(&home).unwrap().count(), 0);
        fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn confirmation_needs_the_word_reset() {
        assert!(confirmed(&mut "reset\n".as_bytes()));
        assert!(!confirmed(&mut "yes\n".as_bytes()));
        assert!(!confirmed(&mut "".as_bytes()));
    }

    #[test]
    fn dangerous_homes_are_refused() {
        for bad in ["/", "/tmp", "relative/dir", ""] {
            assert!(check_home(Path::new(bad)).is_err(), "{bad} accepted");
            assert!(reset_in(Path::new(bad)).is_err());
            assert!(clean_in(Path::new(bad), true).is_err());
        }
    }

    #[cfg(unix)]
    #[test]
    fn symlinks_are_unlinked_not_followed() {
        let home = fake_home("link");
        let outside = std::env::temp_dir().join(format!("whlah-outside-{}", std::process::id()));
        fs::create_dir_all(&outside).unwrap();
        fs::write(outside.join("keep"), "x").unwrap();
        fs::remove_dir_all(home.join("cache")).unwrap();
        std::os::unix::fs::symlink(&outside, home.join("cache")).unwrap();
        clean_in(&home, false).unwrap();
        reset_in(&home).unwrap();
        assert!(outside.join("keep").exists());
        fs::remove_dir_all(&home).unwrap();
        fs::remove_dir_all(&outside).unwrap();
    }
}
