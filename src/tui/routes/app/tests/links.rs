//! The links to the other tabs: the picker of the Packing list box, and the requests of `gp` and
//! `gw`.

use crossterm::event::{KeyCode, KeyEvent};

use super::{app, pick_list};
use crate::{
    model::{AdventureId, Grams, ListId},
    tui::{
        links::PackingList,
        routes::{
            app::{App, Command, Mode, Overlay, links::ListPick},
            keys::Action,
        },
    },
};

/// Two invented packing lists of the Gear tab.
fn lists() -> Vec<PackingList> {
    vec![
        PackingList {
            id: ListId(1),
            name: "Summer Hike".to_owned(),
            base: Grams::new(5310),
            template: true,
        },
        PackingList {
            id: ListId(2),
            name: "Winter Tour".to_owned(),
            base: Grams::new(7420),
            template: true,
        },
    ]
}

/// The app with the lists. The cursor stands on `Valley Walk` (id 3), the first planned trip.
fn linked_app() -> App {
    let mut app = app();
    app.lists = lists();
    app
}

fn key(app: &mut App, code: KeyCode) -> Option<Command> {
    app.list_picker_key(&KeyEvent::from(code))
}

/// The labels of the choices of the open picker.
fn labels(app: &App) -> Vec<String> {
    let picker = app.list_picker().unwrap();
    app.list_choices(picker)
        .into_iter()
        .map(|choice| choice.label)
        .collect()
}

#[test]
fn the_packing_list_box_opens_the_picker_with_the_lists_and_their_base_weights() {
    let mut app = linked_app();
    assert_eq!(app.selected().unwrap().id, AdventureId(3));
    pick_list(&mut app);
    assert_eq!(app.mode(), Mode::Pick);
    assert_eq!(Mode::Pick.name(), "PICK");
    assert_eq!(labels(&app), ["Summer Hike", "Winter Tour"]);
    let picker = app.list_picker().unwrap();
    let choices = app.list_choices(picker);
    assert_eq!(choices[0].detail, "5310 g");
    assert_eq!(choices[1].pick, ListPick::List(ListId(2)));
    assert_eq!(picker.cursor, 0);
    // Esc closes the picker and asks for nothing.
    assert_eq!(key(&mut app, KeyCode::Esc), None);
    assert_eq!(app.overlay, None);
}

#[test]
fn the_filter_narrows_the_lists_and_enter_asks_for_the_store() {
    let mut app = linked_app();
    pick_list(&mut app);
    for character in "WIN".chars() {
        assert_eq!(key(&mut app, KeyCode::Char(character)), None);
    }
    assert_eq!(labels(&app), ["Winter Tour"]);
    assert_eq!(
        key(&mut app, KeyCode::Enter),
        Some(Command::SetList {
            id: AdventureId(3),
            list: Some(ListId(2)),
        })
    );
    assert_eq!(app.overlay, None);
    // Enter without a match takes nothing.
    pick_list(&mut app);
    for character in "zzz".chars() {
        key(&mut app, KeyCode::Char(character));
    }
    assert!(labels(&app).is_empty());
    assert_eq!(key(&mut app, KeyCode::Enter), None);
    assert_eq!(app.overlay, None);
}

#[test]
fn the_picker_shows_only_the_templates_and_offers_the_unlink_last() {
    let mut app = linked_app();
    app.lists.push(PackingList {
        id: ListId(3),
        name: "Valley Walk, 1.12.2026".to_owned(),
        base: Grams::new(5310),
        template: false,
    });
    app.adventures[2].list_id = Some(ListId(3));
    pick_list(&mut app);
    assert_eq!(
        labels(&app),
        ["Summer Hike", "Winter Tour", "No packing list"]
    );
    assert_eq!(app.list_picker().unwrap().cursor, 0);
    key(&mut app, KeyCode::Down);
    key(&mut app, KeyCode::Down);
    assert_eq!(
        key(&mut app, KeyCode::Enter),
        Some(Command::SetList {
            id: AdventureId(3),
            list: None,
        })
    );
}

#[test]
fn p_without_a_template_gives_a_message() {
    let mut app = linked_app();
    for list in &mut app.lists {
        list.template = false;
    }
    pick_list(&mut app);
    assert_eq!(app.overlay, None);
    assert!(
        app.status
            .text
            .contains("No templates yet. :template in the lists")
    );
    // A linked adventure gets the picker, so the link can go.
    app.adventures[2].list_id = Some(ListId(1));
    pick_list(&mut app);
    assert_eq!(labels(&app), ["No packing list"]);
    assert_eq!(
        key(&mut app, KeyCode::Enter),
        Some(Command::SetList {
            id: AdventureId(3),
            list: None,
        })
    );
}

