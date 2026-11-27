//! The protected areas: the fetch from the test server when the adventure shows, the store
//! write in the loop, `r` with its pause, a result for a changed track, and the areas of the
//! store without a network.

use serde_json::json;

use super::*;
use crate::{
    http::server::{Reply, Server},
    model::{AreaClass, AreaSection, AreaSource},
};

/// A Naturschutzgebiet across the tracks of the ridge, from 10.31° to 10.32° east.
fn wfs_answer() -> String {
    let square = [
        [10.31, 50.89],
        [10.32, 50.89],
        [10.32, 50.93],
        [10.31, 50.93],
        [10.31, 50.89],
    ];
    json!({
        "type": "FeatureCollection",
        "features": [{
            "properties": { "NAME": "Invented Moor" },
            "geometry": { "type": "Polygon", "coordinates": [square] }
        }]
    })
    .to_string()
}

async fn services() -> Server {
    Server::start(vec![
        (
            "TYPENAMES=schutzgebiet%3ANaturschutzgebiete",
            Reply::ok(wfs_answer()),
        ),
        (
            "/wfs",
            Reply::ok(r#"{"type":"FeatureCollection","features":[]}"#),
        ),
        ("/overpass", Reply::ok(r#"{"elements":[]}"#)),
    ])
    .await
}

/// The session on the ridge with its shapes, and the services of the areas on `server`.
async fn on_ridge(
    dir: &tempfile::TempDir,
    server: &Server,
) -> (Session, mpsc::UnboundedReceiver<Msg>) {
    let (mut session, mut messages) = session(dir);
    settle(&mut session, &mut messages).await;
    session.on_event(&key(KeyCode::Char('j')));
    settle(&mut session, &mut messages).await;
    assert_eq!(session.app.selected().unwrap().name, "Ridge");
    session.area_sites = Some(AreaSites::below(server.base()));
    (session, messages)
}

fn ridge_areas(session: &Session) -> Vec<AreaSection> {
    let ridge = session.app.selected().unwrap();
    ridge.track(TrackKind::Tracked).unwrap().areas.clone()
}

#[tokio::test]
async fn an_adventure_without_areas_fetches_them_one_time_and_the_store_keeps_them() {
    let dir = tempfile::tempdir().unwrap();
    let server = services().await;
    let (mut session, mut messages) = on_ridge(&dir, &server).await;
    session.on_event(&Event::FocusGained);
    let key = (session.app.selected().unwrap().id, TrackKind::Tracked);
    assert_eq!(session.app.areas.loading, Some(key));
    assert!(settle(&mut session, &mut messages).await);
    assert_eq!(session.app.areas.loading, None);
    let areas = ridge_areas(&session);
    assert_eq!(areas.len(), 1);
    assert_eq!(areas[0].name, "Invented Moor");
    assert_eq!(areas[0].class, AreaClass::Naturschutzgebiet);
    assert_eq!(areas[0].source, AreaSource::Bfn);
    let stored = session.store.adventures().unwrap();
    let ridge = stored
        .iter()
        .find(|adventure| adventure.id == key.0)
        .unwrap();
    assert_eq!(ridge.track(TrackKind::Tracked).unwrap().areas, areas);
    // The areas are there, so a new event asks nothing.
    let requests = server.requests().len();
    session.on_event(&Event::FocusGained);
    assert_eq!(session.app.areas.loading, None);
    assert_eq!(server.requests().len(), requests);
}

#[tokio::test]
async fn r_waits_for_the_pause_and_then_fetches_again() {
    let dir = tempfile::tempdir().unwrap();
    let server = services().await;
    let (mut session, mut messages) = on_ridge(&dir, &server).await;
    session.on_event(&key(KeyCode::Char('r')));
    assert!(session.app.areas.loading.is_some());
    session.on_event(&key(KeyCode::Char('r')));
    assert_eq!(session.app.status.text, "The protected areas load already.");
    settle(&mut session, &mut messages).await;
    session.on_event(&key(KeyCode::Char('r')));
    assert!(
        session.app.status.text.contains("less than 30 s ago"),
        "{}",
        session.app.status.text
    );
    let requests = server.requests().len();
    session.app.areas.started = None;
    session.on_event(&key(KeyCode::Char('r')));
    settle(&mut session, &mut messages).await;
    assert_eq!(server.requests().len(), 2 * requests);
    assert_eq!(ridge_areas(&session).len(), 1);
}

#[tokio::test]
async fn a_result_for_a_changed_track_drops_and_an_error_shows_in_the_section() {
    let dir = tempfile::tempdir().unwrap();
    let server = services().await;
    let (mut session, mut messages) = on_ridge(&dir, &server).await;
    session.on_event(&key(KeyCode::Char('r')));
    // A new import changes the files of the track while the task runs.
    let id = session.app.selected().unwrap().id;
    for adventure in &mut session.app.adventures {
        if adventure.id == id {
            adventure.tracks[1].file_names = vec!["other.gpx".to_owned()];
        }
    }
    settle(&mut session, &mut messages).await;
    assert!(ridge_areas(&session).is_empty());
    assert_eq!(session.app.areas.loading, None);
    // Both services fail: the error stays for the section, and nothing goes into the store.
    session.area_sites = Some(AreaSites::below("http://127.0.0.1:9"));
    session.app.areas.started = None;
    session.on_event(&key(KeyCode::Char('r')));
    settle(&mut session, &mut messages).await;
    let error = session
        .app
        .areas
        .error_of((id, TrackKind::Tracked))
        .unwrap();
    assert!(error.contains("The BfN does not answer"), "{error}");
}

#[tokio::test]
async fn without_a_network_the_areas_of_the_store_show_and_nothing_asks() {
    let dir = tempfile::tempdir().unwrap();
    let server = Server::start(Vec::new()).await;
    let (mut session, mut messages) = on_ridge(&dir, &server).await;
    let id = session.app.selected().unwrap().id;
    let section = AreaSection {
        source: AreaSource::Osm,
        class: AreaClass::NatureReserve,
        name: "Invented Marsh".to_owned(),
        from_m: 100,
        to_m: 900,
    };
    session
        .store
        .replace_areas(id, TrackKind::Tracked, std::slice::from_ref(&section))
        .unwrap();
    session
        .app
        .areas_stored(session.store.adventures().unwrap());
    session.on_event(&Event::FocusGained);
    assert_eq!(session.app.areas.loading, None);
    assert_eq!(ridge_areas(&session), [section]);
    assert!(server.requests().is_empty());
    // The view "planned" has no areas yet, so `Tab` fetches them.
    session.on_event(&key(KeyCode::Tab));
    assert_eq!(session.app.areas.loading, Some((id, TrackKind::Planned)));
    settle(&mut session, &mut messages).await;
    assert!(
        session
            .app
            .areas
            .error_of((id, TrackKind::Planned))
            .is_some()
    );
}

#[tokio::test]
async fn r_on_stored_areas_shows_the_fetch_and_its_error_and_a_note_stays() {
    let dir = tempfile::tempdir().unwrap();
    let server = services().await;
    let (mut session, mut messages) = on_ridge(&dir, &server).await;
    session.on_event(&key(KeyCode::Char('r')));
    assert_eq!(session.app.status.text, "Fetching the protected areas…");
    settle(&mut session, &mut messages).await;
    assert_eq!(ridge_areas(&session).len(), 1);
    // Without a network, the stored areas stay and the error shows.
    session.area_sites = Some(AreaSites::below("http://127.0.0.1:9"));
    session.app.areas.started = None;
    session.on_event(&key(KeyCode::Char('r')));
    settle(&mut session, &mut messages).await;
    let error = session.app.status.error.clone().unwrap();
    assert!(error.starts_with("The areas do not load: "), "{error}");
    assert_eq!(ridge_areas(&session).len(), 1);
}

#[tokio::test]
async fn a_layer_that_does_not_answer_leaves_a_note_with_the_stored_areas() {
    let dir = tempfile::tempdir().unwrap();
    let server = Server::start(vec![
        (
            "TYPENAMES=schutzgebiet%3ANaturschutzgebiete",
            Reply::status(500),
        ),
        (
            "/wfs",
            Reply::ok(r#"{"type":"FeatureCollection","features":[]}"#),
        ),
    ])
    .await;
    let (mut session, mut messages) = on_ridge(&dir, &server).await;
    session.on_event(&key(KeyCode::Char('r')));
    settle(&mut session, &mut messages).await;
    let id = session.app.selected().unwrap().id;
    let note = session.app.areas.note_of((id, TrackKind::Tracked)).unwrap();
    assert_eq!(note, "The BfN layer Naturschutzgebiete does not answer.");
    assert_eq!(session.app.status.error.as_deref(), Some(note));
    assert!(
        server
            .requests()
            .iter()
            .all(|request| request.starts_with("/wfs?"))
    );
}
