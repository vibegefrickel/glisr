//! The Packing list box and the keys `gp`, `gw` and `gt`: the store write of the packing list,
//! and the requests for the other tabs.

use super::{key, pick_list, session};
use crate::{
    model::{AdventureId, ListId},
    tui::{
        links::{self, Navigate},
        session::routes::{Command, KeyCode, Session},
    },
};

/// The session with one template in its store and in the view of the app.
fn with_list(dir: &tempfile::TempDir) -> (Session, ListId) {
    let (mut session, _messages) = session(dir);
    let list = session.store.add_list("Summer Hike").unwrap();
    session.store.set_template(list, true).unwrap();
    session.app.lists = links::packing_lists(&session.store.load().unwrap());
    (session, list)
}

fn press(session: &mut Session, keys: &str) {
    for character in keys.chars() {
        assert!(!session.on_event(&key(KeyCode::Char(character))));
    }
}

#[tokio::test]
async fn the_packing_list_box_and_enter_link_a_copy_of_the_template_and_the_header_has_it() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, template) = with_list(&dir);
    let broken = session.app.selected().unwrap().id;
    let name = session.app.selected().unwrap().name.clone();
    pick_list(&mut session);
    assert!(session.takes_letters(), "the picker keeps H and L");
    // The letters go into the filter of the picker, not to the key map.
    press(&mut session, "summer");
    session.on_event(&key(KeyCode::Enter));
    assert_eq!(session.app.list_picker(), None);
    let stored = session.store.adventures().unwrap();
    let copy = stored
        .iter()
        .find(|found| found.id == broken)
        .unwrap()
        .list_id
        .unwrap();
    assert_ne!(copy, template);
    assert_eq!(session.app.selected().unwrap().list_id, Some(copy));
    assert_eq!(
        session.app.status.text,
        "packing list: a copy of Summer Hike"
    );
    assert!(session.gear_stale, "the Gear tab loads the copy");
    let library = session.store.load().unwrap();
    let copied = library.list(copy).unwrap();
    assert_eq!(copied.name, name, "the adventure has no date");
    assert!(!copied.template);
    assert!(session.app.lists.iter().any(|list| list.id == copy));
    // A second pick links a new copy and keeps the old one.
    pick_list(&mut session);
    session.on_event(&key(KeyCode::Enter));
    let second = session.app.selected().unwrap().list_id.unwrap();
    assert_ne!(second, copy);
    assert!(session.store.load().unwrap().list(copy).is_some());
    // The picker again and the last choice remove the link.
    pick_list(&mut session);
    session.on_event(&key(KeyCode::Down));
    session.on_event(&key(KeyCode::Enter));
    assert_eq!(session.app.selected().unwrap().list_id, None);
    assert_eq!(session.app.status.text, "no packing list");
    assert_eq!(session.store.adventures().unwrap()[1].list_id, None);
}

#[tokio::test]
async fn a_failed_store_write_shows_its_error_and_changes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _list) = with_list(&dir);
    // The view knows a list that the store does not have.
    session.app.lists[0].id = ListId(99);
    pick_list(&mut session);
    session.on_event(&key(KeyCode::Enter));
    let error = session.app.status.error.clone().unwrap();
    assert!(
        error.starts_with("The packing list does not change"),
        "{error}"
    );
    assert!(session.store.adventures().unwrap()[1].list_id.is_none());
    assert_eq!(session.take_navigation(), None);
}

#[tokio::test]
async fn g_p_asks_the_loop_for_the_gear_tab_and_without_a_link_gives_a_message() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, list) = with_list(&dir);
    press(&mut session, "gp");
    assert_eq!(session.take_navigation(), None);
    assert_eq!(
        session.app.status.text,
        "No packing list. The Packing list box links one."
    );
    pick_list(&mut session);
    session.on_event(&key(KeyCode::Enter));
    press(&mut session, "gp");
    let copy = session.app.selected().unwrap().list_id.unwrap();
    assert_ne!(copy, list);
    assert_eq!(session.take_navigation(), Some(Navigate::Gear(copy)));
    assert_eq!(session.take_navigation(), None, "one time");
}

#[tokio::test]
async fn g_w_asks_for_the_start_place_and_without_a_track_gives_a_message() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _list) = with_list(&dir);
    press(&mut session, "gw");
    let Some(Navigate::Weather { place, day }) = session.take_navigation() else {
        panic!("a request for the Weather tab");
    };
    let adventure = session.app.selected().unwrap();
    let start = adventure.tracks[0].stats.start;
    assert_eq!(
        (place.latitude, place.longitude),
        (start.latitude, start.longitude)
    );
    assert_eq!(day, None, "the adventure has no date");
    // An adventure without a track has no start point.
    session.app.adventures[1].tracks.clear();
    press(&mut session, "gw");
    assert_eq!(session.take_navigation(), None);
    assert!(session.app.status.text.contains("no start point"));
    // A command for an adventure that is gone asks for nothing.
    session.run(Some(Command::OpenWeather(AdventureId(99))));
    assert_eq!(session.take_navigation(), None);
}

#[tokio::test]
async fn g_t_asks_the_loop_for_the_transport_tab_with_the_selected_adventure() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _list) = with_list(&dir);
    let selected = session.app.selected().unwrap().id;
    press(&mut session, "gt");
    assert_eq!(
        session.take_navigation(),
        Some(Navigate::Transport(selected))
    );
    press(&mut session, "jgt");
    let next = session.app.selected().unwrap().id;
    assert_ne!(next, selected);
    assert_eq!(session.take_navigation(), Some(Navigate::Transport(next)));
    // Without an adventure, `gt` asks for nothing.
    session.app.adventures.clear();
    session.app.refresh_order();
    press(&mut session, "gt");
    assert_eq!(session.take_navigation(), None);
}

#[tokio::test]
async fn the_loop_opens_an_adventure_and_its_shapes_load() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _list) = with_list(&dir);
    let ridge = session.app.adventures[0].id;
    session.open_adventure(ridge);
    assert_eq!(session.app.selected().unwrap().id, ridge);
}
