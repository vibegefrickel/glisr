//! The links between the tabs: `gp`, `gw` and `gt` of the Routes tab and `gr` of the Gear tab
//! change the tab and select the entry. The loop shares the packing lists and the adventures. No test
//! asks a real service: the forecast comes from the test server.

use std::time::Duration;

use super::{drawn, key};
use crate::{
    config::Config,
    http::server::{Reply, Server},
    model::{Adventure, AdventureId, ListId},
    msg::Msg,
    paths::Paths,
    store::Store,
    tui::{
        gear::app::{Mode as GearMode, Selection},
        routes::app::tests::adventures,
        session::{KeyCode, Session, Start, Tab, mpsc},
    },
};

/// The recorded answer of Open-Meteo for one place.
const ONE_PLACE: &str = include_str!("../../../meteo/fixtures/leipzig.json");

/// The test library, no places, and the invented adventures. `Ridge Trail` (1) and
/// `Valley Walk` (3) use the list `Bavarian Forest` (1).
fn linked_adventures() -> Vec<Adventure> {
    let mut adventures = adventures();
    adventures[0].list_id = Some(ListId(1));
    adventures[2].list_id = Some(ListId(1));
    adventures
}

/// A session on a tempdir with the test library, no places and `adventures`.
fn session_with(
    dir: &tempfile::TempDir,
    adventures: Vec<Adventure>,
) -> (Session, mpsc::UnboundedReceiver<Msg>) {
    let paths = Paths::below(dir.path());
    let store = Store::open(paths.database_file()).unwrap();
    let (tx, messages) = mpsc::unbounded_channel();
    let data = (
        crate::tui::gear::app::tests::library(),
        Vec::new(),
        adventures,
    );
    let session = Session::new(
        &Config::default(),
        paths,
        store,
        data,
        Start::without_kitty(),
        tx,
    );
    (session, messages)
}

fn press(session: &mut Session, keys: &str) {
    for character in keys.chars() {
        assert!(!session.on_event(&key(KeyCode::Char(character))));
    }
}

#[tokio::test]
async fn the_loop_shares_the_lists_and_the_adventures_at_the_start_and_on_a_tab_change() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages) = session_with(&dir, linked_adventures());
    assert_eq!(session.routes.app.lists.len(), 3);
    assert_eq!(session.routes.app.lists[0].name, "Bavarian Forest");
    let linked: Vec<i64> = session
        .gear
        .app
        .adventures
        .iter()
        .map(|adventure| adventure.id.0)
        .collect();
    assert_eq!(linked, [1, 3]);
    // A new link of the Routes tab reaches the Gear tab with the next tab change.
    session.routes.app.adventures[1].list_id = Some(ListId(2));
    session.change_tab(Tab::Gear);
    assert_eq!(session.gear.app.adventures.len(), 3);
}

#[tokio::test]
async fn g_p_changes_to_the_gear_tab_and_selects_the_list() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages) = session_with(&dir, linked_adventures());
    session.change_tab(Tab::Routes);
    assert_eq!(session.routes.app.selected().unwrap().id, AdventureId(3));
    assert!(drawn(&mut session).contains("gear: Bavarian Forest"));
    press(&mut session, "gp");
    assert_eq!(session.bar.current, Tab::Gear);
    assert_eq!(session.gear.app.selection(), Selection::List(ListId(1)));
    // Without a link, `gp` stays in the tab and gives a message.
    session.change_tab(Tab::Routes);
    session.routes.app.select(1);
    press(&mut session, "gp");
    assert_eq!(session.bar.current, Tab::Routes);
    assert!(drawn(&mut session).contains("No packing list. p links one."));
    // A list that the Gear tab removed counts as no link, also with the old id in this tab.
    session.routes.app.adventures[1].list_id = Some(ListId(99));
    press(&mut session, "gp");
    assert_eq!(session.bar.current, Tab::Routes);
    assert!(drawn(&mut session).contains("No packing list. p links one."));
}

#[tokio::test]
async fn g_r_changes_to_the_routes_tab_and_selects_the_adventure() {
    let dir = tempfile::tempdir().unwrap();
    let mut adventures = linked_adventures();
    adventures[2].list_id = None;
    let (mut session, _messages) = session_with(&dir, adventures);
    session.change_tab(Tab::Gear);
    session.gear.app.select(Selection::List(ListId(1)));
    press(&mut session, "gr");
    assert_eq!(session.bar.current, Tab::Routes);
    assert_eq!(session.routes.app.selected().unwrap().id, AdventureId(1));
    // A list without an adventure stays in the tab.
    session.change_tab(Tab::Gear);
    session.gear.app.select(Selection::List(ListId(2)));
    press(&mut session, "gr");
    assert_eq!(session.bar.current, Tab::Gear);
}

