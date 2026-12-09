//! `:merge` and the merge through the store, and the trips in memory after a merge or a removal.

use super::*;
use crate::tracks::merge;

/// Hands the messages of the tasks to the session up to the end of the merge.
async fn merged(session: &mut Session, messages: &mut mpsc::UnboundedReceiver<Msg>) {
    settle_until(session, messages, |message| {
        matches!(message, Msg::Merged { .. })
    })
    .await;
}

/// The session on the list "Broken" (planned, no tracks that load), "Ridge" (both tracks).
/// Both have a planned track, so the question has two answers.
#[tokio::test]
async fn merge_merges_the_selected_adventure_and_keeps_the_cursor_on_the_target() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages) = session(&dir);
    settle(&mut session, &mut messages).await;
    let broken = session.app.selected().unwrap().id;
    run_command(&mut session, LineCommand::Merge);
    press(&mut session, "j");
    assert_eq!(session.app.mode(), Mode::Merge);
    assert!(session.takes_letters());
    session.on_event(&key(KeyCode::Enter));
    assert!(session.app.merge_asks());
    let ridge = session.app.selected().unwrap().id;
    session.on_event(&key(KeyCode::Char('y')));
    assert_eq!(session.app.status.text, "Merging …");
    merged(&mut session, &mut messages).await;
    assert_eq!(session.app.status.text, "merged \"Broken\" into \"Ridge\"");
    assert_eq!(session.app.status.error, None);
    assert_eq!(session.app.mode(), Mode::Normal);
    assert_eq!(session.app.adventures.len(), 1);
    assert_eq!(session.app.selected().unwrap().id, ridge);
    assert!(session.app.adventure_by_id(broken).is_none());
    assert_eq!(session.store.adventures().unwrap().len(), 1);
    // The merge dropped the shapes of the target, or marked the running task of the cursor move
    // as stale. A second task loads the shapes of the target again.
    assert!(!session.app.shapes.contains_key(&ridge));
    while !session.app.shapes.contains_key(&ridge) {
        settle(&mut session, &mut messages).await;
    }
}

/// While the merge task runs, a second `:merge` waits, and the help that the user opens stays
/// open after the end of the merge.
#[tokio::test]
async fn a_running_merge_refuses_a_second_merge_and_keeps_a_new_overlay() {
    use crate::tui::routes::app::Overlay;
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages) = session(&dir);
    settle(&mut session, &mut messages).await;
    run_command(&mut session, LineCommand::Merge);
    press(&mut session, "j");
    session.on_event(&key(KeyCode::Enter));
    session.on_event(&key(KeyCode::Char('y')));
    run_command(&mut session, LineCommand::Merge);
    assert_eq!(
        session.app.status.error.as_deref(),
        Some("A merge runs. Wait for it.")
    );
    assert_eq!(session.app.mode(), Mode::Normal);
    session.app.overlay = Some(Overlay::Help);
    merged(&mut session, &mut messages).await;
    assert_eq!(session.app.overlay, Some(Overlay::Help));
    assert!(!session.app.merging);
}

/// A transport without legs.
fn trip_draft() -> crate::model::TripDraft {
    let departure = "2026-05-18T05:00:00Z";
    crate::model::TripDraft {
        neighbours: crate::model::Neighbours::default(),
        origin: "Ashford".to_owned(),
        destination: "Fernhill".to_owned(),
        itinerary: crate::model::Itinerary {
            departure: departure.parse().unwrap(),
            arrival: departure.parse().unwrap(),
            transfers: 0,
            legs: Vec::new(),
        },
        json: "{}".to_owned(),
    }
}

#[tokio::test]
async fn a_merge_moves_the_transport_in_memory_without_a_change_of_the_tab() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages) = session(&dir);
    settle(&mut session, &mut messages).await;
    let broken = session.app.selected().unwrap().id;
    session
        .store
        .save_transport(&trip_draft(), Some(broken.into()))
        .unwrap();
    session.reload_transports();
    assert_eq!(session.app.transports.len(), 1);
    run_command(&mut session, LineCommand::Merge);
    press(&mut session, "j");
    session.on_event(&key(KeyCode::Enter));
    session.on_event(&key(KeyCode::Char('y')));
    merged(&mut session, &mut messages).await;
    assert_eq!(session.app.status.error, None);
    let ridge = session.app.selected().unwrap().id;
    let adventures: Vec<_> = session
        .app
        .transports
        .iter()
        .map(|transport| transport.adventure)
        .collect();
    assert_eq!(adventures, [Some(ridge)]);
}

#[tokio::test]
async fn an_adventure_removal_keeps_its_transports_without_the_link_in_memory() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages) = session(&dir);
    settle(&mut session, &mut messages).await;
    let broken = session.app.selected().unwrap().id;
    session
        .store
        .save_transport(&trip_draft(), Some(broken.into()))
        .unwrap();
    session.reload_transports();
    assert_eq!(session.app.transports.len(), 1);
    session.edit(&crate::tui::routes::app::Edit::RemoveAdventure(broken));
    assert_eq!(session.app.transports.len(), 1);
    assert_eq!(session.app.transports[0].adventure, None);
}

