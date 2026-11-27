//! The session of the Transport tab on a temporary store and the test server with the invented
//! plan of `src/transit/fixtures/plan.json`. No test asks Transitous or opens a browser.

use std::{cell::RefCell, io};

use crossterm::event::{KeyEvent, MouseButton, MouseEvent, MouseEventKind};

use super::*;
use crate::{
    http::server::{Reply, Server},
    model::{AdventureTarget, TrackDraft, TrackKind, TrackSource},
    paths::Paths,
    tracks::{file, stats},
    transit::booking,
    tui::transport::app::Overlay,
};

const PLANNED: &str = include_str!("../../../tracks/fixtures/planned.gpx");
const PLAN: &str = include_str!("../../../transit/fixtures/plan.json");

thread_local! {
    /// The URLs that `record_open` got, in place of a browser.
    static OPENED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// Records the URL and opens nothing.
#[expect(
    clippy::unnecessary_wraps,
    reason = "the opener of the session returns a result"
)]
fn record_open(url: &str) -> io::Result<()> {
    OPENED.with(|opened| opened.borrow_mut().push(url.to_owned()));
    Ok(())
}

/// The URLs that the session opened since the last call.
fn opened() -> Vec<String> {
    OPENED.with(RefCell::take)
}

/// A starred place, home.
fn home() -> Place {
    Place {
        latitude: 51.3,
        longitude: 12.3,
        name: Some("Ashford".to_owned()),
        country: None,
        starred: true,
    }
}

/// A store with one planned adventure from 18 to 20 May 2026 with the planned fixture track, and
/// the session in UTC on it with home and the recorder of the URLs. The adventure has no trip, so
/// it shows as the pending adventure of `a`, without the prompt.
fn session(dir: &tempfile::TempDir) -> (Session, mpsc::UnboundedReceiver<Msg>, AdventureId) {
    let store = Store::open(Paths::below(dir.path()).database_file()).unwrap();
    let segments = file::segments(&file::read(PLANNED.as_bytes()).unwrap());
    let draft = TrackDraft {
        kind: TrackKind::Planned,
        source: TrackSource::Other,
        file_names: vec!["fixture.gpx".to_owned()],
        gpx: PLANNED.as_bytes().to_vec(),
        stats: stats::of_segments(&segments, false).unwrap(),
        days: None,
        region: Some("Fernhill".to_owned()),
        link: None,
    };
    let id = store
        .save_track(&AdventureTarget::New("Ridge".to_owned()), &draft)
        .unwrap();
    let days = (
        jiff::civil::date(2026, 5, 18),
        jiff::civil::date(2026, 5, 20),
    );
    store.set_dates(id, Some(days)).unwrap();
    let adventures = store.adventures().unwrap();
    let (tx, messages) = mpsc::unbounded_channel();
    let mut session = Session::new(&Config::default(), store, adventures.clone(), tx);
    session.app.zone = TimeZone::UTC;
    session.open_url = record_open;
    session.share(&adventures, &[home()], &[]);
    session.app.pending = Some(id);
    session.app.sync_list(Some(id));
    opened();
    (session, messages, id)
}

/// Waits for the next message of a task and hands it to the session.
async fn settle(session: &mut Session, messages: &mut mpsc::UnboundedReceiver<Msg>) -> bool {
    let message = tokio::time::timeout(Duration::from_secs(20), messages.recv())
        .await
        .unwrap()
        .unwrap();
    session.on_message(message)
}

fn key(code: KeyCode) -> Event {
    Event::Key(KeyEvent::from(code))
}

/// Presses each character as a key.
fn press(session: &mut Session, characters: &str) {
    for character in characters.chars() {
        session.on_event(&key(KeyCode::Char(character)));
    }
}

/// Clears the field of the open prompt and types `text`.
fn type_text(session: &mut Session, text: &str) {
    session.on_event(&Event::Key(KeyEvent::new(
        KeyCode::Char('u'),
        KeyModifiers::CONTROL,
    )));
    press(session, text);
}

