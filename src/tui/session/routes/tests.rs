//! The session of the Routes tab on a temporary store with the invented GPX fixtures.

use crossterm::event::{KeyEvent, MouseButton, MouseEvent};

use super::*;
use crate::{
    model::{AdventureTarget, TrackDraft, TrackSource},
    paths::Paths,
    tracks::stats,
    tui::routes::app::Mode,
};

const PLANNED: &str = include_str!("../../../tracks/fixtures/planned.gpx");
const DAY_ONE: &str = include_str!("../../../tracks/fixtures/tracked_day1.gpx");

/// A track draft of a fixture, with its stats.
fn draft(kind: TrackKind, gpx: &[u8]) -> TrackDraft {
    let segments = file::segments(&file::read(gpx).unwrap());
    TrackDraft {
        kind,
        source: TrackSource::Other,
        file_names: vec!["fixture.gpx".to_owned()],
        gpx: gpx.to_vec(),
        stats: stats::of_segments(&segments, kind == TrackKind::Tracked).unwrap(),
        days: None,
        region: None,
        link: None,
    }
}

/// A store with one adventure that has both tracks of the fixtures, and a second adventure
/// whose planned file does not parse. The second adventure is the first entry of the list.
fn session(dir: &tempfile::TempDir) -> Session {
    let store = Store::open(Paths::below(dir.path()).database_file()).unwrap();
    let ridge = store
        .save_track(
            &AdventureTarget::New("Ridge".to_owned()),
            &draft(TrackKind::Planned, PLANNED.as_bytes()),
        )
        .unwrap();
    store
        .save_track(
            &AdventureTarget::Existing(ridge),
            &draft(TrackKind::Tracked, DAY_ONE.as_bytes()),
        )
        .unwrap();
    let mut broken = draft(TrackKind::Planned, PLANNED.as_bytes());
    broken.gpx = b"not a gpx file".to_vec();
    store
        .save_track(&AdventureTarget::New("Broken".to_owned()), &broken)
        .unwrap();
    let adventures = store.adventures().unwrap();
    Session::new(&Config::default(), store, adventures)
}

fn key(code: KeyCode) -> Event {
    Event::Key(KeyEvent::from(code))
}

#[test]
fn a_track_that_does_not_load_shows_its_error_and_loads_no_more() {
    let dir = tempfile::tempdir().unwrap();
    let session = session(&dir);
    let broken = session.app.selected().unwrap().id;
    assert_eq!(session.app.adventures[1].id, broken);
    let error = session.app.status.error.clone().unwrap();
    assert!(
        error.starts_with("The planned track does not load: "),
        "{error}"
    );
    assert_eq!(session.app.shapes[&broken], Shapes::default());
}

#[test]
fn the_shapes_of_an_adventure_load_when_the_cursor_reaches_it() {
    let dir = tempfile::tempdir().unwrap();
    let mut session = session(&dir);
    assert!(!session.on_event(&key(KeyCode::Char('j'))));
    let ridge = session.app.selected().unwrap().clone();
    assert_eq!(ridge.name, "Ridge");
    let shapes = &session.app.shapes[&ridge.id];
    assert_eq!(shapes.planned.as_ref().unwrap().lines[0].len(), 5);
    assert_eq!(shapes.tracked.as_ref().unwrap().series.len(), 5);
    // The error of the broken file cleared with the key.
    assert_eq!(session.app.status.error, None);
}

#[test]
fn the_keys_go_to_the_filter_the_help_and_the_app() {
    let dir = tempfile::tempdir().unwrap();
    let mut session = session(&dir);
    assert!(!session.takes_letters());
    session.on_event(&key(KeyCode::Char('/')));
    assert!(session.takes_letters());
    session.on_event(&key(KeyCode::Char('q')));
    assert_eq!(session.app.filter.text(), "q");
    session.on_event(&key(KeyCode::Esc));
    session.on_event(&key(KeyCode::Char('?')));
    assert_eq!(session.app.mode(), Mode::Help);
    session.on_event(&key(KeyCode::Char('z')));
    assert_eq!(session.app.mode(), Mode::Normal);
    let mut release = KeyEvent::from(KeyCode::Char('j'));
    release.kind = KeyEventKind::Release;
    session.on_event(&Event::Key(release));
    assert_eq!(session.app.cursor, 0);
    session.on_event(&Event::FocusGained);
    session.on_event(&key(KeyCode::Char('g')));
    session.left_tab();
    session.on_event(&key(KeyCode::Char('G')));
    session.on_event(&key(KeyCode::Char('g')));
    assert_eq!(session.app.cursor, 1, "a reset drops the first g");
    assert!(session.on_event(&key(KeyCode::Char('q'))));
    assert!(session.on_event(&Event::Key(KeyEvent::new(
        KeyCode::Char('c'),
        KeyModifiers::CONTROL
    ))));
}

#[test]
fn a_click_reaches_the_app() {
    let dir = tempfile::tempdir().unwrap();
    let mut session = session(&dir);
    session.app.mouse.layout.screen = ratatui::layout::Rect::new(0, 0, 80, 24);
    session.app.mouse.layout.details = ratatui::layout::Rect::new(40, 0, 40, 20);
    session.on_event(&Event::Mouse(MouseEvent {
        kind: crossterm::event::MouseEventKind::Down(MouseButton::Left),
        column: 50,
        row: 5,
        modifiers: KeyModifiers::NONE,
    }));
    assert_eq!(session.app.pane, crate::tui::routes::app::Pane::Details);
}
