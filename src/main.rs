//! glisr: an outdoor planning hub in the terminal, on the shared screen frame of tuilibr. The
//! Weather tab shows the Open-Meteo forecast of your places. The Gear tab holds a gear closet and
//! packing lists, as lighterpack, with the weight totals by category.

mod areas;
mod chart;
mod cli;
mod config;
mod geo;
mod http;
mod import;
mod map;
mod meteo;
mod model;
mod msg;
mod paths;
mod pois;
mod sky;
mod store;
mod totals;
mod tracks;
mod transit;
mod tui;

use std::time::Duration;

use anyhow::Context;
use clap::Parser;
use tracing_subscriber::EnvFilter;
use tuilibr::log_file::{CappedLog, DEFAULT_CAP};

use crate::config::Config;
use crate::paths::Paths;
use crate::store::Store;

/// A temp file older than this belongs to a write that a crash stopped.
const STALE_TEMP_AGE: Duration = Duration::from_secs(3600);

fn main() -> anyhow::Result<()> {
    // The temp files and the thread names of the picture module carry the app name. The probe
    // of the terminal query writes a temp file, so the name comes first.
    tuilibr::pictures::names::set_app_name(env!("CARGO_PKG_NAME"));
    let cli = cli::Cli::parse();
    let paths = Paths::from_env()?;
    init_logging(&paths)?;
    install_tls_provider();
    tracing::info!(version = env!("CARGO_PKG_VERSION"), "glisr starts");
    let Some(command) = &cli.command else {
        return start_tui(&paths);
    };
    cli::run(command, &paths)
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

/// Opens the database of the maintainer, and creates it when it is missing.
fn open_store(paths: &Paths) -> anyhow::Result<Store> {
    Store::open(paths.database_file())
}