#[tokio::test]
async fn a_picks_the_adventure_the_first_trip_keeps_it_and_x_of_the_last_trip_drops_it() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages, id) = session(&dir);
    session.app.release_pending();
    assert!(session.app.order.is_empty());
    let server = Server::start(vec![("/api/v1/plan", Reply::ok(PLAN))]).await;
    session.site = server.base().to_owned();
    press(&mut session, "a");
    assert_eq!(session.app.mode(), Mode::Pick);
    assert!(session.takes_letters());
    press(&mut session, "q");
    assert_eq!(session.app.mode(), Mode::Pick);
    session.on_event(&key(KeyCode::Backspace));
    session.on_event(&key(KeyCode::Enter));
    assert_eq!(session.app.mode(), Mode::Edit);
    assert_eq!(session.app.pending, Some(id));
    assert_eq!(session.app.order.len(), 1);
    session.on_event(&key(KeyCode::Enter));
    assert!(settle(&mut session, &mut messages).await);
    session.on_event(&key(KeyCode::Enter));
    assert_eq!(session.app.status.text, "stored the outbound trip");
    assert_eq!(session.app.pending, None);
    // The boxes have the focus: `j` and `k` change the box, and the adventure stays.
    press(&mut session, "jk");
    assert_eq!(session.app.order.len(), 1);
    press(&mut session, "xy");
    assert_eq!(session.app.status.text, "removed the outbound trip");
    assert!(session.app.order.is_empty());
}

#[tokio::test]
async fn f_searches_enter_stores_the_trip_and_x_removes_it() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages, id) = session(&dir);
    let server = Server::start(vec![("/api/v1/plan", Reply::ok(PLAN))]).await;
    session.site = server.base().to_owned();
    press(&mut session, "f");
    assert_eq!(session.app.mode(), Mode::Edit);
    assert!(session.takes_letters());
    session.on_event(&key(KeyCode::Enter));
    assert!(session.app.searching.is_some());
    assert!(settle(&mut session, &mut messages).await);
    assert_eq!(session.app.mode(), Mode::Pick);
    let request = &server.requests()[0];
    assert!(request.contains("fromPlace=51.3%2C12.3"), "{request}");
    assert!(
        request.contains("time=2026-05-18T07%3A00%3A00Z"),
        "{request}"
    );
    session.on_event(&key(KeyCode::Enter));
    assert_eq!(session.app.status.text, "stored the outbound trip");
    let stored = session.store.trips().unwrap();
    assert_eq!(stored.len(), 1);
    assert_eq!(stored[0].adventure, id);
    assert_eq!(stored[0].origin, "Ashford");
    assert_eq!(stored[0].destination, "Fernhill");
    assert_eq!(stored[0].itinerary.legs.len(), 4);
    assert_eq!(session.app.trips, stored);
    press(&mut session, "x");
    assert_eq!(session.app.mode(), Mode::Confirm);
    press(&mut session, "y");
    assert_eq!(session.app.status.text, "removed the outbound trip");
    assert!(session.store.trips().unwrap().is_empty());
    assert!(session.app.trips.is_empty());
}

#[tokio::test]
async fn a_search_error_shows_in_the_message_row() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages, _id) = session(&dir);
    let server = Server::start(vec![("/api/v1/plan", Reply::status(503))]).await;
    session.site = server.base().to_owned();
    press(&mut session, "f");
    session.on_event(&key(KeyCode::Enter));
    assert!(settle(&mut session, &mut messages).await);
    let error = session.app.status.error.clone().unwrap();
    assert!(error.starts_with("the search failed: "), "{error}");
    assert!(error.contains("HTTP status 503"), "{error}");
    assert_eq!(session.app.searching, None);
    assert_eq!(session.app.overlay, None);
}

