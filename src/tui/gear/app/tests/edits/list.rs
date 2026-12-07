//! The edits in a list: the rows and the categories.

use crossterm::event::KeyCode;

use super::{Fixture, category_named, item_named, list_named};
use crate::tui::command::Command;
use crate::{
    model::{CategoryId, Flags, List, ListId, ListKind, RowPlace},
    tui::gear::app::{ContentLine, Mode, Overlay, Selection, edit::row_place},
};

const FOREST: &str = "Bavarian Forest";

/// The fixture with `Bavarian Forest` open and the cursor on the row of `item`.
fn on_row(category: &str, item: &str) -> Fixture {
    let mut fixture = Fixture::new();
    fixture.open_list(FOREST);
    let line = row_line(&fixture, category, item);
    fixture.cursor_on(line);
    fixture
}

/// The fixture with `Bavarian Forest` open and the cursor on the heading of `category`.
fn on_heading(category: &str) -> Fixture {
    let mut fixture = Fixture::new();
    fixture.open_list(FOREST);
    let id = fixture.category(FOREST, category).id;
    fixture.cursor_on(ContentLine::Category(id));
    fixture
}

fn row_line(fixture: &Fixture, category: &str, item: &str) -> ContentLine {
    let id = fixture.category(FOREST, category).id;
    ContentLine::Row(id, fixture.row(FOREST, category, item).id)
}

#[test]
fn a_adds_the_picked_item_into_the_category_of_the_cursor() {
    let mut fixture = on_row("Kitchen", "Stove");
    fixture.press(KeyCode::Char('a'));
    assert_eq!(fixture.app().mode(), Mode::Pick);
    fixture.keys("socks");
    fixture.press(KeyCode::Enter);
    assert!(fixture.closed());
    let kitchen = fixture.category(FOREST, "Kitchen");
    assert_eq!(kitchen.rows.len(), 4);
    let socks = item_named(&fixture.app().library, "Wool socks").id;
    let row = kitchen.rows.last().unwrap();
    assert_eq!(row.item, socks);
    assert_eq!(fixture.line(), Some(ContentLine::Row(kitchen.id, row.id)));
    assert_eq!(fixture.stored(), fixture.app().library);
}

#[test]
fn a_in_an_empty_list_puts_the_row_into_a_category_with_the_closet_name() {
    let mut fixture = Fixture::new();
    fixture.open(Selection::Lists);
    fixture.keys("aCoast");
    fixture.press(KeyCode::Enter);
    let id = fixture.list("Coast").id;
    fixture.open(Selection::List(id));
    assert_eq!(fixture.line(), None);
    fixture.keys("atarp");
    fixture.press(KeyCode::Enter);
    let coast = list_named(&fixture.app().library, "Coast");
    let shelter = category_named(coast, "Shelter");
    assert_eq!(shelter.rows.len(), 1);
    assert_eq!(
        fixture.line(),
        Some(ContentLine::Row(shelter.id, shelter.rows[0].id))
    );
    assert_eq!(fixture.stored(), fixture.app().library);
}

#[test]
fn a_without_a_line_under_the_cursor_takes_the_category_with_the_closet_name() {
    let mut fixture = Fixture::new();
    fixture.open_list(FOREST);
    crate::tui::gear::app::tests::type_filter(fixture.app_mut(), "nothing matches");
    assert_eq!(fixture.line(), None);
    fixture.keys("atarp");
    fixture.press(KeyCode::Enter);
    assert_eq!(fixture.category(FOREST, "Shelter").rows.len(), 4);
    assert_eq!(fixture.list(FOREST).categories.len(), 3);
}

