//! The protected areas: the fetch from the test server when the adventure shows, the store
//! write in the loop, `r` with its pause, a result for a changed track, and the areas of the
//! store without a network.

use serde_json::json;

use super::*;
use crate::{
    http::server::{Reply, Server},
    model::{AreaClass, AreaSection, AreaSource, AreaWrite},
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

/// Stores `sections` on the tracked ridge with the marks of both sources, as a complete fetch
/// does, and loads the adventures again.
fn store_complete(session: &mut Session, id: AdventureId, sections: &[AreaSection]) {
    let writes = AreaSource::ALL.map(|source| AreaWrite {
        source,
        sections: sections
            .iter()
            .filter(|section| section.source == source)
            .cloned()
            .collect(),
        mark: true,
    });
    session
        .store
        .replace_areas(id, TrackKind::Tracked, &writes)
        .unwrap();
    session
        .app
        .areas_stored(session.store.adventures().unwrap());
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
        area_id: "way/7".to_owned(),
        from_m: 100,
        to_m: 900,
    };
    store_complete(&mut session, id, std::slice::from_ref(&section));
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
async fn a_layer_that_does_not_answer_keeps_the_stored_areas_and_leaves_a_note() {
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
    let id = session.app.selected().unwrap().id;
    let stored = AreaSection {
        source: AreaSource::Bfn,
        class: AreaClass::Naturschutzgebiet,
        name: "Invented Moor".to_owned(),
        area_id: "NSG01".to_owned(),
        from_m: 100,
        to_m: 900,
    };
    store_complete(&mut session, id, std::slice::from_ref(&stored));
    session.on_event(&key(KeyCode::Char('r')));
    settle(&mut session, &mut messages).await;
    let note = session.app.areas.note_of((id, TrackKind::Tracked)).unwrap();
    assert_eq!(
        note,
        "The BfN layer Naturschutzgebiete does not answer. The stored areas stay."
    );
    assert_eq!(session.app.status.error.as_deref(), Some(note));
    assert_eq!(ridge_areas(&session), std::slice::from_ref(&stored));
    let adventures = session.store.adventures().unwrap();
    let ridge = adventures
        .iter()
        .find(|adventure| adventure.id == id)
        .unwrap();
    assert_eq!(ridge.track(TrackKind::Tracked).unwrap().areas, [stored]);
    assert!(
        server
            .requests()
            .iter()
            .all(|request| request.starts_with("/wfs?"))
    );
}

#[tokio::test]
async fn a_failed_fetch_out_of_view_stays_out_of_the_status_and_the_view_fetches_next() {
    let dir = tempfile::tempdir().unwrap();
    let server = Server::start(Vec::new()).await;
    let (mut session, mut messages) = on_ridge(&dir, &server).await;
    let id = session.app.selected().unwrap().id;
    session.on_event(&key(KeyCode::Char('r')));
    assert_eq!(session.app.areas.loading, Some((id, TrackKind::Tracked)));
    // `Tab` shows the planned track while the fetch of the tracked track runs.
    session.on_event(&key(KeyCode::Tab));
    assert_eq!(session.app.areas.loading, Some((id, TrackKind::Tracked)));
    settle(&mut session, &mut messages).await;
    let error = session.app.areas.error_of((id, TrackKind::Tracked));
    assert!(error.is_some_and(|error| error.contains("The BfN does not answer")));
    assert_eq!(session.app.status.error, None);
    // The end of the failed fetch starts the fetch of the track in view, without a key.
    assert_eq!(session.app.areas.loading, Some((id, TrackKind::Planned)));
    settle(&mut session, &mut messages).await;
    let error = session.app.status.error.clone().unwrap();
    assert!(error.starts_with("The areas do not load: "), "{error}");
}

#[tokio::test]
async fn a_stored_fetch_clears_only_the_error_of_the_areas() {
    let dir = tempfile::tempdir().unwrap();
    let server = services().await;
    let (mut session, mut messages) = on_ridge(&dir, &server).await;
    session.on_event(&key(KeyCode::Char('r')));
    let poi_error = "The POIs do not load: no network".to_owned();
    session
        .app
        .pois
        .show(&mut session.app.status.error, poi_error.clone());
    settle(&mut session, &mut messages).await;
    assert_eq!(ridge_areas(&session).len(), 1);
    assert_eq!(session.app.status.error, Some(poi_error));
    session.app.areas.started = None;
    session.on_event(&key(KeyCode::Char('r')));
    session.app.areas.show(
        &mut session.app.status.error,
        "The areas do not load: no network".to_owned(),
    );
    settle(&mut session, &mut messages).await;
    assert_eq!(session.app.status.error, None);
}

/// A planned track from Bad Schandau past Hřensko into the Czech part of the Sächsische Schweiz.
fn border_gpx() -> String {
    let points: Vec<String> = (0..=30)
        .map(|step| {
            let step = f64::from(step);
            format!(
                "<trkpt lat=\"{:.5}\" lon=\"{:.5}\"><ele>200.0</ele></trkpt>",
                50.917 - step * 0.0022,
                14.153 + step * 0.0049
            )
        })
        .collect();
    let points = points.concat();
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
         <gpx xmlns=\"http://www.topografix.com/GPX/1/1\" version=\"1.1\" creator=\"test\">\
         <trk><name>Border</name><trkseg>{points}</trkseg></trk></gpx>"
    )
}

