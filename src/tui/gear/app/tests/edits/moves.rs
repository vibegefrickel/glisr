//! The moves of `J` and `K`: the rows, the categories, the lists, the items and the closet
//! categories. Each move keeps the positions dense.

use crossterm::event::KeyCode;

use super::Fixture;
use crate::{
    model::{ItemId, List},
    tui::gear::app::{ContentLine, Pane, RowOrder, Selection, tests::type_filter},
};

const FOREST: &str = "Bavarian Forest";

/// The item names of each category of `list`, in their order.
fn names(fixture: &Fixture, list: &List) -> Vec<Vec<String>> {
    let library = &fixture.app().library;
    list.categories
        .iter()
        .map(|category| {
            category
                .rows
                .iter()
                .map(|row| library.item(row.item).unwrap().name.clone())
                .collect()
        })
        .collect()
}

/// The item names of `Bavarian Forest`, by category.
fn forest(fixture: &Fixture) -> Vec<Vec<String>> {
    names(fixture, fixture.list(FOREST))
}

/// The category names of `Bavarian Forest` in their order.
fn categories(fixture: &Fixture) -> Vec<String> {
    let list = fixture.list(FOREST);
    list.categories
        .iter()
        .map(|category| category.name.clone())
        .collect()
}

/// The fixture with `Bavarian Forest` open and the cursor on the row of `item`.
fn on_row(category: &str, item: &str) -> Fixture {
    let mut fixture = Fixture::new();
    fixture.open_list(FOREST);
    let id = fixture.category(FOREST, category).id;
    let row = fixture.row(FOREST, category, item).id;
    fixture.cursor_on(ContentLine::Row(id, row));
    fixture
}

/// The line of the row of `item`, wherever it is in `Bavarian Forest`.
fn row_of(fixture: &Fixture, item: &str) -> ContentLine {
    let item = fixture.item(item).id;
    fixture
        .list(FOREST)
        .categories
        .iter()
        .find_map(|category| {
            let row = category.rows.iter().find(|row| row.item == item)?;
            Some(ContentLine::Row(category.id, row.id))
        })
        .unwrap()
}

fn strings(rows: &[&[&str]]) -> Vec<Vec<String>> {
    rows.iter()
        .map(|names| names.iter().map(|name| (*name).to_owned()).collect())
        .collect()
}

#[test]
fn j_alone_moves_a_row_from_the_first_to_the_last_category() {
    let mut fixture = on_row("Shelter", "Tarp");
    for _ in 0..9 {
        fixture.press(KeyCode::Char('J'));
        assert_eq!(fixture.line(), Some(row_of(&fixture, "Tarp")));
        fixture.assert_dense();
    }
    assert_eq!(
        forest(&fixture),
        strings(&[
            &["Stakes", "Quilt"],
            &["Stove", "Water", "Pot"],
            &["Rain jacket", "Wool socks", "Tarp"],
        ])
    );
    let before = fixture.app().library.clone();
    fixture.press(KeyCode::Char('J'));
    assert_eq!(fixture.app().library, before);
    assert_eq!(fixture.line(), Some(row_of(&fixture, "Tarp")));
}

#[test]
fn k_moves_a_row_inside_its_category_and_to_the_end_of_the_previous_one() {
    let mut fixture = on_row("Kitchen", "Water");
    fixture.press(KeyCode::Char('K'));
    assert_eq!(forest(&fixture)[1], ["Water", "Stove", "Pot"]);
    fixture.press(KeyCode::Char('K'));
    assert_eq!(forest(&fixture)[0], ["Tarp", "Stakes", "Quilt", "Water"]);
    assert_eq!(forest(&fixture)[1], ["Stove", "Pot"]);
    assert_eq!(fixture.line(), Some(row_of(&fixture, "Water")));
    let water = fixture.row(FOREST, "Shelter", "Water");
    assert_eq!(water.qty, 2);
    assert!(water.flags.consumable);
    fixture.assert_dense();
}

#[test]
fn k_on_the_first_row_of_the_first_category_does_nothing() {
    let mut fixture = on_row("Shelter", "Tarp");
    let before = fixture.app().library.clone();
    fixture.press(KeyCode::Char('K'));
    assert_eq!(fixture.app().library, before);
    assert_eq!(fixture.stored(), before);
}

