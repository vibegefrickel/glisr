//! The search of the Transport tab: the places, the picker, the errors and the spoken moments.

use super::*;

/// Two hits of the geocoder: a stop and a place far from it.
const TWO_HITS: &str = r#"[
    {"type": "STOP", "name": "Fernhill", "lat": 50.25, "lon": 11.5},
    {"type": "PLACE", "name": "Fernhill", "lat": 53.5, "lon": 9.5,
     "areas": [{"name": "North", "default": true}]}]"#;

#[tokio::test]
async fn a_free_search_asks_the_place_search_and_transitous_and_a_saves_a_result_alone() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages, _id) = session(&dir);
    let server = serve(&mut session, ONE_HIT).await;
    search(&mut session, "Fernhill 18.5.2026 at 7");
    assert!(session.takes_letters() || session.app.lookup.is_some());
    assert!(session.app.lookup.is_some());
    assert!(settle(&mut session, &mut messages).await);
    assert!(session.app.searching.is_some());
    assert!(settle(&mut session, &mut messages).await);
    let requests = server.requests();
    assert!(
        requests[0].starts_with("/api/v1/geocode?text=Fernhill"),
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
    assert_eq!(stored(&session), [(1, None, false)]);
    press(&mut session, "a");
    assert_eq!(session.app.status.text, "This result is already saved.");
    assert_eq!(stored(&session), [(1, None, false)]);
    let trip = &session.app.transports[0].there;
    assert_eq!(trip.origin, "Ashford");
    assert_eq!(trip.destination, "Fernhill");
    assert_eq!(
        trip.itinerary.departure,
        session.store.transports().unwrap()[0]
            .there
            .itinerary
            .departure
    );
}

#[tokio::test]
async fn several_hits_open_the_picker_and_an_unknown_place_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages, _id) = session(&dir);
    let _hits = serve(&mut session, TWO_HITS).await;
    search(&mut session, "Fernhill");
    assert!(settle(&mut session, &mut messages).await);
    assert_eq!(session.app.mode(), Mode::Pick);
    session.on_event(&key(KeyCode::Down));
    session.on_event(&key(KeyCode::Enter));
    assert!(session.app.searching.is_some());
    assert_eq!(
        session.app.searching.as_ref().unwrap().query.to.latitude,
        53.5
    );
    assert!(settle(&mut session, &mut messages).await);
    let server = serve(&mut session, "[]").await;
    search(&mut session, "Nowhere");
    assert!(settle(&mut session, &mut messages).await);
    let error = session.app.status.error.clone().unwrap();
    assert!(
        error.starts_with("no place or station \"Nowhere\": type a station"),
        "{error}"
    );
    assert_eq!(server.requests().len(), 1);
}

#[tokio::test]
async fn a_failed_search_and_a_failed_write_show_in_the_message_row() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages, id) = session(&dir);
    let server = Server::start(vec![("/api/v1/plan", Reply::status(503))]).await;
    session.site = server.base().to_owned();
    search(&mut session, "50.25, 11.5");
    assert!(settle(&mut session, &mut messages).await);
    let error = session.app.status.error.clone().unwrap();
    assert!(error.contains("the search failed"), "{error}");
    session.store.remove_adventure(id).unwrap();
    session.run(Some(Command::Link(TransportId(7), id)));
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
            neighbours: crate::model::Neighbours::default(),
            origin: "Ashford".to_owned(),
            destination: "Fernhill".to_owned(),
            itinerary: crate::tui::transport::app::tests::itinerary(
                "2026-05-18T06:12:00Z",
                "2026-05-18T08:00:00Z",
            ),
            json: "{}".to_owned(),
        }),
        Some(Way::There(id)),
        None,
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
    // An adventure that the tab no longer shows gets no write by its bare id.
    session.app.set_adventures(Vec::new());
    session.app.status.error = None;
    session.run(Some(Command::Link(TransportId(7), id)));
    assert_eq!(
        session.app.status.error.as_deref(),
        Some("the adventure is gone")
    );
}

