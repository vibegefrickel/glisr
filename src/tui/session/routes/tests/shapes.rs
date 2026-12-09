//! The load of the shapes of the selected adventure in a task, one at a time, and the results
//! that come after the user moved on.

use super::*;

#[tokio::test]
async fn a_track_that_does_not_load_keeps_its_error_and_loads_no_more() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages) = session(&dir);
    let broken = session.app.selected().unwrap().id;
    assert_eq!(session.app.adventures[1].id, broken);
    assert!(session.app.loading.contains(&broken));
    assert!(!session.app.shapes.contains_key(&broken));
    assert!(settle(&mut session, &mut messages).await);
    let error = session.app.status.error.clone().unwrap();
    assert!(
        error.starts_with("The planned track does not load: "),
        "{error}"
    );
    let shapes = &session.app.shapes[&broken];
    assert!(shapes.error(TrackKind::Planned).is_some());
    assert_eq!(shapes.planned, None);
    assert!(session.app.loading.is_empty());
    session.on_event(&key(KeyCode::Char('k')));
    assert!(session.app.loading.is_empty(), "no second load");
    messages.try_recv().unwrap_err();
    // `r` reads the track again, so a fixed store or a passing error gets its shape.
    session.open_adventure(broken);
    assert_eq!(session.app.selected().unwrap().id, broken);
    assert!(session.app.loading.is_empty(), "no load on the way back");
    session.fetch_along(broken, TrackKind::Planned);
    assert!(session.app.loading.contains(&broken));
    assert_eq!(
        session.app.status.text,
        "The track loads again. r again later."
    );
}

#[tokio::test]
async fn the_shapes_of_an_adventure_load_when_the_cursor_reaches_it() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages) = session(&dir);
    settle(&mut session, &mut messages).await;
    assert!(!session.on_event(&key(KeyCode::Char('j'))));
    let ridge = session.app.selected().unwrap().clone();
    assert_eq!(ridge.name, "Ridge");
    assert!(session.app.loading.contains(&ridge.id));
    settle(&mut session, &mut messages).await;
    let shapes = &session.app.shapes[&ridge.id];
    assert_eq!(shapes.planned.as_ref().unwrap().lines[0].len(), 5);
    assert_eq!(shapes.tracked.as_ref().unwrap().series.len(), 5);
    assert_eq!(shapes.error(TrackKind::Tracked), None);
    // The error of the broken file cleared with the key.
    assert_eq!(session.app.status.error, None);
}

#[tokio::test]
async fn a_result_after_the_user_moved_on_goes_into_the_cache() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages) = session(&dir);
    let broken = session.app.selected().unwrap().id;
    session.on_event(&key(KeyCode::Char('j')));
    let ridge = session.app.selected().unwrap().id;
    // One task runs at a time. The key starts no task for the adventure that it reaches.
    assert_eq!(session.app.loading.len(), 1);
    assert!(session.app.loading.contains(&broken));
    settle(&mut session, &mut messages).await;
    // The broken file belongs to an adventure that the user left: no error in the message row.
    assert_eq!(session.app.status.error, None);
    assert!(session.app.shapes.contains_key(&broken));
    // The end of the task starts the load of the selected adventure.
    assert!(session.app.loading.contains(&ridge));
    settle(&mut session, &mut messages).await;
    assert!(session.app.shapes.contains_key(&broken));
    assert!(session.app.shapes.contains_key(&ridge));
    assert!(session.app.loading.is_empty());
}

#[tokio::test]
async fn a_late_result_does_not_start_a_second_load_of_the_selected_adventure() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages) = session(&dir);
    let selected = session.app.selected().unwrap().id;
    let late = Msg::ShapesLoaded {
        id: AdventureId(99),
        shapes: Shapes::default(),
    };
    assert!(session.on_message(late));
    assert!(session.app.shapes.contains_key(&AdventureId(99)));
    assert!(session.app.loading.contains(&selected));
    settle(&mut session, &mut messages).await;
    messages.try_recv().unwrap_err();
}

#[tokio::test]
async fn an_adventure_without_tracks_has_empty_shapes_at_once() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages) = session(&dir);
    settle(&mut session, &mut messages).await;
    let id = session.app.selected().unwrap().id;
    session.app.shapes.remove(&id);
    session.app.adventures[1].tracks.clear();
    session.follow_selection();
    assert_eq!(session.app.shapes[&id], Shapes::default());
    assert!(session.app.loading.is_empty());
}

#[tokio::test]
async fn another_message_changes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages) = session(&dir);
    assert!(!session.on_message(Msg::FetchEnded(1)));
}

#[tokio::test]
async fn a_track_that_the_store_lost_meanwhile_has_no_shape_and_no_error() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages) = session(&dir);
    settle(&mut session, &mut messages).await;
    let ridge = session.app.adventures[0].id;
    assert_eq!(session.app.adventures[0].name, "Ridge");
    // The store loses the tracked track. The list in memory still has the track.
    session
        .store
        .remove_track(ridge, TrackKind::Tracked)
        .unwrap();
    session.on_event(&key(KeyCode::Char('j')));
    assert!(session.app.loading.contains(&ridge));
    settle(&mut session, &mut messages).await;
    let shapes = &session.app.shapes[&ridge];
    assert!(shapes.get(TrackKind::Planned).is_some());
    assert!(shapes.get(TrackKind::Tracked).is_none());
    assert_eq!(shapes.error(TrackKind::Tracked), None);
}

/// A read that panics, as a bug in the GPX parse can.
fn panicking_read(_: &Store, _: AdventureId, _: &[TrackKind]) -> Shapes {
    panic!("the parse broke")
}

#[tokio::test]
async fn a_read_that_panics_clears_the_loading_mark_and_shows_the_error() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages) = session(&dir);
    settle(&mut session, &mut messages).await;
    session.read_shapes = panicking_read;
    session.on_event(&key(KeyCode::Char('j')));
    let ridge = session.app.selected().unwrap().id;
    assert!(session.app.loading.contains(&ridge));
    settle(&mut session, &mut messages).await;
    assert!(session.app.loading.is_empty());
    let error = session.app.status.error.clone().unwrap();
    assert!(error.contains("the task failed"), "{error}");
    assert!(
        session.app.shapes[&ridge]
            .error(TrackKind::Tracked)
            .is_some()
    );
}
