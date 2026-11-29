//! The session of the Transport tab on a temporary store and the test server with the invented
//! plan of `src/transit/fixtures/plan.json` and invented hits of the place search. No test asks
//! Transitous or Open-Meteo, and no test opens a browser.

use std::{cell::RefCell, io};

use crossterm::event::{KeyEvent, MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::Rect;

use super::*;
use crate::{
    http::server::{Reply, Server},
    model::{AdventureTarget, TrackDraft, TrackKind, TrackSource},
    paths::Paths,
    tracks::{file, stats},
    transit::booking,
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
/// the session in UTC at noon on 10 May 2026 on it with home and the recorder of the URLs.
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
    session.app.clock = || "2026-05-10T12:00:00Z".parse().unwrap();
    session.open_url = record_open;
    session.share(&adventures, &[home()], &[]);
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

/// Clears the field with the focus of the search and types `text`.
fn type_text(session: &mut Session, text: &str) {
    session.on_event(&Event::Key(KeyEvent::new(
        KeyCode::Char('u'),
        KeyModifiers::CONTROL,
    )));
    press(session, text);
}

/// One hit of the place search: Fernhill.
const ONE_HIT: &str = r#"{"results": [{"name": "Fernhill", "admin1": "Example Region",
    "country": "Germany", "country_code": "DE", "latitude": 50.25, "longitude": 11.5}]}"#;
/// Two hits of the place search.
const TWO_HITS: &str = r#"{"results": [
    {"name": "Fernhill", "latitude": 50.25, "longitude": 11.5},
    {"name": "Fernhill", "admin1": "North", "latitude": 53.5, "longitude": 9.5}]}"#;

/// Two stops of Transitous: one near the start of the planned track, one near its end.
const STOPS: &str = r#"[
    {"name": "Ridge Village Station", "lat": 50.921, "lon": 10.341},
    {"name": "Ridge Foot", "lat": 50.901, "lon": 10.301}]"#;

/// The test server with the plan, the stops and the place search with `hits`, and the session
/// on it.
async fn serve(session: &mut Session, hits: &'static str) -> Server {
    let server = Server::start(vec![
        ("/api/v1/plan", Reply::ok(PLAN)),
        ("/api/v1/reverse-geocode", Reply::ok(STOPS)),
        ("/v1/search", Reply::ok(hits)),
    ])
    .await;
    session.site = server.base().to_owned();
    session.place_site = server.base().to_owned();
    server
}

/// The answer of the stop search opens the picker, and Enter takes the nearest stop. The search
/// takes the keys again on `when`.
async fn take_nearest_stop(session: &mut Session, messages: &mut mpsc::UnboundedReceiver<Msg>) {
    assert!(settle(session, messages).await);
    assert_eq!(session.app.mode(), Mode::Pick);
    session.on_event(&key(KeyCode::Enter));
    assert_eq!(session.app.mode(), Mode::Edit);
    assert_eq!(
        session.app.form.field,
        crate::tui::transport::app::Field::When
    );
}

/// `s`, the three fields with Tab between them, then Enter.
fn search(session: &mut Session, from: &str, to: &str, when: &str) {
    press(session, "s");
    for (index, text) in [from, to, when].into_iter().enumerate() {
        if index > 0 {
            session.on_event(&key(KeyCode::Tab));
        }
        type_text(session, text);
    }
    session.on_event(&key(KeyCode::Enter));
}

/// The id, the adventure and the direction of each stored transport.
fn stored(session: &Session) -> Vec<(i64, Option<(AdventureId, Direction)>)> {
    session
        .store
        .trips()
        .unwrap()
        .into_iter()
        .map(|trip| {
            let link = trip
                .attachment
                .map(|attachment| (attachment.adventure, attachment.direction));
            (trip.id.0, link)
        })
        .collect()
}

