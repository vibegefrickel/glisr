//! `:import` while other things change: an open dialog, `gr`, a removal, a merge or a second
//! import.

use super::*;
use crate::tui::session::command::NOTHING_SELECTED;

#[tokio::test]
async fn the_question_waits_until_no_other_dialog_is_open() {
    let mut bench = Bench::plain().await;
    bench.import('p', "planned.gpx").await;
    bench.start('p', &fixture("planned.gpx"));
    bench.press('/');
    assert_eq!(bench.session.app.mode(), Mode::Filter);
    bench.settle_the_read().await;
    assert_eq!(bench.session.app.mode(), Mode::Filter);
    bench.session.on_event(&key(KeyCode::Esc));
    assert_eq!(
        bench.question(),
        "\"Coast\" has a planned track. Replace it?"
    );
}

/// A `g` while the file loads drops when the question opens, so the key after the answer works.
#[tokio::test]
async fn the_question_drops_a_waiting_prefix() {
    let mut bench = Bench::plain().await;
    bench.import('p', "planned.gpx").await;
    bench.start('p', &fixture("planned.gpx"));
    bench.press('g');
    assert_eq!(bench.session.app.keys.pending(), Some("g"));
    bench.settle_the_read().await;
    assert_eq!(
        bench.question(),
        "\"Coast\" has a planned track. Replace it?"
    );
    assert_eq!(bench.session.app.keys.pending(), None);
    bench.answer(KeyCode::Char('n')).await;
    bench.press('l');
    assert!(bench.session.app.focused_box().is_some());
}

/// Enter on the command line closes the line, runs the command, then lets the question open. So
/// `:delete!` with nothing to remove cannot answer the question of the import with its `y`.
#[tokio::test]
async fn the_question_waits_until_a_command_ran_and_delete_never_answers_it() {
    let mut bench = Bench::plain().await;
    bench.import('p', "planned.gpx").await;
    bench.start('p', &fixture("planned.gpx"));
    assert!(bench.session.open_command_line());
    bench.settle_the_read().await;
    assert_eq!(bench.session.app.mode(), Mode::Command);
    // The filter hides every adventure, so `x` finds nothing.
    bench.session.app.set_filter("no such adventure");
    bench.session.close_command_line();
    assert_eq!(bench.session.app.mode(), Mode::Normal);
    bench.session.delete(false);
    assert_eq!(bench.session.app.status.text, NOTHING_SELECTED);
    bench.session.after_command();
    assert_eq!(
        bench.question(),
        "\"Coast\" has a planned track. Replace it?"
    );
    assert_eq!(bench.session.store.adventures().unwrap().len(), 1);
}

#[tokio::test]
async fn an_adventure_that_goes_away_during_the_import_ends_it() {
    let mut bench = Bench::plain().await;
    bench.start('p', &fixture("planned.gpx"));
    bench
        .session
        .store
        .remove_adventure(AdventureId(1))
        .unwrap();
    bench.settle().await;
    assert_eq!(bench.error(), "The import failed: the adventure is gone");
    assert!(bench.session.store.adventures().unwrap().is_empty());
}

#[tokio::test]
async fn a_late_message_without_an_import_changes_nothing() {
    let mut bench = Bench::plain().await;
    assert!(
        !bench
            .session
            .on_message(Msg::ImportLoaded(Err("late".to_owned())))
    );
    assert!(
        !bench
            .session
            .on_message(Msg::ImportDrafted(Err("late".to_owned())))
    );
    bench.session.import_answer(true);
    assert_eq!(bench.session.app.status.error, None);
}

#[tokio::test]
async fn a_question_that_g_r_closed_opens_again() {
    let mut bench = Bench::plain().await;
    bench.import('t', "tracked_day1.gpx").await;
    bench.import('t', "tracked_day2.gpx").await;
    let question = bench.question();
    // `gr` of the Gear tab closes every dialog of the Routes tab.
    bench.session.open_adventure(AdventureId(1));
    assert_eq!(bench.question(), question);
    // Another way to close the overlay: the next key opens the question again.
    bench.session.app.overlay = None;
    bench.session.on_event(&key(KeyCode::Char('j')));
    assert_eq!(bench.question(), question);
    bench.answer(KeyCode::Char('y')).await;
    assert_eq!(
        bench.file_names(TrackKind::Tracked),
        ["tracked_day1.gpx", "tracked_day2.gpx"]
    );
    assert_eq!(bench.session.app.importing, None);
    assert_eq!(bench.session.app.overlay, None);
}