#[tokio::test]
async fn without_home_the_search_asks_for_a_place() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages, _id) = session(&dir);
    let server = Server::start(vec![("/api/v1/plan", Reply::ok(PLAN))]).await;
    session.site = server.base().to_owned();
    let adventures = session.app.adventures.clone();
    session.share(&adventures, &[], &[]);
    assert_eq!(session.app.home(), None);
    press(&mut session, "f");
    session.on_event(&key(KeyCode::Enter));
    let Some(Overlay::Prompt(prompt)) = &session.app.overlay else {
        panic!("no home prompt");
    };
    assert_eq!(
        prompt.kind.label(),
        "home, a place of Weather or lat, lon: "
    );
    assert!(session.app.searching.is_none());
    type_text(&mut session, "51.6, 12.6");
    session.on_event(&key(KeyCode::Enter));
    assert!(settle(&mut session, &mut messages).await);
    let request = &server.requests()[0];
    assert!(request.contains("fromPlace=51.6%2C12.6"), "{request}");
    assert_eq!(session.app.mode(), Mode::Pick);
}

#[tokio::test]
async fn the_answer_of_another_search_changes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages, _id) = session(&dir);
    let server = Server::start(vec![("/api/v1/plan", Reply::ok(PLAN))]).await;
    session.site = server.base().to_owned();
    press(&mut session, "f");
    session.on_event(&key(KeyCode::Enter));
    let message = tokio::time::timeout(Duration::from_secs(20), messages.recv())
        .await
        .unwrap()
        .unwrap();
    let running = session.app.searching.take();
    assert!(!session.on_message(message.clone()));
    session.app.searching = running;
    assert!(!session.on_message(Msg::FetchEnded(1)));
    assert!(session.on_message(message));
}

#[tokio::test]
async fn a_save_of_a_removed_adventure_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages, id) = session(&dir);
    let server = Server::start(vec![("/api/v1/plan", Reply::ok(PLAN))]).await;
    session.site = server.base().to_owned();
    press(&mut session, "f");
    session.on_event(&key(KeyCode::Enter));
    settle(&mut session, &mut messages).await;
    session.store.remove_adventure(id).unwrap();
    session.on_event(&key(KeyCode::Enter));
    let error = session.app.status.error.clone().unwrap();
    assert!(error.contains("does not exist"), "{error}");
    session.remove(id, Direction::Outbound);
    let error = session.app.status.error.clone().unwrap();
    assert!(error.contains("outbound trip"), "{error}");
}

#[test]
fn o_d_and_o_l_open_the_sites_and_g_r_asks_for_the_routes_tab() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages, id) = session(&dir);
    press(&mut session, "od");
    press(&mut session, "ol");
    assert_eq!(
        opened(),
        [
            booking::BAHN_SEARCH.to_owned(),
            booking::LDE_PLANNER.to_owned()
        ]
    );
    assert!(
        session.app.status.text.contains("opened"),
        "{}",
        session.app.status.text
    );
    press(&mut session, "gr");
    assert_eq!(session.take_navigation(), Some(Navigate::Routes(id)));
    assert_eq!(session.take_navigation(), None);
    press(&mut session, "g");
    session.left_tab();
    press(&mut session, "r");
    assert_eq!(session.take_navigation(), None);
}

#[test]
fn an_opener_error_shows_in_the_message_row() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages, _id) = session(&dir);
    session.open_url = |_| Err(io::Error::other("no browser"));
    press(&mut session, "ol");
    let error = session.app.status.error.clone().unwrap();
    assert!(error.contains("no browser"), "{error}");
}