#[tokio::test]
async fn a_free_search_asks_the_place_search_and_transitous_and_a_saves_a_result_alone() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages, _id) = session(&dir);
    let server = serve(&mut session, ONE_HIT).await;
    search(&mut session, "Ashford", "Fernhill", "d 18.5.2026 7:00");
    assert!(session.takes_letters() || session.app.lookup.is_some());
    assert!(session.app.lookup.is_some());
    assert!(settle(&mut session, &mut messages).await);
    assert!(session.app.searching.is_some());
    assert!(settle(&mut session, &mut messages).await);
    let requests = server.requests();
    assert!(
        requests[0].starts_with("/v1/search?name=Fernhill"),
        "{requests:?}"
    );
    assert!(
        requests[1].contains("fromPlace=51.3%2C12.3&toPlace=50.25%2C11.5"),
        "{requests:?}"
    );
    assert!(
        requests[1].contains("time=2026-05-18T07%3A00%3A00Z"),
        "{requests:?}"
    );
    assert_eq!(session.app.pane, crate::tui::transport::app::Pane::Detail);
    assert!(stored(&session).is_empty());
    press(&mut session, "ja");
    assert_eq!(session.app.status.text, "saved the transport");
    assert_eq!(stored(&session), [(1, None)]);
    press(&mut session, "a");
    assert_eq!(session.app.status.text, "This result is already saved.");
    assert_eq!(stored(&session), [(1, None)]);
    let trip = &session.app.trips[0];
    assert_eq!(trip.origin, "Ashford");
    assert_eq!(trip.destination, "Fernhill");
    assert_eq!(
        trip.itinerary.departure,
        session.store.trips().unwrap()[0].itinerary.departure
    );
}

#[tokio::test]
async fn several_hits_open_the_picker_and_an_unknown_place_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages, _id) = session(&dir);
    let _hits = serve(&mut session, TWO_HITS).await;
    search(&mut session, "Fernhill", "Ashford", "");
    assert!(settle(&mut session, &mut messages).await);
    assert_eq!(session.app.mode(), Mode::Pick);
    session.on_event(&key(KeyCode::Down));
    session.on_event(&key(KeyCode::Enter));
    assert!(session.app.searching.is_some());
    assert_eq!(
        session.app.searching.as_ref().unwrap().query.from.latitude,
        53.5
    );
    assert!(settle(&mut session, &mut messages).await);
    let server = serve(&mut session, "{}").await;
    search(&mut session, "Nowhere", "Ashford", "");
    assert!(settle(&mut session, &mut messages).await);
    let error = session.app.status.error.clone().unwrap();
    assert!(error.contains("no place \"Nowhere\""), "{error}");
    assert_eq!(server.requests().len(), 1);
}

#[tokio::test]
async fn gt_fills_the_search_and_the_saves_link_the_outbound_and_the_return_trip() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages, id) = session(&dir);
    let server = serve(&mut session, ONE_HIT).await;
    session.open_adventure(id);
    assert_eq!(session.app.form.when.text(), "d 18.5.2026 7:00");
    // The stops near the start of the track open the picker, the nearest first.
    take_nearest_stop(&mut session, &mut messages).await;
    assert!(
        server.requests()[0].contains("place=50.9%2C10.3&type=STOP"),
        "{:?}",
        server.requests()
    );
    assert_eq!(session.app.form.to.text(), "Ridge Foot");
    session.on_event(&key(KeyCode::Enter));
    assert!(settle(&mut session, &mut messages).await);
    assert!(server.requests()[1].contains("toPlace=50.901%2C10.301"));
    press(&mut session, "a");
    assert_eq!(stored(&session), [(1, Some((id, Direction::Outbound)))]);
    // The return trip starts at the stop near the end and arrives home by 18:00 on the last day.
    take_nearest_stop(&mut session, &mut messages).await;
    assert_eq!(session.app.form.from.text(), "Ridge Village Station");
    assert_eq!(session.app.form.to.text(), "Ashford");
    assert_eq!(session.app.form.when.text(), "a 20.5.2026 18:00");
    press(&mut session, "+");
    assert_eq!(session.app.form.when.text(), "a 21.5.2026 18:00");
    press(&mut session, "-");
    // Esc and a later gt fill the same search of the return trip.
    session.on_event(&key(KeyCode::Esc));
    session.app.form = crate::tui::transport::app::SearchForm::default();
    session.open_adventure(id);
    take_nearest_stop(&mut session, &mut messages).await;
    assert_eq!(session.app.form.when.text(), "a 20.5.2026 18:00");
    session.on_event(&key(KeyCode::Enter));
    assert!(settle(&mut session, &mut messages).await);
    let requests = server.requests();
    assert!(
        requests[4].contains("time=2026-05-20T18%3A00%3A00Z&arriveBy=true"),
        "{requests:?}"
    );
    press(&mut session, "a");
    assert_eq!(
        stored(&session),
        [
            (1, Some((id, Direction::Outbound))),
            (2, Some((id, Direction::Return)))
        ]
    );
    // The return trip of the plan leaves on 18 May, so the adventure ends then.
    let adventure = session.store.adventures().unwrap().remove(0);
    assert_eq!(adventure.end_date, Some(jiff::civil::date(2026, 5, 18)));
    // With linked transports, gt selects the first one, and g r opens the adventure in Routes.
    session.open_adventure(id);
    assert_eq!(session.app.selected_trip().unwrap().id.0, 1);
    press(&mut session, "gr");
    assert_eq!(session.take_navigation(), Some(Navigate::Routes(id)));
    assert_eq!(session.take_navigation(), None);
}