#[tokio::test]
async fn a_complete_bfn_stays_with_its_mark_when_overpass_fails_and_the_next_run_asks_only_overpass()
 {
    let dir = tempfile::tempdir().unwrap();
    let park = json!({
        "type": "FeatureCollection",
        "features": [{
            "properties": { "NAME": "Invented Park", "BFN_ID": "NLP01" },
            "geometry": { "type": "Polygon", "coordinates": [[
                [14.15, 50.88], [14.19, 50.88], [14.19, 50.93], [14.15, 50.93], [14.15, 50.88]
            ]] }
        }]
    });
    let server = Server::start(vec![
        (
            "TYPENAMES=schutzgebiet%3ANationalparke",
            Reply::ok(park.to_string()),
        ),
        (
            "/wfs",
            Reply::ok(r#"{"type":"FeatureCollection","features":[]}"#),
        ),
        ("/overpass", Reply::status(502)),
    ])
    .await;
    let (mut session, mut messages) = on_ridge(&dir, &server).await;
    let border = session
        .store
        .save_track(
            &AdventureTarget::New("Border".to_owned()),
            &draft(TrackKind::Planned, border_gpx().as_bytes()),
        )
        .unwrap();
    session
        .app
        .areas_stored(session.store.adventures().unwrap());
    let index = session
        .app
        .order
        .iter()
        .position(|&entry| session.app.adventures[entry].id == border)
        .unwrap();
    session.app.select(index);
    session.on_event(&Event::FocusGained);
    // The shapes load first, then the areas.
    while session.app.areas.loading.is_none() {
        settle(&mut session, &mut messages).await;
    }
    settle(&mut session, &mut messages).await;
    let key = (border, TrackKind::Planned);
    let note = session.app.areas.note_of(key).unwrap().to_owned();
    assert!(note.starts_with("Overpass does not answer"), "{note}");
    assert!(note.contains("The stored areas stay."), "{note}");
    let names: Vec<String> = session
        .app
        .adventure_by_id(border)
        .unwrap()
        .track(TrackKind::Planned)
        .unwrap()
        .areas
        .iter()
        .map(|section| section.name.clone())
        .collect();
    assert_eq!(names, ["Invented Park"]);
    assert_eq!(
        session
            .app
            .adventure_by_id(border)
            .unwrap()
            .track(TrackKind::Planned)
            .unwrap()
            .area_marks,
        [AreaSource::Bfn]
    );
    // The next run asks only Overpass, and the BfN sections stay.
    let before = server.requests().len();
    session.app.areas.asked.clear();
    session.on_event(&Event::FocusGained);
    assert_eq!(session.app.areas.loading, Some(key));
    settle(&mut session, &mut messages).await;
    assert_eq!(server.requests()[before..], ["/overpass"]);
    assert!(session.app.areas.error_of(key).is_some());
    assert_eq!(
        session
            .app
            .adventure_by_id(border)
            .unwrap()
            .track(TrackKind::Planned)
            .unwrap()
            .areas
            .len(),
        1
    );
    // With both marks, a new run asks nothing.
    session
        .store
        .replace_areas(
            border,
            TrackKind::Planned,
            &[AreaWrite {
                source: AreaSource::Osm,
                sections: Vec::new(),
                mark: true,
            }],
        )
        .unwrap();
    session
        .app
        .areas_stored(session.store.adventures().unwrap());
    session.app.areas.asked.clear();
    session.on_event(&Event::FocusGained);
    assert_eq!(session.app.areas.loading, None);
    assert_eq!(server.requests().len(), before + 1);
}

#[tokio::test]
async fn the_marks_in_memory_decide_the_fetch_without_the_store() {
    let dir = tempfile::tempdir().unwrap();
    let server = services().await;
    let (mut session, mut messages) = on_ridge(&dir, &server).await;
    let id = session.app.selected().unwrap().id;
    // Only the loaded adventures hold the marks. The store has none.
    let ridge = session
        .app
        .adventures
        .iter_mut()
        .find(|adventure| adventure.id == id)
        .unwrap();
    for track in &mut ridge.tracks {
        track.area_marks = AreaSource::ALL.to_vec();
    }
    session.on_event(&Event::FocusGained);
    assert_eq!(session.app.areas.loading, None);
    assert!(server.requests().is_empty());
    // Without the sites, a track without marks does not start a fetch either.
    let ridge = session
        .app
        .adventures
        .iter_mut()
        .find(|adventure| adventure.id == id)
        .unwrap();
    for track in &mut ridge.tracks {
        track.area_marks.clear();
    }
    session.area_sites = None;
    session.on_event(&Event::FocusGained);
    assert_eq!(session.app.areas.loading, None);
    assert!(session.app.areas.asked.is_empty());
    // With the sites, the track fetches the sources without a mark.
    session.area_sites = Some(AreaSites::below(server.base()));
    session.on_event(&Event::FocusGained);
    assert_eq!(session.app.areas.loading, Some((id, TrackKind::Tracked)));
    settle(&mut session, &mut messages).await;
    assert_eq!(ridge_areas(&session).len(), 1);
    let ridge = session.app.selected().unwrap();
    assert_eq!(
        ridge.track(TrackKind::Tracked).unwrap().area_marks,
        AreaSource::ALL
    );
}
