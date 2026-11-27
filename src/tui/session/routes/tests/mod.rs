//! The session of the Routes tab on a temporary store with the invented GPX fixtures.

mod areas;
mod edits;
mod import;
mod links;
mod map;
mod planners;
mod pois;
mod view;

use crossterm::event::{KeyEvent, MouseButton, MouseEvent};

use std::time::Duration;

use super::*;
use crate::{
    model::{AdventureTarget, TrackDraft, TrackSource},
    paths::Paths,
    tracks::stats,
    tui::routes::app::Mode,
};

const PLANNED: &str = include_str!("../../../../tracks/fixtures/planned.gpx");
const DAY_ONE: &str = include_str!("../../../../tracks/fixtures/tracked_day1.gpx");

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
fn session(dir: &tempfile::TempDir) -> (Session, mpsc::UnboundedReceiver<Msg>) {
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
    let (tx, messages) = mpsc::unbounded_channel();
    let mut session = Session::new(
        &Config::default(),
        store,
        adventures,
        tx,
        dir.path().join("tiles"),
    );
    // No test asks the BfN or Overpass. The tests of the areas set the test server.
    session.area_sites = None;
    session.poi_site = None;
    (session, messages)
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

#[tokio::test]
async fn a_track_that_does_not_load_keeps_its_error_and_loads_no_more() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages) = session(&dir);
    let broken = session.app.selected().unwrap().id;
    assert_eq!(session.app.adventures[1].id, broken);
    assert!(session.app.loading.contains(&broken));
    assert!(!session.app.shapes.contains_key(&broken));
    assert!(settle(&mut session, &mut messages).await);
    let error = session.app.status.error.clone().unwrap();
    assert!(
        error.starts_with("The planned track does not load: "),
        "{error}"
    );
    let shapes = &session.app.shapes[&broken];
    assert!(shapes.error(TrackKind::Planned).is_some());
    assert_eq!(shapes.planned, None);
    assert!(session.app.loading.is_empty());
    session.on_event(&key(KeyCode::Char('k')));
    assert!(session.app.loading.is_empty(), "no second load");
    messages.try_recv().unwrap_err();
}

#[tokio::test]
async fn the_shapes_of_an_adventure_load_when_the_cursor_reaches_it() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages) = session(&dir);
    settle(&mut session, &mut messages).await;
    assert!(!session.on_event(&key(KeyCode::Char('j'))));
    let ridge = session.app.selected().unwrap().clone();
    assert_eq!(ridge.name, "Ridge");
    assert!(session.app.loading.contains(&ridge.id));
    settle(&mut session, &mut messages).await;
    let shapes = &session.app.shapes[&ridge.id];
    assert_eq!(shapes.planned.as_ref().unwrap().lines[0].len(), 5);
    assert_eq!(shapes.tracked.as_ref().unwrap().series.len(), 5);
    assert_eq!(shapes.error(TrackKind::Tracked), None);
    // The error of the broken file cleared with the key.
    assert_eq!(session.app.status.error, None);
}

#[tokio::test]
async fn a_result_after_the_user_moved_on_goes_into_the_cache() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages) = session(&dir);
    let broken = session.app.selected().unwrap().id;
    session.on_event(&key(KeyCode::Char('j')));
    let ridge = session.app.selected().unwrap().id;
    // One task runs at a time. The key starts no task for the adventure that it reaches.
    assert_eq!(session.app.loading.len(), 1);
    assert!(session.app.loading.contains(&broken));
    settle(&mut session, &mut messages).await;
    // The broken file belongs to an adventure that the user left: no error in the message row.
    assert_eq!(session.app.status.error, None);
    assert!(session.app.shapes.contains_key(&broken));
    // The end of the task starts the load of the selected adventure.
    assert!(session.app.loading.contains(&ridge));
    settle(&mut session, &mut messages).await;
    assert!(session.app.shapes.contains_key(&broken));
    assert!(session.app.shapes.contains_key(&ridge));
    assert!(session.app.loading.is_empty());
}

#[tokio::test]
async fn a_late_result_does_not_start_a_second_load_of_the_selected_adventure() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages) = session(&dir);
    let selected = session.app.selected().unwrap().id;
    let late = Msg::ShapesLoaded {
        id: AdventureId(99),
        shapes: Shapes::default(),
    };
    assert!(session.on_message(late));
    assert!(session.app.shapes.contains_key(&AdventureId(99)));
    assert!(session.app.loading.contains(&selected));
    settle(&mut session, &mut messages).await;
    messages.try_recv().unwrap_err();
}

