//! The command `:delete` in each tab: the question, the missing selection and the removal.

use super::{
    command::{command, message, mode, session_with_places},
    transport_links::give_transport,
    *,
};
use crate::tui::{
    gear::app::Selection,
    routes::app::{DetailBox, Pane},
    session::command::NOTHING_SELECTED,
    weather::app::tests::places,
};

#[test]
fn delete_asks_before_it_removes_the_selected_place() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages) = session_with_places(&dir, places());
    let count = session.weather.app.places.len();
    let first = session.weather.app.selected_place().unwrap().id();
    command(&mut session, "delete");
    assert_eq!(mode(&session), "CONFIRM");
    // `n` is no answer: the question stays, and Esc keeps the place.
    press(&mut session, "n");
    assert_eq!(mode(&session), "CONFIRM");
    session.on_event(&key(KeyCode::Esc));
    assert_eq!(session.weather.app.places.len(), count);
    command(&mut session, "delete");
    press(&mut session, "y");
    assert_eq!(session.weather.app.places.len(), count - 1);
    assert!(
        session
            .weather
            .app
            .places
            .iter()
            .all(|place| place.id() != first)
    );
    command(&mut session, "delete!");
    assert_eq!(mode(&session), "NORMAL");
    assert_eq!(session.weather.app.places.len(), count - 2);
    let store = Store::open(Paths::below(dir.path()).database_file()).unwrap();
    assert_eq!(store.places().unwrap().len(), count - 2);
}

#[test]
fn delete_without_a_selection_says_so_in_each_tab() {
    let (_dir, mut session) = session();
    session.gear.app.select(Selection::Closet);
    for tab in Tab::ALL {
        session.change_tab(tab);
        command(&mut session, "delete");
        assert_eq!(mode(&session), "NORMAL", "{tab:?}");
        assert_eq!(message(&session), NOTHING_SELECTED, "{tab:?}");
    }
}

#[test]
fn delete_in_the_gear_tab_runs_x_of_the_view() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages) = session_with_places(&dir, Vec::new());
    session.change_tab(Tab::Gear);
    let list = session.gear.app.library.lists[0].id;
    session.gear.app.select(Selection::List(list));
    command(&mut session, "delete");
    assert_eq!(mode(&session), "CONFIRM");
    assert!(drawn(&mut session).contains("remove the list Test Trip"));
    press(&mut session, "n");
    session.on_event(&key(KeyCode::Esc));
    assert_eq!(session.gear.app.library.lists.len(), 2);
    command(&mut session, "delete");
    press(&mut session, "y");
    assert_eq!(session.gear.app.library.lists.len(), 1);
    let list = session.gear.app.library.lists[0].id;
    session.gear.app.select(Selection::List(list));
    command(&mut session, "delete!");
    assert_eq!(mode(&session), "NORMAL");
    assert!(session.gear.app.library.lists.is_empty());
}

#[tokio::test]
async fn delete_in_the_routes_tab_removes_the_adventure_of_the_view() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages) = session_with(&dir, &adventures());
    session.change_tab(Tab::Routes);
    let count = session.routes.app.adventures.len();
    command(&mut session, "delete");
    assert_eq!(mode(&session), "CONFIRM");
    assert!(drawn(&mut session).contains("with its tracks"));
    press(&mut session, "n");
    session.on_event(&key(KeyCode::Esc));
    assert_eq!(session.routes.app.adventures.len(), count);
    command(&mut session, "delete");
    press(&mut session, "y");
    assert_eq!(session.routes.app.adventures.len(), count - 1);
    command(&mut session, "delete!");
    assert_eq!(mode(&session), "NORMAL");
    assert_eq!(session.routes.app.adventures.len(), count - 2);
    let store = Store::open(Paths::below(dir.path()).database_file()).unwrap();
    assert_eq!(store.adventures().unwrap().len(), count - 2);
}

#[tokio::test]
async fn delete_in_the_transport_tab_removes_the_selected_transport() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages) = session_with(&dir, &adventures());
    give_transport(&dir, &[AdventureId(1), AdventureId(2)]);
    session.change_tab(Tab::Transport);
    press(&mut session, "j");
    command(&mut session, "delete");
    assert_eq!(mode(&session), "CONFIRM");
    press(&mut session, "n");
    session.on_event(&key(KeyCode::Esc));
    assert_eq!(session.transport.app.transports.len(), 2);
    command(&mut session, "delete");
    press(&mut session, "y");
    assert_eq!(session.transport.app.transports.len(), 1);
    command(&mut session, "delete!");
    assert_eq!(mode(&session), "NORMAL");
    assert!(session.transport.app.transports.is_empty());
}

#[tokio::test]
async fn delete_in_the_details_removes_the_adventure_and_on_the_links_box_the_link() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages) = session_with(&dir, &adventures());
    session.change_tab(Tab::Routes);
    let count = session.routes.app.adventures.len();
    // Enter gives the focus to the Map box, and `:delete` asks for the adventure.
    session.on_event(&key(KeyCode::Enter));
    assert_eq!(session.routes.app.focused_box(), Some(DetailBox::Map));
    command(&mut session, "delete");
    assert_eq!(mode(&session), "CONFIRM");
    assert!(drawn(&mut session).contains("with its tracks"));
    session.on_event(&key(KeyCode::Esc));
    // Inside the Map box, `:delete!` removes it at once.
    session.on_event(&key(KeyCode::Enter));
    press(&mut session, "i");
    assert_eq!(session.routes.app.inside_box(), Some(DetailBox::Map));
    command(&mut session, "delete!");
    assert_eq!(session.routes.app.adventures.len(), count - 1);
    // On the Links box, `:delete` asks for the link under the cursor.
    let with_link = session
        .routes
        .app
        .order
        .iter()
        .position(|&index| !session.routes.app.adventures[index].links.is_empty())
        .unwrap();
    session.routes.app.select(with_link);
    session.routes.app.pane = Pane::Details;
    session.routes.app.focus(DetailBox::Links);
    command(&mut session, "delete");
    assert_eq!(session.routes.app.inside_box(), Some(DetailBox::Links));
    assert!(drawn(&mut session).contains("remove the link"));
    session.on_event(&key(KeyCode::Esc));
    assert_eq!(session.routes.app.adventures.len(), count - 1);
}
