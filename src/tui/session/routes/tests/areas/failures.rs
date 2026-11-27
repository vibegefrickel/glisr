//! The fetches that start nothing or do not save: `r` before the shapes load, and a fetch whose
//! store write fails.

use super::*;

#[tokio::test]
async fn r_before_the_shapes_load_asks_again_later() {
    let dir = tempfile::tempdir().unwrap();
    let server = services().await;
    let (mut session, _messages) = session(&dir);
    session.area_sites = Some(AreaSites::below(server.base()));
    session.poi_site = Some(Interpreter::below(server.base()));
    session.on_event(&key(KeyCode::Char('j')));
    assert_eq!(session.app.selected().unwrap().name, "Ridge");
    session.on_event(&key(KeyCode::Char('r')));
    assert_eq!(session.app.status.text, "The track loads. r again later.");
    assert_eq!(session.app.areas.loading, None);
    assert_eq!(session.app.pois.loading, None);
    assert!(server.requests().is_empty());
}

#[tokio::test]
async fn areas_that_do_not_save_leave_the_error_of_the_track() {
    let dir = tempfile::tempdir().unwrap();
    let server = services().await;
    let (mut session, mut messages) = on_ridge(&dir, &server).await;
    refuse_inserts(&dir, "areas");
    session.on_event(&Event::FocusGained);
    let key = (session.app.selected().unwrap().id, TrackKind::Tracked);
    assert!(settle(&mut session, &mut messages).await);
    assert_eq!(session.app.areas.loading, None);
    let error = session.app.areas.error_of(key).unwrap();
    assert!(
        error.starts_with("The areas do not save: ") && error.contains("the disk is full"),
        "{error}"
    );
    assert!(ridge_areas(&session).is_empty());
    let stored = session.store.adventures().unwrap();
    let ridge = stored
        .iter()
        .find(|adventure| adventure.id == key.0)
        .unwrap();
    let track = ridge.track(TrackKind::Tracked).unwrap();
    assert!(track.areas.is_empty());
    assert!(track.area_marks.is_empty());
}
