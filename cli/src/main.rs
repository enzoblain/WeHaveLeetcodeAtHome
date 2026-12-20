//! The `whlah` command line.

mod checkers;
mod clean;
mod compare;
mod cpp;
mod docker;
mod fetch;
mod haskell;
mod home;
mod index;
mod language;
mod local;
mod ocaml;
mod odin;
mod open;
mod problem;
mod python;
mod runner;
mod rust;
mod saves;
mod search;
mod show;
mod stats;

use std::process::ExitCode;

use clap::{Args, Parser, Subcommand, ValueEnum};

use index::ProblemRef;

#[derive(Parser)]
#[command(name = "whlah", version, about = "A local LeetCode in the terminal")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

/// The difficulties of the catalogue.
#[derive(Clone, Copy, ValueEnum)]
#[value(rename_all = "lower")]
enum Difficulty {
    Easy,
    Medium,
    Hard,
}

impl Difficulty {
    fn name(self) -> &'static str {
        match self {
            Self::Easy => "easy",
            Self::Medium => "medium",
            Self::Hard => "hard",
        }
    }
}

/// Filters shared by `list` and `random`.
#[derive(Args)]
struct FilterArgs {
    /// Keep problems of this difficulty
    #[arg(short, long, value_enum, ignore_case = true)]
    difficulty: Option<Difficulty>,
    /// Keep problems with this tag (`dp` means dynamic-programming)
    #[arg(short, long)]
    tag: Option<String>,
    /// Keep problems in this category
    #[arg(short, long)]
    category: Option<String>,
    /// Also keep problems that cannot be judged yet (their checker is not built in)
    #[arg(short, long)]
    all: bool,
}

impl From<FilterArgs> for search::Filters {
    fn from(a: FilterArgs) -> Self {
        Self {
            tag: a.tag,
            category: a.category,
            difficulty: a.difficulty.map(|d| d.name().to_string()),
            text: None,
            all: a.all,
        }
    }
}

/// The language flags shared by `open`, `test`, `save` and `close`; at most one may be given.
#[derive(Args)]
#[group(multiple = false)]
#[command(next_help_heading = "Language")]
struct LanguageArgs {
    /// Use this language (same as its own flag, e.g. `--lang py` is `--py`)
    #[arg(
        short,
        long,
        value_name = "LANG",
        value_parser = clap::builder::PossibleValuesParser::new(LANG_NAMES)
    )]
    lang: Option<String>,
    /// Use Odin
    #[arg(long)]
    odin: bool,
    /// Use Rust
    #[arg(long)]
    rust: bool,
    /// Use Python
    #[arg(long, visible_alias = "python")]
    py: bool,
    /// Use C++
    #[arg(long)]
    cpp: bool,
    /// Use Haskell
    #[arg(long, visible_alias = "haskell")]
    hs: bool,
    /// Use OCaml
    #[arg(long)]
    ocaml: bool,
}

/// Names `--lang` accepts: the language ids and the short forms of their flags.
const LANG_NAMES: [&str; 8] = [
    "odin", "rust", "python", "py", "cpp", "haskell", "hs", "ocaml",
];

impl LanguageArgs {
    /// The language a flag chose, or `None` to use that of the answer in the folder.
    fn chosen(&self) -> Option<&'static language::Language> {
        if let Some(name) = &self.lang {
            let id = if name == "py" {
                "python"
            } else if name == "hs" {
                "haskell"
            } else {
                name
            };
            return language::by_id(id);
        }
        let id = [
            (self.odin, "odin"),
            (self.rust, "rust"),
            (self.py, "python"),
            (self.cpp, "cpp"),
            (self.hs, "haskell"),
            (self.ocaml, "ocaml"),
        ]
        .into_iter()
        .find_map(|(set, id)| set.then_some(id))?;
        language::by_id(id)
    }
}

