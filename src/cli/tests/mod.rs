//! The parse of the commands and their run on a temporary store and the test server. Each topic
//! has its own file, and this file holds the shared helpers.

mod data;
mod network;
mod parse;
mod store;

use super::*;
use crate::http::server::{Reply, Server};

fn cli(arguments: &[&str]) -> Result<Cli, clap::Error> {
    Cli::try_parse_from(std::iter::once("glisr").chain(arguments.iter().copied()))
}

/// A temporary root and a test server for all services. `run_with` starts its own runtime, so
/// the server runs on a runtime of the test and the commands run outside of it.
struct Bench {
    server: Server,
    paths: Paths,
    _runtime: tokio::runtime::Runtime,
    _dir: tempfile::TempDir,
}

impl Bench {
    fn new(routes: Vec<(&str, Reply)>) -> Self {
        let runtime = runtime().unwrap();
        let server = runtime.block_on(Server::start(routes));
        let dir = tempfile::tempdir().unwrap();
        Self {
            server,
            paths: Paths::below(dir.path()),
            _runtime: runtime,
            _dir: dir,
        }
    }

    /// A bench for the commands that ask no service.
    fn offline() -> Self {
        Self::new(Vec::new())
    }

    /// Runs the command of `arguments` in UTC, with `typed` as the answers. Returns the result
    /// and the report.
    fn run(&self, arguments: &[&str], typed: &str) -> (anyhow::Result<()>, String) {
        let command = cli(arguments).unwrap().command.unwrap();
        let sites = Sites {
            search: self.server.base(),
            reverse: self.server.base(),
            elevation: self.server.base(),
            pause: Duration::ZERO,
            tiles: Some(Sources::below(self.server.base())),
            open: |_| Ok(()),
            geofabrik: self.server.base(),
            osmium: offline::osmium::fake,
            bfn: self.server.base(),
            dem: self.server.base(),
            offline: false,
        };
        let mut output = Vec::new();
        let terminal = Terminal {
            zone: TimeZone::UTC,
            input: &mut typed.as_bytes(),
            out: &mut output,
        };
        let result = run_with(&command, &self.paths, &sites, terminal);
        (result, String::from_utf8(output).unwrap())
    }

    fn store(&self) -> Store {
        open_store(&self.paths).unwrap()
    }
}

/// The path of a fixture of another module.
fn fixture(path: &str) -> String {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join(path)
        .display()
        .to_string()
}