#[test]
fn the_row_rule_matches_the_closet_name_without_regard_to_case() {
    let list = List {
        id: ListId(1),
        name: "Coast".to_owned(),
        description: String::new(),
        starred: false,
        template: false,
        kind: ListKind::Gear,
        links: Vec::new(),
        position: 0,
        categories: vec![crate::tui::gear::app::tests::category(
            7,
            "SHELTER",
            Vec::new(),
        )],
    };
    assert_eq!(
        row_place(&list, None, "Shelter"),
        RowPlace::Category(CategoryId(7))
    );
    assert_eq!(
        row_place(&list, Some(CategoryId(3)), "Shelter"),
        RowPlace::Category(CategoryId(3))
    );
    assert_eq!(
        row_place(&list, None, " Kitchen "),
        RowPlace::NewCategory(ListId(1), "Kitchen".to_owned())
    );
}

#[test]
fn a_capital_adds_a_category_at_the_end_and_puts_the_cursor_on_it() {
    let mut fixture = on_heading("Shelter");
    fixture.press(KeyCode::Char('A'));
    fixture.keys("Electronics");
    fixture.press(KeyCode::Enter);
    let list = fixture.list(FOREST);
    let last = list.categories.last().unwrap();
    assert_eq!(last.name, "Electronics");
    assert_eq!(fixture.line(), Some(ContentLine::Category(last.id)));
    assert_eq!(fixture.stored(), fixture.app().library);
}

#[test]
fn a_category_name_that_the_list_has_is_an_error_before_the_store() {
    let mut fixture = on_heading("Shelter");
    let before = fixture.app().library.clone();
    fixture.press(KeyCode::Char('A'));
    fixture.keys("kitchen");
    fixture.press(KeyCode::Enter);
    assert_eq!(
        fixture.error(),
        Some("the category kitchen exists in this list")
    );
    assert_eq!(fixture.prompt_text(), Some("kitchen"));
    fixture.press(KeyCode::Esc);
    fixture.press(KeyCode::Char('R'));
    fixture.control('u');
    fixture.keys(" KITCHEN ");
    fixture.press(KeyCode::Enter);
    assert_eq!(
        fixture.error(),
        Some("the category KITCHEN exists in this list")
    );
    assert_eq!(fixture.stored(), before);
    // The own name in another case is no conflict.
    fixture.press(KeyCode::Esc);
    fixture.press(KeyCode::Char('R'));
    fixture.control('u');
    fixture.keys("SHELTER");
    fixture.press(KeyCode::Enter);
    assert!(fixture.closed());
    assert_eq!(fixture.list(FOREST).categories[0].name, "SHELTER");
}

#[test]
fn e_opens_the_form_of_the_item_of_the_row_and_ctrl_s_saves_it() {
    let mut fixture = on_row("Shelter", "Tarp");
    let line = fixture.line();
    fixture.press(KeyCode::Char('e'));
    let Some(Overlay::Form(form)) = &fixture.app().overlay else {
        panic!("no form");
    };
    assert_eq!(form.name.text(), "Tarp");
    assert_eq!(form.weight.text(), "312");
    fixture.keys(" XL");
    fixture.control('s');
    assert!(fixture.closed());
    assert_eq!(item_named(&fixture.stored(), "Tarp XL").weight.value(), 312);
    assert_eq!(fixture.line(), line);
}

#[test]
fn r_renames_the_category_of_the_heading_or_of_the_row() {
    let mut fixture = on_row("Kitchen", "Water");
    let line = fixture.line();
    fixture.press(KeyCode::Char('R'));
    fixture.control('u');
    fixture.keys("Cook");
    fixture.press(KeyCode::Enter);
    assert_eq!(fixture.list(FOREST).categories[1].name, "Cook");
    let id = fixture.category(FOREST, "Cook").id;
    assert_eq!(fixture.line(), Some(ContentLine::Category(id)));
    assert_ne!(fixture.line(), line);
}

#[test]
fn c_moves_the_row_to_the_end_of_the_picked_category() {
    let mut fixture = on_row("Shelter", "Tarp");
    fixture.press(KeyCode::Char('c'));
    let Some(Overlay::Picker(picker)) = &fixture.app().overlay else {
        panic!("no picker");
    };
    assert_eq!(
        picker.cursor, 0,
        "the cursor starts on the category of the row"
    );
    fixture.keys("cloth");
    fixture.press(KeyCode::Enter);
    let clothing = fixture.category(FOREST, "Clothing");
    let tarp = item_named(&fixture.app().library, "Tarp").id;
    let row = clothing.rows.last().unwrap();
    assert_eq!(row.item, tarp);
    assert_eq!(fixture.line(), Some(ContentLine::Row(clothing.id, row.id)));
    assert_eq!(fixture.category(FOREST, "Shelter").rows.len(), 2);
    assert_eq!(fixture.stored(), fixture.app().library);
}