#[tokio::test]
async fn a_track_that_a_removal_changed_during_the_import_stays_as_it_is() {
    let mut bench = Bench::plain().await;
    bench.import('t', "tracked_day1.gpx").await;
    bench.start('t', &fixture("tracked_day2.gpx"));
    // The removal question of `x` is open when the file arrives, so the import question waits.
    bench.press('x');
    bench.settle_the_read().await;
    assert!(
        bench
            .question()
            .starts_with("remove \"Coast\" with its tracks")
    );
    bench.press('t');
    assert!(bench.coast().track(TrackKind::Tracked).is_none());
    assert_eq!(
        bench.question(),
        "\"Coast\" has a tracked track. Add 2026-05-19 from tracked_day2.gpx?"
    );
    bench.answer(KeyCode::Char('y')).await;
    assert_eq!(
        bench.error(),
        "The import failed: the tracked track of \"Coast\" changed during the import. \
         Nothing imported. Import the file again."
    );
    assert!(bench.coast().track(TrackKind::Tracked).is_none());
    assert_eq!(bench.session.app.importing, None);
}

#[tokio::test]
async fn a_second_import_with_the_same_file_names_during_the_question_stops_the_save() {
    let mut bench = Bench::plain().await;
    bench.import('t', "tracked_day1.gpx").await;
    bench.import('t', "tracked_day2.gpx").await;
    assert!(bench.question().contains("Add 2026-05-19"));
    // A second import in another terminal changes the GPX file, but not the file names.
    let copy = std::fs::read(fixture("tracked_copy.gpx")).unwrap();
    let mut other = draft(TrackKind::Tracked, &copy);
    other.file_names = vec!["tracked_day1.gpx".to_owned()];
    let target = AdventureTarget::Existing(AdventureId(1));
    bench.session.store.save_track(&target, &other).unwrap();
    bench.answer(KeyCode::Char('y')).await;
    assert_eq!(
        bench.error(),
        "The import failed: the tracked track of \"Coast\" changed during the import. \
         Nothing imported. Import the file again."
    );
    let stored = bench
        .session
        .store
        .track_file(AdventureId(1), TrackKind::Tracked)
        .unwrap()
        .unwrap();
    assert_eq!(stored, copy);
}

/// The error of an import whose adventure went away.
const GONE: &str = "The import failed: the adventure is gone. Nothing imported.";

#[tokio::test]
async fn a_removal_and_a_new_adventure_with_the_same_id_during_the_read_end_the_import() {
    let mut bench = Bench::plain().await;
    bench.start('p', &fixture("planned.gpx"));
    let remove = crate::tui::routes::app::Edit::RemoveAdventure(AdventureId(1));
    bench.session.edit(&remove);
    let add = crate::tui::routes::app::Edit::AddAdventure("Ridge".to_owned());
    bench.session.edit(&add);
    // SQLite gives the id of the removed newest adventure to the new one.
    assert_eq!(bench.coast().id, AdventureId(1));
    bench.settle().await;
    assert_eq!(bench.error(), GONE);
    let adventure = bench.coast();
    assert_eq!(adventure.name, "Ridge");
    assert!(adventure.tracks.is_empty());
    assert!(bench.session.import.is_none());
    assert_eq!(bench.session.app.importing, None);
}

#[tokio::test]
async fn a_rename_in_glisr_during_the_draft_keeps_the_import() {
    let mut bench = Bench::plain().await;
    bench.start('p', &fixture("planned.gpx"));
    bench.settle_the_read().await;
    let rename = crate::tui::routes::app::Edit::Rename(AdventureId(1), "Cliffs".to_owned());
    bench.session.edit(&rename);
    bench.settle().await;
    assert_eq!(bench.session.app.status.error, None);
    let adventure = bench.coast();
    assert_eq!(adventure.name, "Cliffs");
    assert!(adventure.track(TrackKind::Planned).is_some());
}

