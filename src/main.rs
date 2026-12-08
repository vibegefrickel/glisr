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
mod offline;
mod paths;
mod pois;
mod sheet;
mod sky;
mod store;
#[cfg(test)]
mod test_support;
mod totals;
mod tracks;
mod transit;
mod tui;

use std::time::Duration;

use anyhow::Context;
use clap::Parser;
use tracing_subscriber::{EnvFilter, util::SubscriberInitExt};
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
    let (config, store, data) = prepare(paths)?;
    runtime()?.block_on(tui::run(&config, paths.clone(), store, data))
}

/// The steps of the start before the terminal changes. A test runs them without a terminal.
fn prepare(paths: &Paths) -> anyhow::Result<(Config, Store, tui::Data)> {
    let store = open_store(paths)?;
    let config = Config::load(paths)?;
    meteo::cache::remove_stale_temps(paths, STALE_TEMP_AGE);
    let data = (store.load()?, store.places()?, store.adventures()?);
    Ok((config, store, data))
}

/// The tokio runtime of the TUI and of the commands that ask the network.
fn runtime() -> anyhow::Result<tokio::runtime::Runtime> {
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .context("start the tokio runtime")
}

/// reqwest with `rustls-no-provider` needs a process-level TLS provider. aws-lc-rs is the one
/// that `Cargo.toml` enables, because it has post-quantum key exchange. A second install returns
/// an error, and the first provider stays.
pub(crate) fn install_tls_provider() {
    if rustls::crypto::aws_lc_rs::default_provider()
        .install_default()
        .is_err()
    {
        tracing::debug!("a TLS provider is installed already");
    }
}

/// Logs go to a file in the state directory, because the TUI owns the terminal. `GLISR_LOG`
/// sets the filter, for example `GLISR_LOG=debug` or `GLISR_LOG=glisr::store=trace`.
fn init_logging(paths: &Paths) -> anyhow::Result<()> {
    logger(paths, std::env::var("GLISR_LOG").ok().as_deref())?.init();
    Ok(())
}

/// The subscriber of `init_logging`. A test gives the filter in place of `GLISR_LOG` and sets
/// the subscriber for its own thread only.
fn logger(
    paths: &Paths,
    directives: Option<&str>,
) -> anyhow::Result<impl tracing::Subscriber + Send + Sync + 'static> {
    let log_file = CappedLog::open(paths.log_file(), DEFAULT_CAP)
        .with_context(|| format!("open {}", paths.log_file().display()))?;
    let filter = directives
        .and_then(|directives| EnvFilter::try_new(directives).ok())
        .unwrap_or_else(|| EnvFilter::new("info"));
    Ok(tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::sync::Arc::new(log_file))
        .with_ansi(false)
        .finish())
}

/// Opens the database of the maintainer, and creates it when it is missing.
fn open_store(paths: &Paths) -> anyhow::Result<Store> {
    Store::open(paths.database_file())
}

#[cfg(test)]
mod tests {
    //! The steps of the start that run without a terminal: the logging, the runtime and the
    //! preparation of the TUI.

    use std::{
        fs::{self, File},
        time::SystemTime,
    };

    use super::*;

    /// Writes one info and one debug line through the logger with `directives`, and returns the
    /// log file.
    fn logged(directives: Option<&str>) -> String {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::below(dir.path());
        let subscriber = logger(&paths, directives).unwrap();
        tracing::subscriber::with_default(subscriber, || {
            tracing::info!(place = "Example Hut", "an info line");
            tracing::debug!("a debug line");
        });
        fs::read_to_string(paths.log_file()).unwrap()
    }

    #[test]
    fn the_log_goes_to_the_file_at_info_without_colours() {
        let log = logged(None);
        assert!(log.contains("an info line place=\"Example Hut\""), "{log}");
        assert!(!log.contains("a debug line"));
        assert!(!log.contains('\u{1b}'));
    }

    #[test]
    fn the_filter_raises_the_level_and_a_bad_filter_keeps_info() {
        assert!(logged(Some("debug")).contains("a debug line"));
        let log = logged(Some("glisr=nonsense["));
        assert!(log.contains("an info line"));
        assert!(!log.contains("a debug line"));
    }

    #[test]
    fn a_log_file_that_cannot_open_names_its_path() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::below(dir.path());
        fs::create_dir_all(paths.log_file()).unwrap();
        let error = logger(&paths, None).err().unwrap();
        assert_eq!(
            error.to_string(),
            format!("open {}", paths.log_file().display())
        );
    }

    #[test]
    fn the_runtime_has_workers_a_timer_and_sockets() {
        let runtime = runtime().unwrap();
        assert_eq!(
            runtime.handle().runtime_flavor(),
            tokio::runtime::RuntimeFlavor::MultiThread
        );
        let answer = runtime.block_on(async {
            tokio::time::sleep(Duration::ZERO).await;
            tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            tokio::spawn(async { 42 }).await.unwrap()
        });
        assert_eq!(answer, 42);
    }

    #[test]
    fn the_start_creates_the_store_and_removes_only_old_temp_files() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::below(dir.path());
        fs::create_dir_all(paths.forecast_dir()).unwrap();
        let stale = paths.forecast_dir().join(".a.json.1.1.tmp");
        let fresh = paths.forecast_dir().join(".b.json.1.1.tmp");
        File::create(&stale)
            .unwrap()
            .set_modified(SystemTime::now() - 2 * STALE_TEMP_AGE)
            .unwrap();
        File::create(&fresh).unwrap();
        let (config, _store, (library, places, adventures)) = prepare(&paths).unwrap();
        assert!(paths.database_file().exists());
        assert!(library.lists.is_empty() && library.items.is_empty());
        assert!(places.is_empty() && adventures.is_empty());
        assert!(config.pictures);
        assert!(!stale.exists());
        assert!(fresh.exists());
    }

    #[test]
    fn a_bad_config_stops_the_start_before_the_terminal() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::below(dir.path());
        fs::create_dir_all(paths.config_file().parent().unwrap()).unwrap();
        fs::write(paths.config_file(), "forecast_days = \"many\"").unwrap();
        let error = prepare(&paths).err().unwrap();
        assert!(format!("{error:#}").contains("forecast_days"), "{error:#}");
    }
}
