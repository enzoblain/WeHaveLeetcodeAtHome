//! `whlah show <n>`: opening a problem sheet in the user's editor.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::home;
use crate::index::{self, Entry};

/// Path of the sheet of one problem.
fn sheet_path(data_dir: &Path, entry: &Entry) -> PathBuf {
    data_dir
        .join("problems")
        .join(&entry.folder)
        .join("README.md")
}

/// The editor command: `$VISUAL`, else `$EDITOR`, ignoring empty values.
fn editor(visual: Option<OsString>, editor: Option<OsString>) -> Result<String, String> {
    [visual, editor]
        .into_iter()
        .flatten()
        .filter_map(|v| v.into_string().ok())
        .find(|v| !v.trim().is_empty())
        .ok_or_else(|| "no editor: set $VISUAL or $EDITOR".to_string())
}

/// Splits an editor setting such as `code --wait` into the program and its arguments.
fn split(command: &str) -> (String, Vec<String>) {
    let mut words = command.split_whitespace().map(str::to_string);
    let program = words.next().unwrap_or_default();
    (program, words.collect())
}

/// Opens the sheet of problem `n` in the editor and waits for it to close.
pub fn run(n: u32) -> Result<(), String> {
    let data_dir = home::data_dir()?;
    let index = index::load(&data_dir)?;
    let entry = index
        .problems
        .iter()
        .find(|e| e.id == n)
        .ok_or_else(|| format!("no problem {n} in the catalogue"))?;
    let path = sheet_path(&data_dir, entry);
    if !path.is_file() {
        return Err(format!(
            "no sheet at {}; run `whlah fetch` again",
            path.display()
        ));
    }
    let command = editor(std::env::var_os("VISUAL"), std::env::var_os("EDITOR"))?;
    let (program, args) = split(&command);
    let status = Command::new(&program)
        .args(args)
        .arg(&path)
        .status()
        .map_err(|e| format!("cannot start `{program}`: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("`{program}` exited with {status}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visual_wins_over_editor() {
        assert_eq!(
            editor(Some("vim".into()), Some("nano".into())).unwrap(),
            "vim"
        );
    }

    #[test]
    fn empty_visual_falls_back_to_editor() {
        assert_eq!(
            editor(Some("".into()), Some("nano".into())).unwrap(),
            "nano"
        );
    }

    #[test]
    fn no_editor_is_an_error() {
        assert!(editor(None, Some("  ".into())).is_err());
    }

    #[test]
    fn editor_arguments_are_split() {
        assert_eq!(split("code --wait"), ("code".into(), vec!["--wait".into()]));
    }

    #[test]
    fn sheet_lives_in_the_problem_folder() {
        let entry = Entry {
            id: 1,
            slug: "two-sum".into(),
            title: "Two Sum".into(),
            difficulty: "easy".into(),
            tags: vec![],
            categories: vec![],
            folder: "0001-two-sum".into(),
        };
        assert_eq!(
            sheet_path(Path::new("/h/data"), &entry),
            PathBuf::from("/h/data/problems/0001-two-sum/README.md")
        );
    }
}
