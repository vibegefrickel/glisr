//! The section `Routes` in the details of a list, `gr`, and `gp` of the Routes tab.

use crossterm::event::KeyCode;

use super::Fixture;
use crate::{
    model::{AdventureId, ListId, Status},
    tui::{
        gear::app::{ContentLine, Mode, Overlay, Pane, Selection},
        links::{LinkedAdventure, Navigate},
    },
};

const LIST: &str = "Bavarian Forest";

fn trip(id: i64, name: &str, list: ListId) -> LinkedAdventure {
    LinkedAdventure {
        id: AdventureId(id),
        name: name.to_owned(),
        status: Status::Planned,
        list,
    }
}

/// The fixture with `Bavarian Forest` open in the rows and the adventures of `names` linked
/// to it, with the ids 1, 2 and so on. An adventure of another list comes last.
fn linked(names: &[&str]) -> Fixture {
    let mut fixture = Fixture::new();
    let list = fixture.list(LIST).id;
    let mut adventures: Vec<LinkedAdventure> = (1..)
        .zip(names)
        .map(|(id, name)| trip(id, name, list))
        .collect();
    adventures.push(trip(90, "Elsewhere", ListId(list.0 + 1)));
    fixture.app_mut().adventures = adventures;
    fixture.open_list(LIST);
    fixture
}

/// `g` and `r`, then the request of the session.
fn g_r(fixture: &mut Fixture) -> Option<Navigate> {
    fixture.keys("gr");
    fixture.session.take_navigation()
}

#[test]
fn the_details_list_the_adventures_of_the_list_after_the_links() {
    let mut fixture = linked(&["Ridge Trail", "Lake Loop"]);
    fixture.press(KeyCode::Tab);
    let lines = fixture.app().content_lines();
    assert_eq!(
        lines[lines.len() - 3..],
        [
            ContentLine::Routes,
            ContentLine::Adventure(AdventureId(1)),
            ContentLine::Adventure(AdventureId(2)),
        ]
    );
    // Enter on an adventure asks for the Routes tab.
    fixture.cursor_on(ContentLine::Adventure(AdventureId(2)));
    fixture.press(KeyCode::Enter);
    assert_eq!(
        fixture.session.take_navigation(),
        Some(Navigate::Routes(AdventureId(2)))
    );
    // `gr` on an adventure of the details takes that adventure, not the picker.
    assert_eq!(g_r(&mut fixture), Some(Navigate::Routes(AdventureId(2))));
}

#[test]
fn g_r_opens_the_one_adventure_of_the_list() {
    let mut fixture = linked(&["Ridge Trail"]);
    assert_eq!(g_r(&mut fixture), Some(Navigate::Routes(AdventureId(1))));
    assert_eq!(fixture.session.take_navigation(), None, "one time");
    assert!(fixture.app().overlay.is_none());
}

#[test]
fn g_r_without_an_adventure_or_on_the_closet_gives_a_message() {
    let mut fixture = linked(&[]);
    assert_eq!(g_r(&mut fixture), None);
    assert!(
        fixture
            .app()
            .status
            .text
            .contains("No adventure uses this list. Enter in the Packing list box"),
        "{}",
        fixture.app().status.text
    );
    fixture.open(Selection::Closet);
    assert_eq!(g_r(&mut fixture), None);
    assert!(fixture.app().status.text.contains("Select a list"));
}

#[test]
fn g_r_on_a_row_of_the_lists_table_takes_that_list() {
    let mut fixture = linked(&["Ridge Trail"]);
    let list = fixture.list(LIST).id;
    fixture.open(Selection::Lists);
    fixture.cursor_on(ContentLine::List(list));
    assert_eq!(g_r(&mut fixture), Some(Navigate::Routes(AdventureId(1))));
    // With the focus in the left pane, the row under the cursor of the table does not count.
    fixture.app_mut().pane = Pane::Lists;
    assert_eq!(g_r(&mut fixture), None);
    assert!(fixture.app().status.text.contains("Select a list"));
}

#[test]
fn g_r_with_several_adventures_opens_the_picker() {
    let mut fixture = linked(&["Ridge Trail", "Lake Loop", "Valley Walk"]);
    assert_eq!(g_r(&mut fixture), None);
    assert_eq!(fixture.app().mode(), Mode::Pick);
    let Some(Overlay::Picker(picker)) = &fixture.app().overlay else {
        panic!("the picker of gr");
    };
    assert_eq!(picker.title(), "Open the adventure");
    let choices = fixture.app().picker_choices(picker);
    let labels: Vec<&str> = choices.iter().map(|choice| choice.label.as_str()).collect();
    assert_eq!(labels, ["Ridge Trail", "Lake Loop", "Valley Walk"]);
    assert_eq!(choices[0].detail, "planned");
    // The letters filter the adventures, and Enter asks for the Routes tab.
    fixture.keys("valley");
    fixture.press(KeyCode::Enter);
    assert!(fixture.app().overlay.is_none());
    assert_eq!(
        fixture.session.take_navigation(),
        Some(Navigate::Routes(AdventureId(3)))
    );
}

#[test]
fn g_p_of_the_routes_tab_selects_the_list_in_the_left_pane() {
    let mut fixture = linked(&[]);
    fixture.open(Selection::Closet);
    let list = fixture.list(LIST).id;
    fixture.app_mut().open_list(list);
    assert_eq!(fixture.app().selection(), Selection::List(list));
    assert_eq!(fixture.app().pane, Pane::Lists);
    fixture.app_mut().open_list(ListId(list.0 + 999));
    assert_eq!(fixture.error(), Some("The packing list is gone."));
    assert_eq!(fixture.app().selection(), Selection::List(list));
}
