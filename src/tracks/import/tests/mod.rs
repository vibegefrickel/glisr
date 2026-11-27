//! `glisr route import`, `export` and `list` on a temporary store and the test server, with the
//! invented fixtures. Each topic has its own file, and this file holds the shared helpers.

mod commands;
mod elevations;
mod files;
mod joins;
mod targets;

use jiff::civil::date;

use super::*;
use crate::{
    http::{
        self,
        server::{Reply, Server},
    },
    model::Status,
    paths::Paths,
};

const VILLAGE: &str = include_str!("../../../geo/fixtures/reverse_weissenbach.json");

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("src/tracks/fixtures")
        .join(name)
}

/// A store below a tempdir and a test server for the elevations and the names.
struct Bench {
    server: Server,
    store: Store,
    dir: tempfile::TempDir,
}

impl Bench {
    async fn new(elevation: Reply, reverse: Reply) -> Self {
        let server = Server::start(vec![("/v1/elevation", elevation), ("/reverse", reverse)]).await;
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(Paths::below(dir.path()).database_file()).unwrap();
        Self { server, store, dir }
    }

    async fn plain() -> Self {
        Self::new(Reply::status(500), Reply::ok(VILLAGE)).await
    }

    /// Imports a fixture and answers the questions with `typed`. Returns the result and the
    /// output.
    async fn import(
        &self,
        name: &str,
        kind: TrackKind,
        to: Option<&str>,
        typed: &str,
    ) -> (Result<Option<AdventureId>>, String) {
        self.import_file(&fixture(name), kind, to, typed).await
    }

    /// Imports the file at `file`, as `import` does with a fixture.
    async fn import_file(
        &self,
        file: &Path,
        kind: TrackKind,
        to: Option<&str>,
        typed: &str,
    ) -> (Result<Option<AdventureId>>, String) {
        let mut output = Vec::new();
        let result = self.import_to(file, kind, to, typed, &mut output).await;
        (result, String::from_utf8(output).unwrap())
    }

    /// Imports the file at `file` and writes the output to `output`.
    async fn import_to(
        &self,
        file: &Path,
        kind: TrackKind,
        to: Option<&str>,
        typed: &str,
        output: &mut impl Write,
    ) -> Result<Option<AdventureId>> {
        let client = http::http_client(Duration::from_secs(5)).unwrap();
        let services = Services {
            client: &client,
            elevation: self.server.base(),
            reverse: self.server.base(),
            pause: Duration::ZERO,
        };
        let request = Request {
            file,
            kind,
            to,
            name: None,
            zone: &TimeZone::UTC,
        };
        import(
            &services,
            &self.store,
            &request,
            &mut typed.as_bytes(),
            output,
        )
        .await
    }

    fn adventures(&self) -> Vec<Adventure> {
        self.store.adventures().unwrap()
    }

    /// A start date for a planned adventure. H1 has no command for it yet.
    fn set_start_date(&self, id: AdventureId, day: &str) {
        rusqlite::Connection::open(Paths::below(self.dir.path()).database_file())
            .unwrap()
            .execute(
                "UPDATE adventures SET start_date = ?1 WHERE id = ?2",
                (day, id.0),
            )
            .unwrap();
    }
}
