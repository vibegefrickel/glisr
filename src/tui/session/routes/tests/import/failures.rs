//! The ends of `i` after the read: a removal during the draft, a draft that failed, and a
//! store that does not read, take or load the track.

use super::*;

/// Runs SQL on the store of the bench through a second connection.
fn execute(bench: &Bench, sql: &str) {
    rusqlite::Connection::open(Paths::below(bench.dir.path()).database_file())
        .unwrap()
        .execute_batch(sql)
        .unwrap();
}

/// Starts the import of the planned fixture and waits until the read ends and the draft runs.
async fn drafting() -> Bench {
    let mut bench = Bench::plain().await;
    bench.start(Some('p'), &fixture("planned.gpx"));
    bench.settle_the_read().await;
    assert!(bench.session.import.is_some());
    bench
}

#[tokio::test]
async fn a_removal_during_the_draft_ends_the_import() {
    let mut bench = drafting().await;
    let remove = crate::tui::routes::app::Edit::RemoveAdventure(AdventureId(1));
    bench.session.edit(&remove);
    assert!(bench.session.import.is_some());
    bench.settle().await;
    assert_eq!(
        bench.error(),
        "The import failed: the adventure is gone. Nothing imported."
    );
    assert_eq!(bench.session.app.importing, None);
    assert!(bench.session.store.adventures().unwrap().is_empty());
}

#[tokio::test]
async fn a_draft_that_failed_shows_its_error_and_saves_nothing() {
    let mut bench = drafting().await;
    let message = tokio::time::timeout(Duration::from_secs(20), bench.messages.recv())
        .await
        .unwrap()
        .unwrap();
    assert!(matches!(message, Msg::ImportDrafted(Ok(_))), "{message:?}");
    let failed = Msg::ImportDrafted(Err("the track has no points".to_owned()));
    assert!(bench.session.on_message(failed));
    assert_eq!(bench.error(), "The import failed: the track has no points");
    assert!(bench.session.import.is_none());
    assert!(bench.coast().tracks.is_empty());
}

#[tokio::test]
async fn a_stored_track_that_does_not_read_before_the_save_stops_the_import() {
    let mut bench = Bench::plain().await;
    bench.import('p', "planned.gpx").await;
    bench.session.app.view = View::Planned;
    bench.start(None, &fixture("no_elevation.gpx"));
    bench.settle().await;
    assert_eq!(
        bench.question(),
        "\"Coast\" has a planned track. Replace it?"
    );
    // y starts the draft. Then the file names of the stored track turn into bytes that the
    // check before the save does not read.
    bench.session.on_event(&key(KeyCode::Char('y')));
    assert!(bench.session.import.is_some());
    execute(&bench, "UPDATE tracks SET file_names = x'00ff';");
    bench.settle().await;
    let error = bench.error();
    assert!(
        error.starts_with("The import failed: ") && error.contains("file_names"),
        "{error}"
    );
    assert_eq!(bench.session.app.importing, None);
    // The save did not run, so the stored track keeps the bytes.
    let stored: String = rusqlite::Connection::open(Paths::below(bench.dir.path()).database_file())
        .unwrap()
        .query_row("SELECT typeof(file_names) FROM tracks", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(stored, "blob");
}

#[tokio::test]
async fn a_store_that_does_not_take_the_track_shows_the_error() {
    let mut bench = drafting().await;
    refuse_inserts(&bench.dir, "tracks");
    bench.settle().await;
    assert!(
        bench.error().starts_with("The import failed: ")
            && bench.error().contains("the disk is full"),
        "{}",
        bench.error()
    );
    assert!(bench.coast().tracks.is_empty());
    assert_eq!(bench.session.app.importing, None);
}

#[tokio::test]
async fn a_saved_track_whose_list_does_not_load_says_so() {
    let mut bench = drafting().await;
    // The save writes a date that the load of the adventures does not read.
    execute(
        &bench,
        "CREATE TRIGGER spoil AFTER INSERT ON tracks \
         BEGIN UPDATE adventures SET end_date = 'not a date'; END;",
    );
    bench.settle().await;
    assert!(
        bench
            .error()
            .starts_with("Imported, but the list does not load: "),
        "{}",
        bench.error()
    );
    assert_eq!(bench.session.app.importing, None);
    let files: i64 = rusqlite::Connection::open(Paths::below(bench.dir.path()).database_file())
        .unwrap()
        .query_row("SELECT COUNT(*) FROM tracks", [], |row| row.get(0))
        .unwrap();
    assert_eq!(files, 1);
}
