//! The goal of milestone 5: a user builds a list from an empty database with the keys only.

use crossterm::event::KeyCode;

use super::{Fixture, category_named, list_named};
use crate::{
    model::Flags,
    tui::gear::app::{ContentLine, Selection},
};

#[test]
fn the_keys_build_a_list_from_an_empty_database() {
    let mut fixture = Fixture::empty();
    // The left pane starts on the closet. `j` goes to `Lists`, `l` to the lists table.
    fixture.keys("jl");
    fixture.keys("aCoast to coast");
    fixture.press(KeyCode::Enter);
    // Enter on the row of the table opens the list.
    fixture.press(KeyCode::Enter);
    let coast = fixture.list("Coast to coast").id;
    assert_eq!(fixture.app().selection(), Selection::List(coast));
    // The item picker of an empty closet offers the new item only.
    fixture.keys("aTarp");
    fixture.press(KeyCode::Enter);
    fixture.keys("\tDCF\t312\t");
    fixture.press(KeyCode::Enter);
    fixture.keys("Shelter");
    fixture.press(KeyCode::Enter);
    // A second item into the category of the cursor, with a quantity and a flag.
    fixture.keys("aStakes");
    fixture.press(KeyCode::Enter);
    fixture.keys("\t\t11");
    fixture.control('s');
    fixture.keys("+++w");
    // A second category and a row from the closet in it.
    fixture.keys("AWorn");
    fixture.press(KeyCode::Enter);
    fixture.keys("atarp");
    fixture.press(KeyCode::Enter);

    let stored = fixture.stored();
    assert_eq!(stored, fixture.app().library);
    let names: Vec<&str> = stored.items.iter().map(|item| item.name.as_str()).collect();
    assert_eq!(names, ["Tarp", "Stakes"]);
    assert_eq!(stored.closet_categories.len(), 1);
    assert_eq!(stored.closet_categories[0].name, "Shelter");
    let list = list_named(&stored, "Coast to coast");
    let shelter = category_named(list, "Shelter");
    assert_eq!(shelter.rows.len(), 2);
    assert_eq!(shelter.rows[1].qty, 4);
    assert_eq!(
        shelter.rows[1].flags,
        Flags {
            worn: true,
            ..Flags::default()
        }
    );
    let worn = category_named(list, "Worn");
    assert_eq!(worn.rows.len(), 1);
    assert_eq!(worn.rows[0].item, stored.items[0].id);
    assert_eq!(
        fixture.line(),
        Some(ContentLine::Row(worn.id, worn.rows[0].id))
    );
}
