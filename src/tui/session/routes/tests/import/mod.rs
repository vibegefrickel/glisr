//! `i` on a temporary store with the invented GPX fixtures. The test server answers for
//! Open-Meteo and Nominatim.

mod failures;
mod files;
mod races;

use crate::{
    http::server::{Reply, Server},
    model::Status,
    tui::{
        command::Command,
        routes::app::{Overlay, View},
        session::routes::import::ImportSites,
    },
};

use super::*;

const VILLAGE: &str = include_str!("../../../../../geo/fixtures/reverse_weissenbach.json");
const ELEVATIONS: &str = r#"{"elevation":[700.0,740.0,720.0]}"#;

/// The path of a fixture of `src/tracks/fixtures/`.
fn fixture(name: &str) -> String {
    format!("{}/src/tracks/fixtures/{name}", env!("CARGO_MANIFEST_DIR"))
}

/// A session with the one adventure "Coast" without tracks, and a test server for the
/// elevations and the names.
struct Bench {
    session: Session,
    messages: mpsc::UnboundedReceiver<Msg>,
    server: Server,
    dir: tempfile::TempDir,
}

impl Bench {
    async fn new(elevation: Reply, reverse: Reply) -> Self {
        let server = Server::start(vec![("/v1/elevation", elevation), ("/reverse", reverse)]).await;
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(Paths::below(dir.path()).database_file()).unwrap();
        store.add_adventure("Coast").unwrap();
        let adventures = store.adventures().unwrap();
        let (tx, messages) = mpsc::unbounded_channel();
        let mut session = Session::new(
            &Config::default(),
            store,
            adventures,
            tx,
            dir.path().join("tiles"),
        );
        session.import_sites = ImportSites {
            elevation: server.base().to_owned(),
            reverse: server.base().to_owned(),
        };
        session.zone = TimeZone::UTC;
        Self {
            session,
            messages,
            server,
            dir,
        }
    }

    async fn plain() -> Self {
        Self::new(Reply::ok(ELEVATIONS), Reply::ok(VILLAGE)).await
    }

    fn press(&mut self, character: char) {
        self.session.on_event(&key(KeyCode::Char(character)));
    }

    /// `:import`, as the command line runs it: the import action, then a waiting question.
    fn import_command(&mut self) {
        self.session.tab_command(Command::Import, "");
        self.session.after_command();
    }

    /// `:import` in the current view, the answer to the kind question if the view asks, then
    /// the path and Enter.
    fn start(&mut self, kind: Option<char>, path: &str) {
        self.import_command();
        if let Some(kind) = kind {
            self.press(kind);
        }
        for character in path.chars() {
            self.press(character);
        }
        self.session.on_event(&key(KeyCode::Enter));
    }

    /// Hands the messages of the tasks to the session until the import ends or asks.
    async fn settle(&mut self) {
        while self.session.import.is_some() && self.session.app.mode() != Mode::Confirm {
            settle(&mut self.session, &mut self.messages).await;
        }
    }

    /// Imports a fixture in the view "both" and waits for the end or the question.
    async fn import(&mut self, kind: char, name: &str) {
        self.start(Some(kind), &fixture(name));
        self.settle().await;
    }

    /// Answers the question of the import and waits for the end.
    async fn answer(&mut self, answer: KeyCode) {
        assert_eq!(self.session.app.mode(), Mode::Confirm);
        self.session.on_event(&key(answer));
        self.settle().await;
    }

    /// Hands the messages of the tasks to the session up to the end of the read of the file.
    async fn settle_the_read(&mut self) {
        loop {
            let message = tokio::time::timeout(Duration::from_secs(20), self.messages.recv())
                .await
                .unwrap()
                .unwrap();
            let read = matches!(message, Msg::ImportLoaded(_));
            self.session.on_message(message);
            if read {
                return;
            }
        }
    }

    fn coast(&self) -> Adventure {
        self.session.store.adventures().unwrap().remove(0)
    }

    fn file_names(&self, kind: TrackKind) -> Vec<String> {
        self.coast().track(kind).unwrap().file_names.clone()
    }

    fn error(&self) -> &str {
        self.session.app.status.error.as_deref().unwrap_or_default()
    }

    fn question(&self) -> String {
        match &self.session.app.overlay {
            Some(Overlay::Question(question)) => question.text.clone(),
            overlay => panic!("no question: {overlay:?}"),
        }
    }
}
