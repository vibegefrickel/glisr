//! The fetches of the POIs that start nothing or end without a save: `r` while a fetch runs, a
//! remark for a track out of view, and POIs that do not save.

use super::*;

#[tokio::test]
async fn r_while_the_pois_load_starts_no_second_fetch() {
    let dir = tempfile::tempdir().unwrap();
    let server = services().await;
    let (mut session, mut messages) = on_ridge(&dir, &server).await;
    session.on_event(&key(KeyCode::Char('r')));
    assert_eq!(session.app.status.text, "Fetching the POIs…");
    session.on_event(&key(KeyCode::Char('r')));
    assert_eq!(session.app.status.text, "The POIs load already.");
    settle(&mut session, &mut messages).await;
    assert_eq!(session.app.pois.loading, None);
    let overpass = server
        .requests()
        .iter()
        .filter(|request| request.starts_with("/overpass"))
        .count();
    assert_eq!(overpass, 1);
}

#[tokio::test]
async fn a_remark_out_of_view_keeps_its_note_out_of_the_status() {
    let dir = tempfile::tempdir().unwrap();
    let server = services().await;
    let (mut session, mut messages) = fetched(&dir, &server).await;
    let timed_out = json!({ "remark": "runtime error: Query timed out", "elements": [] });
    let busy = Server::start(vec![("/overpass", Reply::ok(timed_out.to_string()))]).await;
    session.poi_site = Some(Interpreter::below(busy.base()));
    session.app.pois.started = None;
    session.on_event(&key(KeyCode::Char('r')));
    let tracked = (session.app.selected().unwrap().id, TrackKind::Tracked);
    assert_eq!(session.app.pois.loading, Some(tracked));
    // Tab shows the planned track before the answer comes.
    session.on_event(&key(KeyCode::Tab));
    settle(&mut session, &mut messages).await;
    assert!(session.app.pois.note_of(tracked).is_some());
    assert_eq!(session.app.status.error, None);
}

#[tokio::test]
async fn pois_that_do_not_save_leave_the_error_of_the_track() {
    let dir = tempfile::tempdir().unwrap();
    let server = services().await;
    let (mut session, mut messages) = on_ridge(&dir, &server).await;
    refuse_inserts(&dir, "pois");
    session.on_event(&key(KeyCode::Char('r')));
    let key = (session.app.selected().unwrap().id, TrackKind::Tracked);
    settle(&mut session, &mut messages).await;
    assert_eq!(session.app.pois.loading, None);
    let error = session.app.pois.error_of(key).unwrap();
    assert!(
        error.starts_with("The POIs do not save: ") && error.contains("the disk is full"),
        "{error}"
    );
    assert!(shown(&session).is_empty());
}
