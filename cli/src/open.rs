//! `whlah open <n>` and `whlah close <n>`: the answer file of a problem in the current
//! folder, in the language chosen by a flag or found there.

use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use crate::home;
use crate::index;
use crate::language::{self, Language};
#[cfg(test)]
use crate::odin;
use crate::output;
use crate::problem;
use crate::saves;

/// What `open` did with the answer file.
#[derive(Debug, PartialEq)]
pub enum Opened {
    /// The starter file was written at this path.
    Created(PathBuf),
    /// The latest saved version was written at this path.
    Restored(PathBuf),
    /// A file already existed at this path and was left unchanged.
    Kept(PathBuf),
    /// A file already existed at this path, differs from the saved version and was left unchanged.
    KeptDiffering(PathBuf),
}

/// Name of the Odin answer file of a problem (`0001-two-sum.odin`).
#[cfg(test)]
pub fn file_name(folder: &str) -> String {
    language::default().file_name(folder)
}

/// Folder name of problem `n` in the catalogue under `home`.
fn folder_of(home: &Path, n: u32) -> Result<String, String> {
    let index = index::load(&home.join("data"))?;
    index
        .problems
        .iter()
        .find(|e| e.id == n)
        .map(|e| e.folder.clone())
        .ok_or_else(|| format!("no problem {n} in the catalogue"))
}

/// Writes `text` to a new file `path`, failing with `Ok(false)` when it already exists.
fn create_new(path: &Path, text: &[u8]) -> Result<bool, String> {
    let mut file = match OpenOptions::new().write(true).create_new(true).open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == ErrorKind::AlreadyExists => return Ok(false),
        Err(e) => return Err(format!("cannot create {}: {e}", path.display())),
    };
    file.write_all(text)
        .map_err(|e| format!("cannot write {}: {e}", path.display()))?;
    Ok(true)
}

/// Puts the answer file of problem `n` into `dir`, in the language of the answer already
/// there, else of the latest save, else Odin; see [`open_with`].
#[cfg(test)]
pub fn open_in(home: &Path, dir: &Path, n: u32) -> Result<Opened, String> {
    open_with(home, dir, n, None)
}

/// Puts the answer file of problem `n` into `dir` in the `chosen` language (when `None`:
/// that of the answer already there, else of the latest save, else Odin): the latest
/// saved version under `home`, else the starter file generated from the data.
///
/// An existing file is never overwritten. Errors when the problem is unknown, the language
/// is not written yet or cannot be told, the signature cannot be translated, or the file
/// cannot be written.
pub fn open_with(
    home: &Path,
    dir: &Path,
    n: u32,
    chosen: Option<&'static Language>,
) -> Result<Opened, String> {
    let data_dir = home.join("data");
    let folder = folder_of(home, n)?;
    let language = language::resolve(chosen, dir, &folder, n, || {
        language::latest_saved(home, &folder).unwrap_or_else(language::default)
    })?;
    let adapter = language.adapter()?;
    let file = language.file_name(&folder);
    let path = dir.join(&file);
    let saved = saves::latest_path(home, language, &file);
    let saved_text = fs::read(&saved).ok();
    if let Ok(local) = fs::read(&path) {
        return Ok(match saved_text {
            Some(saved) if saved != local => Opened::KeptDiffering(path),
            _ => Opened::Kept(path),
        });
    }
    let (text, restored) = match saved_text {
        Some(text) => (text, true),
        None => {
            let problem = problem::load(&data_dir.join("problems").join(&folder))?;
            let starter = (adapter.starter)(&problem).map_err(|e| format!("problem {n}: {e}"))?;
            (starter.into_bytes(), false)
        }
    };
    if !create_new(&path, &text)? {
        return Ok(Opened::Kept(path));
    }
    Ok(if restored {
        Opened::Restored(path)
    } else {
        Opened::Created(path)
    })
}

/// Saves the answer of problem `n` found in `dir`, in the language of the answer there;
/// see [`close_with`].
#[cfg(test)]
pub fn close_in(home: &Path, dir: &Path, n: u32) -> Result<PathBuf, String> {
    close_with(home, dir, n, None)
}