#[derive(Subcommand)]
enum Command {
    /// Build the local problem data into the home folder
    Fetch {
        /// Stop after this many converted problems
        #[arg(long)]
        limit: Option<u32>,
    },
    /// List the problems matching the filters and the words of QUERY (title, slug or number)
    #[command(visible_alias = "ls")]
    List {
        /// Words to look for in the title, slug or number
        query: Vec<String>,
        #[command(flatten)]
        filters: FilterArgs,
        /// Show at most this many problems
        #[arg(short = 'n', long)]
        limit: Option<usize>,
    },
    /// Pick one random problem among those matching the filters
    Random {
        #[command(flatten)]
        filters: FilterArgs,
        /// Open the picked problem at once, like `whlah open`
        #[arg(long)]
        open: bool,
        #[command(flatten)]
        language: LanguageArgs,
    },
    /// Print a problem statement, through $PAGER on a terminal
    Show {
        /// Problem number or slug
        problem: ProblemRef,
        /// Open the statement in $VISUAL or $EDITOR instead
        #[arg(short, long)]
        edit: bool,
    },
    /// Restore the latest saved answer of a problem, or create its starter file, in the current folder
    Open {
        /// Problem number or slug
        problem: ProblemRef,
        #[command(flatten)]
        language: LanguageArgs,
    },
    /// Save the answer of a problem and keep its file in the current folder
    Save {
        /// Problem number or slug
        problem: ProblemRef,
        #[command(flatten)]
        language: LanguageArgs,
    },
    /// Save the answer of a problem, then remove its file from the current folder
    Close {
        /// Problem number or slug
        problem: ProblemRef,
        #[command(flatten)]
        language: LanguageArgs,
    },
    /// Compile and run the answer of a problem in the current folder, and print the verdict
    Test {
        /// Problem number or slug
        problem: ProblemRef,
        /// Run without a container: no isolation, approximate time and memory limits
        #[arg(long)]
        local: bool,
        #[command(flatten)]
        language: LanguageArgs,
    },
    /// Show the overall progress by difficulty and category
    Stats,
    /// Show the attempts of one problem
    #[command(visible_alias = "log")]
    History {
        /// Problem number or slug
        problem: ProblemRef,
    },
    /// Remove build files and caches (keeps data, solutions and history)
    Clean {
        /// Also remove the problem data in `data/`
        #[arg(long)]
        data: bool,
    },
    /// Delete everything in the home folder, saved code and history included
    Reset {
        /// Skip the confirmation prompt
        #[arg(short = 'y', long)]
        yes: bool,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let result = match cli.command {
        Command::Test {
            problem,
            local,
            language,
        } => {
            return match index::resolve(&problem)
                .and_then(|n| runner::run(n, local, language.chosen()))
            {
                Ok(true) => ExitCode::SUCCESS,
                // A verdict other than Accepted is not an error of whlah, but scripts can tell.
                Ok(false) => ExitCode::FAILURE,
                Err(message) => {
                    eprintln!("whlah: {message}");
                    ExitCode::from(2)
                }
            };
        }
        Command::Fetch { limit } => fetch::run(limit),
        Command::List {
            query,
            filters,
            limit,
        } => {
            let mut filters: search::Filters = filters.into();
            if !query.is_empty() {
                filters.text = Some(query.join(" "));
            }
            search::list(&filters, limit)
        }
        Command::Random {
            filters,
            open,
            language,
        } => search::random(&filters.into()).and_then(|n| {
            if open {
                open::run(n, language.chosen())
            } else {
                Ok(())
            }
        }),
        Command::Show { problem, edit } => {
            index::resolve(&problem).and_then(|n| show::run(n, edit))
        }
        Command::Open { problem, language } => {
            index::resolve(&problem).and_then(|n| open::run(n, language.chosen()))
        }
        Command::Close { problem, language } => {
            index::resolve(&problem).and_then(|n| open::close(n, language.chosen()))
        }
        Command::Save { problem, language } => {
            index::resolve(&problem).and_then(|n| open::save(n, language.chosen()))
        }
        Command::Stats => stats::run(None),
        Command::History { problem } => index::resolve(&problem).and_then(|n| stats::run(Some(n))),
        Command::Clean { data } => clean::clean(data),
        Command::Reset { yes } => clean::reset(yes),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("whlah: {message}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<Cli, clap::Error> {
        Cli::try_parse_from(std::iter::once("whlah").chain(args.iter().copied()))
    }

    #[test]
    fn list_takes_a_positional_query_and_ls_is_its_alias() {
        for name in ["list", "ls"] {
            let cli = parse(&[name, "two", "sum"]).unwrap();
            let Command::List { query, .. } = cli.command else {
                panic!("not a list");
            };
            assert_eq!(query, ["two", "sum"]);
        }
    }

    #[test]
    fn list_short_flags() {
        let cli = parse(&[
            "ls", "-d", "hard", "-t", "dp", "-c", "graph", "-a", "-n", "5",
        ])
        .unwrap();
        let Command::List { filters, limit, .. } = cli.command else {
            panic!("not a list");
        };
        assert_eq!(filters.difficulty.map(Difficulty::name), Some("hard"));
        assert_eq!(filters.tag.as_deref(), Some("dp"));
        assert_eq!(filters.category.as_deref(), Some("graph"));
        assert!(filters.all);
        assert_eq!(limit, Some(5));
    }

    #[test]
    fn an_unknown_difficulty_lists_the_valid_values() {
        let err = parse(&["list", "-d", "extreme"]).err().unwrap().to_string();
        assert!(err.contains("easy") && err.contains("medium") && err.contains("hard"));
    }

    #[test]
    fn commands_take_a_number_or_a_slug() {
        for args in [["show", "1"], ["show", "two-sum"], ["open", "two-sum"]] {
            assert!(parse(&args).is_ok());
        }
        let cli = parse(&["show", "-e", "two-sum"]).unwrap();
        let Command::Show { problem, edit } = cli.command else {
            panic!("not a show");
        };
        assert_eq!(problem, ProblemRef::Slug("two-sum".into()));
        assert!(edit);
        assert!(parse(&["test", "two sum!"]).is_err());
    }

    #[test]
    fn search_is_gone() {
        assert!(parse(&["search"]).is_err());
    }

    #[test]
    fn random_opens_with_a_language_flag() {
        let cli = parse(&["random", "-d", "easy", "--open", "--py"]).unwrap();
        let Command::Random {
            filters,
            open,
            language,
        } = cli.command
        else {
            panic!("not a random");
        };
        assert_eq!(filters.difficulty.map(Difficulty::name), Some("easy"));
        assert!(open);
        assert_eq!(language.chosen().map(|l| l.id), Some("python"));
    }

    #[test]
    fn lang_equals_its_flag_and_two_languages_are_refused() {
        let chosen = |args: &[&str]| {
            let Command::Test { language, .. } = parse(args).unwrap().command else {
                panic!("not a test");
            };
            language.chosen().map(|l| l.id)
        };
        assert_eq!(
            chosen(&["test", "1", "--lang", "py"]),
            chosen(&["test", "1", "--py"])
        );
        assert_eq!(chosen(&["test", "1", "-l", "hs"]), Some("haskell"));
        assert_eq!(chosen(&["test", "1", "--lang", "rust"]), Some("rust"));
        assert!(parse(&["test", "1", "--lang", "cobol"]).is_err());
        assert!(parse(&["test", "1", "--py", "--rust"]).is_err());
        assert!(parse(&["test", "1", "--lang", "py", "--rust"]).is_err());
        assert!(parse(&["save", "1", "-l", "py", "-l", "rust"]).is_err());
    }

    #[test]
    fn history_replaces_stats_with_a_problem() {
        assert!(parse(&["stats", "1"]).is_err());
        assert!(parse(&["stats"]).is_ok());
        for name in ["history", "log"] {
            assert!(parse(&[name, "1"]).is_ok());
        }
        assert!(parse(&["history"]).is_err());
    }

    #[test]
    fn clean_data_replaces_clean_all() {
        assert!(parse(&["clean", "--all"]).is_err());
        assert!(matches!(
            parse(&["clean", "--data"]).unwrap().command,
            Command::Clean { data: true }
        ));
        assert!(matches!(
            parse(&["reset", "-y"]).unwrap().command,
            Command::Reset { yes: true }
        ));
    }
}
