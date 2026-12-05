//! The marks per source: a complete source keeps its mark and its rows, a failed source asks
//! again, and the marks in memory decide the next fetch.

use super::*;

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
            &session.store.stamp(border, TrackKind::Planned),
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

#[tokio::test]
async fn a_failed_layer_and_a_failed_overpass_write_nothing_and_leave_both_notes() {
    let dir = tempfile::tempdir().unwrap();
    let server = Server::start(vec![
        ("TYPENAMES=schutzgebiet%3ANationalparke", Reply::status(400)),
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
    while session.app.areas.loading.is_none() {
        settle(&mut session, &mut messages).await;
    }
    settle(&mut session, &mut messages).await;
    let key = (border, TrackKind::Planned);
    assert_eq!(session.app.areas.loading, None);
    assert_eq!(session.app.areas.error_of(key), None);
    let note = session.app.areas.note_of(key).unwrap().to_owned();
    assert!(note.contains("Nationalparke does not answer"), "{note}");
    assert!(note.contains("Overpass does not answer"), "{note}");
    assert_eq!(session.app.status.error.as_deref(), Some(note.as_str()));
    let adventures = session.store.adventures().unwrap();
    let track = adventures
        .iter()
        .find(|adventure| adventure.id == border)
        .and_then(|adventure| adventure.track(TrackKind::Planned))
        .unwrap();
    assert!(track.areas.is_empty());
    assert!(track.area_marks.is_empty());
}
