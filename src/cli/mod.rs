//! The commands of glisr without the TUI: the clap types and the run of each command.

#[cfg(test)]
mod tests;

use std::{
    io::{BufRead, Write},
    path::{Path, PathBuf},
    time::Duration,
};

use clap::{Parser, Subcommand};
use jiff::tz::TimeZone;

use crate::model::TrackKind;
use crate::paths::Paths;
use crate::store::Store;
use crate::{
    areas,
    config::Config,
    geo, http, import,
    map::{cache, fetch::Blocked, layer::Sources},
    offline, open_store, runtime, sheet, tracks,
};

#[derive(Debug, Parser)]
#[command(name = "glisr", version, about)]
pub(super) struct Cli {
    /// Without a command, glisr starts the TUI.
    #[command(subcommand)]
    pub(super) command: Option<Command>,
}

#[derive(Debug, Subcommand)]
pub(super) enum Command {
    /// Show the paths that glisr uses.
    Paths,
    /// Import a lighterpack CSV file as a new list.
    Import {
        file: PathBuf,
        /// The name of the list. The default is the file name without its extension, with each
        /// run of `_` as one space, as lighterpack names its files. Give `--name` to keep a `_`.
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
    /// Copy the whole database: the gear, the lists, the adventures and the places.
    Backup {
        /// The file for the copy. The default is `glisr-backup-<UTC time>.sqlite3` next to the
        /// database.
        file: Option<PathBuf>,
    },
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
    /// The offline copy of the OSM data for the Routes tab.
    Data {
        #[command(subcommand)]
        command: DataCommand,
    },
}

#[derive(Debug, Subcommand)]
pub(super) enum DataCommand {
    /// Download the extracts of `offline.regions` from Geofabrik and build the offline file.
    /// Needs osmium-tool on `PATH`.
    Update,
    /// Show the date of each source, the size, the counts and the coverage of the offline file.
    Status,
}

#[derive(Debug, Subcommand)]
pub(super) enum RouteCommand {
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
    /// Move the planned or the tracked track of an adventure with both tracks into a new
    /// adventure, with its POIs, its areas and its Outdooractive link.
    Split {
        /// The name or the id of the adventure.
        adventure: String,
        #[command(flatten)]
        kind: KindFlags,
        /// Split without the question.
        #[arg(long)]
        yes: bool,
    },
    /// Show the adventures with the stats of their tracks.
    List,
    /// Write the A4 sheet of an adventure for the trip as a PDF and open it for the print: the
    /// maps, the profiles, the transport, the notes, the water, the food and the places to stay.
    Sheet {
        /// The name or the id of the adventure.
        adventure: String,
    },
    /// Look up the region of each adventure again at the start of its track: the village, else
    /// the town, else the city. Shows the changes, asks y, and writes a backup of the database
    /// first. Between two adventures, glisr waits 1.1 s for Nominatim.
    Regions,
}

/// The kind of the track: one of the two flags.
#[derive(Debug, clap::Args)]
#[group(required = true, multiple = false)]
pub(super) struct KindFlags {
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
pub(super) enum WeatherCommand {
    /// List the places, the starred places first.
    List,
    /// Add a place by its name or by its coordinates, for example `51.3396, 12.3713`.
    Add {
        /// The name to search, or two numbers with a comma.
        #[arg(required = true, allow_hyphen_values = true)]
        query: Vec<String>,
    },
}

/// The services that the commands ask. A test points them at the test server.
pub(super) struct Sites<'a> {
    /// The place search of Open-Meteo.
    pub(super) search: &'a str,
    /// The reverse lookup of Nominatim.
    pub(super) reverse: &'a str,
    /// The Elevation API of Open-Meteo.
    pub(super) elevation: &'a str,
    /// The wait between two files of `glisr route import`.
    pub(super) pause: Duration,
    /// The tile servers for the map of `glisr route sheet`. `None` asks the real servers.
    pub(super) tiles: Option<Sources>,
    /// Opens the written sheet. A test opens nothing.
    pub(super) open: fn(&Path) -> std::io::Result<()>,
    /// The Geofabrik directory of `glisr data update`.
    pub(super) geofabrik: &'a str,
    /// The run of osmium-tool. A test gives a fake.
    pub(super) osmium: offline::osmium::Osmium,
    /// The WFS of the BfN for `glisr data update`.
    pub(super) bfn: &'a str,
    /// The tile server of the DEM for `glisr data update`.
    pub(super) dem: &'a str,
    /// `true` reads the offline file in the commands that use it. A test gives `false`.
    pub(super) offline: bool,
}

impl Sites<'static> {
    /// The real services.
    const LIVE: Self = Self {
        search: geo::search::BASE_URL,
        reverse: geo::reverse::BASE_URL,
        elevation: tracks::elevation::BASE_URL,
        pause: tracks::import::PAUSE,
        tiles: None,
        open: sheet::open,
        geofabrik: offline::GEOFABRIK,
        osmium: offline::osmium::run,
        bfn: areas::bfn::WFS,
        dem: offline::dem::BASE_URL,
        offline: true,
    };
}

