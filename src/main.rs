//! glisr: an outdoor planning hub in the terminal, on the shared screen frame of tuilibr. The
//! Weather tab shows the Open-Meteo forecast of your places. The Gear tab holds a gear closet and
//! packing lists, as lighterpack, with the weight totals by category.

mod chart;
mod config;
mod geo;
mod http;
mod import;
mod meteo;
mod model;
mod msg;
mod paths;
mod sky;
mod store;
mod totals;
mod tracks;
mod tui;

use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use anyhow::Context;
use clap::{Parser, Subcommand};
use tracing_subscriber::EnvFilter;
use tuilibr::log_file::{CappedLog, DEFAULT_CAP};

use crate::config::Config;
use crate::model::TrackKind;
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
    /// The places of the Weather tab.
    Weather {
        #[command(subcommand)]
        command: WeatherCommand,
    },
    /// The adventures of the Routes tab and their GPX tracks.
    Route {
        #[command(subcommand)]
        command: RouteCommand,
    },
}

#[derive(Debug, Subcommand)]
enum RouteCommand {
    /// Import GPX files as the planned or the tracked tracks of adventures, one after the other.
    Import {
        /// The GPX files. Between two files, glisr waits 1.1 s, because Nominatim allows one
        /// request a second.
        #[arg(required = true)]
        files: Vec<PathBuf>,
        #[command(flatten)]
        kind: KindFlags,
        /// The name or the id of the adventure. Without it, a planned track makes a new
        /// adventure, and a tracked track first looks for its planned adventure.
        #[arg(long)]
        to: Option<String>,
        /// The name of a new adventure, for one file only. The default is the name in the GPX
        /// file, else the file name.
        #[arg(long, conflicts_with = "to")]
        name: Option<String>,
    },
    /// Write the GPX file of a track of an adventure.
    Export {
        /// The name or the id of the adventure.
        adventure: String,
        #[command(flatten)]
        kind: KindFlags,
        /// The file for the GPX. The default is stdout.
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Merge one adventure into another: the tracks, the links, the notes and the dates.
    Merge {
        /// The name or the id of the adventure that goes away.
        from: String,
        /// The name or the id of the adventure that takes the parts of the other.
        into: String,
    },
    /// Show the adventures with the stats of their tracks.
    List,
}

/// The kind of the track: one of the two flags.
#[derive(Debug, clap::Args)]
#[group(required = true, multiple = false)]
struct KindFlags {
    /// The track of the route planner.
    #[arg(long)]
    planned: bool,
    /// The recording of the trip.
    #[arg(long)]
    tracked: bool,
}

impl KindFlags {
    /// clap makes sure that exactly one flag is set.
    const fn kind(&self) -> TrackKind {
        if self.tracked {
            TrackKind::Tracked
        } else {
            TrackKind::Planned
        }
    }
}

#[derive(Debug, Subcommand)]
enum WeatherCommand {
    /// List the places, the starred places first.
    List,
    /// Add a place by its name or by its coordinates, for example `51.3396, 12.3713`.
    Add {
        /// The name to search, or two numbers with a comma.
        #[arg(required = true)]
        query: Vec<String>,
    },
}

/// A temp file older than this belongs to a write that a crash stopped.
const STALE_TEMP_AGE: Duration = Duration::from_secs(3600);

fn main() -> anyhow::Result<()> {
    // The temp files and the thread names of the picture module carry the app name. The probe
    // of the terminal query writes a temp file, so the name comes first.
    tuilibr::pictures::names::set_app_name(env!("CARGO_PKG_NAME"));
    let cli = Cli::parse();
    let paths = Paths::from_env()?;
    init_logging(&paths)?;
    install_tls_provider();
    tracing::info!(version = env!("CARGO_PKG_VERSION"), "glisr starts");
    let Some(command) = &cli.command else {
        return start_tui(&paths);
    };
    run(command, &paths)
}

/// Opens the store, loads the library and the places and reads the config before the terminal
/// changes, so an error shows on a normal screen. The tokio runtime carries the TUI loop and the
/// fetches. The commands without network need none.
fn start_tui(paths: &Paths) -> anyhow::Result<()> {
    let store = open_store(paths)?;
    let config = Config::load(paths)?;
    meteo::cache::remove_stale_temps(paths, STALE_TEMP_AGE);
    let data = (store.load()?, store.places()?, store.adventures()?);
    runtime()?.block_on(tui::run(&config, paths.clone(), store, data))
}

/// The tokio runtime of the TUI and of the commands that ask the network.
fn runtime() -> anyhow::Result<tokio::runtime::Runtime> {
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .context("start the tokio runtime")
}

/// reqwest with `rustls-no-provider` needs a process-level TLS provider. ring is the one that
/// `Cargo.toml` enables. A second install returns an error, and the first provider stays.
pub(crate) fn install_tls_provider() {
    if rustls::crypto::ring::default_provider()
        .install_default()
        .is_err()
    {
        tracing::debug!("a TLS provider is installed already");
    }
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
        Command::Weather {
            command: WeatherCommand::List,
        } => geo::list::list(&open_store(paths)?, &mut out),
        Command::Weather {
            command: WeatherCommand::Add { query },
        } => run_add(query, &open_store(paths)?),
        Command::Route { command } => run_route(command, &open_store(paths)?, &mut out),
    }
}

