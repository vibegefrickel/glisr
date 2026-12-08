//! The POIs: the fetch from the test server when the adventure shows, the store write in the
//! loop, `r` for the areas and the POIs, a failed fetch that keeps the stored POIs, the POIs of
//! the store without a network, and the cursor, Enter, Esc and `og` on a POI. No test asks
//! Overpass or opens Google Maps.

mod failures;

use serde_json::json;

use super::*;
use crate::model::PoiGroup;
use crate::{
    http::server::{Reply, Server},
    model::{Poi, PoiCategory},
};

/// A bakery and a water tap beside the tracked track of the ridge, and a pub that no category
/// wants.
fn overpass_answer() -> String {
    json!({
        "elements": [
            { "type": "node", "id": 7, "lat": 50.9125, "lon": 10.3255,
              "tags": { "man_made": "water_tap" } },
            { "type": "node", "id": 3, "lat": 50.9060, "lon": 10.3120,
              "tags": { "shop": "bakery", "name": "Invented Bakery",
                        "opening_hours": "Mo-Sa 06:00-12:00" } },
            { "type": "node", "id": 9, "lat": 50.9100, "lon": 10.3200,
              "tags": { "amenity": "pub" } }
        ]
    })
    .to_string()
}

async fn services() -> Server {
    Server::start(vec![
        ("/overpass", Reply::ok(overpass_answer())),
        (
            "/wfs",
            Reply::ok(r#"{"type":"FeatureCollection","features":[]}"#),
        ),
    ])
    .await
}

/// The session on the ridge with its shapes, and Overpass on `server`.
async fn on_ridge(
    dir: &tempfile::TempDir,
    server: &Server,
) -> (Session, mpsc::UnboundedReceiver<Msg>) {
    let (mut session, mut messages) = session(dir);
    settle(&mut session, &mut messages).await;
    session.on_event(&key(KeyCode::Char('j')));
    settle(&mut session, &mut messages).await;
    assert_eq!(session.app.selected().unwrap().name, "Ridge");
    session.poi_site = Some(Interpreter::below(server.base()));
    session.open_url = record_open;
    (session, messages)
}

/// The POIs of the tracked track of the selected adventure in the app.
fn shown(session: &Session) -> Vec<Poi> {
    let adventure = session.app.selected().unwrap();
    session
        .app
        .shown_pois(adventure)
        .map(|(_, pois)| pois.to_vec())
        .unwrap()
}

/// The ridge after the first fetch of its POIs.
async fn fetched(
    dir: &tempfile::TempDir,
    server: &Server,
) -> (Session, mpsc::UnboundedReceiver<Msg>) {
    let (mut session, mut messages) = on_ridge(dir, server).await;
    session.on_event(&Event::FocusGained);
    assert!(session.app.pois.loading.is_some());
    assert!(settle(&mut session, &mut messages).await);
    (session, messages)
}

#[tokio::test]
async fn an_adventure_fetches_its_pois_once_and_shows_them_from_the_store() {
    let dir = tempfile::tempdir().unwrap();
    let server = services().await;
    let (mut session, _messages) = fetched(&dir, &server).await;
    let pois = shown(&session);
    let ids: Vec<&str> = pois.iter().map(|poi| poi.osm_id.as_str()).collect();
    assert_eq!(ids, ["node/3", "node/7"]);
    assert_eq!(pois[0].category, PoiCategory::Bakery);
    assert!(pois[0].at_m < pois[1].at_m);
    assert!(pois[0].off_m < 200, "{}", pois[0].off_m);
    assert_eq!(session.app.pois.loading, None);
    let requests = server.requests();
    assert_eq!(requests, ["/overpass"]);
    assert!(server.bodies()[0].starts_with("data="));
    // The POIs are there, so a new event asks nothing.
    session.on_event(&Event::FocusGained);
    assert_eq!(session.app.pois.loading, None);
    assert_eq!(server.requests().len(), 1);
    // Outdoors: a new session on the store without a network shows the stored POIs.
    let id = session.app.selected().unwrap().id;
    let store = session.store.clone();
    drop(session);
    let adventures = store.adventures().unwrap();
    let (tx, _offline_messages) = mpsc::unbounded_channel();
    let mut offline = Session::new(
        &Config::default(),
        store,
        adventures,
        tx,
        (dir.path().join("tiles"), dir.path().join("sheets")),
    );
    offline.area_sites = None;
    offline.poi_site = Some(Interpreter::below("http://127.0.0.1:9"));
    let ridge = offline.app.adventure_by_id(id).unwrap();
    assert_eq!(ridge.track(TrackKind::Tracked).unwrap().pois, pois);
}

#[tokio::test]
async fn a_track_with_the_mark_and_no_pois_starts_no_fetch_but_r_fetches() {
    let dir = tempfile::tempdir().unwrap();
    let server = services().await;
    let (mut session, mut messages) = on_ridge(&dir, &server).await;
    let id = session.app.selected().unwrap().id;
    let stamp = session.store.stamp(id, TrackKind::Tracked);
    session
        .store
        .replace_pois(id, TrackKind::Tracked, &stamp, &[])
        .unwrap();
    session.on_event(&Event::FocusGained);
    assert_eq!(session.app.pois.loading, None);
    assert!(server.requests().is_empty());
    fetch_again(&mut session);
    assert!(session.app.pois.loading.is_some());
    settle(&mut session, &mut messages).await;
    assert_eq!(server.requests(), ["/overpass"]);
}

#[tokio::test]
async fn r_fetches_the_areas_and_the_pois_and_a_failed_fetch_leaves_none() {
    let dir = tempfile::tempdir().unwrap();
    let server = services().await;
    let (mut session, mut messages) = fetched(&dir, &server).await;
    session.area_sites = Some(AreaSites::below(server.base()));
    session.app.pois.started = None;
    fetch_again(&mut session);
    assert_eq!(
        session.app.status.text,
        "Fetching the protected areas and the POIs…"
    );
    settle(&mut session, &mut messages).await;
    settle(&mut session, &mut messages).await;
    assert_eq!(session.app.areas.loading, None);
    assert_eq!(session.app.pois.loading, None);
    fetch_again(&mut session);
    assert!(
        session
            .app
            .status
            .text
            .contains("POIs started less than 30 s ago"),
        "{}",
        session.app.status.text
    );
    // The start of a fetch removes the stored POIs. Without a network, none come back, and the
    // error shows.
    assert_eq!(shown(&session).len(), 2);
    session.area_sites = None;
    session.poi_site = Some(Interpreter::below("http://127.0.0.1:9"));
    session.app.pois.started = None;
    fetch_again(&mut session);
    assert_eq!(session.app.status.text, "Fetching the POIs…");
    assert!(
        shown(&session).is_empty(),
        "the fetch starts without the old POIs"
    );
    settle(&mut session, &mut messages).await;
    let error = session.app.status.error.clone().unwrap();
    assert!(
        error.starts_with("The POIs do not load: Overpass does not answer"),
        "{error}"
    );
    let key = (session.app.selected().unwrap().id, TrackKind::Tracked);
    assert!(session.app.pois.error_of(key).is_some());
    assert!(shown(&session).is_empty());
    assert!(!session.store.pois_fetched(key.0, key.1).unwrap());
}

#[tokio::test]
async fn a_remark_without_elements_leaves_no_pois_and_shows_the_note() {
    let dir = tempfile::tempdir().unwrap();
    let server = services().await;
    let (mut session, mut messages) = fetched(&dir, &server).await;
    assert_eq!(shown(&session).len(), 2);
    let timed_out = json!({ "remark": "runtime error: Query timed out", "elements": [] });
    let busy = Server::start(vec![("/overpass", Reply::ok(timed_out.to_string()))]).await;
    session.poi_site = Some(Interpreter::below(busy.base()));
    session.app.pois.started = None;
    fetch_again(&mut session);
    settle(&mut session, &mut messages).await;
    assert!(shown(&session).is_empty());
    let id = session.app.selected().unwrap().id;
    let ridge = session.store.adventures().unwrap();
    let ridge = ridge.iter().find(|adventure| adventure.id == id).unwrap();
    assert!(ridge.track(TrackKind::Tracked).unwrap().pois.is_empty());
    let error = session.app.status.error.clone().unwrap();
    assert!(error.contains("Query timed out"), "{error}");
    let key = (id, TrackKind::Tracked);
    assert!(session.app.pois.note_of(key).is_some());
    assert_eq!(session.app.pois.loading, None);
}

#[tokio::test]
async fn a_result_for_a_changed_track_drops() {
    let dir = tempfile::tempdir().unwrap();
    let server = services().await;
    let (mut session, mut messages) = on_ridge(&dir, &server).await;
    session.on_event(&Event::FocusGained);
    let id = session.app.selected().unwrap().id;
    session
        .store
        .save_track(
            &AdventureTarget::Existing(id),
            &draft(TrackKind::Tracked, DAY_ONE.as_bytes()),
        )
        .unwrap();
    session.app.adventures = session.store.adventures().unwrap();
    let mut changed = session.app.adventures.clone();
    for adventure in &mut changed {
        for track in &mut adventure.tracks {
            track.file_names = vec!["other.gpx".to_owned()];
        }
    }
    session.app.adventures = changed;
    settle(&mut session, &mut messages).await;
    assert_eq!(session.app.pois.loading, None);
    let stored = session.store.adventures().unwrap();
    let ridge = stored.iter().find(|adventure| adventure.id == id).unwrap();
    assert!(ridge.track(TrackKind::Tracked).unwrap().pois.is_empty());
}

#[tokio::test]
async fn the_box_lists_the_pois_where_enter_centres_the_map_and_og_opens_it() {
    let dir = tempfile::tempdir().unwrap();
    let server = services().await;
    let (mut session, _messages) = fetched(&dir, &server).await;
    session.on_event(&key(KeyCode::Char('l')));
    assert_eq!(session.app.pane, Pane::Details);
    // `j` `j` focus the box of the water, and `l` the box of the food next to it.
    for code in ['j', 'j', 'l', 'i'] {
        session.on_event(&key(KeyCode::Char(code)));
    }
    assert_eq!(
        session.app.inside_box(),
        Some(DetailBox::Pois(PoiGroup::Food))
    );
    // The tap has no name and lists in the box of the water. The pub is no category.
    let adventure = session.app.selected().unwrap();
    let water = session.app.listed_pois(adventure, PoiGroup::Water);
    assert!(water.iter().any(|poi| poi.name.is_none()), "{water:?}");
    assert_eq!(session.app.cursor_poi().unwrap().osm_id, "node/3");
    session.on_event(&key(KeyCode::Enter));
    let id = session.app.selected().unwrap().id;
    assert_eq!(session.app.focus_of(id).unwrap().osm_id, "node/3");
    session.on_event(&key(KeyCode::Char('o')));
    session.on_event(&key(KeyCode::Char('g')));
    assert_eq!(
        opened(),
        ["https://www.google.com/maps/search/?api=1&query=50.906000%2C10.312000"]
    );
    // The first Esc closes the popup and the map keeps the keys, the second leaves the map.
    session.on_event(&key(KeyCode::Esc));
    assert_eq!(session.app.inside_box(), Some(DetailBox::Map));
    session.on_event(&key(KeyCode::Esc));
    assert_eq!(session.app.poi_focus, None);
    assert_eq!(session.app.pane, Pane::Details);
    // Another adventure ends the focus too.
    session.app.focus(DetailBox::Pois(PoiGroup::Food));
    session.on_event(&key(KeyCode::Char('i')));
    session.on_event(&key(KeyCode::Enter));
    assert!(session.app.poi_focus.is_some());
    session.on_event(&key(KeyCode::Esc));
    session.on_event(&key(KeyCode::Char('h')));
    session.on_event(&key(KeyCode::Char('h')));
    session.on_event(&key(KeyCode::Char('k')));
    assert_eq!(session.app.poi_focus, None);
}

#[tokio::test]
async fn a_failed_fetch_out_of_view_stays_out_of_the_status() {
    let dir = tempfile::tempdir().unwrap();
    let server = Server::start(Vec::new()).await;
    let (mut session, mut messages) = on_ridge(&dir, &server).await;
    let id = session.app.selected().unwrap().id;
    fetch_again(&mut session);
    assert_eq!(session.app.pois.loading, Some((id, TrackKind::Tracked)));
    session.on_event(&key(KeyCode::Char('k')));
    settle(&mut session, &mut messages).await;
    assert!(
        session
            .app
            .pois
            .error_of((id, TrackKind::Tracked))
            .is_some()
    );
    assert_eq!(session.app.status.error, None);
    // "Broken" has no shape, so no fetch follows.
    assert_eq!(session.app.pois.loading, None);
}

#[tokio::test]
async fn a_stored_fetch_clears_only_the_error_of_the_pois() {
    let dir = tempfile::tempdir().unwrap();
    let server = services().await;
    let (mut session, mut messages) = on_ridge(&dir, &server).await;
    fetch_again(&mut session);
    let area_error = "The areas do not load: no network".to_owned();
    session
        .app
        .areas
        .show(&mut session.app.status.error, area_error.clone());
    settle(&mut session, &mut messages).await;
    assert_eq!(shown(&session).len(), 2);
    assert_eq!(session.app.status.error, Some(area_error));
    session.app.pois.started = None;
    fetch_again(&mut session);
    session.app.pois.show(
        &mut session.app.status.error,
        "The POIs do not load: no network".to_owned(),
    );
    settle(&mut session, &mut messages).await;
    assert_eq!(session.app.status.error, None);
}

/// Offline POIs with a note (the part outside is down) reach the store
/// and the view, and no mark stops the next fetch.
#[tokio::test]
async fn pois_with_a_note_are_stored_without_the_mark_and_show_the_note() {
    let dir = tempfile::tempdir().unwrap();
    let server = services().await;
    let (mut session, _messages) = fetched(&dir, &server).await;
    let pois = shown(&session);
    let id = session.app.selected().unwrap().id;
    let key = (id, TrackKind::Tracked);
    session.store.clear_pois(id, TrackKind::Tracked).unwrap();
    let stamp = session.store.stamp(id, TrackKind::Tracked);
    let note = "Overpass stopped early.".to_owned();
    let result = Ok(crate::pois::Fetched {
        web: true,
        pois: pois.clone(),
        note: Some(note.clone()),
    });
    session.pois_fetched(id, TrackKind::Tracked, &stamp, result);
    assert_eq!(shown(&session), pois);
    assert!(!session.store.pois_fetched(id, TrackKind::Tracked).unwrap());
    assert_eq!(session.app.status.error.as_deref(), Some(note.as_str()));
    assert_eq!(session.app.pois.note_of(key), Some(note.as_str()));
}