#[tokio::test]
async fn the_outbound_trip_dates_an_adventure_without_dates_as_an_overnighter() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages, id) = session(&dir);
    let _server = serve(&mut session, ONE_HIT).await;
    session.store.set_dates(id, None).unwrap();
    let adventures = session.store.adventures().unwrap();
    session.share(&adventures, &[home()], &[]);
    session.open_adventure(id);
    assert_eq!(session.app.form.when.text(), "d 7:00");
    take_nearest_stop(&mut session, &mut messages).await;
    type_text(&mut session, "d 18.5.2026 7:00");
    session.on_event(&key(KeyCode::Enter));
    assert!(settle(&mut session, &mut messages).await);
    press(&mut session, "a");
    let adventure = session.store.adventures().unwrap().remove(0);
    assert_eq!(
        (adventure.start_date, adventure.end_date),
        (
            Some(jiff::civil::date(2026, 5, 18)),
            Some(jiff::civil::date(2026, 5, 19))
        )
    );
    take_nearest_stop(&mut session, &mut messages).await;
    assert_eq!(session.app.form.when.text(), "a 19.5.2026 18:00");
}

#[tokio::test]
async fn a_failed_stop_search_keeps_the_point_of_the_track() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages, id) = session(&dir);
    let server = Server::start(vec![("/api/v1/reverse-geocode", Reply::status(500))]).await;
    session.site = server.base().to_owned();
    session.open_adventure(id);
    assert!(settle(&mut session, &mut messages).await);
    let error = session.app.status.error.clone().unwrap();
    assert!(error.contains("the stop search failed"), "{error}");
    assert_eq!(session.app.mode(), Mode::Edit);
    assert_eq!(session.app.form.to.text(), "Fernhill");
    assert_eq!(
        session.app.form.attachment(),
        Some(Attachment {
            adventure: id,
            direction: Direction::Outbound
        })
    );
}

#[tokio::test]
async fn a_links_a_saved_transport_and_a_taken_direction_asks_first() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages, id) = session(&dir);
    let _server = serve(&mut session, ONE_HIT).await;
    search(&mut session, "Ashford", "50.25, 11.5", "d 18.5.2026 7:00");
    assert!(settle(&mut session, &mut messages).await);
    press(&mut session, "ajah");
    assert_eq!(stored(&session), [(1, None), (2, None)]);
    press(&mut session, "j");
    session.on_event(&key(KeyCode::Char('A')));
    assert_eq!(session.app.mode(), Mode::Pick);
    session.on_event(&key(KeyCode::Enter));
    press(&mut session, "o");
    assert!(session.app.status.text.contains("as its outbound trip"));
    assert_eq!(
        stored(&session),
        [(1, Some((id, Direction::Outbound))), (2, None)]
    );
    press(&mut session, "j");
    session.on_event(&key(KeyCode::Char('A')));
    session.on_event(&key(KeyCode::Enter));
    press(&mut session, "o");
    assert_eq!(session.app.mode(), Mode::Confirm);
    press(&mut session, "y");
    assert_eq!(
        stored(&session),
        [(1, None), (2, Some((id, Direction::Outbound)))]
    );
    session.on_event(&key(KeyCode::Char('A')));
    assert_eq!(
        session.app.status.text,
        "unlinked the transport from \"Ridge\""
    );
    assert_eq!(stored(&session), [(1, None), (2, None)]);
    press(&mut session, "xy");
    assert_eq!(session.app.status.text, "removed the transport");
    assert_eq!(stored(&session), [(1, None)]);
}