#[test]
fn c_onto_the_same_category_writes_nothing() {
    let mut fixture = on_row("Shelter", "Tarp");
    let before = fixture.stored();
    fixture.press(KeyCode::Char('c'));
    fixture.press(KeyCode::Enter);
    assert!(fixture.closed());
    assert_eq!(fixture.stored(), before);
}

#[test]
fn plus_and_minus_change_the_quantity_and_minus_stops_at_0() {
    let mut fixture = on_row("Kitchen", "Pot");
    fixture.press(KeyCode::Char('-'));
    assert_eq!(fixture.row(FOREST, "Kitchen", "Pot").qty, 0);
    fixture.keys("++");
    assert_eq!(fixture.row(FOREST, "Kitchen", "Pot").qty, 2);
    let line = row_line(&fixture, "Kitchen", "Pot");
    assert_eq!(fixture.line(), Some(line));
    fixture.press(KeyCode::Char('-'));
    let stored = fixture.stored();
    let pot = item_named(&stored, "Pot").id;
    let kitchen = category_named(list_named(&stored, FOREST), "Kitchen");
    let row = kitchen.rows.iter().find(|row| row.item == pot).unwrap();
    assert_eq!(row.qty, 1);
}

#[test]
fn the_flag_keys_toggle_one_flag_each() {
    let mut fixture = on_row("Kitchen", "Stove");
    fixture.keys("wC%u!$v");
    let all = Flags {
        worn: true,
        consumable: true,
        partner: true,
        undecided: true,
        reweigh: true,
        luxury: true,
        review: true,
        packed: false,
    };
    assert_eq!(fixture.row(FOREST, "Kitchen", "Stove").flags, all);
    fixture.press(KeyCode::Char('w'));
    assert_eq!(
        fixture.row(FOREST, "Kitchen", "Stove").flags,
        Flags { worn: false, ..all }
    );
    assert_eq!(fixture.stored(), fixture.app().library);
}

#[test]
fn x_removes_a_row_at_once_and_the_cursor_goes_to_the_neighbour() {
    let mut fixture = on_row("Shelter", "Stakes");
    let index = fixture.app().content_cursor;
    fixture.press(KeyCode::Char('x'));
    assert!(fixture.closed());
    assert_eq!(fixture.category(FOREST, "Shelter").rows.len(), 2);
    assert_eq!(fixture.app().content_cursor, index);
    assert_eq!(fixture.line(), Some(row_line(&fixture, "Shelter", "Quilt")));
    assert_eq!(fixture.stored(), fixture.app().library);
}

#[test]
fn x_on_the_last_row_puts_the_cursor_on_the_new_last_line() {
    let mut fixture = on_row("Clothing", "Wool socks");
    fixture.press(KeyCode::Char('x'));
    assert_eq!(
        fixture.line(),
        Some(row_line(&fixture, "Clothing", "Rain jacket"))
    );
}

#[test]
fn x_on_a_category_with_rows_asks_and_y_removes_it() {
    let mut fixture = on_heading("Kitchen");
    fixture.press(KeyCode::Char('x'));
    let Some(Overlay::Question(question)) = &fixture.app().overlay else {
        panic!("no question");
    };
    assert_eq!(question.text, "remove the category Kitchen with 3 rows");
    fixture.press(KeyCode::Char('y'));
    let clothing = fixture.category(FOREST, "Clothing").id;
    assert_eq!(fixture.list(FOREST).categories.len(), 2);
    assert_eq!(fixture.line(), Some(ContentLine::Category(clothing)));
    assert_eq!(fixture.stored(), fixture.app().library);
}