/// Another process removes the adventure during the draft and adds a new one, which gets its
/// id. The tab change loads the list again, but the save still checks the name that the join
/// read, so the track does not go into the new adventure.
#[tokio::test]
async fn a_new_adventure_of_another_process_with_the_id_gets_no_track() {
    let mut bench = Bench::plain().await;
    bench.start('p', &fixture("planned.gpx"));
    bench.settle_the_read().await;
    let store = &bench.session.store;
    store.remove_adventure(AdventureId(1)).unwrap();
    assert_eq!(store.add_adventure("Valley").unwrap(), AdventureId(1));
    bench.session.reload_adventures();
    bench.settle().await;
    let error = bench.error();
    assert!(error.contains("changed outside glisr"), "{error}");
    let adventure = bench.coast();
    assert_eq!(adventure.name, "Valley");
    assert!(adventure.tracks.is_empty());
    assert_eq!(bench.session.app.importing, None);
}

#[tokio::test]
async fn a_removal_during_the_question_ends_the_import_at_once() {
    let mut bench = Bench::plain().await;
    bench.import('t', "tracked_day1.gpx").await;
    bench.import('t', "tracked_day2.gpx").await;
    assert!(bench.question().contains("Add 2026-05-19"));
    bench.session.app.overlay = None;
    let remove = crate::tui::routes::app::Edit::RemoveAdventure(AdventureId(1));
    bench.session.edit(&remove);
    assert!(bench.session.import.is_none());
    assert_eq!(bench.error(), GONE);
    assert_eq!(bench.session.app.importing, None);
    assert!(bench.session.store.adventures().unwrap().is_empty());
}

#[tokio::test]
async fn a_merge_of_the_adventure_of_the_import_into_another_ends_the_import() {
    let mut bench = Bench::plain().await;
    let add = |name: &str| crate::tui::routes::app::Edit::AddAdventure(name.to_owned());
    bench.session.edit(&add("Ridge"));
    assert_eq!(bench.session.app.selected().unwrap().id, AdventureId(2));
    bench.start('p', &fixture("planned.gpx"));
    bench
        .session
        .merge(AdventureId(2), AdventureId(1), KeepPlanned::Into);
    // The merge runs in a task. The loop takes its end first, as on a fast store, and the
    // messages of the import after it. "Lake" comes after the merge, so it can take the id of
    // "Ridge".
    let mut held = Vec::new();
    loop {
        let message = bench.messages.recv().await.unwrap();
        if matches!(message, Msg::Merged { .. }) {
            bench.session.on_message(message);
            break;
        }
        held.push(message);
    }
    for message in held {
        bench.session.on_message(message);
    }
    bench.session.edit(&add("Lake"));
    bench.settle().await;
    assert_eq!(bench.error(), GONE);
    let adventures = bench.session.store.adventures().unwrap();
    assert_eq!(adventures.len(), 2);
    assert!(
        adventures
            .iter()
            .all(|adventure| adventure.tracks.is_empty())
    );
}

#[tokio::test]
async fn a_removal_of_another_adventure_keeps_the_import() {
    let mut bench = Bench::plain().await;
    let add = crate::tui::routes::app::Edit::AddAdventure("Ridge".to_owned());
    bench.session.edit(&add);
    for index in 0..2 {
        bench.session.app.select(index);
        if bench.session.app.selected().unwrap().id == AdventureId(1) {
            break;
        }
    }
    assert_eq!(bench.session.app.selected().unwrap().id, AdventureId(1));
    bench.start('p', &fixture("planned.gpx"));
    let remove = crate::tui::routes::app::Edit::RemoveAdventure(AdventureId(2));
    bench.session.edit(&remove);
    bench.settle().await;
    assert_eq!(bench.error(), "");
    assert!(bench.coast().track(TrackKind::Planned).is_some());
}