/// Runs one command without the TUI. The commands write their report to stdout, and the
/// questions read stdin.
pub(super) fn run(command: &Command, paths: &Paths) -> anyhow::Result<()> {
    let terminal = Terminal {
        zone: TimeZone::system(),
        input: &mut std::io::stdin().lock(),
        out: &mut std::io::stdout().lock(),
    };
    run_with(command, paths, &Sites::LIVE, terminal)
}

/// The time zone, the answers and the report of a command. A test gives UTC and bytes.
pub(super) struct Terminal<'a> {
    pub(super) zone: TimeZone,
    pub(super) input: &'a mut dyn BufRead,
    pub(super) out: &'a mut dyn Write,
}

/// The offline file for the commands that read it. A test reads none.
fn offline_source(paths: &Paths, sites: &Sites<'_>) -> Option<offline::Source> {
    sites.offline.then(|| offline::Source::new(paths))
}

/// `run` with the services and the terminal as parameters.
pub(super) fn run_with(
    command: &Command,
    paths: &Paths,
    sites: &Sites<'_>,
    terminal: Terminal<'_>,
) -> anyhow::Result<()> {
    let Terminal {
        zone,
        mut input,
        mut out,
    } = terminal;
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
        Command::Backup { file } => {
            let store = open_store(paths)?;
            let path = file.clone().unwrap_or_else(|| store.beside("backup"));
            store.backup_to(&path)?;
            writeln!(out, "{}", path.display())?;
            Ok(())
        }
        Command::Weather {
            command: WeatherCommand::List,
        } => geo::list::list(&open_store(paths)?, &mut out),
        Command::Weather {
            command: WeatherCommand::Add { query },
        } => run_add(
            query,
            (&open_store(paths)?, paths),
            sites,
            &mut input,
            &mut out,
        ),
        Command::Route { command } => {
            let terminal = Terminal { zone, input, out };
            run_route(command, &open_store(paths)?, paths, sites, terminal)
        }
        Command::Data {
            command: DataCommand::Update,
        } => {
            let tools = offline::update::Tools {
                osmium: sites.osmium,
                geofabrik: sites.geofabrik,
                bfn: sites.bfn,
                dem: sites.dem,
            };
            let regions = Config::load(paths)?.offline.regions;
            offline::update::update(paths, &regions, &tools, &mut out)
        }
        Command::Data {
            command: DataCommand::Status,
        } => offline::status(paths, &mut out),
    }
}

