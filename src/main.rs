//! glisr: a gear closet and packing lists in the terminal, as lighterpack. It shows the items of
//! a list by category with the weight totals, on the shared screen frame of tuilibr.

mod chart;
mod config;
mod import;
mod model;
mod paths;
mod store;
mod totals;
mod tui;

use std::path::PathBuf;

use anyhow::Context;
use clap::{Parser, Subcommand};
use tracing_subscriber::EnvFilter;
use tuilibr::log_file::{CappedLog, DEFAULT_CAP};

use crate::config::Config;
use crate::paths::Paths;
use crate::store::Store;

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
    /// Import a lighterpack CSV file as a new list.
    Import {
        file: PathBuf,
        /// The name of the list. The default is the file name without its extension.
        #[arg(long)]
        name: Option<String>,
    },
    /// Export a list as a lighterpack CSV, or all lists into a directory.
    Export {
        /// The name or the id of the list.
        #[arg(required_unless_present = "all", conflicts_with = "all")]
        list: Option<String>,
        /// The file for the CSV. The default is stdout.
        #[arg(long, conflicts_with = "all")]
        out: Option<PathBuf>,
        /// Write one CSV file per list into this directory.
        #[arg(long, value_name = "DIR")]
        all: Option<PathBuf>,
    },
    /// Show the lists with their rows and weights.
    List,
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let paths = Paths::from_env()?;
    init_logging(&paths)?;
    tracing::info!(version = env!("CARGO_PKG_VERSION"), "glisr starts");
    let Some(command) = &cli.command else {
        return start_tui(&paths);
    };
    run(command, &paths)
}

/// Opens the store, loads the library and reads the config before the terminal changes, so an
/// error shows on a normal screen.
fn start_tui(paths: &Paths) -> anyhow::Result<()> {
    let config = Config::load(paths)?;
    let store = open_store(paths)?;
    let library = store.load()?;
    tui::run(&config, library, store, paths)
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

/// Runs one command without the TUI. The commands write their report to stdout.
fn run(command: &Command, paths: &Paths) -> anyhow::Result<()> {
    let mut out = std::io::stdout().lock();
    match command {
        Command::Paths => {
            paths.print();
            Ok(())
        }
        Command::Import { file, name } => {
            import::import(&open_store(paths)?, file, name.as_deref(), &mut out)
        }
        Command::Export {
            list,
            out: file,
            all,
        } => import::export(
            &open_store(paths)?,
            list.as_deref(),
            file.as_deref(),
            all.as_deref(),
            &mut out,
        ),
        Command::List => import::list(&open_store(paths)?, &mut out),
    }
}

/// Opens the database of the maintainer, and creates it when it is missing.
fn open_store(paths: &Paths) -> anyhow::Result<Store> {
    Store::open(paths.database_file())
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
        run(&Command::Paths, &paths).unwrap();
    }

    #[test]
    fn the_import_and_export_commands_parse() {
        let command = cli(&["import", "trip.csv", "--name", "Trip"])
            .unwrap()
            .command;
        assert!(matches!(
            command,
            Some(Command::Import { name: Some(_), .. })
        ));
        cli(&["import"]).unwrap_err();
        cli(&["export", "Trip", "--out", "trip.csv"]).unwrap();
        cli(&["export", "--all", "backup"]).unwrap();
        cli(&["export"]).unwrap_err();
        cli(&["export", "Trip", "--all", "backup"]).unwrap_err();
        cli(&["export", "--all", "backup", "--out", "x.csv"]).unwrap_err();
        assert!(matches!(
            cli(&["list"]).unwrap().command,
            Some(Command::List)
        ));
    }

    #[test]
    fn the_commands_run_on_a_temporary_store() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::below(dir.path());
        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("src/import/fixtures/example.csv");
        let import = Command::Import {
            file: fixture,
            name: None,
        };
        run(&import, &paths).unwrap();
        run(&Command::List, &paths).unwrap();
        let export = Command::Export {
            list: Some("example".to_owned()),
            out: Some(dir.path().join("example.csv")),
            all: None,
        };
        run(&export, &paths).unwrap();
        assert!(dir.path().join("example.csv").exists());
    }
}