/// Saves the answer of problem `n` found in `dir` in the `chosen` language (when `None`:
/// that of the answer there) as the latest version, then removes it from `dir`. Errors,
/// removing nothing, when the file is missing, the language is not written yet or cannot
/// be told, or the file cannot be saved.
pub fn close_with(
    home: &Path,
    dir: &Path,
    n: u32,
    chosen: Option<&'static Language>,
) -> Result<PathBuf, String> {
    let folder = folder_of(home, n)?;
    let language = language::resolve(chosen, dir, &folder, n, language::default)?;
    language.adapter()?;
    let file = language.file_name(&folder);
    let path = dir.join(&file);
    if !path.is_file() {
        return Err(format!("no {file} in this folder"));
    }
    saves::close_save(home, n, language, &file, &path, "closed")?;
    fs::remove_file(&path).map_err(|e| format!("cannot remove {}: {e}", path.display()))?;
    Ok(path)
}

/// Saves the answer of problem `n` found in `dir` in the `chosen` language (when `None`:
/// that of the answer there), like `close` but leaving the file in place. Errors, saving
/// nothing, when the file is missing or the language cannot be told.
pub fn save_with(
    home: &Path,
    dir: &Path,
    n: u32,
    chosen: Option<&'static Language>,
) -> Result<PathBuf, String> {
    let folder = folder_of(home, n)?;
    let language = language::resolve(chosen, dir, &folder, n, language::default)?;
    language.adapter()?;
    let file = language.file_name(&folder);
    let path = dir.join(&file);
    if !path.is_file() {
        return Err(format!("no {file} in this folder"));
    }
    saves::close_save(home, n, language, &file, &path, "saved")?;
    Ok(path)
}

/// `whlah save <n>`: saves the answer file of the current folder and keeps it.
pub fn save(n: u32, chosen: Option<&'static Language>) -> Result<(), String> {
    let cwd = std::env::current_dir().map_err(|e| format!("no current folder: {e}"))?;
    let path = save_with(&home::home()?, &cwd, n, chosen)?;
    output::print(&format!("saved {}\n", display_name(&path)))
}

/// `whlah open <n>`: restores or creates the answer file in the current folder.
pub fn run(n: u32, chosen: Option<&'static Language>) -> Result<(), String> {
    let cwd = std::env::current_dir().map_err(|e| format!("no current folder: {e}"))?;
    match open_with(&home::home()?, &cwd, n, chosen)? {
        Opened::Created(path) => output::print(&format!("created {}\n", display_name(&path))),
        Opened::Restored(path) => output::print(&format!(
            "restored {} from your last save\n",
            display_name(&path)
        )),
        Opened::Kept(path) => {
            crate::output::warn(&format!(
                "whlah: {} already exists; left unchanged",
                display_name(&path)
            ));
            Ok(())
        }
        Opened::KeptDiffering(path) => {
            crate::output::warn(&format!(
                "whlah: {} already exists and differs from your last save; left unchanged (the save is kept)",
                display_name(&path)
            ));
            Ok(())
        }
    }
}

/// `whlah close <n>`: saves the answer file of the current folder, then removes it.
pub fn close(n: u32, chosen: Option<&'static Language>) -> Result<(), String> {
    let cwd = std::env::current_dir().map_err(|e| format!("no current folder: {e}"))?;
    let path = close_with(&home::home()?, &cwd, n, chosen)?;
    output::print(&format!("saved and removed {}\n", display_name(&path)))
}

