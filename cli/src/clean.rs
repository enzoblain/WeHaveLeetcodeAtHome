//! `whlah clean` and `whlah reset`: removing what lives in the home folder.

use std::fs;
use std::io::{self, BufRead};
use std::path::{Path, PathBuf};

use crate::docker;
use crate::home;
use crate::output;

/// Folders that `clean` empties: build output and downloaded caches.
const DISPOSABLE: [&str; 2] = ["build", "cache"];

/// Folder that only `clean --data` also removes.
const DATA: &str = "data";

/// Word the user must type to confirm `reset`.
const CONFIRMATION: &str = "reset";

/// Refuses homes that are not a dedicated absolute folder, so a bad
/// `WHLAH_HOME` can never make us delete something else.
fn check_home(home: &Path, user: Option<&Path>) -> Result<(), String> {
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
    // A home that does not exist yet has nothing to delete.
    let real = match fs::canonicalize(home) {
        Ok(real) => real,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(format!("cannot resolve {}: {e}", home.display())),
    };
    if let Some(user) = user {
        // Compare real paths so `$HOME/../user` and symlinks to `$HOME` match;
        // an ancestor of `$HOME` would contain it, so it is refused too.
        let user = fs::canonicalize(user).unwrap_or_else(|_| user.to_path_buf());
        if user.starts_with(&real) {
            return Err("refusing to delete in your home folder itself".to_string());
        }
    }
    let marked = fs::symlink_metadata(real.join(home::MARKER)).is_ok_and(|m| m.is_file());
    if !marked {
        return Err(format!(
            "refusing to delete in {}: not a whlah home (no {} marker; `whlah fetch` creates it)",
            home.display(),
            home::MARKER
        ));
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
fn remove_folders(home: &Path, user: Option<&Path>, names: &[&str]) -> Result<(), String> {
    check_home(home, user)?;
    for name in names {
        remove_entry(&home.join(name))?;
    }
    Ok(())
}

/// Empties build files and caches; with `data`, also the problem data.
pub fn clean_in(home: &Path, user: Option<&Path>, data: bool) -> Result<(), String> {
    let mut names = DISPOSABLE.to_vec();
    if data {
        names.push(DATA);
    }
    remove_folders(home, user, &names)
}

/// Deletes everything inside `home`, saved code, history and stats included.
pub fn reset_in(home: &Path, user: Option<&Path>) -> Result<(), String> {
    check_home(home, user)?;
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

/// The user's own home folder, which must never be deleted.
fn user_home() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

/// `whlah clean [--data]`.
pub fn clean(data: bool) -> Result<(), String> {
    let home = home::home()?;
    clean_in(&home, user_home().as_deref(), data)?;
    output::print(&format!("cleaned {}\n", home.display()))?;
    clean_images()
}

/// Lists and removes the Docker images whlah built, old versions included. Without a
/// reachable Docker there is nothing to remove: that is a note, not a failure.
fn clean_images() -> Result<(), String> {
    let images = match docker::whlah_images() {
        Ok(images) => images,
        Err(e) => return output::print(&format!("no Docker images removed ({e})\n")),
    };
    if images.is_empty() {
        return output::print("no whlah Docker image to remove\n");
    }
    for image in &images {
        output::print(&format!("removing image {image}\n"))?;
    }
    let removed = docker::remove_images(&images)?;
    output::print(&format!("removed {removed} Docker image(s)\n"))
}

/// True when the line typed by the user is the confirmation word.
fn confirmed(input: &mut impl BufRead) -> bool {
    let mut line = String::new();
    input.read_line(&mut line).is_ok() && line.trim() == CONFIRMATION
}

/// `whlah reset [-y]`: asks the user to type `reset` unless `yes` is set.
pub fn reset(yes: bool) -> Result<(), String> {
    let home: PathBuf = home::home()?;
    if !yes {
        check_home(&home, user_home().as_deref())?;
        output::print(&format!(
            "This deletes everything in {}, including your solutions, history and stats.\nType `{CONFIRMATION}` to continue: ",
            home.display()
        ))?;
        if !confirmed(&mut io::stdin().lock()) {
            return Err("reset cancelled: nothing was deleted".to_string());
        }
    }
    reset_in(&home, user_home().as_deref())?;
    output::print(&format!("reset {}\n", home.display()))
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
        fs::write(home.join(home::MARKER), "whlah home\n").unwrap();
        home
    }

    fn exists(home: &Path, name: &str) -> bool {
        home.join(name).exists()
    }

    #[test]
    fn clean_keeps_data_solutions_and_history() {
        let home = fake_home("clean");
        clean_in(&home, None, false).unwrap();
        assert!(!exists(&home, "build") && !exists(&home, "cache"));
        for kept in ["data", "solutions", "history", "stats.json"] {
            assert!(exists(&home, kept), "{kept} was removed");
        }
        fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn clean_data_keeps_solutions_and_history() {
        let home = fake_home("data");
        clean_in(&home, None, true).unwrap();
        assert!(!exists(&home, "data") && !exists(&home, "build") && !exists(&home, "cache"));
        for kept in ["solutions", "history", "stats.json"] {
            assert!(exists(&home, kept), "{kept} was removed");
        }
        fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn clean_on_a_missing_home_is_fine() {
        let home = std::env::temp_dir().join(format!("whlah-clean-{}-none", std::process::id()));
        assert!(clean_in(&home, None, true).is_ok());
    }

    #[test]
    fn reset_empties_the_home_but_keeps_the_folder() {
        let home = fake_home("reset");
        reset_in(&home, None).unwrap();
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
            assert!(check_home(Path::new(bad), None).is_err(), "{bad} accepted");
            assert!(reset_in(Path::new(bad), None).is_err());
            assert!(clean_in(Path::new(bad), None, true).is_err());
        }
    }

    /// Runs every deleting command on `home` and checks all refuse.
    fn assert_all_refuse(home: &Path, user: &Path) {
        assert!(clean_in(home, Some(user), false).is_err());
        assert!(clean_in(home, Some(user), true).is_err());
        assert!(reset_in(home, Some(user)).is_err());
    }

    #[test]
    fn a_folder_without_the_marker_is_refused() {
        let home = fake_home("nomarker");
        fs::remove_file(home.join(home::MARKER)).unwrap();
        assert_all_refuse(&home, Path::new("/nonexistent-user"));
        for kept in ["build", "cache", "data", "solutions", "history"] {
            assert!(exists(&home, kept), "{kept} was removed");
        }
        fs::remove_dir_all(&home).unwrap();
    }

    /// A fake user home (marked, so only the user-home check can refuse it).
    fn fake_user(tag: &str) -> PathBuf {
        let base = std::env::temp_dir().join(format!("whlah-user-{}-{tag}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let user = base.join("alice");
        fs::create_dir_all(user.join("build")).unwrap();
        fs::write(user.join(home::MARKER), "whlah home\n").unwrap();
        user
    }

    #[test]
    fn the_user_home_and_its_ancestors_are_refused() {
        let user = fake_user("direct");
        assert_all_refuse(&user, &user);
        assert_all_refuse(&user.join("..").join("alice"), &user);
        assert_all_refuse(user.parent().unwrap(), &user);
        assert!(user.join("build").exists());
        fs::remove_dir_all(user.parent().unwrap()).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_symlink_to_the_user_home_is_refused() {
        let user = fake_user("link");
        let link = user.parent().unwrap().join("link");
        std::os::unix::fs::symlink(&user, &link).unwrap();
        assert_all_refuse(&link, &user);
        assert!(user.join("build").exists());
        fs::remove_dir_all(user.parent().unwrap()).unwrap();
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
        clean_in(&home, None, false).unwrap();
        reset_in(&home, None).unwrap();
        assert!(outside.join("keep").exists());
        fs::remove_dir_all(&home).unwrap();
        fs::remove_dir_all(&outside).unwrap();
    }
}
