//! The links between the tabs: `gp` and `gw` of the Routes tab and `gr` of the Gear tab change
//! the tab and select the entry. The loop shares the packing lists and the adventures. No test
//! asks a real service: the forecast comes from the test server.

use super::*;
use crate::{
    http::server::{Reply, Server},
    model::ListKind,
    tui::{
        gear::app::{Command as GearCommand, Edit as GearEdit, Mode as GearMode, Selection},
        routes::app::{DetailBox, Pane as RoutesPane},
    },
};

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
    press(&mut session, "gp");
    assert_eq!(session.bar.current, Tab::Gear);
    assert_eq!(session.gear.app.selection(), Selection::List(ListId(1)));
    // Without a link, `gp` stays in the tab and gives a message.
    session.change_tab(Tab::Routes);
    session.routes.app.select(1);
    press(&mut session, "gp");
    assert_eq!(session.bar.current, Tab::Routes);
    assert!(drawn(&mut session).contains("No packing list. The Packing list box links one."));
    // A list that the Gear tab removed counts as no link, also with the old id in this tab.
    session.routes.app.adventures[1].list_id = Some(ListId(99));
    press(&mut session, "gp");
    assert_eq!(session.bar.current, Tab::Routes);
    assert!(drawn(&mut session).contains("No packing list. The Packing list box links one."));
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
    let mut session = Session::new(&config(), paths, store, data, Start::without_kitty(), tx);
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
    assert!(drawn(&mut session).contains("No packing list. The Packing list box links one."));
}

#[tokio::test]
async fn t_reloads_a_linked_trip_list_at_the_next_gear_tab_change() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages) = session_with(&dir, &linked_adventures());
    let store = Store::open(Paths::below(dir.path()).database_file()).unwrap();
    let trip = store.add_list("Coast 2026").unwrap();
    store.set_list_kind(trip, ListKind::Hike).unwrap();
    session.gear.load_library();
    session.change_tab(Tab::Routes);
    assert_eq!(session.routes.app.selected().unwrap().list_id, Some(trip));
    press(&mut session, "t");
    assert!(session.routes.gear_stale);
    assert_eq!(
        session.gear.app.library.list(trip).unwrap().kind,
        ListKind::Hike,
        "the Gear tab keeps its library until the tab change"
    );
    session.change_tab(Tab::Gear);
    assert_eq!(
        session.gear.app.library.list(trip).unwrap().kind,
        ListKind::Bike
    );
    assert!(!session.routes.gear_stale);
}

#[tokio::test]
async fn the_copy_of_the_packing_list_box_reaches_the_gear_tab_with_the_next_tab_change() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages) = session_with(&dir, &linked_adventures());
    // The invented library of the Gear tab is not in the store, so the template goes there.
    let store = Store::open(Paths::below(dir.path()).database_file()).unwrap();
    let template = store.add_list("Winter overnighter").unwrap();
    store.set_template(template, true).unwrap();
    session.gear.load_library();
    assert_eq!(session.gear.app.library.lists.len(), 1);
    session.change_tab(Tab::Routes);
    session.routes.app.pane = RoutesPane::Details;
    session.routes.app.focus(DetailBox::PackingList);
    press(&mut session, "i");
    session.on_event(&key(KeyCode::Enter));
    let copy = session.routes.app.selected().unwrap().list_id.unwrap();
    assert_ne!(copy, template);
    assert!(
        session.gear.app.library.list(copy).is_none(),
        "not before the change"
    );
    session.change_tab(Tab::Gear);
    assert_eq!(session.gear.app.library.lists.len(), 2);
    assert!(!session.gear.app.library.list(copy).unwrap().template);
    assert!(
        session
            .gear
            .app
            .adventures
            .iter()
            .any(|adventure| adventure.list == copy)
    );
}
