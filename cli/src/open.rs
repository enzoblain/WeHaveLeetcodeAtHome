//! `whlah open <n>`: writing the Odin starter file of a problem into the current folder.

use std::fs::OpenOptions;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use crate::home;
use crate::index;
use crate::odin;
use crate::problem;

/// What `open` did with the answer file.
#[derive(Debug, PartialEq)]
pub enum Opened {
    /// The starter file was written at this path.
    Created(PathBuf),
    /// A file already existed at this path and was left unchanged.
    Kept(PathBuf),
}

/// Name of the answer file of a problem: its folder name with `.odin` (`0001-two-sum.odin`).
pub fn file_name(folder: &str) -> String {
    format!("{folder}.odin")
}

/// Writes the starter file of problem `n` from `data_dir` into `dir`, and nothing else.
///
/// An existing file is never overwritten. Errors when the problem is unknown, its
/// signature cannot be translated, or the file cannot be written.
pub fn open_in(data_dir: &Path, dir: &Path, n: u32) -> Result<Opened, String> {
    let index = index::load(data_dir)?;
    let entry = index
        .problems
        .iter()
        .find(|e| e.id == n)
        .ok_or_else(|| format!("no problem {n} in the catalogue"))?;
    let problem = problem::load(&data_dir.join("problems").join(&entry.folder))?;
    let text = odin::starter(&problem).map_err(|e| format!("problem {n}: {e}"))?;
    let path = dir.join(file_name(&entry.folder));
    let mut file = match OpenOptions::new().write(true).create_new(true).open(&path) {
        Ok(file) => file,
        Err(e) if e.kind() == ErrorKind::AlreadyExists => return Ok(Opened::Kept(path)),
        Err(e) => return Err(format!("cannot create {}: {e}", path.display())),
    };
    file.write_all(text.as_bytes())
        .map_err(|e| format!("cannot write {}: {e}", path.display()))?;
    Ok(Opened::Created(path))
}

/// Creates the starter file of problem `n` in the current folder.
pub fn run(n: u32) -> Result<(), String> {
    let cwd = std::env::current_dir().map_err(|e| format!("no current folder: {e}"))?;
    match open_in(&home::data_dir()?, &cwd, n)? {
        Opened::Created(path) => println!("created {}", display_name(&path)),
        Opened::Kept(path) => eprintln!(
            "whlah: {} already exists; left unchanged",
            display_name(&path)
        ),
    }
    Ok(())
}

fn display_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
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
        let opened = open_in(&data, &work, 1).unwrap();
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
        let opened = open_in(&data, &work, 1).unwrap();
        assert_eq!(opened, Opened::Kept(work.join("0001-two-sum.odin")));
        assert_eq!(
            fs::read_to_string(work.join("0001-two-sum.odin")).unwrap(),
            "my code"
        );
    }

    #[test]
    fn unknown_problem_is_an_error() {
        let data = example_data("unknown");
        let work = temp("unknown-work");
        assert!(open_in(&data, &work, 9999).is_err());
        assert!(listing(&work).is_empty());
    }

    /// Assembles the starter file of `folder` with the harness in a fresh folder and
    /// runs `odin check` on it; returns the compiler output on failure.
    fn odin_check(data: &Path, folder: &str, n: u32) -> Result<(), String> {
        let build = temp(&format!("check-{folder}"));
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
            odin_check(&data, folder, n).unwrap();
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
            if text.contains(r#""kind": "design""#) || text.contains(r#""kind":"design""#) {
                designs.push(item.clone());
            }
            all.push(item);
        }
        let mut sample = spread(&all, 100);
        sample.extend(spread(&lists, 10));
        sample.extend(spread(&trees, 10));
        sample.extend(spread(&designs, 10));
        sample.sort();
        sample.dedup();
        let failures: Vec<String> = sample
            .iter()
            .filter_map(|(folder, n)| odin_check(&data, folder, *n).err())
            .collect();
        println!(
            "{} sampled problems ({} with ListNode, {} with TreeNode, {} design in the catalogue)",
            sample.len(),
            lists.len(),
            trees.len(),
            designs.len()
        );
        assert!(sample.len() >= 100);
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }
}