#[test]
fn x_on_an_empty_category_removes_it_at_once() {
    let mut fixture = on_heading("Clothing");
    fixture.keys("AEmpty");
    fixture.press(KeyCode::Enter);
    fixture.press(KeyCode::Char('x'));
    assert!(fixture.closed());
    assert_eq!(fixture.list(FOREST).categories.len(), 3);
}

#[test]
fn the_keys_of_a_row_do_nothing_on_a_heading() {
    let mut fixture = on_heading("Shelter");
    let before = fixture.stored();
    fixture.keys("ec+-w");
    fixture.command(Command::Merge);
    assert!(fixture.closed());
    assert_eq!(fixture.stored(), before);
}

#[test]
fn x_on_the_last_row_of_a_category_steps_over_the_empty_line() {
    let mut fixture = on_row("Shelter", "Quilt");
    fixture.press(KeyCode::Char('x'));
    let kitchen = fixture.category(FOREST, "Kitchen").id;
    assert_eq!(fixture.line(), Some(ContentLine::Category(kitchen)));
}

#[test]
fn an_item_edit_in_a_sorted_list_keeps_the_cursor_on_its_row() {
    let mut fixture = on_row("Shelter", "Tarp");
    fixture.keys("zo");
    let line = fixture.line();
    let index = fixture.app().content_cursor;
    fixture.press(KeyCode::Char('e'));
    fixture.keys("\t\t");
    fixture.control('u');
    fixture.keys("9999");
    fixture.control('s');
    assert!(fixture.closed());
    assert_eq!(item_named(&fixture.stored(), "Tarp").weight.value(), 9999);
    assert_eq!(fixture.line(), line, "the cursor follows the row");
    assert_eq!(
        fixture.app().content_cursor,
        index - 1,
        "the row is now the heaviest"
    );
}

#[test]
fn space_packs_the_row_and_moves_to_the_next_row_across_the_heading() {
    let mut fixture = on_row("Kitchen", "Water");
    fixture.press(KeyCode::Char(' '));
    assert!(fixture.row(FOREST, "Kitchen", "Water").flags.packed);
    assert_eq!(fixture.line(), Some(row_line(&fixture, "Kitchen", "Pot")));
    fixture.press(KeyCode::Char(' '));
    assert_eq!(
        fixture.line(),
        Some(row_line(&fixture, "Clothing", "Rain jacket")),
        "the heading of Clothing takes no Space"
    );
    fixture.keys("  ");
    assert!(fixture.row(FOREST, "Clothing", "Wool socks").flags.packed);
    assert_eq!(
        fixture.line(),
        Some(row_line(&fixture, "Clothing", "Wool socks")),
        "the last row keeps the cursor"
    );
    fixture.press(KeyCode::Char(' '));
    let socks = fixture.row(FOREST, "Clothing", "Wool socks").flags;
    assert!(!socks.packed, "a second Space unpacks");
    assert!(socks.review, "the other flags stay");
    assert_eq!(fixture.stored(), fixture.app().library);
}

#[test]
fn u_asks_and_y_unpacks_every_row_of_the_list() {
    let mut fixture = on_row("Shelter", "Tarp");
    fixture.press(KeyCode::Char('U'));
    assert_eq!(fixture.app().overlay, None);
    assert_eq!(fixture.app().status.text, "no row of this list is packed");
    fixture.keys("   ");
    fixture.press(KeyCode::Char('U'));
    let Some(Overlay::Question(question)) = &fixture.app().overlay else {
        panic!("no question");
    };
    assert_eq!(question.text, "unpack 3 rows of Bavarian Forest");
    fixture.press(KeyCode::Char('y'));
    let packed = fixture
        .stored()
        .list(fixture.list(FOREST).id)
        .unwrap()
        .categories
        .iter()
        .flat_map(|category| &category.rows)
        .filter(|row| row.flags.packed)
        .count();
    assert_eq!(packed, 0);
    assert_eq!(fixture.stored(), fixture.app().library);
}
