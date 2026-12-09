//! Session tests: the shared helpers. Each topic has its own file.

use std::{path::Path, time::Duration};

use crossterm::event::{KeyEvent, MouseEvent, MouseEventKind};

use super::*;
use crate::{
    model::{Dropped, Fetched},
    tui::weather::app::tests::place,
};

mod events;
mod fetch;
mod open;
mod places;
mod sheet;

/// The recorded answer of Open-Meteo for one place at 51.34, 12.37.
const ONE_PLACE: &str = include_str!("../../../../meteo/fixtures/leipzig.json");

/// The place of the recorded answer.
fn fixture_place() -> Place {
    place("Leipzig", Some("Saxony"), 51.34, 12.37)
}

/// A session on a tempdir and the receiver of the messages of its tasks. The store starts empty,
/// and the first edit saves the places.
pub(crate) fn wired(root: &Path, places: Vec<Place>) -> (Session, mpsc::UnboundedReceiver<Msg>) {
    let paths = Paths::below(root);
    let store = Store::open(paths.database_file()).unwrap();
    let (tx, messages) = mpsc::unbounded_channel();
    let mut session = Session::new(&Config::default(), paths, store, places, tx);
    session.open_sheet = |_| Ok(());
    (session, messages)
}

/// An executable shell script in `dir`. Returns its path for a helper program.
pub(crate) fn script(dir: &Path, name: &str, body: &str) -> String {
    use std::os::unix::fs::PermissionsExt;
    let path = dir.join(name);
    std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path.display().to_string()
}

async fn next(messages: &mut mpsc::UnboundedReceiver<Msg>) -> Msg {
    tokio::time::timeout(Duration::from_secs(20), messages.recv())
        .await
        .unwrap()
        .unwrap()
}

fn key(code: KeyCode) -> Event {
    Event::Key(KeyEvent::new(code, KeyModifiers::NONE))
}

fn mouse(kind: MouseEventKind) -> Event {
    Event::Mouse(MouseEvent {
        kind,
        column: 1,
        row: 1,
        modifiers: KeyModifiers::NONE,
    })
}
