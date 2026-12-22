//! The solution languages: everything `open`, `test`, `close` and the saves need to know
//! about one language, in one [`Language`] description.
//!
//! A language without an [`Adapter`] is known by its flag and file extension but cannot be
//! used yet: every command naming it fails with "<Name> is not available yet".

use std::fs;
use std::path::Path;

use crate::cpp;
use crate::haskell;
use crate::ocaml;
use crate::odin;
use crate::problem::{Limits, Problem};
use crate::python;
use crate::rust;

/// The harness files of a problem, as `(file name, text)`.
pub type HarnessFiles = Vec<(&'static str, String)>;

/// What it takes to write, compile and run answers in one language.
pub struct Adapter {
    /// The starter file of a problem: the signature to fill in, without a `main`.
    pub starter: fn(&Problem) -> Result<String, String>,
    /// The harness files written next to the answer in `<build>/src`, as `(name, text)`.
    pub harness: fn(&Problem) -> Result<HarnessFiles, String>,
    /// The Dockerfile of the language's image, built without a build context.
    pub dockerfile: &'static str,
    /// The command that builds `src` into the program `out` (`<out>/harness`); `container`
    /// is set when it runs in the language's image rather than on this machine.
    pub compile: fn(src: &Path, out: &Path, container: bool) -> Vec<String>,
    /// The command that runs the compiled program in `out` on the tests file `tests`.
    pub run: fn(out: &Path, tests: &Path) -> Vec<String>,
    /// A command that succeeds when the local toolchain is installed (for `--local`).
    pub check: &'static [&'static str],
    /// What to install for `--local`, as said in its error.
    pub toolchain: &'static str,
}

/// One solution language.
pub struct Language {
    /// Name shown to the user (`Odin`).
    pub name: &'static str,
    /// Short name: folder of its saves, `language` of its runs, name of its Docker image.
    pub id: &'static str,
    /// Command-line flags choosing it, without the dashes; the first is the main one.
    pub flags: &'static [&'static str],
    /// Extension of its answer files, without the dot.
    pub extension: &'static str,
    /// `None` until the language is written.
    pub adapter: Option<Adapter>,
    /// Factor applied to a problem's time limit, which is calibrated on Python reference
    /// solutions run outside Docker: room for the harness and the container where a
    /// language needs it (see `docs/architecture.md`).
    pub time_margin: f64,
}

impl Language {
    /// The problem's `limits` with this language's time margin applied.
    pub fn limits(&self, limits: Limits) -> Limits {
        Limits {
            time_ms: (limits.time_ms as f64 * self.time_margin).ceil() as u64,
            memory_mb: limits.memory_mb,
        }
    }

    /// The adapter, or the error every command gives for a language not written yet.
    pub fn adapter(&self) -> Result<&Adapter, String> {
        self.adapter
            .as_ref()
            .ok_or_else(|| format!("{} is not available yet", self.name))
    }

    /// Name of the answer file of a problem: its folder name with the extension
    /// (`0001-two-sum.odin`).
    pub fn file_name(&self, folder: &str) -> String {
        format!("{folder}.{}", self.extension)
    }

    /// The main flag with its dashes (`--odin`).
    pub fn flag(&self) -> String {
        format!("--{}", self.flags[0])
    }
}

fn odin_harness(problem: &Problem) -> Result<HarnessFiles, String> {
    Ok(vec![
        ("runtime.odin", odin::RUNTIME.to_string()),
        ("main.odin", odin::harness(problem)?),
    ])
}

fn odin_compile(src: &Path, out: &Path, container: bool) -> Vec<String> {
    let mut cmd = vec![
        "odin".to_string(),
        "build".to_string(),
        src.display().to_string(),
        format!("-out:{}", out.join("harness").display()),
    ];
    if container {
        cmd.push(odin::container_target().to_string());
    }
    cmd
}

fn python_harness(problem: &Problem) -> Result<HarnessFiles, String> {
    let mut files: HarnessFiles = python::SITE_FILES
        .iter()
        .map(|(name, text)| (*name, text.to_string()))
        .collect();
    files.push((python::HARNESS_FILE, python::harness(problem)?));
    Ok(files)
}

fn rust_harness(problem: &Problem) -> Result<HarnessFiles, String> {
    Ok(vec![
        (rust::RUNTIME_FILE, rust::RUNTIME.to_string()),
        (rust::MAIN_FILE, rust::harness(problem)?),
    ])
}

