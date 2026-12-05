//! The buffer: `dd` and `yy` fill it, `p` and `P` put its row into a list.

use crossterm::event::KeyCode;

use super::{Fixture, category_named, list_named};
use crate::tui::command::Command;
use crate::{
    model::{Flags, ItemId},
    tui::gear::app::{Buffer, ContentLine, Selection},
};

const FOREST: &str = "Bavarian Forest";
const ELBE: &str = "Elbe by bike";

/// The items of a category of a list, in their order.
fn items(fixture: &Fixture, list: &str, category: &str) -> Vec<ItemId> {
    let rows = &fixture.category(list, category).rows;
    rows.iter().map(|row| row.item).collect()
}

/// Opens `list` and puts the cursor on the row of `item` in `category`.
fn cursor_on_row(fixture: &mut Fixture, list: &str, category: &str, item: &str) {
    fixture.open_list(list);
    let id = fixture.category(list, category).id;
    let row = fixture.row(list, category, item).id;
    fixture.cursor_on(ContentLine::Row(id, row));
}

/// Opens `Bavarian Forest` and puts the cursor on the heading of `category`.
fn cursor_on_heading(fixture: &mut Fixture, category: &str) {
    fixture.open_list(FOREST);
    let id = fixture.category(FOREST, category).id;
    fixture.cursor_on(ContentLine::Category(id));
}

#[test]
fn dd_cuts_a_row_and_p_puts_it_into_another_list() {
    let mut fixture = Fixture::new();
    cursor_on_row(&mut fixture, FOREST, "Kitchen", "Water");
    fixture.keys("dd");
    let water = fixture.item("Water").id;
    let consumable = Flags {
        consumable: true,
        ..Flags::default()
    };
    let buffer = Buffer {
        item: water,
        qty: 2,
        flags: consumable,
    };
    assert_eq!(fixture.app().buffer, Some(buffer));
    let (stove, pot) = (fixture.item("Stove").id, fixture.item("Pot").id);
    assert_eq!(items(&fixture, FOREST, "Kitchen"), [stove, pot]);
    fixture.assert_dense();
    cursor_on_row(&mut fixture, ELBE, "Sleep", "Quilt");
    fixture.press(KeyCode::Char('p'));
    let (quilt, tarp) = (fixture.item("Quilt").id, fixture.item("Tarp").id);
    assert_eq!(items(&fixture, ELBE, "Sleep"), [quilt, water, tarp]);
    let sleep = fixture.category(ELBE, "Sleep");
    let row = &sleep.rows[1];
    assert_eq!((row.qty, row.flags), (2, consumable));
    assert_eq!(fixture.line(), Some(ContentLine::Row(sleep.id, row.id)));
    assert_eq!(fixture.app().buffer, Some(buffer));
    fixture.assert_dense();
}

#[test]
fn yy_in_the_closet_and_shift_p_in_a_list_add_the_item_with_qty_1() {
    let mut fixture = Fixture::new();
    fixture.open(Selection::Closet);
    let socks = fixture.item("Wool socks").id;
    fixture.cursor_on(ContentLine::Item(socks));
    fixture.keys("yy");
    let buffer = Buffer {
        item: socks,
        qty: 1,
        flags: Flags::default(),
    };
    assert_eq!(fixture.app().buffer, Some(buffer));
    cursor_on_row(&mut fixture, "Winter overnighter", "Gear", "Quilt");
    fixture.press(KeyCode::Char('P'));
    let (quilt, jacket) = (fixture.item("Quilt").id, fixture.item("Rain jacket").id);
    let gear = items(&fixture, "Winter overnighter", "Gear");
    assert_eq!(gear, [socks, quilt, jacket]);
    let row = fixture.row("Winter overnighter", "Gear", "Wool socks");
    assert_eq!((row.qty, row.flags), (1, Flags::default()));
    fixture.assert_dense();
}

#[test]
fn yy_on_a_row_copies_it_and_keeps_the_row() {
    let mut fixture = Fixture::new();
    cursor_on_row(&mut fixture, FOREST, "Clothing", "Rain jacket");
    fixture.keys("yy");
    let row = fixture.row(FOREST, "Clothing", "Rain jacket");
    let buffer = Buffer {
        item: row.item,
        qty: row.qty,
        flags: row.flags,
    };
    assert_eq!(fixture.app().buffer, Some(buffer));
    fixture.press(KeyCode::Char('p'));
    let jacket = fixture.item("Rain jacket").id;
    let socks = fixture.item("Wool socks").id;
    assert_eq!(items(&fixture, FOREST, "Clothing"), [jacket, jacket, socks]);
    fixture.assert_dense();
}

#[test]
fn p_and_shift_p_on_a_heading() {
    let mut fixture = Fixture::new();
    fixture.open(Selection::Closet);
    let socks = fixture.item("Wool socks").id;
    fixture.cursor_on(ContentLine::Item(socks));
    fixture.keys("yy");
    cursor_on_heading(&mut fixture, "Kitchen");
    fixture.press(KeyCode::Char('p'));
    assert_eq!(items(&fixture, FOREST, "Kitchen")[0], socks);
    cursor_on_heading(&mut fixture, "Kitchen");
    fixture.press(KeyCode::Char('P'));
    assert_eq!(items(&fixture, FOREST, "Shelter").last(), Some(&socks));
    // The first heading has no category before it, so `P` puts at its start.
    cursor_on_heading(&mut fixture, "Shelter");
    fixture.press(KeyCode::Char('P'));
    assert_eq!(items(&fixture, FOREST, "Shelter")[0], socks);
    let shelter = fixture.category(FOREST, "Shelter");
    let line = ContentLine::Row(shelter.id, shelter.rows[0].id);
    assert_eq!(fixture.line(), Some(line));
    fixture.assert_dense();
}

