//! glisr: a gear closet and packing lists in the terminal, as lighterpack. It shows the items of
//! a list by category with the weight totals, on the shared screen frame of tuilibr.

mod model;
mod paths;
mod store;
mod totals;

use anyhow::Context;
use clap::{Parser, Subcommand};
use tracing_subscriber::EnvFilter;
use tuilibr::log_file::{CappedLog, DEFAULT_CAP};

use crate::paths::Paths;

#[derive(Debug, Parser)]
#[command(name = "glisr", version, about)]
struct Cli {
    /// Without a command, glisr starts the TUI.
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Show the paths that glisr uses.
    Paths,
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let paths = Paths::from_env()?;
    init_logging(&paths)?;
    tracing::info!(version = env!("CARGO_PKG_VERSION"), "glisr starts");
    let Some(command) = &cli.command else {
        anyhow::bail!("the TUI comes with milestone 4; run `glisr paths`");
    };
    run(command, &paths);
    Ok(())
}

/// Logs go to a file in the state directory, because the TUI owns the terminal. `GLISR_LOG`
/// sets the filter, for example `GLISR_LOG=debug` or `GLISR_LOG=glisr::store=trace`.
fn init_logging(paths: &Paths) -> anyhow::Result<()> {
    let log_file = CappedLog::open(paths.log_file(), DEFAULT_CAP)
        .with_context(|| format!("open {}", paths.log_file().display()))?;
    let filter = EnvFilter::try_from_env("GLISR_LOG").unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::sync::Arc::new(log_file))
        .with_ansi(false)
        .init();
    Ok(())
}

/// Milestone 3 adds the commands that can fail, and the result type with them.
fn run(command: &Command, paths: &Paths) {
    match command {
        Command::Paths => paths.print(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cli(arguments: &[&str]) -> Result<Cli, clap::Error> {
        Cli::try_parse_from(std::iter::once("glisr").chain(arguments.iter().copied()))
    }

    #[test]
    fn the_commands_parse() {
        assert!(matches!(
            cli(&["paths"]).unwrap().command,
            Some(Command::Paths)
        ));
        assert!(cli(&[]).unwrap().command.is_none());
    }

    #[test]
    fn an_unknown_command_is_an_error() {
        cli(&["weigh"]).unwrap_err();
    }

    #[test]
    fn paths_runs_without_files() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::below(dir.path());
        run(&Command::Paths, &paths);
    }
}