#[test]
fn the_help_takes_the_next_key_and_q_and_ctrl_c_quit() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages, _id) = session(&dir);
    press(&mut session, "?");
    assert_eq!(session.app.mode(), Mode::Help);
    assert!(!session.on_event(&key(KeyCode::Char('q'))));
    assert_eq!(session.app.mode(), Mode::Normal);
    let mut release = KeyEvent::new(KeyCode::Char('q'), KeyModifiers::NONE);
    release.kind = KeyEventKind::Release;
    assert!(!session.on_event(&Event::Key(release)));
    assert!(!session.on_event(&key(KeyCode::Char('z'))));
    assert!(!session.on_event(&Event::FocusGained));
    press(&mut session, "f");
    let control_c = Event::Key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL));
    assert!(session.on_event(&control_c));
    session.app.overlay = None;
    assert!(session.on_event(&key(KeyCode::Char('q'))));
}

#[test]
fn a_click_reaches_the_app_and_a_dialog_keeps_the_list_still() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages, _id) = session(&dir);
    session.app.layout.boxes = vec![(Direction::Return, ratatui::layout::Rect::new(40, 5, 30, 5))];
    let click = Event::Mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: 45,
        row: 6,
        modifiers: KeyModifiers::NONE,
    });
    press(&mut session, "?");
    session.on_event(&click);
    assert_eq!(session.app.direction, Direction::Outbound);
    session.app.overlay = None;
    session.on_event(&click);
    assert_eq!(session.app.direction, Direction::Return);
}

#[tokio::test]
async fn results_that_arrive_under_the_help_wait_until_it_closes() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages, _id) = session(&dir);
    let server = Server::start(vec![("/api/v1/plan", Reply::ok(PLAN))]).await;
    session.site = server.base().to_owned();
    press(&mut session, "f");
    session.on_event(&key(KeyCode::Enter));
    press(&mut session, "?");
    assert!(settle(&mut session, &mut messages).await);
    assert_eq!(session.app.mode(), Mode::Help);
    assert!(session.app.ready.is_some());
    press(&mut session, "y");
    assert_eq!(session.app.mode(), Mode::Pick);
    assert!(session.app.ready.is_none());
    assert_eq!(session.app.picker().unwrap().filter.text(), "");
}

#[tokio::test]
async fn a_click_that_closes_the_help_opens_the_waiting_results() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages, _id) = session(&dir);
    let server = Server::start(vec![("/api/v1/plan", Reply::ok(PLAN))]).await;
    session.site = server.base().to_owned();
    press(&mut session, "f");
    session.on_event(&key(KeyCode::Enter));
    press(&mut session, "?");
    settle(&mut session, &mut messages).await;
    session.on_event(&Event::Mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: 1,
        row: 1,
        modifiers: KeyModifiers::NONE,
    }));
    assert_eq!(session.app.mode(), Mode::Pick);
}

#[test]
fn g_t_to_another_adventure_closes_a_prompt_of_f_and_keeps_a_question() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages, ridge) = session(&dir);
    let coast = session.store.add_adventure("Coast").unwrap();
    let adventures = session.store.adventures().unwrap();
    session.share(&adventures, &[home()], &[]);
    assert_eq!(session.app.selected().unwrap().id, ridge);
    press(&mut session, "f");
    assert_eq!(session.app.mode(), Mode::Edit);
    // The same adventure keeps the prompt.
    session.open_adventure(ridge);
    assert_eq!(session.app.mode(), Mode::Edit);
    // Another adventure closes it, so Enter can never search the trip of the wrong adventure.
    session.open_adventure(coast);
    assert_eq!(session.app.overlay, None);
    assert_eq!(session.app.selected().unwrap().id, coast);
    // A question holds its adventure, so it stays, and the cursor stays on its adventure.
    let question = crate::tui::transport::app::Question {
        text: "remove the outbound trip".to_owned(),
        adventure: coast,
        direction: Direction::Outbound,
    };
    session.app.overlay = Some(Overlay::Question(question.clone()));
    session.open_adventure(ridge);
    assert_eq!(session.app.overlay, Some(Overlay::Question(question)));
    assert_eq!(session.app.selected().unwrap().id, coast);
}