#[tokio::test]
async fn an_adventure_without_tracks_has_empty_shapes_at_once() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages) = session(&dir);
    settle(&mut session, &mut messages).await;
    let id = session.app.selected().unwrap().id;
    session.app.shapes.remove(&id);
    session.app.adventures[1].tracks.clear();
    session.follow_selection();
    assert_eq!(session.app.shapes[&id], Shapes::default());
    assert!(session.app.loading.is_empty());
}

#[tokio::test]
async fn another_message_changes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages) = session(&dir);
    assert!(!session.on_message(Msg::FetchEnded(1)));
}

#[tokio::test]
async fn the_keys_go_to_the_filter_the_help_and_the_app() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages) = session(&dir);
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

#[tokio::test]
async fn a_click_reaches_the_app() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages) = session(&dir);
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

/// Presses the keys of the list: `M`, then `j` or `k` to the target, then Enter.
fn press(session: &mut Session, characters: &str) {
    for character in characters.chars() {
        session.on_event(&key(KeyCode::Char(character)));
    }
}

/// The session on the list "Broken" (planned, no tracks that load), "Ridge" (both tracks).
/// Both have a planned track, so the question has two answers.
#[tokio::test]
async fn m_merges_the_selected_adventure_and_keeps_the_cursor_on_the_target() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages) = session(&dir);
    settle(&mut session, &mut messages).await;
    let broken = session.app.selected().unwrap().id;
    press(&mut session, "Mj");
    assert_eq!(session.app.mode(), Mode::Merge);
    assert!(session.takes_letters());
    session.on_event(&key(KeyCode::Enter));
    assert!(session.app.merge_asks());
    let ridge = session.app.selected().unwrap().id;
    session.on_event(&key(KeyCode::Char('y')));
    assert_eq!(session.app.status.text, "merged \"Broken\" into \"Ridge\"");
    assert_eq!(session.app.status.error, None);
    assert_eq!(session.app.mode(), Mode::Normal);
    assert_eq!(session.app.adventures.len(), 1);
    assert_eq!(session.app.selected().unwrap().id, ridge);
    assert!(session.app.adventure_by_id(broken).is_none());
    assert_eq!(session.store.adventures().unwrap().len(), 1);
    // The task of the cursor move started before the merge, so its result drops. A second task
    // loads the shapes of the target again.
    assert!(session.app.stale.contains(&ridge));
    settle(&mut session, &mut messages).await;
    assert!(session.app.loading.contains(&ridge));
    settle(&mut session, &mut messages).await;
    assert!(session.app.shapes.contains_key(&ridge));
}

/// A stored trip of one direction, with no legs.
fn trip_draft(direction: crate::model::Direction) -> crate::model::TripDraft {
    let departure = "2026-05-18T05:00:00Z";
    crate::model::TripDraft {
        direction,
        origin: "Ashford".to_owned(),
        destination: "Fernhill".to_owned(),
        itinerary: crate::model::Itinerary {
            departure: departure.parse().unwrap(),
            arrival: departure.parse().unwrap(),
            transfers: 0,
            legs: Vec::new(),
        },
        json: "{}".to_owned(),
    }
}

#[tokio::test]
async fn a_merge_moves_the_trips_in_memory_without_a_change_of_the_tab() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages) = session(&dir);
    settle(&mut session, &mut messages).await;
    let broken = session.app.selected().unwrap().id;
    let outbound = crate::model::Direction::Outbound;
    session
        .store
        .save_trip(broken, &trip_draft(outbound))
        .unwrap();
    session.reload_trips();
    assert_eq!(session.app.trips.len(), 1);
    press(&mut session, "Mj");
    session.on_event(&key(KeyCode::Enter));
    session.on_event(&key(KeyCode::Char('y')));
    assert_eq!(session.app.status.error, None);
    let ridge = session.app.selected().unwrap().id;
    let trips: Vec<_> = session
        .app
        .trips
        .iter()
        .map(|trip| trip.adventure)
        .collect();
    assert_eq!(trips, [ridge]);
}

#[tokio::test]
async fn an_adventure_removal_drops_its_trips_in_memory() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages) = session(&dir);
    settle(&mut session, &mut messages).await;
    let broken = session.app.selected().unwrap().id;
    session
        .store
        .save_trip(broken, &trip_draft(crate::model::Direction::Return))
        .unwrap();
    session.reload_trips();
    assert_eq!(session.app.trips.len(), 1);
    session.edit(&crate::tui::routes::app::Edit::RemoveAdventure(broken));
    assert!(session.app.trips.is_empty());
}