#[tokio::test]
async fn o_keeps_the_planned_track_of_the_adventure_that_goes_away() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages) = session(&dir);
    settle(&mut session, &mut messages).await;
    run_command(&mut session, LineCommand::Merge);
    press(&mut session, "j");
    session.on_event(&key(KeyCode::Enter));
    session.on_event(&key(KeyCode::Char('o')));
    merged(&mut session, &mut messages).await;
    assert_eq!(session.app.status.error, None);
    let merged = session.app.selected().unwrap().clone();
    assert_eq!(merged.name, "Ridge");
    let bytes = session
        .store
        .track_file(merged.id, TrackKind::Planned)
        .unwrap()
        .unwrap();
    // The planned file of "Broken" replaced the planned file of "Ridge".
    assert_eq!(bytes, b"not a gpx file");
}

#[tokio::test]
async fn a_cancel_at_each_step_changes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages) = session(&dir);
    settle(&mut session, &mut messages).await;
    run_command(&mut session, LineCommand::Merge);
    session.on_event(&key(KeyCode::Esc));
    assert_eq!(session.app.mode(), Mode::Normal);
    run_command(&mut session, LineCommand::Merge);
    press(&mut session, "j");
    session.on_event(&key(KeyCode::Enter));
    assert!(session.app.merge_asks());
    // A key without a meaning keeps the question.
    press(&mut session, "x");
    assert!(session.app.merge_asks());
    session.on_event(&key(KeyCode::Esc));
    assert_eq!(session.app.mode(), Mode::Normal);
    assert_eq!(session.app.adventures.len(), 2);
    assert_eq!(session.store.adventures().unwrap().len(), 2);
    // Enter on the adventure itself does nothing.
    run_command(&mut session, LineCommand::Merge);
    session.on_event(&key(KeyCode::Enter));
    assert!(session.app.merging() && !session.app.merge_asks());
}

#[tokio::test]
async fn a_merge_error_shows_in_red_and_changes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages) = session(&dir);
    settle(&mut session, &mut messages).await;
    let broken = session.app.selected().unwrap().id;
    let ridge = session.app.adventures[0].id;
    // The store merged the two behind the back of the list, so the adventure is gone.
    let (from, into) = (
        session.app.adventure_by_id(broken).unwrap().clone(),
        session.app.adventure_by_id(ridge).unwrap().clone(),
    );
    merge::merge(
        &session.store,
        &from,
        &into,
        KeepPlanned::Into,
        &TimeZone::UTC,
    )
    .unwrap();
    run_command(&mut session, LineCommand::Merge);
    press(&mut session, "j");
    session.on_event(&key(KeyCode::Enter));
    session.on_event(&key(KeyCode::Char('y')));
    merged(&mut session, &mut messages).await;
    let error = session.app.status.error.clone().unwrap();
    assert!(error.starts_with("The merge failed: "), "{error}");
    // The list loads the store again, which has only the merged adventure.
    assert_eq!(session.app.adventures.len(), 1);
    assert_eq!(session.app.selected().unwrap().id, ridge);
    assert_eq!(session.app.mode(), Mode::Normal);
}

/// Another glisr writes a note of "Ridge" after the load of the list. The first `:merge` fails and
/// loads the adventures again, so the second `:merge` merges.
#[tokio::test]
async fn a_merge_of_changed_rows_fails_and_the_next_merge_merges() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages) = session(&dir);
    settle(&mut session, &mut messages).await;
    let ridge = session.app.adventures[0].id;
    session
        .store
        .set_notes(
            ridge,
            crate::model::NoteKind::Before,
            "",
            "Water at the hut",
        )
        .unwrap();
    let merge_keys = |session: &mut Session| {
        run_command(session, LineCommand::Merge);
        press(session, "j");
        session.on_event(&key(KeyCode::Enter));
        session.on_event(&key(KeyCode::Char('y')));
    };
    merge_keys(&mut session);
    merged(&mut session, &mut messages).await;
    let error = session.app.status.error.clone().unwrap();
    assert_eq!(
        error,
        "The merge failed: \"Ridge\" changed after the read of the merge, nothing merged. \
         glisr loaded the adventures again, M can run again."
    );
    assert_eq!(session.store.adventures().unwrap().len(), 2);
    assert_eq!(
        session.app.adventure_by_id(ridge).unwrap().notes,
        "Water at the hut"
    );
    // The pick of `:merge` left the cursor on "Ridge".
    press(&mut session, "k");
    assert_eq!(session.app.selected().unwrap().name, "Broken");
    merge_keys(&mut session);
    merged(&mut session, &mut messages).await;
    assert_eq!(session.app.status.error, None);
    assert_eq!(session.app.status.text, "merged \"Broken\" into \"Ridge\"");
    assert_eq!(session.store.adventures().unwrap().len(), 1);
    assert_eq!(
        session.store.adventures().unwrap()[0].notes,
        "Water at the hut"
    );
}