/// `glisr route`: the import asks the network, and the import and the merge ask `y` on the
/// terminal.
fn run_route(
    command: &RouteCommand,
    store: &Store,
    out: &mut impl std::io::Write,
) -> anyhow::Result<()> {
    match command {
        RouteCommand::Import {
            files,
            kind,
            to,
            name,
        } => {
            let client = http::http_client(Duration::from_secs(30))?;
            let services = tracks::import::Services {
                client: &client,
                elevation: tracks::elevation::BASE_URL,
                reverse: geo::reverse::BASE_URL,
                pause: tracks::import::PAUSE,
            };
            let zone = jiff::tz::TimeZone::system();
            let request = tracks::import::Request {
                file: Path::new(""),
                kind: kind.kind(),
                to: to.as_deref(),
                name: name.as_deref(),
                zone: &zone,
            };
            runtime()?.block_on(tracks::import::import_files(
                &services,
                store,
                files,
                &request,
                &mut std::io::stdin().lock(),
                out,
            ))
        }
        RouteCommand::Export {
            adventure,
            kind,
            out: file,
        } => tracks::export::export(store, adventure, kind.kind(), file.as_deref(), out),
        RouteCommand::Merge { from, into } => tracks::merge::run(
            store,
            from,
            into,
            &jiff::tz::TimeZone::system(),
            &mut std::io::stdin().lock(),
            out,
        ),
        RouteCommand::List => tracks::list::list(store, out),
    }
}

/// `glisr weather add`: the question and the answer use the terminal on purpose.
fn run_add(query: &[String], store: &Store) -> anyhow::Result<()> {
    let client = http::http_client(Duration::from_secs(10))?;
    let bases = geo::add::Bases {
        search: geo::search::BASE_URL,
        reverse: geo::reverse::BASE_URL,
    };
    runtime()?.block_on(geo::add::add(
        &client,
        &bases,
        store,
        &query.join(" "),
        &mut std::io::stdin().lock(),
        &mut std::io::stdout().lock(),
    ))?;
    Ok(())
}

