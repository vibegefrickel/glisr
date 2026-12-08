//! The boxes of the POIs: the inner cursor over the POIs, Enter and Esc, `og`, and the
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
        tags: std::collections::BTreeMap::new(),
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
    inside(&mut app, DetailBox::Pois(crate::model::PoiGroup::Water));
    app
}

#[test]
fn the_inner_cursor_moves_over_the_listed_pois_of_the_track_of_the_view() {
    let mut app = on_ridge();
    // A POI without a name lists and counts too.
    app.adventures[0].tracks[1].pois.insert(
        1,
        Poi {
            name: None,
            ..poi("node/9", 3000, 50.06)
        },
    );
    assert_eq!(app.cursor_poi().unwrap().osm_id, "node/1");
    app.apply(Action::Down);
    assert_eq!(app.cursor_poi().unwrap().osm_id, "node/9");
    assert!(app.detail_follow, "the next draw shows the line");
    app.apply(Action::Down);
    assert_eq!(app.cursor_poi().unwrap().osm_id, "node/2");
    app.apply(Action::Down);
    assert_eq!(app.poi_cursor, 2, "the cursor stays on the last POI");
    app.apply(Action::First);
    assert_eq!(app.poi_cursor, 0);
    app.apply(Action::Last);
    assert_eq!(app.poi_cursor, 2);
    app.apply(Action::Up);
    assert_eq!(app.poi_cursor, 1);
    // `h` inside the box moves nothing, and the focus stays.
    app.apply(Action::Left);
    assert_eq!(
        (app.pane, app.detail_box),
        (
            Pane::Details,
            DetailBox::Pois(crate::model::PoiGroup::Water)
        )
    );
    // Outside the box, no POI is under the cursor.
    app.apply(Action::Back);
    assert_eq!(app.cursor_poi(), None);
}

#[test]
fn enter_centres_the_map_on_the_poi_and_esc_keeps_the_view() {
    let mut app = on_ridge();
    app.detail_scroll = 7;
    app.poi_cursor = 1;
    assert_eq!(app.apply(Action::Enter), None);
    let focus = app.focus_of(AdventureId(1)).unwrap();
    assert_eq!(focus.osm_id, "node/2");
    assert!((focus.at.latitude - 50.07).abs() < 1e-9);
    assert_eq!(app.detail_scroll, 0, "the map shows");
    assert!(app.status.text.is_empty(), "the popup names the POI");
    assert_eq!(app.focus_of(AdventureId(3)), None);
    // With the popup open, `k` moves the popup to the POI before.
    app.apply(Action::Up);
    assert_eq!(app.focus_of(AdventureId(1)).unwrap().osm_id, "node/1");
    app.map_view.steps = 2;
    app.apply(Action::Back);
    assert_eq!(app.poi_focus, None, "the first Esc closes the popup");
    assert!(app.in_box);
    assert!(
        app.map_view.around.is_some(),
        "the map keeps the POI in its centre"
    );
    assert_eq!(app.map_view.steps, 2, "the map keeps its zoom");
    app.apply(Action::Up);
    assert_eq!(
        app.poi_focus, None,
        "without the popup, k only moves the cursor"
    );
    app.apply(Action::Back);
    assert!(!app.in_box, "the second Esc leaves the box");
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

#[test]
fn oo_opens_the_osm_page_and_ow_the_website_of_the_poi_under_the_cursor() {
    let mut app = on_ridge();
    assert_eq!(
        app.apply(Action::OpenOsm),
        Some(Command::Open(
            "https://www.openstreetmap.org/node/1".to_owned()
        ))
    );
    assert_eq!(app.apply(Action::OpenWebsite), None);
    assert_eq!(
        app.status.error.take().as_deref(),
        Some("Invented Spring node/1 has no website in OSM.")
    );
    app.adventures[0].tracks[1].pois[0]
        .tags
        .insert("website".to_owned(), "https://spring.example".to_owned());
    assert_eq!(
        app.apply(Action::OpenWebsite),
        Some(Command::Open("https://spring.example".to_owned()))
    );
    app.in_box = false;
    for (action, key) in [(Action::OpenOsm, "oo"), (Action::OpenWebsite, "ow")] {
        assert_eq!(app.apply(action), None);
        let error = app.status.error.take().unwrap();
        assert!(error.starts_with(&format!("{key} opens a POI")), "{error}");
    }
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
    app.reloaded(three);
    assert_eq!(app.cursor_poi().unwrap().osm_id, "node/2");
    assert_eq!(
        (app.detail_box, app.in_box),
        (DetailBox::Pois(crate::model::PoiGroup::Water), true)
    );
    // The POI under the cursor went away: the cursor keeps its index within the new POIs.
    let gone = with_pois(&app, vec![poi("node/0", 100, 50.01)]);
    app.reloaded(gone);
    assert_eq!(app.cursor_poi().unwrap().osm_id, "node/0");
}

#[test]
fn a_reload_without_the_focused_poi_ends_the_focus_and_the_zoom() {
    let mut app = on_ridge();
    app.apply(Action::Enter);
    app.map_view.steps = 2;
    app.reloaded(with_pois(&app, vec![poi("node/2", 5400, 50.07)]));
    app.follow_selection();
    assert_eq!(app.poi_focus, None);
    assert_eq!(app.map_view.steps, 0, "the map fits the track again");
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

#[test]
fn each_group_has_its_own_box_and_another_box_starts_its_cursor_at_the_top() {
    let mut app = on_ridge();
    app.adventures[0].tracks[1].pois.push(Poi {
        category: PoiCategory::Bakery,
        ..poi("node/5", 3000, 50.06)
    });
    // The box of the water lists only the two springs.
    app.apply(Action::Down);
    assert_eq!(app.cursor_poi().unwrap().osm_id, "node/2");
    app.apply(Action::Down);
    assert_eq!(app.poi_cursor, 1, "the bakery is not water");
    app.apply(Action::Back);
    app.apply(Action::Right);
    app.apply(Action::EnterBox);
    assert_eq!(
        app.inside_box(),
        Some(DetailBox::Pois(crate::model::PoiGroup::Food))
    );
    assert_eq!(app.cursor_poi().unwrap().osm_id, "node/5");
}

#[test]
fn the_cursor_moves_over_the_rows_and_a_click_focuses_the_clicked_poi_of_a_row() {
    let mut app = on_ridge();
    // Both springs lie 4.2 km apart: two rows. A third spring 100 m after the first joins it.
    app.adventures[0].tracks[1]
        .pois
        .insert(1, poi("node/3", 1300, 50.051));
    let id = app.adventures[0].id;
    let rows = app.poi_rows(&app.adventures[0], crate::model::PoiGroup::Water);
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].len(), 2);
    app.apply(Action::Down);
    assert_eq!(app.cursor_poi().unwrap().osm_id, "node/2");
    app.apply(Action::Down);
    assert_eq!(app.poi_cursor, 1, "the cursor stays on the last row");
    // The click on the second POI of the first row focuses that POI, with the cursor on its row.
    app.click_poi(crate::model::PoiGroup::Water, "node/3");
    assert_eq!(app.poi_cursor, 0);
    assert_eq!(app.focus_of(id).unwrap().osm_id, "node/3");
}