fn display_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runner::{self, Backend, Compiled, Decided, Run, Verdict};
    use std::process::Command;

    /// A fresh empty folder under the system temp folder.
    fn temp(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("whlah-open-{}-{tag}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn examples() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../schema/examples")
    }

    /// A data folder holding the hand-written schema examples and their index.
    fn example_data(tag: &str) -> PathBuf {
        let data = temp(tag).join("data");
        let mut entries = Vec::new();
        for folder in ["0001-two-sum", "0146-lru-cache", "0206-reverse-linked-list"] {
            let target = data.join("problems").join(folder);
            fs::create_dir_all(&target).unwrap();
            fs::copy(
                examples().join(folder).join("problem.json"),
                target.join("problem.json"),
            )
            .unwrap();
            fs::copy(
                examples().join(folder).join("tests.json"),
                target.join("tests.json"),
            )
            .unwrap();
            let p = problem::load(&target).unwrap();
            entries.push(format!(
                r#"{{"id":{},"slug":"{}","title":"{}","difficulty":"{}","tags":[],"categories":[],"folder":"{folder}"}}"#,
                p.id, p.slug, p.title, p.difficulty
            ));
        }
        fs::write(
            data.join("index.json"),
            format!(
                r#"{{"formatVersion":1,"problems":[{}]}}"#,
                entries.join(",")
            ),
        )
        .unwrap();
        data
    }

    /// A backend whose compiler always fails, enough to get a verdict.
    struct NoCompile;

    impl Backend for NoCompile {
        fn prepare(&self) -> Result<(), String> {
            Ok(())
        }
        fn compile(&self, _: &Path, _: std::time::Duration) -> Result<Compiled, String> {
            Ok(Compiled::Failed("nope".into()))
        }
        fn run(&self, _: &Path, _: problem::Limits, _: Decided) -> Result<Run, String> {
            Err("not reached".into())
        }
    }

    fn listing(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn open_creates_only_the_answer_file() {
        let data = example_data("only");
        let work = temp("only-work");
        let opened = open_in(data.parent().unwrap(), &work, 1).unwrap();
        assert_eq!(opened, Opened::Created(work.join("0001-two-sum.odin")));
        assert_eq!(listing(&work), vec!["0001-two-sum.odin"]);
        let text = fs::read_to_string(work.join("0001-two-sum.odin")).unwrap();
        assert!(text.contains("two_sum :: proc(nums: []int, target: int) -> []int"));
        assert!(!text.contains("main"));
    }

    #[test]
    fn open_never_overwrites() {
        let data = example_data("keep");
        let work = temp("keep-work");
        fs::write(work.join("0001-two-sum.odin"), "my code").unwrap();
        let opened = open_in(data.parent().unwrap(), &work, 1).unwrap();
        assert_eq!(opened, Opened::Kept(work.join("0001-two-sum.odin")));
        assert_eq!(
            fs::read_to_string(work.join("0001-two-sum.odin")).unwrap(),
            "my code"
        );
    }

    #[test]
    fn open_edit_test_close_open_gives_back_the_edited_code() {
        let data = example_data("cycle");
        let home = data.parent().unwrap().to_path_buf();
        let work = temp("cycle-work");
        let file = work.join("0001-two-sum.odin");
        assert!(matches!(open_in(&home, &work, 1), Ok(Opened::Created(_))));
        fs::write(&file, "edited").unwrap();
        // A test saves the latest code and adds one history copy and one runs.jsonl line.
        for expected in 1..=2 {
            let verdict = runner::test_in(&NoCompile, &home, &work, 1).unwrap();
            assert!(matches!(verdict, Verdict::CompileError { .. }));
            let history = home.join("history/1");
            assert_eq!(listing(&history).len(), expected + 1);
            let log = fs::read_to_string(history.join("runs.jsonl")).unwrap();
            assert_eq!(log.lines().count(), expected);
            assert!(log.contains("compile-error"));
        }
        assert_eq!(
            fs::read_to_string(home.join("solutions/odin/0001-two-sum.odin")).unwrap(),
            "edited"
        );
        assert_eq!(close_in(&home, &work, 1).unwrap(), file);
        assert!(listing(&work).is_empty());
        assert_eq!(open_in(&home, &work, 1), Ok(Opened::Restored(file.clone())));
        assert_eq!(fs::read_to_string(&file).unwrap(), "edited");
    }

    #[test]
    fn save_keeps_the_file_and_adds_a_dated_copy() {
        let data = example_data("save");
        let home = data.parent().unwrap().to_path_buf();
        let work = temp("save-work");
        let file = work.join("0001-two-sum.odin");
        assert!(matches!(open_in(&home, &work, 1), Ok(Opened::Created(_))));
        fs::write(&file, "draft").unwrap();
        assert_eq!(save_with(&home, &work, 1, None).unwrap(), file);
        assert_eq!(fs::read_to_string(&file).unwrap(), "draft");
        assert_eq!(
            fs::read_to_string(home.join("solutions/odin/0001-two-sum.odin")).unwrap(),
            "draft"
        );
        let history = home.join("history/1");
        let copies = listing(&history);
        assert_eq!(copies.len(), 1);
        assert!(copies[0].ends_with("-saved.odin"));
        assert_eq!(
            fs::read_to_string(history.join(&copies[0])).unwrap(),
            "draft"
        );
        fs::remove_file(&file).unwrap();
        assert!(save_with(&home, &work, 1, None).is_err());
    }

    #[test]
    fn a_repeated_close_keeps_every_version() {
        let data = example_data("history");
        let home = data.parent().unwrap().to_path_buf();
        let work = temp("history-work");
        let file = work.join("0001-two-sum.odin");
        assert!(matches!(open_in(&home, &work, 1), Ok(Opened::Created(_))));
        fs::write(&file, "first").unwrap();
        close_in(&home, &work, 1).unwrap();
        assert_eq!(open_in(&home, &work, 1), Ok(Opened::Restored(file.clone())));
        fs::write(&file, "second").unwrap();
        close_in(&home, &work, 1).unwrap();
        let history = home.join("history/1");
        let mut texts: Vec<String> = listing(&history)
            .iter()
            .map(|f| fs::read_to_string(history.join(f)).unwrap())
            .collect();
        texts.sort();
        assert_eq!(texts, vec!["first", "second"]);
        assert_eq!(open_in(&home, &work, 1), Ok(Opened::Restored(file.clone())));
        assert_eq!(fs::read_to_string(&file).unwrap(), "second");
    }

    #[test]
    fn close_backs_up_a_previous_save_that_has_no_copy() {
        let data = example_data("backup");
        let home = data.parent().unwrap().to_path_buf();
        let work = temp("backup-work");
        let saved = home.join("solutions/odin/0001-two-sum.odin");
        fs::create_dir_all(saved.parent().unwrap()).unwrap();
        fs::write(&saved, "old").unwrap();
        fs::write(work.join("0001-two-sum.odin"), "new").unwrap();
        close_in(&home, &work, 1).unwrap();
        let history = home.join("history/1");
        let mut texts: Vec<String> = listing(&history)
            .iter()
            .map(|f| fs::read_to_string(history.join(f)).unwrap())
            .collect();
        texts.sort();
        assert_eq!(texts, vec!["new", "old"]);
        assert_eq!(fs::read_to_string(&saved).unwrap(), "new");
    }

    #[test]
    fn a_differing_local_file_is_never_overwritten() {
        let data = example_data("differ");
        let home = data.parent().unwrap().to_path_buf();
        let work = temp("differ-work");
        let file = work.join("0001-two-sum.odin");
        fs::write(&file, "saved").unwrap();
        close_in(&home, &work, 1).unwrap();
        fs::write(&file, "newer local").unwrap();
        assert_eq!(
            open_in(&home, &work, 1),
            Ok(Opened::KeptDiffering(file.clone()))
        );
        assert_eq!(fs::read_to_string(&file).unwrap(), "newer local");
        fs::write(&file, "saved").unwrap();
        assert_eq!(open_in(&home, &work, 1), Ok(Opened::Kept(file)));
    }

    #[test]
    fn close_without_a_file_changes_nothing() {
        let data = example_data("close-missing");
        let home = data.parent().unwrap().to_path_buf();
        let work = temp("close-missing-work");
        assert!(close_in(&home, &work, 1).is_err());
        assert!(!home.join("solutions").exists());
    }

    #[test]
    fn a_language_not_written_yet_is_a_clear_error() {
        let data = example_data("unwritten");
        let home = data.parent().unwrap().to_path_buf();
        let work = temp("unwritten-work");
        let unwritten = Some(&language::UNWRITTEN);
        assert_eq!(
            open_with(&home, &work, 1, unwritten),
            Err("Cobol is not available yet".into())
        );
        assert!(listing(&work).is_empty());
        let err = runner::test_with(&NoCompile, &home, &work, 1, unwritten).unwrap_err();
        assert_eq!(err, "Cobol is not available yet");
        fs::write(work.join("0001-two-sum.cob"), "STOP RUN.").unwrap();
        assert_eq!(
            close_with(&home, &work, 1, unwritten),
            Err("Cobol is not available yet".into())
        );
        assert!(!home.join("solutions").exists());
    }

    #[test]
    fn the_odin_flag_behaves_as_no_flag() {
        let data = example_data("flag");
        let home = data.parent().unwrap().to_path_buf();
        let work = temp("flag-work");
        let odin = language::by_id("odin");
        let file = work.join("0001-two-sum.odin");
        assert_eq!(
            open_with(&home, &work, 1, odin),
            Ok(Opened::Created(file.clone()))
        );
        let verdict = runner::test_with(&NoCompile, &home, &work, 1, odin).unwrap();
        assert!(matches!(verdict, Verdict::CompileError { .. }));
        let log = fs::read_to_string(home.join("history/1/runs.jsonl")).unwrap();
        assert!(log.contains(r#""language":"odin""#));
        assert_eq!(close_with(&home, &work, 1, odin).unwrap(), file);
        // Without a flag nor a file, the language of the latest save is used.
        assert_eq!(open_in(&home, &work, 1), Ok(Opened::Restored(file)));
    }

    #[test]
    fn answers_in_two_languages_need_a_flag() {
        let data = example_data("two");
        let home = data.parent().unwrap().to_path_buf();
        let work = temp("two-work");
        fs::write(work.join("0001-two-sum.odin"), "odin code").unwrap();
        fs::write(work.join("0001-two-sum.py"), "python code").unwrap();
        let err = runner::test_in(&NoCompile, &home, &work, 1).unwrap_err();
        assert!(err.contains("--odin") && err.contains("--py"), "{err}");
        assert!(close_in(&home, &work, 1).unwrap_err().contains("--py"));
        assert!(open_in(&home, &work, 1).unwrap_err().contains("--odin"));
        // A flag picks one; the other file is left alone.
        close_with(&home, &work, 1, language::by_id("odin")).unwrap();
        assert_eq!(listing(&work), vec!["0001-two-sum.py"]);
    }

    #[test]
    fn unknown_problem_is_an_error() {
        let data = example_data("unknown");
        let work = temp("unknown-work");
        assert!(open_in(data.parent().unwrap(), &work, 9999).is_err());
        assert!(listing(&work).is_empty());
    }

    /// Assembles the starter file of `folder` with the harness in a fresh folder and
    /// runs `odin check` on it; returns the compiler output on failure. The folder is named
    /// after `caller` so that tests running in parallel never share it.
    fn odin_check(caller: &str, data: &Path, folder: &str, n: u32) -> Result<(), String> {
        let build = temp(&format!("{caller}-{folder}"));
        let problem = problem::load(&data.join("problems").join(folder))?;
        fs::write(build.join(file_name(folder)), odin::starter(&problem)?).unwrap();
        fs::write(build.join("runtime.odin"), odin::RUNTIME).unwrap();
        fs::write(build.join("main.odin"), odin::harness(&problem)?).unwrap();
        let out = Command::new("odin")
            .arg("check")
            .arg(&build)
            .arg("-vet")
            .output()
            .map_err(|e| format!("cannot run odin: {e}"))?;
        let _ = fs::remove_dir_all(&build);
        if out.status.success() {
            Ok(())
        } else {
            Err(format!(
                "problem {n} ({folder}):\n{}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            ))
        }
    }

    #[test]
    #[ignore = "needs the odin compiler"]
    fn examples_pass_odin_check() {
        let data = example_data("odin");
        for (folder, n) in [
            ("0001-two-sum", 1),
            ("0146-lru-cache", 146),
            ("0206-reverse-linked-list", 206),
        ] {
            odin_check("examples", &data, folder, n).unwrap();
        }
    }

    /// Picks `count` items spread evenly over `items`.
    fn spread<T: Clone>(items: &[T], count: usize) -> Vec<T> {
        if items.len() <= count {
            return items.to_vec();
        }
        (0..count)
            .map(|i| items[i * items.len() / count].clone())
            .collect()
    }

    #[test]
    #[ignore = "needs the odin compiler and the data built by `whlah fetch`"]
    fn sampled_catalogue_passes_odin_check() {
        let data = home::data_dir().unwrap();
        let index = index::load(&data).unwrap();
        let mut all = Vec::new();
        let mut lists = Vec::new();
        let mut trees = Vec::new();
        let mut designs = Vec::new();
        let mut in_place = Vec::new();
        for e in &index.problems {
            let text =
                fs::read_to_string(data.join("problems").join(&e.folder).join("problem.json"))
                    .unwrap();
            let item = (e.folder.clone(), e.id);
            if text.contains("ListNode") {
                lists.push(item.clone());
            }
            if text.contains("TreeNode") {
                trees.push(item.clone());
            }
            if text.contains(r#""mutates""#) {
                in_place.push(item.clone());
            }
            if text.contains(r#""kind": "design""#) || text.contains(r#""kind":"design""#) {
                designs.push(item.clone());
            }
            all.push(item);
        }
        let mut sample = spread(&all, 100);
        sample.extend(spread(&lists, 10));
        sample.extend(spread(&trees, 10));
        sample.extend(spread(&designs, 10));
        // Every in-place problem: few, and each mutates a different kind of parameter.
        sample.extend(in_place.iter().cloned());
        sample.sort();
        sample.dedup();
        let failures: Vec<String> = sample
            .iter()
            .filter_map(|(folder, n)| odin_check("sampled", &data, folder, *n).err())
            .collect();
        println!(
            "{} sampled problems ({} with ListNode, {} with TreeNode, {} design, {} in place in the catalogue)",
            sample.len(),
            lists.len(),
            trees.len(),
            designs.len(),
            in_place.len()
        );
        assert!(sample.len() >= 100);
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }

    /// Runs `test`, `save` and `close` on an answer that is (or links to) the saved file
    /// and checks that the content survives byte for byte and nothing is deleted.
    fn assert_self_copy_refused(tag: &str, link: fn(&Path, &Path)) {
        let data = example_data(tag);
        let home = data.parent().unwrap().to_path_buf();
        let saved_dir = home.join("solutions").join("odin");
        fs::create_dir_all(&saved_dir).unwrap();
        let saved = saved_dir.join("0001-two-sum.odin");
        let content = b"package main\n// kept\n";
        fs::write(&saved, content).unwrap();
        let work = temp(&format!("{tag}-work"));
        let odin = language::by_id("odin");
        let answer = if tag.ends_with("inside") {
            saved_dir.clone()
        } else {
            work.clone()
        };
        if !tag.ends_with("inside") {
            link(&saved, &answer.join("0001-two-sum.odin"));
        }
        let path = answer.join("0001-two-sum.odin");
        assert!(runner::test_with(&NoCompile, &home, &answer, 1, odin).is_err());
        assert!(save_with(&home, &answer, 1, odin).is_err());
        assert!(close_with(&home, &answer, 1, odin).is_err());
        assert!(path.exists());
        assert_eq!(fs::read(&saved).unwrap(), content);
        assert_eq!(fs::read(&path).unwrap(), content);
        assert!(!home.join("history").exists());
    }

    #[cfg(unix)]
    #[test]
    fn a_symlink_to_the_saved_answer_is_refused() {
        assert_self_copy_refused("self-symlink", |saved, link| {
            std::os::unix::fs::symlink(saved, link).unwrap();
        });
    }

    #[test]
    fn a_hard_link_to_the_saved_answer_is_refused() {
        assert_self_copy_refused("self-hardlink", |saved, link| {
            fs::hard_link(saved, link).unwrap();
        });
    }

    #[test]
    fn working_inside_the_saved_folder_is_refused() {
        assert_self_copy_refused("self-inside", |_, _| {});
    }
}
