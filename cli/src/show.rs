//! `whlah show <problem>`: printing a problem sheet, or opening it in the user's editor.

use std::ffi::OsString;
use std::io::{self, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::{json, Value};

use crate::home;
use crate::index::{self, Entry};
use crate::problem::{self, Limits};
use crate::search;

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

/// The pager command: `$PAGER` when set and not empty, else `less -R` (which keeps colors).
fn pager(var: Option<OsString>) -> String {
    var.and_then(|v| v.into_string().ok())
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| "less -R".to_string())
}

/// Writes the sheet to `out`; a closed pipe (`whlah show 1 | head`) ends quietly.
fn write_sheet(out: &mut impl Write, text: &str) -> Result<(), String> {
    match out.write_all(text.as_bytes()).and_then(|()| out.flush()) {
        Err(e) if e.kind() != io::ErrorKind::BrokenPipe => Err(format!("cannot write: {e}")),
        _ => Ok(()),
    }
}

/// Shows the sheet through the pager; `false` when the pager cannot start, so the caller prints it.
fn page(command: &str, text: &str) -> bool {
    let (program, args) = split(command);
    let Ok(mut child) = Command::new(&program)
        .args(args)
        .stdin(Stdio::piped())
        .spawn()
    else {
        return false;
    };
    if let Some(mut stdin) = child.stdin.take() {
        // The reader may quit before the end: a broken pipe is not an error.
        let _ = stdin.write_all(text.as_bytes());
    }
    child.wait().is_ok()
}

/// Opens the sheet in the editor and waits for it to close.
fn edit(path: &Path, command: &str) -> Result<(), String> {
    let (program, args) = split(command);
    let status = Command::new(&program)
        .args(args)
        .arg(path)
        .status()
        .map_err(|e| format!("cannot start `{program}`: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("`{program}` exited with {status}"))
    }
}

/// The JSON of `whlah show --json`: the catalogue entry, the limits and the Markdown sheet.
fn sheet_json(entry: &Entry, limits: Option<Limits>, statement: &str) -> Value {
    let mut out = search::entry_json(entry);
    out["limits"] = limits.map_or(
        Value::Null,
        |l| json!({ "timeMs": l.time_ms, "memoryMb": l.memory_mb }),
    );
    out["statement"] = json!(statement);
    out
}

/// `whlah show <problem>`: prints the sheet of problem `n`, or opens it in the editor with `edit_it`.
///
/// With `json`, prints one object (metadata and statement) instead of the sheet.
pub fn run(n: u32, edit_it: bool, json: bool) -> Result<(), String> {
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
    if edit_it {
        let command = editor(std::env::var_os("VISUAL"), std::env::var_os("EDITOR"))?;
        return edit(&path, &command);
    }
    let text = std::fs::read_to_string(&path)
        .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let stdout = io::stdout();
    if json {
        let folder = data_dir.join("problems").join(&entry.folder);
        let limits = problem::load(&folder)?.limits;
        let text = sheet_json(entry, limits, &text).to_string() + "\n";
        return write_sheet(&mut stdout.lock(), &text);
    }
    if stdout.is_terminal() && page(&pager(std::env::var_os("PAGER")), &text) {
        return Ok(());
    }
    write_sheet(&mut stdout.lock(), &text)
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
    fn pager_defaults_to_less() {
        assert_eq!(pager(None), "less -R");
        assert_eq!(pager(Some("".into())), "less -R");
        assert_eq!(pager(Some("bat -p".into())), "bat -p");
    }

    #[test]
    fn the_sheet_is_written_unchanged() {
        let mut out = Vec::new();
        write_sheet(&mut out, "# Two Sum\n\nBody\n").unwrap();
        assert_eq!(out, b"# Two Sum\n\nBody\n");
    }

    #[test]
    fn a_closed_pipe_is_not_an_error() {
        struct Closed;
        impl Write for Closed {
            fn write(&mut self, _: &[u8]) -> io::Result<usize> {
                Err(io::ErrorKind::BrokenPipe.into())
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        assert!(write_sheet(&mut Closed, "text").is_ok());
    }

    #[test]
    fn a_missing_pager_falls_back_to_printing() {
        assert!(!page("whlah-no-such-pager", "text"));
    }

    #[test]
    fn the_editor_receives_the_sheet_path() {
        let dir = std::env::temp_dir().join(format!("whlah-show-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let sheet = dir.join("README.md");
        std::fs::write(&sheet, "text").unwrap();
        let log = dir.join("log");
        let script = dir.join("editor.sh");
        std::fs::write(
            &script,
            "#!/bin/sh\necho \"$1\" > \"$(dirname \"$1\")/log\"\n",
        )
        .unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        edit(&sheet, script.to_str().unwrap()).unwrap();
        let logged = std::fs::read_to_string(&log).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(logged.trim(), sheet.to_str().unwrap());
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

    #[test]
    fn the_json_sheet_has_the_metadata_the_limits_and_the_statement() {
        let entry = Entry {
            id: 1,
            slug: "two-sum".into(),
            title: "Two Sum".into(),
            difficulty: "easy".into(),
            tags: vec!["Array".into()],
            categories: vec!["hashing".into()],
            folder: "0001-two-sum".into(),
        };
        let limits = Some(Limits {
            time_ms: 1000,
            memory_mb: 256,
        });
        let v = sheet_json(&entry, limits, "# 1. Two Sum\n");
        assert_eq!(v["title"], "Two Sum");
        assert_eq!(v["difficulty"], "easy");
        assert_eq!(v["limits"], json!({"timeMs": 1000, "memoryMb": 256}));
        assert_eq!(v["statement"], "# 1. Two Sum\n");
        assert!(sheet_json(&entry, None, "")["limits"].is_null());
    }
}