/// Opens the database of the maintainer, and creates it when it is missing. The open that
/// creates the places imports the places of wettr, then moves its other files one time.
fn open_store(paths: &Paths) -> anyhow::Result<Store> {
    let store = Store::open_with_places(paths.database_file(), || import::wettr::places(paths))?;
    if store.created_places() {
        import::wettr::move_files(paths);
    }
    Ok(store)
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
    fn the_route_commands_parse_and_need_one_kind() {
        let command = cli(&["route", "import", "ridge.gpx", "--tracked", "--to", "Ridge"])
            .unwrap()
            .command;
        let Some(Command::Route {
            command: RouteCommand::Import { kind, to, .. },
        }) = command
        else {
            panic!("not an import: {command:?}");
        };
        assert_eq!(kind.kind(), TrackKind::Tracked);
        assert_eq!(to.as_deref(), Some("Ridge"));
        cli(&["route", "import", "ridge.gpx"]).unwrap_err();
        cli(&["route", "import", "a.gpx", "b.gpx", "--planned"]).unwrap();
        cli(&["route", "import", "--planned"]).unwrap_err();
        cli(&[
            "route",
            "import",
            "a.gpx",
            "--planned",
            "--to",
            "1",
            "--name",
            "x",
        ])
        .unwrap_err();
        cli(&["route", "import", "ridge.gpx", "--planned", "--tracked"]).unwrap_err();
        let command = cli(&[
            "route",
            "export",
            "Ridge",
            "--planned",
            "--out",
            "ridge.gpx",
        ])
        .unwrap()
        .command;
        assert!(matches!(
            command,
            Some(Command::Route {
                command: RouteCommand::Export { out: Some(_), .. }
            })
        ));
        cli(&["route", "export", "Ridge"]).unwrap_err();
        cli(&["route", "list"]).unwrap();
        let command = cli(&["route", "merge", "Day 2", "4"]).unwrap().command;
        assert!(matches!(
            command,
            Some(Command::Route {
                command: RouteCommand::Merge { from, into }
            }) if from == "Day 2" && into == "4"
        ));
        cli(&["route", "merge", "Day 2"]).unwrap_err();
    }

    #[test]
    fn the_route_list_and_export_run_on_a_temporary_store() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::below(dir.path());
        let list = Command::Route {
            command: RouteCommand::List,
        };
        run(&list, &paths).unwrap();
        let export = Command::Route {
            command: RouteCommand::Export {
                adventure: "Ridge".to_owned(),
                kind: KindFlags {
                    planned: true,
                    tracked: false,
                },
                out: None,
            },
        };
        run(&export, &paths).unwrap_err();
        let merge = Command::Route {
            command: RouteCommand::Merge {
                from: "Day 2".to_owned(),
                into: "Ridge".to_owned(),
            },
        };
        run(&merge, &paths).unwrap_err();
    }

    #[test]
    fn the_commands_run_on_a_temporary_store() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::below(dir.path());
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/import/fixtures/example.csv");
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

    #[test]
    fn the_weather_commands_parse() {
        assert!(matches!(
            cli(&["weather", "list"]).unwrap().command,
            Some(Command::Weather {
                command: WeatherCommand::List
            })
        ));
        let Some(Command::Weather {
            command: WeatherCommand::Add { query },
        }) = cli(&["weather", "add", "Bad", "Ems"]).unwrap().command
        else {
            panic!("weather add does not parse");
        };
        assert_eq!(query, ["Bad", "Ems"]);
        cli(&["weather", "add"]).unwrap_err();
        cli(&["weather"]).unwrap_err();
    }

    #[test]
    fn the_first_open_imports_the_places_of_wettr_and_moves_the_cache() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::below(dir.path());
        std::fs::create_dir_all(&paths.wettr_config_dir).unwrap();
        std::fs::write(
            paths.wettr_places_file(),
            "[[place]]\nlatitude = 51.33962\nlongitude = 12.37129\nfavorite = true\n",
        )
        .unwrap();
        std::fs::create_dir_all(paths.wettr_forecast_dir()).unwrap();
        std::fs::write(
            paths.wettr_forecast_dir().join("51.3396_12.3713.json"),
            "{}",
        )
        .unwrap();
        let store = open_store(&paths).unwrap();
        let places = store.places().unwrap();
        assert_eq!(places.len(), 1);
        assert!(places[0].starred);
        assert!(paths.forecast_dir().join("51.3396_12.3713.json").exists());
        store.save_places(&[]).unwrap();
        // A second open keeps the store as it is.
        assert!(open_store(&paths).unwrap().places().unwrap().is_empty());
        run(
            &Command::Weather {
                command: WeatherCommand::List,
            },
            &paths,
        )
        .unwrap();
    }

    #[test]
    fn a_broken_places_file_of_wettr_stops_the_open_until_it_is_fixed() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::below(dir.path());
        std::fs::create_dir_all(&paths.wettr_config_dir).unwrap();
        std::fs::write(paths.wettr_places_file(), "[[place]]\nlatitude = 91.0\n").unwrap();
        open_store(&paths).unwrap_err();
        std::fs::write(paths.wettr_places_file(), "").unwrap();
        assert!(open_store(&paths).unwrap().places().unwrap().is_empty());
    }
}