#[tokio::test]
async fn a_failed_search_and_a_failed_write_show_in_the_message_row() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages, id) = session(&dir);
    let server = Server::start(vec![("/api/v1/plan", Reply::status(503))]).await;
    session.site = server.base().to_owned();
    search(&mut session, "Ashford", "50.25, 11.5", "");
    assert!(settle(&mut session, &mut messages).await);
    let error = session.app.status.error.clone().unwrap();
    assert!(error.contains("the search failed"), "{error}");
    session.store.remove_adventure(id).unwrap();
    session.run(Some(Command::Attach(
        TripId(7),
        Attachment {
            adventure: id,
            direction: Direction::Outbound,
        },
    )));
    assert!(
        session
            .app
            .status
            .error
            .as_ref()
            .unwrap()
            .contains("does not exist")
    );
    session.run(Some(Command::Save(
        Box::new(TripDraft {
            origin: "Ashford".to_owned(),
            destination: "Fernhill".to_owned(),
            itinerary: crate::tui::transport::app::tests::itinerary(
                "2026-05-18T06:12:00Z",
                "2026-05-18T08:00:00Z",
            ),
            json: "{}".to_owned(),
        }),
        Some(Attachment {
            adventure: id,
            direction: Direction::Outbound,
        }),
    )));
    assert!(
        session
            .app
            .status
            .error
            .as_ref()
            .unwrap()
            .contains("does not exist")
    );
}

#[tokio::test]
async fn the_answer_of_another_search_or_place_changes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages, _id) = session(&dir);
    let _server = serve(&mut session, ONE_HIT).await;
    search(&mut session, "Ashford", "50.25, 11.5", "");
    let mut other = session.app.searching.clone().unwrap();
    other.origin = "Elsewhere".to_owned();
    assert!(!session.on_message(Msg::TripsFound {
        search: Box::new(other),
        result: Ok(Vec::new()),
    }));
    assert!(!session.on_message(Msg::TransportPlacesFound {
        query: "Elsewhere".to_owned(),
        result: Ok(Vec::new()),
    }));
    assert!(!session.on_message(Msg::FetchEnded(0)));
    assert!(settle(&mut session, &mut messages).await);
}

#[test]
fn o_d_and_o_l_open_the_sites_and_an_opener_error_shows() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages, _id) = session(&dir);
    press(&mut session, "odol");
    assert_eq!(
        opened(),
        [
            booking::BAHN_SEARCH.to_owned(),
            booking::LDE_PLANNER.to_owned()
        ]
    );
    assert!(
        session.app.status.text.contains("l.de"),
        "{}",
        session.app.status.text
    );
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
    press(&mut session, "s");
    session.leave();
    assert_eq!(session.app.overlay, None);
    press(&mut session, "s");
    let control_c = Event::Key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL));
    assert!(session.on_event(&control_c));
    session.on_event(&key(KeyCode::Esc));
    session.left_tab();
    assert!(session.on_event(&key(KeyCode::Char('q'))));
}

#[test]
fn a_click_reaches_the_app_and_a_click_closes_the_help() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages, _id) = session(&dir);
    session.app.layout.detail = Rect::new(40, 0, 60, 20);
    let click = Event::Mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: 45,
        row: 6,
        modifiers: KeyModifiers::NONE,
    });
    press(&mut session, "?");
    session.on_event(&click);
    assert_eq!(session.app.mode(), Mode::Normal);
    assert_eq!(session.app.pane, crate::tui::transport::app::Pane::List);
    session.on_event(&click);
    assert_eq!(session.app.pane, crate::tui::transport::app::Pane::Detail);
    press(&mut session, "s");
    session.on_event(&click);
    assert_eq!(session.app.mode(), Mode::Edit);
}