fn cpp_harness(problem: &Problem) -> Result<HarnessFiles, String> {
    Ok(vec![
        (cpp::RUNTIME_FILE, cpp::RUNTIME.to_string()),
        (cpp::MAIN_FILE, cpp::harness(problem)?),
    ])
}

fn haskell_harness(problem: &Problem) -> Result<HarnessFiles, String> {
    let mut files: HarnessFiles = haskell::STATIC_FILES
        .iter()
        .map(|(name, text)| (*name, text.to_string()))
        .collect();
    files.push((haskell::MAIN_FILE, haskell::harness(problem)?));
    Ok(files)
}

fn ocaml_harness(problem: &Problem) -> Result<HarnessFiles, String> {
    let mut files: HarnessFiles = ocaml::STATIC_FILES
        .iter()
        .map(|(name, text)| (*name, text.to_string()))
        .collect();
    files.push((ocaml::MAIN_FILE, ocaml::harness(problem)?));
    Ok(files)
}

fn compiled_program(out: &Path, tests: &Path) -> Vec<String> {
    vec![
        out.join("harness").display().to_string(),
        tests.display().to_string(),
    ]
}

/// A language without an adapter, for the tests of that case: every real one is written.
#[cfg(test)]
pub static UNWRITTEN: Language = Language {
    name: "Cobol",
    id: "cobol",
    flags: &["cobol"],
    extension: "cob",
    time_margin: 1.0,
    adapter: None,
};

/// Every language, Odin first: it is the default when nothing else decides.
pub static LANGUAGES: [Language; 6] = [
    Language {
        name: "Odin",
        id: "odin",
        flags: &["odin"],
        extension: "odin",
        time_margin: 1.0,
        adapter: Some(Adapter {
            starter: odin::starter,
            harness: odin_harness,
            dockerfile: include_str!("../../adapters/odin/Dockerfile"),
            compile: odin_compile,
            run: compiled_program,
            check: &["odin", "version"],
            toolchain: "the Odin compiler",
        }),
    },
    Language {
        name: "Rust",
        id: "rust",
        flags: &["rust"],
        extension: "rs",
        time_margin: 1.0,
        adapter: Some(Adapter {
            starter: rust::starter,
            harness: rust_harness,
            dockerfile: include_str!("../../adapters/rust/Dockerfile"),
            compile: rust::compile,
            run: compiled_program,
            check: &["rustc", "--version"],
            toolchain: "Rust (`rustc`)",
        }),
    },
    Language {
        name: "Python",
        id: "python",
        flags: &["py", "python"],
        extension: "py",
        time_margin: 1.5,
        adapter: Some(Adapter {
            starter: python::starter,
            harness: python_harness,
            dockerfile: include_str!("../../adapters/python/Dockerfile"),
            compile: python::compile,
            run: python::run,
            check: &["python3", "--version"],
            toolchain: "Python 3 (`python3`)",
        }),
    },
    Language {
        name: "C++",
        id: "cpp",
        flags: &["cpp"],
        extension: "cpp",
        time_margin: 1.0,
        adapter: Some(Adapter {
            starter: cpp::starter,
            harness: cpp_harness,
            dockerfile: include_str!("../../adapters/cpp/Dockerfile"),
            compile: cpp::compile,
            run: compiled_program,
            check: &["c++", "--version"],
            toolchain: "a C++20 compiler (`c++`)",
        }),
    },
    Language {
        name: "Haskell",
        id: "haskell",
        flags: &["hs", "haskell"],
        extension: "hs",
        time_margin: 1.5,
        adapter: Some(Adapter {
            starter: haskell::starter,
            harness: haskell_harness,
            dockerfile: include_str!("../../adapters/haskell/Dockerfile"),
            compile: haskell::compile,
            run: compiled_program,
            check: &["ghc", "--version"],
            toolchain: "GHC 9.4 or later (`ghc`)",
        }),
    },
    Language {
        name: "OCaml",
        id: "ocaml",
        flags: &["ocaml"],
        extension: "ml",
        time_margin: 1.0,
        adapter: Some(Adapter {
            starter: ocaml::starter,
            harness: ocaml_harness,
            dockerfile: include_str!("../../adapters/ocaml/Dockerfile"),
            compile: ocaml::compile,
            run: compiled_program,
            check: &["ocamlopt", "-version"],
            toolchain: "OCaml 5.2 or later (`ocamlopt`)",
        }),
    },
];

/// The default language: Odin.
pub fn default() -> &'static Language {
    &LANGUAGES[0]
}

