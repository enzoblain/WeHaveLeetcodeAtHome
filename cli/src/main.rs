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
mod interrupt;
mod language;
mod local;
mod ocaml;
mod odin;
mod open;
mod output;
mod problem;
mod python;
mod runner;
mod rust;
mod saves;
mod search;
mod show;
mod stats;
mod style;
#[cfg(test)]
mod wrong_answers;

use std::process::ExitCode;

use clap::{Args, CommandFactory, Parser, Subcommand, ValueEnum};
use clap_complete::Shell;

use index::ProblemRef;

#[derive(Parser)]
#[command(
    name = "whlah",
    version,
    about = "A local LeetCode in the terminal",
    after_help = "Exit codes:\n  0  success, or the answer is Accepted\n  1  any other verdict\n  2  usage or system error\n  129, 130, 143  interrupted by SIGHUP, SIGINT or SIGTERM\n\nExamples:\n  whlah fetch\n  whlah list two sum\n  whlah open two-sum --py\n  whlah test 1 --py\n  whlah completions zsh > ~/.zfunc/_whlah"
)]
struct Cli {
    /// When to color verdicts and errors (`NO_COLOR` is respected in auto mode)
    #[arg(
        long,
        global = true,
        value_enum,
        default_value = "auto",
        value_name = "WHEN"
    )]
    color: style::ColorChoice,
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
    #[command(after_help = "Examples:\n  whlah fetch\n  whlah fetch --limit 50")]
    Fetch {
        /// Stop after this many converted problems
        #[arg(long)]
        limit: Option<u32>,
    },
    /// List the problems matching the filters and the words of QUERY (title, slug or number)
    #[command(after_help = "Examples:\n  whlah list two sum\n  whlah ls -d medium -t dp -n 10")]
    #[command(visible_alias = "ls")]
    List {
        /// Words to look for in the title, slug or number
        query: Vec<String>,
        #[command(flatten)]
        filters: FilterArgs,
        /// Show at most this many problems
        #[arg(short = 'n', long)]
        limit: Option<usize>,
        /// Print the problems as one JSON object, for editors
        #[arg(long)]
        json: bool,
    },
    /// Pick one random problem among those matching the filters
    #[command(
        after_help = "Examples:\n  whlah random -d easy\n  whlah random -t graph --open --py"
    )]
    Random {
        #[command(flatten)]
        filters: FilterArgs,
        /// Open the picked problem at once, like `whlah open`
        #[arg(long)]
        open: bool,
        /// Print the problem as one JSON object, for editors
        #[arg(long, conflicts_with = "open")]
        json: bool,
        #[command(flatten)]
        language: LanguageArgs,
    },
    /// Print a problem statement, through $PAGER on a terminal
    #[command(after_help = "Examples:\n  whlah show 1\n  whlah show two-sum --edit")]
    Show {
        /// Problem number or slug
        problem: ProblemRef,
        /// Open the statement in $VISUAL or $EDITOR instead
        #[arg(short, long)]
        edit: bool,
        /// Print the metadata and the statement as one JSON object, for editors
        #[arg(long, conflicts_with = "edit")]
        json: bool,
    },
    /// Restore the latest saved answer of a problem, or create its starter file, in the current folder
    #[command(after_help = "Examples:\n  whlah open 1 --py\n  whlah open two-sum --lang rust")]
    Open {
        /// Problem number or slug
        problem: ProblemRef,
        #[command(flatten)]
        language: LanguageArgs,
    },
    /// Save the answer of a problem and keep its file in the current folder
    #[command(after_help = "Examples:\n  whlah save 1\n  whlah save two-sum --py")]
    Save {
        /// Problem number or slug
        problem: ProblemRef,
        #[command(flatten)]
        language: LanguageArgs,
    },
    /// Save the answer of a problem, then remove its file from the current folder
    #[command(after_help = "Examples:\n  whlah close 1\n  whlah close two-sum --cpp")]
    Close {
        /// Problem number or slug
        problem: ProblemRef,
        #[command(flatten)]
        language: LanguageArgs,
    },
    /// Compile and run the answer of a problem in the current folder, and print the verdict
    #[command(after_help = "Examples:\n  whlah test 1\n  whlah test two-sum --py --local")]
    Test {
        /// Problem number or slug
        problem: ProblemRef,
        /// Run without a container: no isolation, approximate time and memory limits
        #[arg(long)]
        local: bool,
        /// Run only the official examples of the statement, and record nothing
        #[arg(long)]
        examples: bool,
        /// Print the verdict as one JSON object, for editors
        #[arg(long)]
        json: bool,
        #[command(flatten)]
        language: LanguageArgs,
    },
    /// Show the overall progress by difficulty and category
    #[command(after_help = "Examples:\n  whlah stats\n  whlah stats --json")]
    Stats {
        /// Print the progress as one JSON object, for editors
        #[arg(long)]
        json: bool,
    },
    /// Show the attempts of one problem
    #[command(after_help = "Examples:\n  whlah history 1\n  whlah log two-sum")]
    #[command(visible_alias = "log")]
    History {
        /// Problem number or slug
        problem: ProblemRef,
        /// Print the attempts as one JSON object, for editors
        #[arg(long)]
        json: bool,
    },
    /// Remove build files and caches (keeps data, solutions and history)
    #[command(after_help = "Examples:\n  whlah clean\n  whlah clean --data")]
    Clean {
        /// Also remove the problem data in `data/`
        #[arg(long)]
        data: bool,
    },
    /// Print a shell completion script (bash, zsh or fish) on stdout
    #[command(
        after_help = "Examples:\n  whlah completions zsh > ~/.zfunc/_whlah\n  whlah completions bash > /etc/bash_completion.d/whlah\n  whlah completions fish > ~/.config/fish/completions/whlah.fish"
    )]
    Completions {
        /// The shell to generate the script for
        #[arg(value_enum)]
        shell: CompletionShell,
    },
    /// Delete everything in the home folder, saved code and history included
    #[command(after_help = "Examples:\n  whlah reset\n  whlah reset -y")]
    Reset {
        /// Skip the confirmation prompt
        #[arg(short = 'y', long)]
        yes: bool,
    },
}