#[tokio::test]
async fn the_answer_of_another_search_or_place_changes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages, _id) = session(&dir);
    let _server = serve(&mut session, ONE_HIT).await;
    search(&mut session, "50.25, 11.5");
    let mut other = session.app.searching.clone().unwrap();
    other.origin = "Elsewhere".to_owned();
    assert!(!session.on_message(Msg::TripsFound {
        search: Box::new(other),
        result: Ok(Vec::new().into()),
    }));
    assert!(!session.on_message(Msg::TransportPlacesFound {
        query: "Elsewhere".to_owned(),
        result: Ok(Vec::new()),
    }));
    assert!(!session.on_message(Msg::FetchEnded(0)));
    assert!(settle(&mut session, &mut messages).await);
}

#[tokio::test]
async fn a_moment_in_both_fields_searches_the_way_there_and_after_a_the_way_back() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages, _id) = session(&dir);
    let server = serve(&mut session, ONE_HIT).await;
    press(&mut session, "s");
    type_text(&mut session, "Ashford, in 2 days 16:00");
    session.on_event(&key(KeyCode::BackTab));
    type_text(&mut session, "Fernhill, tomorrow around 13");
    assert_eq!(
        session.app.reading().as_deref(),
        Ok("there: Mon 11 May, departs from 12:30 · back: Tue 12 May, departs from 16:00")
    );
    session.on_event(&key(KeyCode::Enter));
    assert!(settle(&mut session, &mut messages).await);
    assert!(
        session.app.status.text.starts_with("there: Mon 11 May"),
        "{}",
        session.app.status.text
    );
    assert!(settle(&mut session, &mut messages).await);
    let requests = server.requests();
    assert!(
        requests[0].starts_with("/api/v1/geocode?text=Fernhill"),
        "{requests:?}"
    );
    assert!(
        requests[1].contains("fromPlace=50.25%2C11.5&toPlace=51.3%2C12.3"),
        "{requests:?}"
    );
    assert!(
        requests[1].contains("time=2026-05-11T12%3A30%3A00Z"),
        "{requests:?}"
    );
    press(&mut session, "a");
    assert_eq!(
        session.app.status.text,
        "saved the transport: searching the way back"
    );
    assert_eq!(stored(&session), [(1, None, false)]);
    let search = session.app.searching.clone().unwrap();
    assert_eq!(search.way, Some(Way::Back(TransportId(1))));
    assert_eq!(
        (search.origin.as_str(), search.destination.as_str()),
        ("Ashford", "Fernhill")
    );
    assert!(settle(&mut session, &mut messages).await);
    let requests = server.requests();
    // The geocoder, then three pages of the way there and three of the way back.
    assert_eq!(requests.len(), 7, "{requests:?}");
    assert!(
        requests[4].contains("time=2026-05-12T16%3A00%3A00Z"),
        "{requests:?}"
    );
    press(&mut session, "a");
    assert_eq!(session.app.status.text, "saved the way back");
    assert_eq!(stored(&session), [(1, None, true)]);
}

#[tokio::test]
async fn a_moment_only_in_the_line_and_known_places_ask_no_geocoder() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages, _id) = session(&dir);
    let server = serve(&mut session, ONE_HIT).await;
    press(&mut session, "s");
    type_text(&mut session, "Ashford, in 2 days 16:00");
    session.on_event(&key(KeyCode::BackTab));
    type_text(&mut session, "50.25, 11.5");
    session.on_event(&key(KeyCode::Enter));
    assert_eq!(session.app.searching.as_ref().unwrap().back, None);
    assert!(settle(&mut session, &mut messages).await);
    let requests = server.requests();
    // No geocoder: the first page, the page before and the page after.
    assert_eq!(requests.len(), 3, "{requests:?}");
    assert!(
        requests[0].contains("time=2026-05-12T16%3A00%3A00Z"),
        "{requests:?}"
    );
    press(&mut session, "a");
    assert_eq!(session.app.status.text, "saved the transport");
    assert_eq!(session.app.searching, None);
}
