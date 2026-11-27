//! The links of the Transport tab: the adventures that it gets, `gr` and `gp` to the other tabs,
//! the answer of a search, and `gt` from the trips row of the Routes tab.

use super::*;
use crate::tui::gear::app::Selection;

#[tokio::test]
async fn the_transport_tab_gets_the_adventures_and_g_r_opens_one_in_the_routes_tab() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages) = session_with(&dir, &linked_adventures());
    session.change_tab(Tab::Transport);
    assert_eq!(session.transport.app.adventures.len(), 4);
    assert!(drawn(&mut session).contains("Valley Walk"));
    session.transport.app.select_adventure(AdventureId(1));
    press(&mut session, "gr");
    assert_eq!(session.bar.current, Tab::Routes);
    assert_eq!(session.routes.app.selected().unwrap().id, AdventureId(1));
    // A removal in the store reaches the Transport tab with the next tab change.
    Store::open(Paths::below(dir.path()).database_file())
        .unwrap()
        .remove_adventure(AdventureId(1))
        .unwrap();
    session.change_tab(Tab::Transport);
    assert_eq!(session.transport.app.adventures.len(), 3);
}

#[tokio::test]
async fn the_answer_of_a_search_goes_to_the_transport_tab() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages) = session_with(&dir, &linked_adventures());
    let search = crate::transit::Search {
        adventure: AdventureId(1),
        direction: crate::model::Direction::Outbound,
        origin: "Ashford".to_owned(),
        destination: "Example Village".to_owned(),
        query: crate::transit::Query {
            from: crate::model::Coordinate {
                latitude: 51.0,
                longitude: 12.0,
            },
            to: crate::model::Coordinate {
                latitude: 50.0,
                longitude: 10.0,
            },
            time: "2026-05-18T07:00:00Z".parse().unwrap(),
            arrive_by: false,
        },
    };
    session.transport.app.searching = Some(search.clone());
    let message = Msg::TripsFound {
        search: Box::new(search),
        result: Err("no network".to_owned()),
    };
    assert!(session.on_message(message));
    assert_eq!(session.transport.app.searching, None);
    let error = session.transport.app.status.error.clone().unwrap();
    assert!(error.contains("no network"), "{error}");
}

#[tokio::test]
async fn g_p_of_the_transport_tab_opens_the_packing_list_in_the_gear_tab() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages) = session_with(&dir, &linked_adventures());
    session.change_tab(Tab::Transport);
    session.transport.app.select_adventure(AdventureId(1));
    press(&mut session, "gp");
    assert_eq!(session.bar.current, Tab::Gear);
    assert_eq!(session.gear.app.selection(), Selection::List(ListId(1)));
    // Without a link, `gp` stays in the tab and gives a message.
    session.change_tab(Tab::Transport);
    session.transport.app.select_adventure(AdventureId(2));
    press(&mut session, "gp");
    assert_eq!(session.bar.current, Tab::Transport);
    assert!(drawn(&mut session).contains("No packing list. p in Routes links one."));
}

#[tokio::test]
async fn the_routes_header_shows_the_stored_trips_and_g_t_opens_the_adventure_in_transport() {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::below(dir.path());
    let store = Store::open(paths.database_file()).unwrap();
    let first = store.add_adventure("Ridge").unwrap();
    let second = store.add_adventure("Coast").unwrap();
    let trip = |direction, departure: &str| crate::model::TripDraft {
        direction,
        origin: "Ashford".to_owned(),
        destination: "Fernhill".to_owned(),
        itinerary: crate::model::Itinerary {
            departure: departure.parse().unwrap(),
            arrival: departure.parse().unwrap(),
            transfers: 0,
            legs: Vec::new(),
        },
        json: "{}".to_owned(),
    };
    store
        .save_trip(
            second,
            &trip(crate::model::Direction::Outbound, "2026-05-18T05:12:00Z"),
        )
        .unwrap();
    let adventures = store.adventures().unwrap();
    let (tx, _messages) = mpsc::unbounded_channel();
    let data = (library(), Vec::new(), adventures);
    let mut session = Session::new(
        &Config::default(),
        paths,
        store,
        data,
        Start::without_kitty(),
        tx,
    );
    // The loop hands the trips of the store to the Routes tab.
    assert_eq!(session.routes.app.trips.len(), 1);
    session.routes.app.zone = jiff::tz::TimeZone::UTC;
    session.change_tab(Tab::Routes);
    assert_eq!(session.routes.app.selected().unwrap().id, first);
    assert!(!drawn(&mut session).contains("out Mon 18 May"));
    press(&mut session, "j");
    assert_eq!(session.routes.app.selected().unwrap().id, second);
    assert!(drawn(&mut session).contains("out Mon 18 May 05:12 Ashford"));
    press(&mut session, "gt");
    assert_eq!(session.bar.current, Tab::Transport);
    assert_eq!(session.transport.app.selected().unwrap().id, second);
    press(&mut session, "gr");
    press(&mut session, "kgt");
    assert_eq!(session.bar.current, Tab::Transport);
    assert_eq!(session.transport.app.selected().unwrap().id, first);
}
