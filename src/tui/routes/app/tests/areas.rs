//! The state of the protected areas: `r` and `ga`, the fetches of this run, the pause and the
//! reload after the store write.

use std::time::{Duration, Instant};

use super::*;

#[test]
fn r_asks_for_the_track_of_the_view() {
    let mut app = app();
    app.select(2);
    let id = app.selected().unwrap().id;
    assert_eq!(
        app.apply(Action::FetchAreas),
        Some(Command::FetchAreas {
            id,
            kind: TrackKind::Tracked
        })
    );
    app.view = View::Planned;
    assert_eq!(
        app.apply(Action::FetchAreas),
        Some(Command::FetchAreas {
            id,
            kind: TrackKind::Planned
        })
    );
    // A planned adventure has no tracked track.
    app.select(0);
    app.view = View::Tracked;
    assert_eq!(app.apply(Action::FetchAreas), None);
    let error = app.status.error.clone().unwrap();
    assert!(
        error.starts_with("No tracked track, so no areas."),
        "{error}"
    );
}

#[test]
fn a_fetch_marks_its_track_and_r_waits_for_the_pause() {
    let mut app = app();
    let id = app.adventures[0].id;
    let key = (id, TrackKind::Planned);
    let now = Instant::now();
    assert!(!app.areas.waits(now));
    app.areas.start(key, now);
    assert!(app.areas.asked.contains(&key));
    assert!(app.areas.waits(now + Duration::from_secs(5)));
    assert!(!app.areas.waits(now + AREA_PAUSE));
    app.areas
        .ended((id, TrackKind::Tracked), Some("other".to_owned()));
    assert_eq!(
        app.areas.loading,
        Some(key),
        "another track does not end the fetch"
    );
    app.areas.ended(key, Some("no network".to_owned()));
    assert_eq!(app.areas.loading, None);
    assert_eq!(app.areas.error_of(key), Some("no network"));
    app.areas.ended((id, TrackKind::Tracked), None);
    assert_eq!(app.areas.error_of(key), Some("no network"));
    app.areas.ended(key, None);
    assert_eq!(app.areas.error_of(key), None);
    // New tracks ask again.
    app.drop_shapes(id);
    assert!(!app.areas.asked.contains(&key));
}

#[test]
fn the_reload_after_the_store_write_keeps_the_selection_and_the_details() {
    let mut app = app();
    app.select(2);
    app.pane = Pane::Details;
    app.detail_cursor = 2;
    app.detail_scroll = 5;
    let selected = app.selected().unwrap().id;
    let adventures = app.adventures.clone();
    app.areas_stored(adventures);
    assert_eq!(app.selected().unwrap().id, selected);
    assert_eq!((app.detail_cursor, app.detail_scroll), (2, 5));
}