/// The language with this short name (`odin`).
pub fn by_id(id: &str) -> Option<&'static Language> {
    LANGUAGES.iter().find(|l| l.id == id)
}

/// The language of an answer file, from its extension.
pub fn of_file(path: &Path) -> Option<&'static Language> {
    let extension = path.extension()?.to_str()?;
    LANGUAGES.iter().find(|l| l.extension == extension)
}

/// The languages of the answers to the problem in `folder` found in `dir`.
pub fn answers_in(dir: &Path, folder: &str) -> Vec<&'static Language> {
    LANGUAGES
        .iter()
        .filter(|l| dir.join(l.file_name(folder)).is_file())
        .collect()
}

/// The language of the answer to problem `n` (folder `folder`) in `dir`: `chosen` when a
/// flag gave one, else the only answer found there, else `fallback()`.
///
/// Errors when no flag was given and `dir` holds answers in several languages, naming
/// their flags.
pub fn resolve(
    chosen: Option<&'static Language>,
    dir: &Path,
    folder: &str,
    n: u32,
    fallback: impl FnOnce() -> &'static Language,
) -> Result<&'static Language, String> {
    if let Some(language) = chosen {
        return Ok(language);
    }
    match answers_in(dir, folder).as_slice() {
        [] => Ok(fallback()),
        [one] => Ok(one),
        several => {
            let names: Vec<String> = several
                .iter()
                .map(|l| format!("{} ({})", l.file_name(folder), l.flag()))
                .collect();
            let flags: Vec<String> = several.iter().map(|l| l.flag()).collect();
            Err(format!(
                "this folder holds several answers to problem {n}: {}; choose one with {}",
                names.join(", "),
                flags.join(" or ")
            ))
        }
    }
}

/// The language of the most recent save of `folder` under `home`, if any.
pub fn latest_saved(home: &Path, folder: &str) -> Option<&'static Language> {
    LANGUAGES
        .iter()
        .filter_map(|l| {
            let saved = home.join("solutions").join(l.id).join(l.file_name(folder));
            let modified = fs::metadata(saved).and_then(|m| m.modified()).ok()?;
            Some((modified, l))
        })
        .max_by_key(|(modified, _)| *modified)
        .map(|(_, l)| l)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("whlah-lang-{}-{tag}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn flags_ids_and_extensions_are_unique() {
        let mut seen = std::collections::BTreeSet::new();
        for l in &LANGUAGES {
            assert!(seen.insert(format!("id:{}", l.id)));
            assert!(seen.insert(format!("ext:{}", l.extension)));
            for f in l.flags {
                assert!(seen.insert(format!("flag:{f}")));
            }
        }
    }

    #[test]
    fn a_language_not_written_yet_says_so() {
        assert_eq!(
            UNWRITTEN.adapter().err().as_deref(),
            Some("Cobol is not available yet")
        );
        assert!(default().adapter().is_ok());
        assert!(LANGUAGES.iter().all(|l| l.adapter().is_ok()));
    }

    #[test]
    fn the_answer_in_the_folder_decides_without_a_flag() {
        let dir = temp("resolve");
        let odin = default();
        let rust = by_id("rust").unwrap();
        assert_eq!(
            resolve(None, &dir, "0001-two-sum", 1, || rust).unwrap().id,
            "rust"
        );
        fs::write(dir.join("0001-two-sum.odin"), "").unwrap();
        assert_eq!(
            resolve(None, &dir, "0001-two-sum", 1, || rust).unwrap().id,
            "odin"
        );
        fs::write(dir.join("0001-two-sum.rs"), "").unwrap();
        let err = resolve(None, &dir, "0001-two-sum", 1, default)
            .err()
            .unwrap();
        assert!(err.contains("--odin") && err.contains("--rust"), "{err}");
        assert_eq!(
            resolve(Some(odin), &dir, "0001-two-sum", 1, default)
                .unwrap()
                .id,
            "odin"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_odin_commands_are_those_of_before() {
        let adapter = default().adapter().unwrap();
        let src = Path::new("/work/src");
        let out = Path::new("/work/out");
        let compile = (adapter.compile)(src, out, false);
        assert_eq!(
            compile,
            ["odin", "build", "/work/src", "-out:/work/out/harness"]
        );
        assert_eq!((adapter.compile)(src, out, true).len(), 5);
        assert_eq!(
            (adapter.run)(out, Path::new("/work/tests.json")),
            ["/work/out/harness", "/work/tests.json"]
        );
    }
}