#[test]
fn j_and_k_on_a_heading_move_the_whole_category() {
    let mut fixture = Fixture::new();
    fixture.open_list(FOREST);
    let shelter = fixture.category(FOREST, "Shelter").id;
    fixture.cursor_on(ContentLine::Category(shelter));
    fixture.press(KeyCode::Char('K'));
    assert_eq!(categories(&fixture), ["Shelter", "Kitchen", "Clothing"]);
    fixture.press(KeyCode::Char('J'));
    assert_eq!(categories(&fixture), ["Kitchen", "Shelter", "Clothing"]);
    assert_eq!(fixture.line(), Some(ContentLine::Category(shelter)));
    fixture.assert_dense();
    fixture.press(KeyCode::Char('J'));
    assert_eq!(categories(&fixture), ["Kitchen", "Clothing", "Shelter"]);
    fixture.press(KeyCode::Char('J'));
    assert_eq!(categories(&fixture), ["Kitchen", "Clothing", "Shelter"]);
    assert_eq!(forest(&fixture)[2], ["Tarp", "Stakes", "Quilt"]);
    fixture.assert_dense();
}

#[test]
fn j_and_k_in_the_left_pane_move_a_list_inside_its_group() {
    let mut fixture = Fixture::new();
    let forest = fixture.list(FOREST).id;
    let elbe = fixture.list("Elbe by bike").id;
    let winter = fixture.list("Winter overnighter").id;
    fixture.app_mut().select(Selection::List(forest));
    fixture.press(KeyCode::Char('J'));
    let lists = |fixture: &Fixture| fixture.app().entries[2..].to_vec();
    let order = [elbe, forest, winter].map(Selection::List);
    assert_eq!(lists(&fixture), order);
    assert_eq!(fixture.app().selection(), Selection::List(forest));
    assert_eq!(fixture.app().pane, Pane::Lists);
    fixture.assert_dense();
    // The last starred list stays above the line, and the first other list stays below it.
    fixture.press(KeyCode::Char('J'));
    assert_eq!(lists(&fixture), order);
    fixture.app_mut().select(Selection::List(winter));
    fixture.press(KeyCode::Char('K'));
    assert_eq!(lists(&fixture), order);
    fixture.app_mut().select(Selection::List(forest));
    fixture.press(KeyCode::Char('K'));
    assert_eq!(lists(&fixture), [forest, elbe, winter].map(Selection::List));
    fixture.assert_dense();
}

#[test]
fn j_and_k_do_nothing_on_a_fixed_entry_and_in_the_lists_table() {
    let mut fixture = Fixture::new();
    let before = fixture.app().entries.clone();
    for selection in [Selection::Closet, Selection::Lists] {
        fixture.app_mut().select(selection);
        fixture.press(KeyCode::Char('J'));
        fixture.press(KeyCode::Char('K'));
    }
    let forest = fixture.list(FOREST).id;
    fixture.app_mut().select(Selection::List(forest));
    fixture.press(KeyCode::Char('K'));
    fixture.open(Selection::Lists);
    fixture.press(KeyCode::Char('J'));
    assert_eq!(fixture.app().entries, before);
}

#[test]
fn j_and_k_in_the_closet_move_an_item_and_a_closet_category() {
    let mut fixture = Fixture::new();
    fixture.open(Selection::Closet);
    let tarp = fixture.item("Tarp").id;
    fixture.cursor_on(ContentLine::Item(tarp));
    fixture.press(KeyCode::Char('J'));
    let shelter = fixture.closet_category("Shelter").id;
    let order = |fixture: &Fixture| -> Vec<ItemId> {
        let library = &fixture.app().library;
        let items = library.items.iter();
        items
            .filter(|item| item.closet_category == shelter)
            .map(|item| item.id)
            .collect()
    };
    let (stakes, quilt) = (fixture.item("Stakes").id, fixture.item("Quilt").id);
    assert_eq!(order(&fixture), [stakes, tarp, quilt]);
    assert_eq!(fixture.line(), Some(ContentLine::Item(tarp)));
    fixture.assert_dense();
    fixture.cursor_on(ContentLine::Item(quilt));
    fixture.press(KeyCode::Char('J'));
    fixture.cursor_on(ContentLine::Item(stakes));
    fixture.press(KeyCode::Char('K'));
    assert_eq!(order(&fixture), [stakes, tarp, quilt]);
    let kitchen = fixture.closet_category("Kitchen").id;
    fixture.cursor_on(ContentLine::ClosetCategory(kitchen));
    fixture.press(KeyCode::Char('K'));
    let names: Vec<&str> = fixture
        .app()
        .library
        .closet_categories
        .iter()
        .map(|category| category.name.as_str())
        .collect();
    assert_eq!(names, ["Kitchen", "Shelter", "Clothing"]);
    assert_eq!(fixture.line(), Some(ContentLine::ClosetCategory(kitchen)));
    fixture.press(KeyCode::Char('K'));
    assert_eq!(fixture.app().library.closet_categories[0].id, kitchen);
    fixture.assert_dense();
}

