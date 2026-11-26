//! The place edits through the session: the keys, the file, the cache and the tasks.

use super::*;
use crate::{
    http::server::{Reply, Server},
    tui::weather::app::{Mode, tests::places},
};

const SEARCH: &str = include_str!("../../../../geo/fixtures/search_leipzig.json");
const VILLAGE: &str = include_str!("../../../../geo/fixtures/reverse_weissenbach.json");

fn press(session: &mut Session, text: &str) {
    for character in text.chars() {
        assert!(!session.on_event(&key(KeyCode::Char(character))));
    }
}

fn saved(session: &Session) -> Vec<Place> {
    session.store.places().unwrap()
}

fn session_for(server: &Server, dir: &Path) -> (Session, mpsc::UnboundedReceiver<Msg>) {
    let (mut session, messages) = wired(dir, places());
    session.site = server.base().to_owned();
    session.search_site = server.base().to_owned();
    session.reverse_site = server.base().to_owned();
    (session, messages)
}

/// The next two messages of an add by coordinates: the forecast and the name, in any order.
async fn settle(session: &mut Session, messages: &mut mpsc::UnboundedReceiver<Msg>, count: usize) {
    for _ in 0..count {
        let message = next(messages).await;
        assert!(session.on_message(message));
    }
}

#[tokio::test]
async fn an_add_by_coordinates_writes_the_file_then_names_and_fetches_the_place() {
    let server = Server::start(vec![
        ("/reverse", Reply::ok(VILLAGE)),
        ("/v1/forecast", Reply::ok(ONE_PLACE)),
    ])
    .await;
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages) = session_for(&server, dir.path());
    press(&mut session, "a");
    assert_eq!(session.app.mode(), Mode::Add);
    press(&mut session, "51.34, 12.37");
    assert!(!session.on_event(&key(KeyCode::Enter)));
    // The file has the place before the answers arrive, without a name.
    let before = saved(&session);
    assert_eq!(before.len(), 5);
    assert_eq!(before[4].name, None);
    settle(&mut session, &mut messages, 2).await;
    let after = saved(&session);
    assert_eq!(after[4].title(), "Weißenbach am Lech, Tyrol");
    assert_eq!(after[..4], before[..4]);
    let new_place = session.app.selected_place().unwrap().clone();
    assert_eq!(new_place.title(), "Weißenbach am Lech, Tyrol");
    assert!(session.app.forecast(&new_place).is_some());
    assert!(
        cache::read(&session.paths, &new_place.id())
            .unwrap()
            .is_some()
    );
}

#[tokio::test]
async fn an_add_by_coordinates_without_an_answer_of_nominatim_keeps_the_coordinates() {
    let server = Server::start(vec![
        ("/reverse", Reply::status(500)),
        ("/v1/forecast", Reply::ok(ONE_PLACE)),
    ])
    .await;
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages) = session_for(&server, dir.path());
    press(&mut session, "a51.34, 12.37");
    session.on_event(&key(KeyCode::Enter));
    settle(&mut session, &mut messages, 2).await;
    assert_eq!(saved(&session)[4].name, None);
    assert_eq!(
        session.app.selected_place().unwrap().title(),
        "51.3400, 12.3700"
    );
    // The name message came last or first. In both orders the note stays or the fetch clears it.
    assert!(session.app.status.error.is_none());
}

#[tokio::test]
async fn an_add_from_the_search_list_writes_the_file_and_fetches_the_place() {
    let server = Server::start(vec![
        ("/v1/search", Reply::ok(SEARCH)),
        ("/v1/forecast", Reply::ok(ONE_PLACE)),
        ("/reverse", Reply::status(500)),
    ])
    .await;
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages) = session_for(&server, dir.path());
    press(&mut session, "aLeipzig");
    session.on_event(&key(KeyCode::Enter));
    let message = next(&mut messages).await;
    assert!(matches!(&message, Msg::SearchFinished { query, .. } if query == "Leipzig"));
    assert!(session.on_message(message));
    press(&mut session, "j");
    session.on_event(&key(KeyCode::Enter));
    let added = saved(&session)[4].clone();
    assert_eq!(added.name.as_deref(), Some("Leipzig, Saskatchewan"));
    // A hit has its name, so the session asks Nominatim for nothing.
    settle(&mut session, &mut messages, 1).await;
    assert!(
        server
            .requests()
            .iter()
            .all(|request| !request.contains("/reverse"))
    );
}

