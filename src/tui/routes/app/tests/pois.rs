//! The POIs below the map: the stops of the cursor, Enter and Esc, `og`, and the end of the
//! focus on another adventure.

use super::*;
use crate::model::{Poi, PoiCategory};

fn poi(osm_id: &str, at_m: u32, latitude: f64) -> Poi {
    Poi {
        osm_id: osm_id.to_owned(),
        category: PoiCategory::DrinkingWater,
        name: Some(format!("Invented Spring {osm_id}")),
        at: Coordinate {
            latitude,
            longitude: 10.05,
        },
        at_m,
        off_m: 90,
        opening_hours: None,
    }
}

/// The app on Ridge Trail with two POIs on its tracked track, the details focused.
fn on_ridge() -> App {
    let mut app = app();
    app.adventures[0]
        .tracks
        .iter_mut()
        .find(|track| track.kind == TrackKind::Tracked)
        .unwrap()
        .pois = vec![poi("node/1", 1200, 50.05), poi("node/2", 5400, 50.07)];
    app.select(2);
    app.follow_selection();
    app.pane = Pane::Details;
    app
}

#[test]
fn the_cursor_stops_on_each_poi_of_the_track_of_the_view() {
    let mut app = on_ridge();
    assert_eq!(app.detail_stop(), Some(Stop::Areas));
    app.apply(Action::Down);
    assert_eq!(app.detail_stop(), Some(Stop::Poi(0)));
    assert_eq!(app.cursor_poi().unwrap().osm_id, "node/1");
    app.apply(Action::Down);
    assert_eq!(app.cursor_poi().unwrap().osm_id, "node/2");
    app.apply(Action::Down);
    assert_eq!(app.detail_stop(), Some(Stop::Notes(NoteKind::Before)));
    // The planned track has no POIs, so the view "planned" has no POI stops.
    app.apply(Action::NextView);
    app.move_detail_cursor(1);
    assert_eq!(app.detail_stop(), Some(Stop::Notes(NoteKind::Before)));
    assert_eq!(app.cursor_poi(), None);
}

#[test]
fn enter_centres_the_map_on_the_poi_and_esc_brings_the_whole_track_back() {
    let mut app = on_ridge();
    app.detail_scroll = 7;
    app.move_detail_cursor(2);
    assert_eq!(app.apply(Action::Enter), None);
    let focus = app.focus_of(AdventureId(1)).unwrap();
    assert_eq!(focus.osm_id, "node/2");
    assert!((focus.at.latitude - 50.07).abs() < 1e-9);
    assert_eq!(app.detail_scroll, 0, "the map shows");
    assert!(
        app.status.text.contains("Invented Spring node/2"),
        "{}",
        app.status.text
    );
    assert_eq!(app.focus_of(AdventureId(3)), None);
    app.apply(Action::Back);
    assert_eq!(app.poi_focus, None);
    assert_eq!(app.pane, Pane::Details, "the first Esc only ends the focus");
    app.apply(Action::Back);
    assert_eq!(app.pane, Pane::Adventures);
}

#[test]
fn another_adventure_ends_the_focus() {
    let mut app = on_ridge();
    app.move_detail_cursor(1);
    app.apply(Action::Enter);
    assert!(app.poi_focus.is_some());
    app.follow_selection();
    assert!(app.poi_focus.is_some(), "the same adventure keeps it");
    app.select(0);
    app.follow_selection();
    assert_eq!(app.poi_focus, None);
}

#[test]
fn og_opens_the_poi_in_google_maps_and_elsewhere_says_how() {
    let mut app = on_ridge();
    assert_eq!(app.apply(Action::OpenMaps), None);
    let error = app.status.error.take().unwrap();
    assert!(error.starts_with("og opens a POI"), "{error}");
    app.move_detail_cursor(1);
    assert_eq!(
        app.apply(Action::OpenMaps),
        Some(Command::Open(
            "https://www.google.com/maps/search/?api=1&query=50.050000%2C10.050000".to_owned()
        ))
    );
}

/// The adventures of `app` with `pois` on the tracked track of Ridge Trail.
fn with_pois(app: &App, pois: Vec<Poi>) -> Vec<Adventure> {
    let mut adventures = app.adventures.clone();
    adventures[0]
        .tracks
        .iter_mut()
        .find(|track| track.kind == TrackKind::Tracked)
        .unwrap()
        .pois = pois;
    adventures
}

#[test]
fn a_reload_with_other_pois_keeps_the_cursor_on_its_line() {
    let mut app = app();
    app.select(2);
    app.follow_selection();
    app.pane = Pane::Details;
    app.move_detail_cursor(1);
    assert_eq!(app.detail_stop(), Some(Stop::Notes(NoteKind::Before)));
    // The first fetch brings two POIs before the notes.
    let two = with_pois(
        &app,
        vec![poi("node/1", 1200, 50.05), poi("node/2", 5400, 50.07)],
    );
    app.areas_stored(two);
    assert_eq!(app.detail_stop(), Some(Stop::Notes(NoteKind::Before)));
    // `r` brings a third POI before the POI under the cursor.
    app.move_detail_cursor(2);
    assert_eq!(app.cursor_poi().unwrap().osm_id, "node/2");
    let three = with_pois(
        &app,
        vec![
            poi("node/0", 100, 50.01),
            poi("node/1", 1200, 50.05),
            poi("node/2", 5400, 50.07),
        ],
    );
    app.areas_stored(three);
    assert_eq!(app.cursor_poi().unwrap().osm_id, "node/2");
    // The POI under the cursor went away: the cursor keeps its index.
    let gone = with_pois(
        &app,
        vec![poi("node/0", 100, 50.01), poi("node/1", 1200, 50.05)],
    );
    app.areas_stored(gone);
    assert_eq!(app.detail_cursor, 3);
    assert_eq!(app.detail_stop(), Some(Stop::Notes(NoteKind::Before)));
}

#[test]
fn tab_keeps_the_cursor_on_its_link_and_ends_the_focus() {
    let mut app = on_ridge();
    app.apply(Action::Last);
    assert_eq!(app.detail_stop(), Some(Stop::Link(LinkId(1))));
    // The planned track has no POIs, so the link moves up two stops.
    app.apply(Action::NextView);
    assert_eq!(app.view, View::Planned);
    assert_eq!(app.detail_stop(), Some(Stop::Link(LinkId(1))));
    app.apply(Action::NextView);
    app.apply(Action::NextView);
    assert_eq!(app.view, View::Both);
    assert_eq!(app.detail_stop(), Some(Stop::Link(LinkId(1))));
    app.move_detail_cursor(1);
    app.apply(Action::Enter);
    assert!(app.poi_focus.is_some());
    app.apply(Action::NextView);
    assert_eq!(app.poi_focus, None);
    // The POI is not on the planned track, so the cursor keeps its index.
    assert_eq!(app.detail_cursor, 1);
    assert_eq!(app.detail_stop(), Some(Stop::Notes(NoteKind::Before)));
}
