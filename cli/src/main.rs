//! The `whlah` command line.

mod fetch;
mod home;
mod index;

use std::process::ExitCode;

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "whlah", version, about = "A local LeetCode in the terminal")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Build the local problem data into the home folder
    Fetch {
        /// Stop after this many converted problems
        #[arg(long)]
        limit: Option<u32>,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let result = match cli.command {
        Command::Fetch { limit } => fetch::run(limit),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("whlah: {message}");
            ExitCode::FAILURE
        }
    }
}
