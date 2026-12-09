//! The session of the Transport tab on a temporary store and the test server with the invented
//! plan of `src/transit/fixtures/plan.json` and invented hits of the geocoder. No test asks
//! Transitous, and no test opens a browser.

mod adventure;
mod keys;
mod search;
mod sheet;

use std::{cell::RefCell, io};

use crossterm::event::{KeyEvent, MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::Rect;

use crossterm::event::{KeyCode, KeyModifiers};

use super::*;
use crate::{
    http::server::{Reply, Server},
    model::{AdventureTarget, TrackDraft, TrackKind, TrackSource},
    paths::Paths,
    tracks::{file, stats},
    transit::booking,
};

const PLANNED: &str = include_str!("../../../../tracks/fixtures/planned.gpx");
const PLAN: &str = include_str!("../../../../transit/fixtures/plan.json");

thread_local! {
    /// The URLs that `record_open` got, in place of a browser.
    static OPENED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// Records the URL and opens nothing.
#[expect(
    clippy::unnecessary_wraps,
    reason = "the opener of the session returns a result"
)]
fn record_open(url: &str) -> io::Result<()> {
    OPENED.with(|opened| opened.borrow_mut().push(url.to_owned()));
    Ok(())
}

/// The URLs that the session opened since the last call.
fn opened() -> Vec<String> {
    OPENED.with(RefCell::take)
}

/// A starred place, home.
fn home() -> Place {
    Place {
        latitude: 51.3,
        longitude: 12.3,
        name: Some("Ashford".to_owned()),
        country: None,
        starred: true,
    }
}

/// A store with one planned adventure from 18 to 20 May 2026 with the planned fixture track, and
/// the session in UTC at noon on 10 May 2026 on it with home and the recorder of the URLs.
fn session(dir: &tempfile::TempDir) -> (Session, mpsc::UnboundedReceiver<Msg>, AdventureId) {
    let store = Store::open(Paths::below(dir.path()).database_file()).unwrap();
    let segments = file::segments(&file::read(PLANNED.as_bytes()).unwrap());
    let draft = TrackDraft {
        kind: TrackKind::Planned,
        source: TrackSource::Other,
        file_names: vec!["fixture.gpx".to_owned()],
        gpx: PLANNED.as_bytes().to_vec(),
        stats: stats::of_segments(&segments, false).unwrap(),
        days: Vec::new(),
        region: Some("Fernhill".to_owned()),
        link: None,
    };
    let id = store
        .save_track(&AdventureTarget::New("Ridge".to_owned()), &draft)
        .unwrap();
    let days = (
        jiff::civil::date(2026, 5, 18),
        jiff::civil::date(2026, 5, 20),
    );
    store.set_dates(id, Some(days)).unwrap();
    let adventures = store.adventures().unwrap();
    let (tx, messages) = mpsc::unbounded_channel();
    let sheets = dir.path().join("sheets");
    let mut session = Session::new(&Config::default(), store, adventures.clone(), tx, sheets);
    session.app.zone = TimeZone::UTC;
    session.app.clock = || "2026-05-10T12:00:00Z".parse().unwrap();
    session.open_url = record_open;
    session.open_sheet = |_| Ok(());
    session.share(&adventures, &[home()], &[]);
    opened();
    (session, messages, id)
}

/// Waits for the next message of a task and hands it to the session.
async fn settle(session: &mut Session, messages: &mut mpsc::UnboundedReceiver<Msg>) -> bool {
    let message = tokio::time::timeout(Duration::from_secs(20), messages.recv())
        .await
        .unwrap()
        .unwrap();
    session.on_message(message)
}

fn key(code: KeyCode) -> Event {
    Event::Key(KeyEvent::from(code))
}

/// Presses each character as a key.
fn press(session: &mut Session, characters: &str) {
    for character in characters.chars() {
        session.on_event(&key(KeyCode::Char(character)));
    }
}

/// Clears the field with the focus of the search and types `text`.
fn type_text(session: &mut Session, text: &str) {
    session.on_event(&Event::Key(KeyEvent::new(
        KeyCode::Char('u'),
        KeyModifiers::CONTROL,
    )));
    press(session, text);
}

/// One hit of the geocoder: the stop Fernhill.
const ONE_HIT: &str = r#"[{"type": "STOP", "name": "Fernhill", "lat": 50.25, "lon": 11.5,
    "areas": [{"name": "Example Region", "default": true}]}]"#;
/// Two stops of Transitous: one near the start of the planned track, one near its end.
const STOPS: &str = r#"[
    {"name": "Ridge Village Station", "lat": 50.921, "lon": 10.341},
    {"name": "Ridge Foot", "lat": 50.901, "lon": 10.301}]"#;

/// The test server with the plan, the stops and the geocoder with `hits`, and the session on
/// it.
async fn serve(session: &mut Session, hits: &'static str) -> Server {
    let server = Server::start(vec![
        ("/api/v1/plan", Reply::ok(PLAN)),
        ("/api/v1/reverse-geocode", Reply::ok(STOPS)),
        ("/api/v1/geocode", Reply::ok(hits)),
    ])
    .await;
    session.site = server.base().to_owned();
    server
}

/// `s`, the line, then Enter.
fn search(session: &mut Session, line: &str) {
    press(session, "s");
    type_text(session, line);
    session.on_event(&key(KeyCode::Enter));
}

/// The id, the adventure and the presence of the way back of each stored transport.
fn stored(session: &Session) -> Vec<(i64, Option<AdventureId>, bool)> {
    session
        .store
        .transports()
        .unwrap()
        .into_iter()
        .map(|transport| {
            (
                transport.id.0,
                transport.adventure,
                transport.back.is_some(),
            )
        })
        .collect()
}