#[tokio::test]
async fn the_result_of_a_task_that_started_before_the_merge_is_dropped() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages) = session(&dir);
    let broken = session.app.selected().unwrap().id;
    assert!(session.app.loading.contains(&broken));
    session.app.drop_shapes(broken);
    assert!(session.app.stale.contains(&broken));
    // The old result: marked shapes that must not reach the cache.
    let old = Shapes {
        planned: Some(crate::tui::routes::app::tests::shape(3, 1.0)),
        ..Shapes::default()
    };
    assert!(session.on_message(Msg::ShapesLoaded {
        id: broken,
        shapes: old
    }));
    assert!(session.app.stale.is_empty());
    assert!(!session.app.shapes.contains_key(&broken));
    // A second task loads the adventure again.
    assert!(session.app.loading.contains(&broken));
    settle(&mut session, &mut messages).await;
    assert!(session.app.shapes.contains_key(&broken));
}

#[tokio::test]
async fn the_wheel_over_the_details_does_not_move_the_pick() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages) = session(&dir);
    settle(&mut session, &mut messages).await;
    run_command(&mut session, LineCommand::Merge);
    session.app.mouse.layout.screen = ratatui::layout::Rect::new(0, 0, 100, 40);
    session.app.mouse.layout.details = ratatui::layout::Rect::new(50, 0, 40, 30);
    session.app.mouse.layout.adventures = ratatui::layout::Rect::new(0, 0, 40, 30);
    let wheel = |column| {
        Event::Mouse(MouseEvent {
            kind: MouseEventKind::ScrollDown,
            column,
            row: 5,
            modifiers: KeyModifiers::NONE,
        })
    };
    session.on_event(&wheel(60));
    assert_eq!(session.app.cursor, 0);
    session.on_event(&wheel(5));
    assert_eq!(session.app.cursor, 1);
}

#[tokio::test]
async fn a_merge_of_an_adventure_that_the_list_does_not_know_changes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages) = session(&dir);
    settle(&mut session, &mut messages).await;
    let ridge = session.app.adventures[0].id;
    session.app.status.clear();
    session.merge(AdventureId(99), ridge, KeepPlanned::Into);
    assert_eq!(session.app.status.error, None);
    assert_eq!(session.app.status.text, "");
    assert_eq!(session.store.adventures().unwrap().len(), 2);
}

/// A third adventure with a start date that does not parse makes the load after the merge fail.
#[tokio::test]
async fn a_load_error_after_the_merge_says_that_the_merge_happened() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages) = session(&dir);
    settle(&mut session, &mut messages).await;
    let broken = session.app.selected().unwrap().id;
    let ridge = session.app.adventures[0].id;
    let other = session.store.add_adventure("Other").unwrap();
    rusqlite::Connection::open(Paths::below(dir.path()).database_file())
        .unwrap()
        .execute(
            "UPDATE adventures SET start_date = 'not a date' WHERE id = ?1",
            [other.0],
        )
        .unwrap();
    session.merge(broken, ridge, KeepPlanned::Into);
    merged(&mut session, &mut messages).await;
    let error = session.app.status.error.clone().unwrap();
    assert!(
        error.starts_with("Merged, but the list does not load: "),
        "{error}"
    );
    assert_eq!(session.app.overlay, None);
}

#[tokio::test]
async fn a_load_error_of_the_transports_keeps_the_old_transports() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages) = session(&dir);
    settle(&mut session, &mut messages).await;
    let adventure = session.app.selected().unwrap().id;
    session
        .store
        .save_transport(&trip_draft(), Some(adventure.into()))
        .unwrap();
    session.reload_transports();
    rusqlite::Connection::open(Paths::below(dir.path()).database_file())
        .unwrap()
        .execute_batch("DROP TABLE trips;")
        .unwrap();
    session.reload_transports();
    assert_eq!(session.app.transports.len(), 1);
}

#[tokio::test]
async fn a_load_error_of_the_adventures_keeps_the_old_adventures_and_shows_the_error() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages) = session(&dir);
    settle(&mut session, &mut messages).await;
    let before = session.app.adventures.clone();
    rusqlite::Connection::open(Paths::below(dir.path()).database_file())
        .unwrap()
        .execute_batch("DROP TABLE areas;")
        .unwrap();
    session.reload_adventures();
    assert_eq!(session.app.adventures, before);
    let error = session.app.status.error.clone().unwrap();
    assert!(error.starts_with("The adventures do not load: "), "{error}");
}

#[tokio::test]
async fn an_overlap_of_another_question_changes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages) = session(&dir);
    settle(&mut session, &mut messages).await;
    let overlap = merge::Overlaps {
        keep_into: Some(50),
        keep_from: None,
    };
    let message = Msg::MergeOverlapRead {
        from: AdventureId(98),
        into: AdventureId(99),
        result: Ok(overlap),
    };
    assert!(!session.on_message(message));
    assert_eq!(session.app.overlay, None);
}
