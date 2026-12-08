//! The shared session: the tabs, the loop on a `TestBackend`, the picture store and the links
//! between the tabs. No test touches the terminal or a real service. The sessions of the tabs
//! have their own tests.

mod command;
mod command_actions;
mod command_delete;
mod event_loop;
mod links;
mod prefix;
mod tabs;
mod transport_links;
mod wakes;

use std::{
    path::Path,
    time::{Duration, SystemTime},
};

use crossterm::event::MouseEvent;
use ratatui::{Terminal, backend::TestBackend};
use tuilibr::{pictures::kitty::answers::Answer, time::MinuteClock};

use super::{event_loop::needs_draw, *};
use crate::{
    model::{Adventure, AdventureId, ListId, Track},
    tui::{
        frame,
        gear::app::{Pane, tests::library},
        routes::app::tests::adventures,
        session::gear::tests::{
            InPlace,
            editor::{add_line, control_g, prompt_text},
        },
    },
};

/// The recorded answer of Open-Meteo for one place.
const ONE_PLACE: &str = include_str!("../../../meteo/fixtures/leipzig.json");

/// The default config without a file picker, so no test starts yazi.
fn config() -> Config {
    let mut config = Config::default();
    "none".clone_into(&mut config.routes.file_picker);
    config
}

/// A session on a tempdir with the test library and no places, so no fetch starts.
fn session_on(dir: &Path, start: Start) -> (Session, mpsc::UnboundedReceiver<Msg>) {
    let paths = Paths::below(dir);
    let store = Store::open(paths.database_file()).unwrap();
    let (tx, messages) = mpsc::unbounded_channel();
    let data = (library(), Vec::new(), Vec::new());
    let mut session = Session::new(&config(), paths, store, data, start, tx);
    // No test asks Open-Meteo for the forecast of an adventure.
    session.routes.forecast_site = None;
    // No test reads the offline file.
    session.routes.use_offline(None);
    session.weather.offline = None;
    (session, messages)
}

fn session() -> (tempfile::TempDir, Session) {
    let dir = tempfile::tempdir().unwrap();
    let (session, _messages) = session_on(dir.path(), Start::without_kitty());
    (dir, session)
}

fn key(code: KeyCode) -> Event {
    Event::Key(KeyEvent::new(code, KeyModifiers::NONE))
}

fn shift(character: char) -> Event {
    Event::Key(KeyEvent::new(KeyCode::Char(character), KeyModifiers::SHIFT))
}

fn click(column: u16, row: u16) -> Event {
    Event::Mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column,
        row,
        modifiers: KeyModifiers::NONE,
    })
}

fn mouse(kind: MouseEventKind) -> Event {
    Event::Mouse(MouseEvent {
        kind,
        column: 1,
        row: 1,
        modifiers: KeyModifiers::NONE,
    })
}

/// One read of the terminal with `events` and no answer.
fn read(events: Vec<Event>) -> Filtered {
    Filtered {
        events,
        answers: Vec::new(),
    }
}

/// The text of the screen after one draw of the current tab.
fn drawn(session: &mut Session) -> String {
    let mut terminal = Terminal::new(TestBackend::new(100, 30)).unwrap();
    session.draw_frame(&mut terminal).unwrap();
    frame::buffer::text(terminal.backend().buffer())
}

/// The test library, no places, and the invented adventures. `Ridge Trail` (1) and
/// `Valley Walk` (3) use the list `Bavarian Forest` (1).
fn linked_adventures() -> Vec<Adventure> {
    let mut adventures = adventures();
    adventures[0].list_id = Some(ListId(1));
    adventures[2].list_id = Some(ListId(1));
    adventures
}

/// Writes the invented adventures with their ids into the store below `dir`, and loads them
/// back. The tab change loads the adventures from the store, so they must be there. The plain
/// connection turns the foreign keys off, so a packing list needs no stored list.
fn stored(dir: &tempfile::TempDir, adventures: &[Adventure]) -> (Store, Vec<Adventure>) {
    let paths = Paths::below(dir.path());
    let store = Store::open(paths.database_file()).unwrap();
    let connection = rusqlite::Connection::open(paths.database_file()).unwrap();
    connection
        .execute_batch("PRAGMA foreign_keys=OFF;")
        .unwrap();
    for adventure in adventures {
        connection
            .execute(
                "INSERT INTO adventures (id, name, status, start_date, end_date, region, notes,
                     list_id, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, '2026-01-01T00:00:00Z',
                     '2026-01-01T00:00:00Z')",
                rusqlite::params![
                    adventure.id.0,
                    adventure.name,
                    adventure.status.key(),
                    adventure.start_date.map(|day| day.to_string()),
                    adventure.end_date.map(|day| day.to_string()),
                    adventure.region,
                    adventure.notes,
                    adventure.list_id.map(|list| list.0),
                ],
            )
            .unwrap();
        for track in &adventure.tracks {
            store_track(&connection, adventure.id, track);
        }
        for link in &adventure.links {
            connection
                .execute(
                    "INSERT INTO adventure_links (adventure_id, label, url, position)
                     VALUES (?1, ?2, ?3, ?4)",
                    rusqlite::params![adventure.id.0, link.label, link.url, link.position],
                )
                .unwrap();
        }
    }
    let loaded = store.adventures().unwrap();
    (store, loaded)
}

/// Writes one invented track with an empty GPX file.
fn store_track(connection: &rusqlite::Connection, id: AdventureId, track: &Track) {
    let stats = &track.stats;
    connection
        .execute(
            "INSERT INTO tracks (adventure_id, kind, source, file_names, gpx, distance_m,
                 ascent_m, descent_m, min_ele_m, max_ele_m, total_s, moving_s, start_lat,
                 start_lon, end_lat, end_lon, min_lat, min_lon, max_lat, max_lon, imported_at)
             VALUES (?1, ?2, 'other', ?3, x'', ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14,
                 ?15, ?16, ?17, ?18, '2026-01-01T00:00:00Z')",
            rusqlite::params![
                id.0,
                track.kind.key(),
                track.file_names.join("\n"),
                stats.distance_m,
                stats.ascent_m,
                stats.descent_m,
                stats.lowest_m,
                stats.highest_m,
                stats.total_s,
                stats.moving_s,
                stats.start.latitude,
                stats.start.longitude,
                stats.end.latitude,
                stats.end.longitude,
                stats.south_west.latitude,
                stats.south_west.longitude,
                stats.north_east.latitude,
                stats.north_east.longitude,
            ],
        )
        .unwrap();
}

/// A session on a tempdir with the test library, no places and `adventures` in the store.
fn session_with(
    dir: &tempfile::TempDir,
    adventures: &[Adventure],
) -> (Session, mpsc::UnboundedReceiver<Msg>) {
    let paths = Paths::below(dir.path());
    let (store, adventures) = stored(dir, adventures);
    let (tx, messages) = mpsc::unbounded_channel();
    let data = (library(), Vec::new(), adventures);
    let mut session = Session::new(&config(), paths, store, data, Start::without_kitty(), tx);
    // No test asks Open-Meteo for the forecast of an adventure.
    session.routes.forecast_site = None;
    // No test reads the offline file.
    session.routes.use_offline(None);
    session.weather.offline = None;
    (session, messages)
}

fn press(session: &mut Session, keys: &str) {
    for character in keys.chars() {
        assert!(!session.on_event(&key(KeyCode::Char(character))));
    }
}