#[test]
fn the_copy_takes_the_adventure_name_and_its_start_date() {
    let mut app = linked_app();
    let adventure = &mut app.adventures[2];
    adventure.name = "Elbe Valley".to_owned();
    adventure.start_date = Some(jiff::civil::date(2026, 12, 1));
    assert_eq!(App::copy_name(adventure), "Elbe Valley, 1.12.2026");
    adventure.start_date = None;
    assert_eq!(App::copy_name(adventure), "Elbe Valley");
}

#[test]
fn p_without_lists_and_without_a_link_gives_a_message() {
    let mut app = app();
    pick_list(&mut app);
    assert_eq!(app.overlay, None);
    assert!(app.status.text.contains("No templates yet"));
    // A key of the picker without the picker does nothing.
    assert_eq!(key(&mut app, KeyCode::Enter), None);
    assert_eq!(app.overlay, None);
    // Without an adventure, the Packing list box does nothing.
    app.status.clear();
    app.set_filter("nothing matches");
    pick_list(&mut app);
    assert!(app.status.text.is_empty() && app.overlay.is_none());
}

#[test]
fn the_stored_list_shows_in_the_message_and_the_cursor_stays() {
    let mut app = linked_app();
    let mut adventures = app.adventures.clone();
    adventures[2].list_id = Some(ListId(1));
    app.list_stored(adventures, AdventureId(3));
    assert_eq!(app.selected().unwrap().id, AdventureId(3));
    assert_eq!(app.status.text, "packing list: Summer Hike");
    let header = app.packing_list(app.selected().unwrap()).unwrap();
    assert_eq!(header.base, Grams::new(5310));
    let adventures = app.adventures.clone();
    let mut unlinked = adventures;
    unlinked[2].list_id = None;
    app.list_stored(unlinked, AdventureId(3));
    assert_eq!(app.status.text, "no packing list");
}

#[test]
fn g_p_asks_for_the_gear_tab_only_with_a_link() {
    let mut app = linked_app();
    assert_eq!(app.apply(Action::OpenList), None);
    assert_eq!(
        app.status.text,
        "No packing list. The Packing list box links one."
    );
    app.adventures[2].list_id = Some(ListId(1));
    assert_eq!(
        app.apply(Action::OpenList),
        Some(Command::OpenList(ListId(1)))
    );
}

#[test]
fn a_link_to_a_list_that_the_gear_tab_removed_counts_as_no_link() {
    let mut app = linked_app();
    // The store set the column to NULL, but this tab still holds the old id.
    app.adventures[2].list_id = Some(ListId(9));
    assert_eq!(app.packing_list(app.selected().unwrap()), None);
    assert_eq!(app.apply(Action::OpenList), None);
    assert_eq!(
        app.status.text,
        "No packing list. The Packing list box links one."
    );
    pick_list(&mut app);
    assert_eq!(labels(&app), ["Summer Hike", "Winter Tour"]);
    assert_eq!(app.list_picker().unwrap().cursor, 0);
}

#[test]
fn g_w_asks_for_the_weather_tab_only_with_a_track() {
    let mut app = linked_app();
    assert_eq!(
        app.apply(Action::OpenWeather),
        Some(Command::OpenWeather(AdventureId(3)))
    );
    // `Lake Loop` has no track.
    app.select(1);
    assert_eq!(app.selected().unwrap().id, AdventureId(2));
    assert_eq!(app.apply(Action::OpenWeather), None);
    assert!(app.status.text.contains("no start point"));
}

#[test]
fn the_loop_opens_an_adventure_and_clears_a_filter_that_hides_it() {
    let mut app = linked_app();
    app.set_filter("Heath");
    app.overlay = Some(Overlay::Help);
    app.open_adventure(AdventureId(1));
    assert!(app.filter.is_empty());
    assert_eq!(app.selected().unwrap().id, AdventureId(1));
    assert_eq!(app.overlay, None);
    app.open_adventure(AdventureId(4));
    assert_eq!(app.selected().unwrap().id, AdventureId(4));
    app.open_adventure(AdventureId(99));
    assert_eq!(app.status.error.as_deref(), Some("The adventure is gone."));
    assert_eq!(app.selected().unwrap().id, AdventureId(4));
}
