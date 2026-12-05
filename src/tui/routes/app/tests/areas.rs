//! The state of the protected areas: `r` and `za`, the fetches of this run, the pause and the
//! reload after the store write.

use std::time::{Duration, Instant};

use super::*;

/// `r` with the focus on the box `target` of the details.
fn fetch_in(app: &mut App, target: DetailBox) -> Option<Command> {
    app.pane = Pane::Details;
    app.focus(target);
    app.apply(Action::Fetch)
}

#[test]
fn r_asks_for_the_track_of_the_view() {
    let mut app = app();
    app.select(2);
    let id = app.selected().unwrap().id;
    assert_eq!(
        fetch_in(&mut app, DetailBox::Areas),
        Some(Command::Fetch {
            id,
            kind: TrackKind::Tracked
        })
    );
    app.view = View::Planned;
    assert_eq!(
        fetch_in(&mut app, DetailBox::Pois),
        Some(Command::Fetch {
            id,
            kind: TrackKind::Planned
        })
    );
    // A planned adventure has no tracked track.
    app.select(0);
    app.view = View::Tracked;
    assert_eq!(fetch_in(&mut app, DetailBox::Areas), None);
    let error = app.status.error.clone().unwrap();
    assert!(
        error.starts_with("No tracked track, so no areas and no POIs."),
        "{error}"
    );
}

#[test]
fn r_works_only_in_the_boxes_of_the_areas_and_of_the_pois() {
    let mut app = app();
    app.select(2);
    let id = app.selected().unwrap().id;
    let fetch = Some(Command::Fetch {
        id,
        kind: TrackKind::Tracked,
    });
    inside(&mut app, DetailBox::Pois);
    assert_eq!(app.apply(Action::Fetch), fetch);
    inside(&mut app, DetailBox::Areas);
    assert_eq!(app.apply(Action::Fetch), fetch);
    for target in [DetailBox::Map, DetailBox::Links, DetailBox::Notes] {
        assert_eq!(fetch_in(&mut app, target), None, "{target:?}");
    }
    inside(&mut app, DetailBox::Map);
    assert_eq!(app.apply(Action::Fetch), None);
    app.focus_adventures();
    assert_eq!(app.apply(Action::Fetch), None);
    assert_eq!(app.status.error, None);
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
    assert!(!app.areas.waits(now + FETCH_PAUSE));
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
    app.detail_box = DetailBox::Links;
    app.in_box = true;
    app.detail_scroll = 5;
    let selected = app.selected().unwrap().id;
    let adventures = app.adventures.clone();
    app.areas_stored(adventures);
    assert_eq!(app.selected().unwrap().id, selected);
    assert_eq!(
        (app.detail_box, app.in_box, app.detail_scroll),
        (DetailBox::Links, true, 5)
    );
}

#[test]
fn z_l_shows_the_legend_and_says_when_the_map_has_nothing_to_name() {
    let mut app = app();
    assert!(!app.legend);
    app.apply(Action::ToggleLegend);
    assert!(app.legend);
    assert_eq!(app.status.text, "legend: shown on the map");
    app.apply(Action::ToggleLegend);
    assert!(!app.legend);
    assert_eq!(app.status.text, "legend: hidden");
    // Without the overlay and without POIs, the legend has no entry.
    app.apply(Action::ToggleAreas);
    app.apply(Action::ToggleLegend);
    assert!(
        app.status.text.contains("nothing to name"),
        "{}",
        app.status.text
    );
}

#[test]
fn z_l_says_so_for_a_track_abroad() {
    let mut app = app();
    let id = app.selected().unwrap().id;
    for adventure in app
        .adventures
        .iter_mut()
        .filter(|adventure| adventure.id == id)
    {
        for track in &mut adventure.tracks {
            track.stats.south_west = Coordinate {
                latitude: 46.5,
                longitude: 7.5,
            };
            track.stats.north_east = Coordinate {
                latitude: 46.6,
                longitude: 7.6,
            };
        }
    }
    app.apply(Action::ToggleLegend);
    assert!(
        app.status.text.contains("nothing to name"),
        "{}",
        app.status.text
    );
}