/// `glisr route`: the import asks the network, and the import, the merge and the split ask `y`
/// on the terminal.
fn run_route(
    command: &RouteCommand,
    store: &Store,
    paths: &Paths,
    sites: &Sites<'_>,
    terminal: Terminal<'_>,
) -> anyhow::Result<()> {
    let Terminal {
        zone,
        mut input,
        mut out,
    } = terminal;
    match command {
        RouteCommand::Import {
            files,
            kind,
            to,
            name,
        } => {
            let client = http::http_client(Duration::from_secs(30))?;
            let offline = offline_source(paths, sites);
            let services = tracks::import::Services {
                client: &client,
                elevation: sites.elevation,
                reverse: sites.reverse,
                pause: sites.pause,
                asked_web: std::sync::atomic::AtomicBool::new(false),
                offline: offline.as_ref(),
            };
            let request = tracks::import::Request {
                file: Path::new(""),
                kind: kind.kind(),
                to: to.as_deref(),
                name: name.as_deref(),
                zone: &zone,
            };
            runtime()?.block_on(tracks::import::import_files(
                &services, store, files, &request, &mut input, &mut out,
            ))
        }
        RouteCommand::Export {
            adventure,
            kind,
            out: file,
        } => tracks::export::export(store, adventure, kind.kind(), file.as_deref(), &mut out),
        RouteCommand::Merge { from, into } => {
            tracks::merge::run(store, from, into, &zone, &mut input, &mut out)
        }
        RouteCommand::Split {
            adventure,
            kind,
            yes,
        } => tracks::split::run(
            store,
            adventure,
            kind.kind(),
            *yes,
            &zone,
            &mut input,
            &mut out,
        ),
        RouteCommand::List => tracks::list::list(store, &mut out),
        RouteCommand::Sheet { adventure } => {
            run_sheet(store, paths, sites, adventure, (&zone, &mut out))
        }
        RouteCommand::Regions => {
            let client = http::http_client(Duration::from_secs(30))?;
            let offline = offline_source(paths, sites);
            let services = tracks::import::Services {
                client: &client,
                elevation: sites.elevation,
                reverse: sites.reverse,
                pause: sites.pause,
                asked_web: std::sync::atomic::AtomicBool::new(false),
                offline: offline.as_ref(),
            };
            runtime()?.block_on(tracks::regions::run(&services, store, &mut input, &mut out))
        }
    }
}

/// `glisr route sheet`: writes the sheet, names its file and opens it.
fn run_sheet(
    store: &Store,
    paths: &Paths,
    sites: &Sites<'_>,
    adventure: &str,
    (zone, out): (&TimeZone, &mut dyn Write),
) -> anyhow::Result<()> {
    let id = tracks::find_adventure(&store.adventures()?, adventure)?.id;
    let prepared = sheet::prepare(store, id)?;
    let map = Config::load(paths)?.map;
    let tiles = sheet::map::Tiles {
        client: http::http_client(Duration::from_secs(30))?,
        sources: sites.tiles.clone().unwrap_or_default(),
        dir: paths.tiles_dir(),
        look: map.look(),
        blocked: Blocked::default(),
        offline: offline_source(paths, sites),
    };
    let dir = paths.sheets_dir();
    let write = sheet::write(&prepared, &tiles, &dir, zone);
    let path = runtime()?.block_on(write)?;
    // The maps of the sheet download tiles, and no map task of the TUI trims after them.
    if let Err(error) = cache::trim(&tiles.dir, map.cache_bytes()) {
        tracing::warn!(%error, "trim the tile cache after the sheet");
    }
    writeln!(out, "{}", path.display())?;
    (sites.open)(&path).map_err(|error| anyhow::anyhow!("open {}: {error}", path.display()))
}

/// `glisr weather add`: the question and the answer use the terminal on purpose.
fn run_add(
    query: &[String],
    (store, paths): (&Store, &Paths),
    sites: &Sites<'_>,
    input: &mut impl BufRead,
    out: &mut impl Write,
) -> anyhow::Result<()> {
    let client = http::http_client(Duration::from_secs(10))?;
    let offline = offline_source(paths, sites);
    let bases = geo::add::Bases {
        search: sites.search,
        reverse: sites.reverse,
        offline: offline.as_ref(),
    };
    runtime()?.block_on(geo::add::add(
        &client,
        &bases,
        store,
        &query.join(" "),
        input,
        out,
    ))?;
    Ok(())
}
