//! The links of the Transport tab: the adventures that it gets, `gr` and `gp` to the other tabs,
//! the answer of a search, and `gt` from the trips row of the Routes tab.

use super::*;
use crate::{
    model::{Direction, Itinerary, TripDraft},
    tui::gear::app::Selection,
};

/// A trip of `direction` at `departure`, without legs.
fn trip(direction: Direction, departure: &str) -> TripDraft {
    TripDraft {
        direction,
        origin: "Ashford".to_owned(),
        destination: "Fernhill".to_owned(),
        itinerary: Itinerary {
            departure: departure.parse().unwrap(),
            arrival: departure.parse().unwrap(),
            transfers: 0,
            legs: Vec::new(),
        },
        json: "{}".to_owned(),
    }
}

/// Stores an outbound trip for each adventure of `ids` in the store below `dir`, so the
/// Transport tab lists them after the next tab change.
pub(super) fn give_transport(dir: &tempfile::TempDir, ids: &[AdventureId]) {
    let store = Store::open(Paths::below(dir.path()).database_file()).unwrap();
    for &id in ids {
        store
            .save_trip(id, &trip(Direction::Outbound, "2026-05-18T05:12:00Z"))
            .unwrap();
    }
}

#[tokio::test]
async fn the_transport_tab_gets_the_adventures_and_g_r_opens_one_in_the_routes_tab() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages) = session_with(&dir, &linked_adventures());
    give_transport(&dir, &[1, 2, 3, 4].map(AdventureId));
    session.change_tab(Tab::Transport);
    assert_eq!(session.transport.app.adventures.len(), 4);
    assert_eq!(session.transport.app.order.len(), 4);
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
        direction: Direction::Outbound,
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
    give_transport(&dir, &[AdventureId(1), AdventureId(2)]);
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
    store
        .save_trip(second, &trip(Direction::Outbound, "2026-05-18T05:12:00Z"))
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
    assert_eq!(session.transport.app.pending, None);
    press(&mut session, "gr");
    // `gt` on an adventure without a trip starts the flow of `a` for it. It has no track, so
    // the prompt does not open, and the adventure stays in the list with an error.
    press(&mut session, "kgt");
    assert_eq!(session.bar.current, Tab::Transport);
    assert_eq!(session.transport.app.selected().unwrap().id, first);
    assert_eq!(session.transport.app.pending, Some(first));
    assert_eq!(session.transport.app.order.len(), 2);
    assert!(drawn(&mut session).contains("no track"));
    // A click on the tab that shows changes no tab and keeps the adventure.
    let transport = session.bar.areas[2];
    session.on_event(&click(transport.x + 1, transport.y));
    assert_eq!(session.transport.app.pending, Some(first));
    // Another tab drops it.
    press(&mut session, "H");
    assert_eq!(session.bar.current, Tab::Routes);
    assert_eq!(session.transport.app.pending, None);
    assert_eq!(session.transport.app.order.len(), 1);
    press(&mut session, "L");
    assert_eq!(session.transport.app.selected().unwrap().id, second);
}

#[tokio::test]
async fn a_load_error_of_the_trips_at_a_tab_change_keeps_the_trips_and_shows_the_error() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages) = session_with(&dir, &linked_adventures());
    give_transport(&dir, &[AdventureId(1)]);
    session.change_tab(Tab::Transport);
    assert_eq!(session.transport.app.trips.len(), 1);
    assert_eq!(session.transport.app.status.error, None);
    rusqlite::Connection::open(Paths::below(dir.path()).database_file())
        .unwrap()
        .execute_batch("DROP TABLE trips;")
        .unwrap();
    session.change_tab(Tab::Routes);
    session.change_tab(Tab::Transport);
    assert_eq!(session.transport.app.trips.len(), 1);
    let error = session.transport.app.status.error.clone().unwrap();
    assert!(error.contains("trips"), "{error}");
}
