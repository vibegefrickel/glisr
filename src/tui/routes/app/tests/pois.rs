//! The box `Along the track`: the inner cursor over the named POIs, Enter and Esc, `og`, and the
//! end of the focus on another adventure.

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

/// The app on Ridge Trail with two POIs on its tracked track, inside the box of the POIs.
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
    inside(&mut app, DetailBox::Pois);
    app
}

#[test]
fn the_inner_cursor_moves_over_the_named_pois_of_the_track_of_the_view() {
    let mut app = on_ridge();
    // A POI without a name does not show and does not count.
    app.adventures[0].tracks[1].pois.insert(
        1,
        Poi {
            name: None,
            ..poi("node/9", 3000, 50.06)
        },
    );
    assert_eq!(app.cursor_poi().unwrap().osm_id, "node/1");
    app.apply(Action::Down);
    assert_eq!(app.cursor_poi().unwrap().osm_id, "node/2");
    assert!(app.detail_follow, "the next draw shows the line");
    app.apply(Action::Down);
    assert_eq!(app.poi_cursor, 1, "the cursor stays on the last POI");
    app.apply(Action::First);
    assert_eq!(app.poi_cursor, 0);
    app.apply(Action::Last);
    assert_eq!(app.poi_cursor, 1);
    app.apply(Action::Up);
    assert_eq!(app.poi_cursor, 0);
    // `h` inside the box moves nothing, and the focus stays.
    app.apply(Action::Left);
    assert_eq!((app.pane, app.detail_box), (Pane::Details, DetailBox::Pois));
    // Tab inside the box does nothing.
    app.apply(Action::NextView);
    assert_eq!(app.view, View::Both);
    // The planned track has no POIs, so the view "planned" has no POI under the cursor.
    app.apply(Action::Back);
    app.apply(Action::NextView);
    app.apply(Action::EnterBox);
    assert_eq!(app.cursor_poi(), None);
    // Outside the box, no POI is under the cursor.
    app.apply(Action::Back);
    app.apply(Action::NextView);
    assert_eq!(app.cursor_poi(), None);
}

#[test]
fn enter_centres_the_map_on_the_poi_and_esc_brings_the_whole_track_back() {
    let mut app = on_ridge();
    app.detail_scroll = 7;
    app.poi_cursor = 1;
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
    assert!(!app.in_box, "the first Esc leaves the box");
    assert!(app.poi_focus.is_some());
    app.apply(Action::Back);
    assert_eq!(app.poi_focus, None);
    assert_eq!(
        app.pane,
        Pane::Details,
        "the second Esc only ends the focus"
    );
    app.apply(Action::Back);
    assert_eq!(app.pane, Pane::Adventures);
}

#[test]
fn another_adventure_ends_the_focus() {
    let mut app = on_ridge();
    app.apply(Action::Enter);
    assert!(app.poi_focus.is_some());
    app.follow_selection();
    assert!(app.poi_focus.is_some(), "the same adventure keeps it");
    app.select(0);
    app.follow_selection();
    assert_eq!(app.poi_focus, None);
    assert_eq!((app.detail_box, app.in_box), (DetailBox::Map, false));
}

#[test]
fn og_opens_the_poi_in_google_maps_and_elsewhere_says_how() {
    let mut app = on_ridge();
    app.in_box = false;
    assert_eq!(app.apply(Action::OpenMaps), None);
    let error = app.status.error.take().unwrap();
    assert!(error.starts_with("og opens a POI"), "{error}");
    app.in_box = true;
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
fn a_reload_with_other_pois_keeps_the_inner_cursor_on_its_poi() {
    let mut app = on_ridge();
    app.poi_cursor = 1;
    // `r` brings a third POI before the POI under the cursor.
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
    assert_eq!((app.detail_box, app.in_box), (DetailBox::Pois, true));
    // The POI under the cursor went away: the cursor keeps its index within the new POIs.
    let gone = with_pois(&app, vec![poi("node/0", 100, 50.01)]);
    app.areas_stored(gone);
    assert_eq!(app.cursor_poi().unwrap().osm_id, "node/0");
}

#[test]
fn tab_keeps_the_inner_cursor_and_ends_the_focus() {
    let mut app = on_ridge();
    app.poi_cursor = 1;
    app.apply(Action::Enter);
    assert!(app.poi_focus.is_some());
    app.apply(Action::Back);
    app.apply(Action::NextView);
    assert_eq!(app.poi_focus, None);
    // The planned track has no POIs, so the cursor keeps its index.
    assert_eq!(app.poi_cursor, 0);
    app.apply(Action::NextView);
    assert_eq!(app.view, View::Tracked);
    app.apply(Action::EnterBox);
    assert_eq!(app.cursor_poi().unwrap().osm_id, "node/1");
}

#[test]
fn zero_ends_the_poi_focus_only_in_the_map_box() {
    let mut app = on_ridge();
    app.apply(Action::Enter);
    assert!(app.poi_focus.is_some());
    app.apply(Action::FitMap);
    assert!(app.poi_focus.is_some(), "0 inside the POIs does nothing");
    app.apply(Action::Back);
    app.focus(DetailBox::Map);
    app.apply(Action::FitMap);
    assert_eq!(app.poi_focus, None);
}