#[test]
fn a_filter_blocks_the_moves_and_says_so() {
    let mut fixture = on_row("Shelter", "Tarp");
    type_filter(fixture.app_mut(), "a");
    let before = fixture.app().library.clone();
    for key in ['J', 'K', 'p', 'P'] {
        fixture.press(KeyCode::Char(key));
        assert!(fixture.app().status.text.contains("filter"), "{key}");
        assert_eq!(fixture.app().library, before);
    }
    fixture.app_mut().pane = Pane::Lists;
    type_filter(fixture.app_mut(), "e");
    fixture.press(KeyCode::Char('J'));
    assert!(fixture.app().status.text.contains("filter"));
    assert_eq!(fixture.stored(), before);
}

#[test]
fn o_cycles_the_order_and_keeps_the_cursor_on_its_row() {
    let mut fixture = on_row("Shelter", "Tarp");
    let tarp = fixture.line();
    let index = fixture.app().content_cursor;
    fixture.press(KeyCode::Char('o'));
    assert_eq!(fixture.app().order, RowOrder::Weight);
    assert_eq!(fixture.line(), tarp);
    assert_ne!(fixture.app().content_cursor, index, "the quilt is heavier");
    fixture.press(KeyCode::Char('o'));
    assert_eq!(fixture.app().order, RowOrder::Name);
    assert_eq!(fixture.line(), tarp);
    fixture.press(KeyCode::Char('o'));
    assert_eq!(fixture.app().order, RowOrder::Stored);
    assert_eq!(fixture.app().content_cursor, index);
}

#[test]
fn o_works_only_in_a_list() {
    let mut fixture = Fixture::new();
    fixture.open(Selection::Closet);
    fixture.press(KeyCode::Char('o'));
    assert_eq!(fixture.app().order, RowOrder::Stored);
    fixture.open_list(FOREST);
    fixture.app_mut().pane = Pane::Lists;
    fixture.press(KeyCode::Char('o'));
    assert_eq!(fixture.app().order, RowOrder::Weight, "both panes, as t");
}

#[test]
fn a_sorted_list_blocks_the_moves_and_the_puts_of_the_rows_and_says_so() {
    let mut fixture = on_row("Shelter", "Tarp");
    fixture.keys("yy");
    fixture.press(KeyCode::Char('o'));
    let before = fixture.stored();
    for key in ['J', 'K', 'p', 'P'] {
        fixture.app_mut().status.text.clear();
        fixture.press(KeyCode::Char(key));
        assert!(
            fixture.app().status.text.contains("stored order"),
            "{key}: {}",
            fixture.app().status.text
        );
        assert_eq!(fixture.stored(), before, "{key}");
    }
    let kitchen = fixture.category(FOREST, "Kitchen").id;
    fixture.cursor_on(ContentLine::Category(kitchen));
    fixture.press(KeyCode::Char('p'));
    assert!(fixture.app().status.text.contains("stored order"));
    assert_eq!(fixture.stored(), before, "a put on a heading puts a row");
    fixture.app_mut().status.text.clear();
    fixture.press(KeyCode::Char('J'));
    assert_eq!(
        categories(&fixture),
        ["Shelter", "Clothing", "Kitchen"],
        "the categories keep their moves"
    );
    assert!(!fixture.app().status.text.contains("stored order"));
}

#[test]
fn the_stored_order_gives_the_moves_back() {
    let mut fixture = on_row("Shelter", "Tarp");
    fixture.keys("ooo");
    assert_eq!(fixture.app().order, RowOrder::Stored);
    fixture.press(KeyCode::Char('J'));
    assert_eq!(forest(&fixture)[0], ["Stakes", "Tarp", "Quilt"]);
}