/// The shells whose completion scripts `whlah completions` can print.
#[derive(Clone, Copy, ValueEnum)]
#[value(rename_all = "lower")]
enum CompletionShell {
    Bash,
    Zsh,
    Fish,
}

impl From<CompletionShell> for Shell {
    fn from(s: CompletionShell) -> Self {
        match s {
            CompletionShell::Bash => Shell::Bash,
            CompletionShell::Zsh => Shell::Zsh,
            CompletionShell::Fish => Shell::Fish,
        }
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    style::init(cli.color);
    interrupt::install();
    let result = match cli.command {
        Command::Test {
            problem,
            local,
            examples,
            json,
            language,
        } => {
            return match index::resolve(&problem)
                .and_then(|n| runner::run(n, local, language.chosen(), examples, json))
            {
                Ok(0) => ExitCode::SUCCESS,
                // A verdict other than Accepted is not an error of whlah, but scripts can tell.
                // 3: the verdict was printed but could not be recorded.
                Ok(code) => ExitCode::from(code),
                Err(message) => {
                    eprintln!("{}", style::error_line(&message));
                    ExitCode::from(2)
                }
            };
        }
        Command::Fetch { limit } => fetch::run(limit),
        Command::List {
            query,
            filters,
            limit,
            json,
        } => {
            let mut filters: search::Filters = filters.into();
            if !query.is_empty() {
                filters.text = Some(query.join(" "));
            }
            search::list(&filters, limit, json)
        }
        Command::Random {
            filters,
            open,
            json,
            language,
        } => search::random(&filters.into(), json).and_then(|n| {
            if open {
                open::run(n, language.chosen())
            } else {
                Ok(())
            }
        }),
        Command::Show {
            problem,
            edit,
            json,
        } => index::resolve(&problem).and_then(|n| show::run(n, edit, json)),
        Command::Open { problem, language } => {
            index::resolve(&problem).and_then(|n| open::run(n, language.chosen()))
        }
        Command::Close { problem, language } => {
            index::resolve(&problem).and_then(|n| open::close(n, language.chosen()))
        }
        Command::Save { problem, language } => {
            index::resolve(&problem).and_then(|n| open::save(n, language.chosen()))
        }
        Command::Stats { json } => stats::run(None, json),
        Command::History { problem, json } => {
            index::resolve(&problem).and_then(|n| stats::run(Some(n), json))
        }
        Command::Clean { data } => clean::clean(data),
        Command::Reset { yes } => clean::reset(yes),
        Command::Completions { shell } => {
            let mut script = Vec::new();
            clap_complete::generate(
                Shell::from(shell),
                &mut Cli::command(),
                "whlah",
                &mut script,
            );
            output::print(&String::from_utf8_lossy(&script))
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{}", style::error_line(&message));
            ExitCode::from(2)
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
        let Command::Show { problem, edit, .. } = cli.command else {
            panic!("not a show");
        };
        assert_eq!(problem, ProblemRef::Slug("two-sum".into()));
        assert!(edit);
        assert!(parse(&["test", "two sum!"]).is_err());
    }

    #[test]
    fn completions_list_every_command_and_every_help_has_examples() {
        let mut script = Vec::new();
        clap_complete::generate(Shell::Zsh, &mut Cli::command(), "whlah", &mut script);
        let script = String::from_utf8(script).unwrap();
        let root = Cli::command();
        for sub in root.get_subcommands().filter(|c| c.get_name() != "help") {
            assert!(script.contains(sub.get_name()), "{}", sub.get_name());
            let help = sub.clone().render_long_help().to_string();
            assert!(help.contains("Examples:"), "{}", sub.get_name());
            assert!(help
                .trim_end()
                .lines()
                .last()
                .unwrap()
                .starts_with("  whlah"));
        }
        assert!(root
            .clone()
            .render_long_help()
            .to_string()
            .contains("Exit codes:"));
        assert!(parse(&["completions", "zsh"]).is_ok());
        assert!(parse(&["completions", "powershell"]).is_err());
    }

    #[test]
    fn color_flag_is_global() {
        assert!(parse(&["--color", "never", "stats"]).is_ok());
        assert!(parse(&["stats", "--color", "always"]).is_ok());
        assert!(parse(&["stats", "--color", "rainbow"]).is_err());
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
            ..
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

    #[test]
    fn json_is_a_flag_of_the_commands_an_editor_calls() {
        for args in [
            &["list", "--json"][..],
            &["random", "--json"],
            &["show", "1", "--json"],
            &["test", "1", "--json", "--examples"],
            &["history", "1", "--json"],
            &["stats", "--json"],
        ] {
            assert!(parse(args).is_ok(), "{args:?}");
        }
        // Printing JSON and opening files or an editor are not meant to mix.
        assert!(parse(&["random", "--json", "--open"]).is_err());
        assert!(parse(&["show", "1", "--json", "--edit"]).is_err());
        assert!(parse(&["open", "1", "--json"]).is_err());
    }
}