#[test]
fn p_in_a_list_without_a_category_makes_the_category_of_the_closet() {
    let mut fixture = Fixture::new();
    fixture.open(Selection::Closet);
    let tarp = fixture.item("Tarp").id;
    fixture.cursor_on(ContentLine::Item(tarp));
    fixture.keys("yy");
    fixture.open(Selection::Lists);
    fixture.keys("aCoast");
    fixture.press(KeyCode::Enter);
    let id = fixture.list("Coast").id;
    fixture.open(Selection::List(id));
    fixture.press(KeyCode::Char('p'));
    let coast = list_named(&fixture.app().library, "Coast");
    let shelter = category_named(coast, "Shelter");
    assert_eq!(shelter.rows.len(), 1);
    assert_eq!(shelter.rows[0].item, tarp);
    let line = ContentLine::Row(shelter.id, shelter.rows[0].id);
    assert_eq!(fixture.line(), Some(line));
    fixture.assert_dense();
}

#[test]
fn p_with_an_empty_buffer_says_so() {
    let mut fixture = Fixture::new();
    cursor_on_row(&mut fixture, FOREST, "Shelter", "Tarp");
    let before = fixture.app().library.clone();
    fixture.press(KeyCode::Char('p'));
    assert!(fixture.app().status.text.contains("buffer is empty"));
    assert_eq!(fixture.stored(), before);
}

#[test]
fn dd_and_yy_on_a_heading_keep_the_buffer_empty() {
    let mut fixture = Fixture::new();
    cursor_on_heading(&mut fixture, "Shelter");
    let before = fixture.app().library.clone();
    fixture.keys("ddyy");
    fixture.open(Selection::Closet);
    let shelter = fixture.closet_category("Shelter").id;
    fixture.cursor_on(ContentLine::ClosetCategory(shelter));
    fixture.keys("yyddpP");
    assert_eq!(fixture.app().buffer, None);
    assert_eq!(fixture.stored(), before);
}

#[test]
fn a_question_takes_y_before_the_key_map() {
    let mut fixture = Fixture::new();
    cursor_on_heading(&mut fixture, "Kitchen");
    // The first `x` after `y` only drops the pair, and the second `x` asks.
    fixture.keys("yxx");
    assert!(!fixture.closed());
    fixture.press(KeyCode::Char('y'));
    assert!(fixture.closed());
    assert_eq!(fixture.list(FOREST).categories.len(), 2);
    assert_eq!(fixture.app().buffer, None);
    fixture.assert_dense();
}

#[test]
fn a_merge_or_a_removal_of_the_item_empties_the_buffer() {
    let mut fixture = Fixture::new();
    fixture.open(Selection::Closet);
    let socks = fixture.item("Wool socks").id;
    fixture.cursor_on(ContentLine::Item(socks));
    fixture.keys("yy");
    fixture.command(Command::Merge);
    fixture.keys("stove");
    fixture.press(KeyCode::Enter);
    assert!(fixture.app().library.item(socks).is_none());
    assert_eq!(fixture.app().buffer, None);
    cursor_on_row(&mut fixture, FOREST, "Shelter", "Tarp");
    fixture.press(KeyCode::Char('p'));
    assert!(fixture.app().status.text.contains("buffer is empty"));
    assert_eq!(fixture.error(), None);
    fixture.keys("yy");
    let tarp = fixture.item("Tarp").id;
    fixture.open(Selection::Closet);
    fixture.cursor_on(ContentLine::Item(tarp));
    fixture.press(KeyCode::Char('x'));
    fixture.press(KeyCode::Char('y'));
    assert!(fixture.app().library.item(tarp).is_none());
    assert_eq!(fixture.app().buffer, None);
}

#[test]
fn an_edit_of_another_item_keeps_the_buffer() {
    let mut fixture = Fixture::new();
    cursor_on_row(&mut fixture, FOREST, "Shelter", "Tarp");
    fixture.keys("yy");
    let buffer = fixture.app().buffer;
    fixture.press(KeyCode::Char('J'));
    assert!(buffer.is_some());
    assert_eq!(fixture.app().buffer, buffer);
}

#[test]
fn yy_drops_the_mark_packed_and_dd_keeps_it() {
    let mut fixture = Fixture::new();
    cursor_on_row(&mut fixture, FOREST, "Clothing", "Rain jacket");
    fixture.press(KeyCode::Char(' '));
    cursor_on_row(&mut fixture, FOREST, "Clothing", "Rain jacket");
    let packed = fixture.row(FOREST, "Clothing", "Rain jacket").flags;
    assert!(packed.packed && packed.worn);
    fixture.keys("yy");
    let copied = fixture.app().buffer.unwrap().flags;
    assert_eq!(
        copied,
        Flags {
            packed: false,
            ..packed
        },
        "the other flags stay"
    );
    fixture.keys("dd");
    assert_eq!(
        fixture.app().buffer.unwrap().flags,
        packed,
        "a cut row moves"
    );
}