#[tokio::test]
async fn o_keeps_the_planned_track_of_the_adventure_that_goes_away() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages) = session(&dir);
    settle(&mut session, &mut messages).await;
    press(&mut session, "Mj");
    session.on_event(&key(KeyCode::Enter));
    session.on_event(&key(KeyCode::Char('o')));
    assert_eq!(session.app.status.error, None);
    let merged = session.app.selected().unwrap().clone();
    assert_eq!(merged.name, "Ridge");
    let bytes = session
        .store
        .track_file(merged.id, TrackKind::Planned)
        .unwrap()
        .unwrap();
    // The planned file of "Broken" replaced the planned file of "Ridge".
    assert_eq!(bytes, b"not a gpx file");
}

#[tokio::test]
async fn a_cancel_at_each_step_changes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages) = session(&dir);
    settle(&mut session, &mut messages).await;
    press(&mut session, "M");
    session.on_event(&key(KeyCode::Esc));
    assert_eq!(session.app.mode(), Mode::Normal);
    press(&mut session, "Mj");
    session.on_event(&key(KeyCode::Enter));
    assert!(session.app.merge_asks());
    // A key without a meaning keeps the question.
    press(&mut session, "x");
    assert!(session.app.merge_asks());
    session.on_event(&key(KeyCode::Esc));
    assert_eq!(session.app.mode(), Mode::Normal);
    assert_eq!(session.app.adventures.len(), 2);
    assert_eq!(session.store.adventures().unwrap().len(), 2);
    // Enter on the adventure itself does nothing.
    press(&mut session, "M");
    session.on_event(&key(KeyCode::Enter));
    assert!(session.app.merging() && !session.app.merge_asks());
}

#[tokio::test]
async fn a_merge_error_shows_in_red_and_changes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages) = session(&dir);
    settle(&mut session, &mut messages).await;
    let broken = session.app.selected().unwrap().id;
    let ridge = session.app.adventures[0].id;
    // The store merged the two behind the back of the list, so the adventure is gone.
    let (from, into) = (
        session.app.adventure_by_id(broken).unwrap().clone(),
        session.app.adventure_by_id(ridge).unwrap().clone(),
    );
    merge::merge(
        &session.store,
        &from,
        &into,
        KeepPlanned::Into,
        &TimeZone::UTC,
    )
    .unwrap();
    press(&mut session, "Mj");
    session.on_event(&key(KeyCode::Enter));
    session.on_event(&key(KeyCode::Char('y')));
    let error = session.app.status.error.clone().unwrap();
    assert!(error.starts_with("The merge failed: "), "{error}");
    assert_eq!(session.app.adventures.len(), 2);
    assert_eq!(session.app.selected().unwrap().id, ridge);
    assert_eq!(session.app.mode(), Mode::Normal);
}

#[tokio::test]
async fn the_result_of_a_task_that_started_before_the_merge_is_dropped() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages) = session(&dir);
    let broken = session.app.selected().unwrap().id;
    assert!(session.app.loading.contains(&broken));
    session.app.drop_shapes(broken);
    assert!(session.app.stale.contains(&broken));
    // The old result: marked shapes that must not reach the cache.
    let old = Shapes {
        planned: Some(crate::tui::routes::app::tests::shape(3, 1.0)),
        ..Shapes::default()
    };
    assert!(session.on_message(Msg::ShapesLoaded {
        id: broken,
        shapes: old
    }));
    assert!(session.app.stale.is_empty());
    assert!(!session.app.shapes.contains_key(&broken));
    // A second task loads the adventure again.
    assert!(session.app.loading.contains(&broken));
    settle(&mut session, &mut messages).await;
    assert!(session.app.shapes.contains_key(&broken));
}

#[tokio::test]
async fn the_wheel_over_the_details_does_not_move_the_pick() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages) = session(&dir);
    settle(&mut session, &mut messages).await;
    press(&mut session, "M");
    session.app.mouse.layout.screen = ratatui::layout::Rect::new(0, 0, 100, 40);
    session.app.mouse.layout.details = ratatui::layout::Rect::new(50, 0, 40, 30);
    session.app.mouse.layout.adventures = ratatui::layout::Rect::new(0, 0, 40, 30);
    let wheel = |column| {
        Event::Mouse(MouseEvent {
            kind: crossterm::event::MouseEventKind::ScrollDown,
            column,
            row: 5,
            modifiers: KeyModifiers::NONE,
        })
    };
    session.on_event(&wheel(60));
    assert_eq!(session.app.cursor, 0);
    session.on_event(&wheel(5));
    assert_eq!(session.app.cursor, 1);
}