#[tokio::test]
async fn a_failed_search_shows_the_error() {
    let server = Server::start(vec![("/v1/search", Reply::status(500))]).await;
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages) = session_for(&server, dir.path());
    press(&mut session, "aLeipzig");
    session.on_event(&key(KeyCode::Enter));
    let message = next(&mut messages).await;
    assert!(session.on_message(message));
    let error = session.app.status.error.clone().unwrap();
    assert!(error.starts_with("Open-Meteo did not answer: "), "{error}");
    assert_eq!(session.app.mode(), Mode::Normal);
}

#[tokio::test]
async fn a_search_that_the_loop_does_not_hear_ends_quietly() {
    let server = Server::start(vec![
        ("/v1/search", Reply::ok(SEARCH)),
        ("/reverse", Reply::ok(VILLAGE)),
    ])
    .await;
    let dir = tempfile::tempdir().unwrap();
    let (session, messages) = session_for(&server, dir.path());
    drop(messages);
    session.start_search("Leipzig".to_owned());
    let id = places()[0].id();
    session.start_lookup(id, 48.771, 9.882);
    // The tasks end on their own. The test waits for the server to see both requests.
    for _ in 0..200 {
        if server.requests().len() == 2 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(server.requests().len(), 2);
}

#[test]
fn a_rename_a_star_and_a_move_save_the_places_at_once() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages) = wired(dir.path(), places());
    assert!(saved(&session).is_empty());
    // Leipzig is the starred place and the cursor is on it.
    press(&mut session, "R");
    press(&mut session, "!");
    session.on_event(&key(KeyCode::Enter));
    assert_eq!(saved(&session)[1].name.as_deref(), Some("Leipzig, Saxony!"));
    // `j` selects Talheim, the first other place. `s` stars it.
    press(&mut session, "js");
    assert!(saved(&session)[0].starred);
    // The starred places are Talheim and Leipzig! in the order of the list. `J` swaps them.
    press(&mut session, "J");
    let names: Vec<_> = saved(&session)
        .iter()
        .map(|place| place.name.clone().unwrap_or_default())
        .collect();
    assert_eq!(
        names,
        [
            "Leipzig, Saxony!",
            "Talheim, Example Region",
            "Bergdorf, Hills",
            ""
        ]
    );
    press(&mut session, "K");
    assert_eq!(saved(&session)[0].short_name(), "Talheim");
}

#[tokio::test]
async fn an_edit_keeps_a_place_that_glisr_weather_add_wrote_meanwhile() {
    let server = Server::start(vec![("/v1/forecast", Reply::ok(ONE_PLACE))]).await;
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages) = session_for(&server, dir.path());
    session.store.save_places(&places()).unwrap();
    let foreign = place("Oberhof", Some("Thuringia"), 50.7050, 10.7266);
    session.store.add_place(&foreign).unwrap();
    // Leipzig is the starred place and the cursor is on it. `R` renames it.
    press(&mut session, "R!");
    session.on_event(&key(KeyCode::Enter));
    let stored = saved(&session);
    assert_eq!(stored.len(), 5);
    assert_eq!(stored[1].name.as_deref(), Some("Leipzig, Saxony!"));
    assert_eq!(stored[4], foreign);
    assert_eq!(session.app.places, stored);
    assert_eq!(
        session.app.selected_place().map(Place::id),
        Some(stored[1].id())
    );
    // The new place gets its forecast.
    settle(&mut session, &mut messages, 1).await;
    assert_eq!(server.requests().len(), 1);
}

