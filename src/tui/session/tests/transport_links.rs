//! The links of the Transport tab: the adventures that it gets, `gr` and `gp` to the other tabs,
//! the answer of a search, and `gt` from the trips row of the Routes tab.

use super::*;
use crate::{
    model::{Attachment, Direction, Itinerary, TripDraft, TripId},
    tui::gear::app::Selection,
};

/// A transport at `departure`, without legs.
fn trip(departure: &str) -> TripDraft {
    TripDraft {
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

/// The link of the outbound trip of `adventure`.
const fn outbound(adventure: AdventureId) -> Attachment {
    Attachment {
        adventure,
        direction: Direction::Outbound,
    }
}

/// Stores an outbound transport for each adventure of `ids` in the store below `dir`, one day
/// after the other in the order of `ids`, so the Transport tab lists them in that order after
/// the next tab change. The ids of the transports count from 1.
pub(super) fn give_transport(dir: &tempfile::TempDir, ids: &[AdventureId]) {
    let store = Store::open(Paths::below(dir.path()).database_file()).unwrap();
    for (day, &id) in (20..).zip(ids) {
        store
            .save_trip(
                &trip(&format!("2099-05-{day}T05:12:00Z")),
                Some(outbound(id)),
            )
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
    session.transport.app.select_trip(TripId(1));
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
    assert_eq!(session.transport.app.order.len(), 4);
    assert_eq!(
        session.transport.app.selected_trip().unwrap().attachment,
        None
    );
    press(&mut session, "gr");
    assert_eq!(session.bar.current, Tab::Transport);
}

#[tokio::test]
async fn the_answer_of_a_search_goes_to_the_transport_tab() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages) = session_with(&dir, &linked_adventures());
    let search = crate::transit::Search {
        attachment: None,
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
    session.transport.app.select_trip(TripId(1));
    press(&mut session, "gp");
    assert_eq!(session.bar.current, Tab::Gear);
    assert_eq!(session.gear.app.selection(), Selection::List(ListId(1)));
    // Without a link, `gp` stays in the tab and gives a message.
    session.change_tab(Tab::Transport);
    session.transport.app.select_trip(TripId(2));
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
        .save_trip(&trip("2026-05-18T05:12:00Z"), Some(outbound(second)))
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
    let selected = session.transport.app.selected_trip().unwrap();
    assert_eq!(selected.adventure(), Some(second));
    press(&mut session, "gr");
    assert_eq!(session.bar.current, Tab::Routes);
    // `gt` on an adventure without a transport fills the search. It has no track, so the
    // search stays as it is, and an error says why.
    press(&mut session, "kgt");
    assert_eq!(session.bar.current, Tab::Transport);
    assert!(session.transport.app.on_search());
    assert!(drawn(&mut session).contains("no track"));
    // A click on the tab that shows changes no tab and keeps the cursor.
    let transport = session.bar.areas[2];
    session.on_event(&click(transport.x + 1, transport.y));
    assert_eq!(session.bar.current, Tab::Transport);
    assert!(session.transport.app.on_search());
    press(&mut session, "H");
    assert_eq!(session.bar.current, Tab::Routes);
}

#[tokio::test]
async fn a_removal_in_routes_drops_the_link_of_the_search_even_for_a_reused_id() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages) = session_with(&dir, &linked_adventures());
    session.change_tab(Tab::Routes);
    // SQLite reuses only the id of the newest row.
    let id = session
        .routes
        .app
        .adventures
        .iter()
        .map(|adventure| adventure.id)
        .max_by_key(|id| id.0)
        .unwrap();
    session.routes.open_adventure(id);
    assert_eq!(session.routes.app.selected().unwrap().id, id);
    session.transport.app.form.target = Some(crate::tui::transport::app::Target {
        attachment: outbound(id),
        track: "Example Village".to_owned(),
    });
    press(&mut session, "xy");
    assert_eq!(session.routes.removed, [id]);
    let store = Store::open(Paths::below(dir.path()).database_file()).unwrap();
    assert_eq!(store.add_adventure("Coast").unwrap(), id);
    session.change_tab(Tab::Transport);
    assert!(session.routes.removed.is_empty());
    assert_eq!(session.transport.app.form.target, None);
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