#[tokio::test]
async fn g_r_with_several_adventures_picks_one_in_the_picker() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages) = session_with(&dir, linked_adventures());
    session.change_tab(Tab::Gear);
    session.gear.app.select(Selection::List(ListId(1)));
    press(&mut session, "gr");
    assert_eq!(session.bar.current, Tab::Gear);
    assert_eq!(session.gear.app.mode(), GearMode::Pick);
    assert!(drawn(&mut session).contains("Open the adventure"));
    // `L` goes into the filter of the picker and changes no tab.
    press(&mut session, "Lley");
    assert_eq!(session.bar.current, Tab::Gear);
    session.on_event(&key(KeyCode::Enter));
    assert_eq!(session.bar.current, Tab::Routes);
    assert_eq!(session.routes.app.selected().unwrap().id, AdventureId(3));
}

#[tokio::test]
async fn g_w_adds_the_start_place_selects_it_and_fetches_its_forecast() {
    let dir = tempfile::tempdir().unwrap();
    let server = Server::start(vec![("/v1/forecast", Reply::ok(ONE_PLACE))]).await;
    let (mut session, mut messages) = session_with(&dir, linked_adventures());
    session.weather.site = server.base().to_owned();
    session.weather.reverse_site = server.base().to_owned();
    session.change_tab(Tab::Routes);
    press(&mut session, "gw");
    assert_eq!(session.bar.current, Tab::Weather);
    let place = session.weather.app.selected_place().unwrap().clone();
    assert_eq!((place.latitude, place.longitude), (50.0, 10.0));
    assert_eq!(place.name.as_deref(), Some("Example Village"));
    let store = Store::open(Paths::below(dir.path()).database_file()).unwrap();
    let stored = store.places().unwrap();
    assert_eq!(stored, std::slice::from_ref(&place));
    // The forecast of the new place comes from the test server. Other tasks may send first.
    let fetched = loop {
        let message = tokio::time::timeout(Duration::from_secs(20), messages.recv())
            .await
            .unwrap()
            .unwrap();
        if matches!(message, Msg::ForecastsFetched(_)) {
            break message;
        }
    };
    session.on_message(fetched);
    assert!(session.weather.app.forecasts.contains_key(&place.id()));
    // `gw` again finds the place and adds no second one.
    session.change_tab(Tab::Routes);
    press(&mut session, "gw");
    assert_eq!(session.weather.app.places.len(), 1);
    assert_eq!(session.weather.app.selected_place(), Some(&place));
}

#[tokio::test]
async fn g_w_without_a_track_stays_in_the_routes_tab() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages) = session_with(&dir, linked_adventures());
    session.change_tab(Tab::Routes);
    // `Lake Loop` has no track.
    session.routes.app.select(1);
    press(&mut session, "gw");
    assert_eq!(session.bar.current, Tab::Routes);
    assert!(session.weather.app.places.is_empty());
    assert!(drawn(&mut session).contains("no start point"));
}

#[tokio::test]
async fn the_transport_tab_gets_the_adventures_and_g_r_opens_one_in_the_routes_tab() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages) = session_with(&dir, linked_adventures());
    session.change_tab(Tab::Transport);
    assert_eq!(session.transport.app.adventures.len(), 4);
    assert!(drawn(&mut session).contains("Valley Walk"));
    session.transport.app.select_adventure(AdventureId(1));
    press(&mut session, "gr");
    assert_eq!(session.bar.current, Tab::Routes);
    assert_eq!(session.routes.app.selected().unwrap().id, AdventureId(1));
    // A removal in the Routes tab reaches the Transport tab with the next tab change.
    session.routes.app.adventures.remove(0);
    session.change_tab(Tab::Transport);
    assert_eq!(session.transport.app.adventures.len(), 3);
}

#[tokio::test]
async fn the_answer_of_a_search_goes_to_the_transport_tab() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages) = session_with(&dir, linked_adventures());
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
    let (mut session, _messages) = session_with(&dir, linked_adventures());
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
    let data = (
        crate::tui::gear::app::tests::library(),
        Vec::new(),
        adventures,
    );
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
