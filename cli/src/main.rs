//! The `whlah` command line.

mod checkers;
mod clean;
mod compare;
mod docker;
mod fetch;
mod home;
mod index;
mod local;
mod odin;
mod open;
mod problem;
mod runner;
mod saves;
mod search;
mod show;
mod stats;

use std::process::ExitCode;

use clap::{Args, Parser, Subcommand};

#[derive(Parser)]
#[command(name = "whlah", version, about = "A local LeetCode in the terminal")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

/// Filters shared by `search` and `random`.
#[derive(Args)]
struct FilterArgs {
    /// Keep problems with this tag (`dp` means dynamic-programming)
    #[arg(long)]
    tag: Option<String>,
    /// Keep problems in this category
    #[arg(long)]
    category: Option<String>,
    /// Keep problems of this difficulty: easy, medium or hard
    #[arg(long)]
    difficulty: Option<String>,
    /// Keep problems whose title, slug or number contains this text
    #[arg(long)]
    text: Option<String>,
    /// Also keep problems that cannot be judged yet (their checker is not built in)
    #[arg(long)]
    all: bool,
}

impl From<FilterArgs> for search::Filters {
    fn from(a: FilterArgs) -> Self {
        Self {
            tag: a.tag,
            category: a.category,
            difficulty: a.difficulty,
            text: a.text,
            all: a.all,
        }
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
    /// List the problems matching the filters
    Search(FilterArgs),
    /// Print one random problem among those matching the filters
    Random(FilterArgs),
    /// Open a problem sheet in $VISUAL or $EDITOR
    Show {
        /// Problem number
        n: u32,
    },
    /// Restore the latest saved answer of a problem, or create its Odin starter file, in the current folder
    Open {
        /// Problem number
        n: u32,
    },
    /// Save the answer of a problem, then remove its file from the current folder
    Close {
        /// Problem number
        n: u32,
    },
    /// Compile and run the answer of a problem in the current folder, and print the verdict
    Test {
        /// Problem number
        n: u32,
        /// Run without a container: no isolation, approximate time and memory limits
        #[arg(long)]
        local: bool,
    },
    /// Show progress by difficulty and category, or the attempt history of one problem
    Stats {
        /// Problem number: show its attempts instead of the overall progress
        n: Option<u32>,
    },
    /// Remove build files and caches (keeps data, solutions and history)
    Clean {
        /// Also remove the problem data in `data/`
        #[arg(long)]
        all: bool,
    },
    /// Delete everything in the home folder, saved code and history included
    Reset {
        /// Skip the confirmation prompt
        #[arg(long)]
        yes: bool,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let result = match cli.command {
        Command::Test { n, local } => {
            return match runner::run(n, local) {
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
        Command::Search(f) => search::search(&f.into()),
        Command::Random(f) => search::random(&f.into()),
        Command::Show { n } => show::run(n),
        Command::Open { n } => open::run(n),
        Command::Close { n } => open::close(n),
        Command::Stats { n } => stats::run(n),
        Command::Clean { all } => clean::clean(all),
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
