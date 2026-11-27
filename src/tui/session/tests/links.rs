//! The links between the tabs: `gp`, `gw` and `gt` of the Routes tab and `gr` of the Gear tab
//! change the tab and select the entry. The loop shares the packing lists and the adventures. No test
//! asks a real service: the forecast comes from the test server.

use std::time::Duration;

use super::{drawn, key};
use crate::{
    config::Config,
    http::server::{Reply, Server},
    model::{Adventure, AdventureId, ListId, Track},
    msg::Msg,
    paths::Paths,
    store::Store,
    tui::{
        gear::app::{Command as GearCommand, Edit as GearEdit, Mode as GearMode, Selection},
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

/// Writes the invented adventures with their ids into the store below `dir`, and loads them
/// back. The tab change loads the adventures from the store, so they must be there. The plain
/// connection turns the foreign keys off, so a packing list needs no stored list.
fn stored(dir: &tempfile::TempDir, adventures: &[Adventure]) -> (Store, Vec<Adventure>) {
    let paths = Paths::below(dir.path());
    let store = Store::open(paths.database_file()).unwrap();
    let connection = rusqlite::Connection::open(paths.database_file()).unwrap();
    connection
        .execute_batch("PRAGMA foreign_keys=OFF;")
        .unwrap();
    for adventure in adventures {
        connection
            .execute(
                "INSERT INTO adventures (id, name, status, start_date, end_date, region, notes,
                     list_id, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, '2026-01-01T00:00:00Z',
                     '2026-01-01T00:00:00Z')",
                rusqlite::params![
                    adventure.id.0,
                    adventure.name,
                    adventure.status.key(),
                    adventure.start_date.map(|day| day.to_string()),
                    adventure.end_date.map(|day| day.to_string()),
                    adventure.region,
                    adventure.notes,
                    adventure.list_id.map(|list| list.0),
                ],
            )
            .unwrap();
        for track in &adventure.tracks {
            store_track(&connection, adventure.id, track);
        }
        for link in &adventure.links {
            connection
                .execute(
                    "INSERT INTO adventure_links (adventure_id, label, url, position)
                     VALUES (?1, ?2, ?3, ?4)",
                    rusqlite::params![adventure.id.0, link.label, link.url, link.position],
                )
                .unwrap();
        }
    }
    let loaded = store.adventures().unwrap();
    (store, loaded)
}

/// Writes one invented track with an empty GPX file.
fn store_track(connection: &rusqlite::Connection, id: AdventureId, track: &Track) {
    let stats = &track.stats;
    connection
        .execute(
            "INSERT INTO tracks (adventure_id, kind, source, file_names, gpx, distance_m,
                 ascent_m, descent_m, min_ele_m, max_ele_m, total_s, moving_s, start_lat,
                 start_lon, end_lat, end_lon, min_lat, min_lon, max_lat, max_lon, imported_at)
             VALUES (?1, ?2, 'other', ?3, x'', ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14,
                 ?15, ?16, ?17, ?18, '2026-01-01T00:00:00Z')",
            rusqlite::params![
                id.0,
                track.kind.key(),
                track.file_names.join("\n"),
                stats.distance_m,
                stats.ascent_m,
                stats.descent_m,
                stats.lowest_m,
                stats.highest_m,
                stats.total_s,
                stats.moving_s,
                stats.start.latitude,
                stats.start.longitude,
                stats.end.latitude,
                stats.end.longitude,
                stats.south_west.latitude,
                stats.south_west.longitude,
                stats.north_east.latitude,
                stats.north_east.longitude,
            ],
        )
        .unwrap();
}

/// A session on a tempdir with the test library, no places and `adventures` in the store.
fn session_with(
    dir: &tempfile::TempDir,
    adventures: &[Adventure],
) -> (Session, mpsc::UnboundedReceiver<Msg>) {
    let paths = Paths::below(dir.path());
    let (store, adventures) = stored(dir, adventures);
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
    let (mut session, _messages) = session_with(&dir, &linked_adventures());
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
    // A new link in the store reaches the Gear tab with the next tab change.
    rusqlite::Connection::open(Paths::below(dir.path()).database_file())
        .unwrap()
        .execute_batch("PRAGMA foreign_keys=OFF; UPDATE adventures SET list_id = 2 WHERE id = 2;")
        .unwrap();
    session.change_tab(Tab::Gear);
    assert_eq!(session.gear.app.adventures.len(), 3);
}

#[tokio::test]
async fn g_p_changes_to_the_gear_tab_and_selects_the_list() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages) = session_with(&dir, &linked_adventures());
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
    let (mut session, _messages) = session_with(&dir, &adventures);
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
    let (mut session, _messages) = session_with(&dir, &linked_adventures());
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
    let (mut session, mut messages) = session_with(&dir, &linked_adventures());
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
    // The forecast of the new place comes from the test server. Other tasks can send first.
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
    let (mut session, _messages) = session_with(&dir, &linked_adventures());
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

#[tokio::test]
async fn a_new_list_with_the_id_of_a_removed_linked_list_shows_as_no_link() {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::below(dir.path());
    let store = Store::open(paths.database_file()).unwrap();
    store.add_list("Weekend").unwrap();
    let newest = store.add_list("Coast").unwrap();
    let id = store.add_adventure("Ridge").unwrap();
    store.set_packing_list(id, Some(newest)).unwrap();
    let data = (
        store.load().unwrap(),
        Vec::new(),
        store.adventures().unwrap(),
    );
    let (tx, _messages) = mpsc::unbounded_channel();
    let mut session = Session::new(
        &Config::default(),
        paths,
        store,
        data,
        Start::without_kitty(),
        tx,
    );
    assert_eq!(session.gear.app.adventures.len(), 1);
    // The Gear tab removes the newest list and adds a new one. SQLite reuses the id.
    session.change_tab(Tab::Gear);
    let edit = |change| Some(GearCommand::Edit(change));
    session.gear.run(edit(GearEdit::RemoveList(newest)));
    session.gear.run(edit(GearEdit::AddList("Lake".to_owned())));
    let lake = &session.gear.app.library.lists[1];
    assert_eq!((lake.id, lake.name.as_str()), (newest, "Lake"));
    // In the Gear tab, the new list has no adventure: no section `Routes`, and `gr` stays.
    assert!(session.gear.app.adventures.is_empty());
    session.gear.app.select(Selection::List(newest));
    press(&mut session, "gr");
    assert_eq!(session.bar.current, Tab::Gear);
    session.change_tab(Tab::Routes);
    let adventure = session.routes.app.selected().unwrap();
    assert_eq!(adventure.list_id, None);
    assert!(session.routes.app.packing_list(adventure).is_none());
    assert!(session.gear.app.adventures.is_empty());
    press(&mut session, "gp");
    assert_eq!(session.bar.current, Tab::Routes);
    assert!(drawn(&mut session).contains("No packing list. p links one."));
}