#[test]
fn a_remove_with_y_deletes_the_place_and_its_cache_file() {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::below(dir.path());
    let doomed = places()[1].clone();
    cache::write(
        &paths,
        &doomed.id(),
        &crate::tui::weather::app::tests::forecast(2),
    )
    .unwrap();
    let (mut session, _messages) = wired(dir.path(), places());
    press(&mut session, "x");
    assert_eq!(session.app.mode(), Mode::Confirm);
    press(&mut session, "y");
    assert_eq!(session.app.mode(), Mode::Normal);
    assert_eq!(saved(&session).len(), 3);
    assert!(
        saved(&session)
            .iter()
            .all(|place| place.id() != doomed.id())
    );
    assert_eq!(cache::read(&session.paths, &doomed.id()).unwrap(), None);
}

#[test]
fn a_remove_that_the_user_cancels_changes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::below(dir.path());
    let kept = places()[1].clone();
    cache::write(
        &paths,
        &kept.id(),
        &crate::tui::weather::app::tests::forecast(2),
    )
    .unwrap();
    let (mut session, _messages) = wired(dir.path(), places());
    press(&mut session, "x");
    assert!(!session.on_event(&key(KeyCode::Esc)));
    press(&mut session, "x");
    press(&mut session, "n");
    assert_eq!(session.app.mode(), Mode::Confirm);
    session.on_event(&key(KeyCode::Esc));
    assert!(saved(&session).is_empty());
    assert!(cache::read(&session.paths, &kept.id()).unwrap().is_some());
    assert_eq!(session.app.places.len(), 4);
}

#[test]
fn a_failed_write_shows_the_error() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages) = wired(dir.path(), places());
    press(&mut session, "s");
    assert_eq!(session.app.status.error, None);
    // A directory with a child in the place of the database makes the open fail, also for root.
    let database = session.paths.database_file();
    std::fs::remove_file(&database).unwrap();
    std::fs::create_dir_all(database.join("child")).unwrap();
    press(&mut session, "s");
    let error = session.app.status.error.clone().unwrap();
    assert!(error.contains("glisr.sqlite3"), "{error}");
    assert!(database.join("child").is_dir());
}

#[test]
fn a_remove_with_a_cache_that_cannot_go_still_writes_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::below(dir.path());
    let doomed = places()[1].clone();
    // A directory in the place of the cache file makes the delete fail.
    std::fs::create_dir_all(paths.forecast_dir().join(format!("{}.json", doomed.id()))).unwrap();
    let (mut session, _messages) = wired(dir.path(), places());
    press(&mut session, "xy");
    assert_eq!(saved(&session).len(), 3);
}

#[test]
fn a_dialog_ignores_the_mouse_and_takes_the_letters() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages) = wired(dir.path(), places());
    press(&mut session, "a");
    assert!(!session.on_event(&mouse(MouseEventKind::ScrollDown)));
    assert_eq!(session.app.mode(), Mode::Add);
    // `q` goes into the text and does not quit. Ctrl-c quits.
    press(&mut session, "q");
    assert_eq!(session.app.input.text(), "q");
    let ctrl_c = Event::Key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL));
    assert!(session.on_event(&ctrl_c));
}

#[test]
fn a_forecast_of_a_removed_place_leaves_no_cache_file() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages) = wired(dir.path(), places());
    let gone = place("Gone", None, 1.0, 2.0);
    let kept = places()[1].clone();
    let forecast = crate::tui::weather::app::tests::forecast(2);
    for id in [gone.id(), kept.id()] {
        cache::write(&session.paths, &id, &forecast).unwrap();
    }
    let message = Msg::ForecastsFetched(Ok(Fetched {
        forecasts: vec![(gone.id(), forecast.clone()), (kept.id(), forecast.clone())],
        dropped: Vec::new(),
    }));
    assert!(session.on_message(message));
    assert_eq!(cache::read(&session.paths, &gone.id()).unwrap(), None);
    assert!(cache::read(&session.paths, &kept.id()).unwrap().is_some());
    assert_eq!(session.app.forecast(&gone), None);
    assert_eq!(session.app.forecast(&kept), Some(&forecast));
}
