//! `:split` and the split through the store, and the share of the recording in the question of `:merge`.

use jiff::civil::date;

use super::*;
use crate::{model::Status, tui::routes::app::Overlay};

/// Moves the cursor of the pick of `:merge` to the adventure `id`.
fn pick(session: &mut Session, id: AdventureId) {
    press(session, "gg");
    while session.app.selected().unwrap().id != id {
        press(session, "j");
    }
}

/// The session with the cursor on "Ridge" (both tracks) in the view of the tracked track.
async fn on_ridge_tracked(
    dir: &tempfile::TempDir,
) -> (Session, mpsc::UnboundedReceiver<Msg>, AdventureId) {
    let (mut session, mut messages) = session(dir);
    settle(&mut session, &mut messages).await;
    press(&mut session, "j");
    let ridge = session.app.selected().unwrap().id;
    assert_eq!(session.app.selected().unwrap().name, "Ridge");
    session.on_event(&key(KeyCode::Tab));
    session.on_event(&key(KeyCode::Tab));
    (session, messages, ridge)
}

#[tokio::test]
async fn split_and_y_move_the_tracked_track_into_a_new_adventure_with_the_cursor() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages, ridge) = on_ridge_tracked(&dir).await;
    run_command(&mut session, LineCommand::Split);
    assert_eq!(session.app.mode(), Mode::Confirm);
    session.on_event(&key(KeyCode::Char('y')));
    assert_eq!(session.app.status.error, None);
    assert_eq!(
        session.app.status.text,
        "moved the tracked track of \"Ridge\" into \"fixture\""
    );
    let adventures = session.store.adventures().unwrap();
    assert_eq!(adventures.len(), 3);
    let new = session.app.selected().unwrap().clone();
    assert_ne!(new.id, ridge);
    assert_eq!(new.name, "fixture");
    assert_eq!(new.status, Status::Done);
    assert_eq!(new.start_date, Some(date(2026, 5, 18)));
    assert_eq!(new.tracks.len(), 1);
    let old = session.app.adventure_by_id(ridge).unwrap();
    assert_eq!(old.status, Status::Planned);
    assert!(old.track(TrackKind::Tracked).is_none());
    // The view belongs to the old adventure, so it resets.
    assert_eq!(session.app.view, crate::tui::routes::app::View::Both);
    settle(&mut session, &mut messages).await;

    // `:merge` of the new adventure into "Ridge" pairs the plan with the recording.
    run_command(&mut session, LineCommand::Merge);
    pick(&mut session, ridge);
    session.on_event(&key(KeyCode::Enter));
    let Some(Overlay::MergeAsk(ask)) = session.app.overlay else {
        panic!("no question");
    };
    assert_eq!(ask.overlap.keep_into, Some(100));
    assert_eq!(ask.overlap.keep_from, None);
}

#[tokio::test]
async fn a_failed_split_shows_its_error_and_keeps_the_adventure() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages, ridge) = on_ridge_tracked(&dir).await;
    refuse_inserts(&dir, "adventures");
    run_command(&mut session, LineCommand::Split);
    session.on_event(&key(KeyCode::Char('y')));
    let error = session.app.status.error.clone().unwrap();
    assert!(error.starts_with("The edit failed:"), "{error}");
    assert_eq!(session.app.selected().unwrap().id, ridge);
    assert_eq!(session.store.adventures().unwrap().len(), 2);
}

#[tokio::test]
async fn an_unreadable_plan_leaves_the_merge_question_without_an_overlap() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages) = session(&dir);
    settle(&mut session, &mut messages).await;
    // "Ridge" goes into "Broken", whose planned file does not parse.
    press(&mut session, "j");
    run_command(&mut session, LineCommand::Merge);
    press(&mut session, "k");
    session.on_event(&key(KeyCode::Enter));
    let Some(Overlay::MergeAsk(ask)) = session.app.overlay else {
        panic!("no question");
    };
    assert_eq!(ask.overlap, crate::tracks::merge::Overlaps::default());
}
