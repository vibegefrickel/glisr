//! The lines of the three views of the right pane and the uses of each item.

use super::*;

#[test]
fn the_closet_groups_the_items_by_closet_category() {
    let app = app();
    let lines = app.content_lines();
    assert_eq!(lines.len(), 11);
    assert_eq!(lines[0], ContentLine::ClosetCategory(ClosetCategoryId(1)));
    assert_eq!(
        lines[1..4],
        [1, 2, 3].map(|id| ContentLine::Item(ItemId(id)))
    );
    assert_eq!(lines[4], ContentLine::ClosetCategory(ClosetCategoryId(2)));
    assert_eq!(lines[8], ContentLine::ClosetCategory(ClosetCategoryId(3)));
}

#[test]
fn an_empty_closet_category_keeps_its_heading() {
    let mut library = library();
    library.closet_categories.push(ClosetCategory {
        id: ClosetCategoryId(9),
        name: "Miscellaneous".to_owned(),
        position: 3,
    });
    let app = App::new(library, Layout::Maximal);
    assert_eq!(
        app.content_lines().last(),
        Some(&ContentLine::ClosetCategory(ClosetCategoryId(9)))
    );
}

#[test]
fn the_lists_table_has_one_line_per_list_in_the_order_of_the_store() {
    let app = app_on(Selection::Lists);
    assert_eq!(
        app.content_lines(),
        [1, 3, 2].map(|id| ContentLine::List(ListId(id)))
    );
}

#[test]
fn a_list_shows_its_categories_with_their_rows() {
    let app = app_on(Selection::List(ListId(2)));
    assert_eq!(
        app.content_lines(),
        [
            ContentLine::Category(CategoryId(21)),
            ContentLine::Row(CategoryId(21), RowId(2103)),
            ContentLine::Row(CategoryId(21), RowId(2101)),
            ContentLine::Category(CategoryId(22)),
            ContentLine::Row(CategoryId(22), RowId(2204)),
        ]
    );
}

#[test]
fn a_row_of_an_unknown_item_and_an_unknown_list_show_nothing() {
    let mut library = library();
    library.lists[1].categories[0]
        .rows
        .push(row(31, 77, 1, Flags::default()));
    let mut app = App::new(library, Layout::Maximal);
    app.select(Selection::List(ListId(3)));
    assert_eq!(
        app.content_lines().len(),
        3,
        "the row of item 77 is left out"
    );
    app.library.lists.retain(|list| list.id != ListId(3));
    assert!(app.content_lines().is_empty());
    assert_eq!(app.content_line(), None);
}

#[test]
fn the_uses_count_each_list_once_also_for_a_row_with_qty_zero() {
    let mut library = library();
    library.lists[2].categories[1]
        .rows
        .push(row(22, 4, 2, WORN));
    let app = App::new(library, Layout::Maximal);
    let uses = app.item_uses();
    assert_eq!(uses.get(&ItemId(3)), Some(&3), "the quilt is in every list");
    assert_eq!(
        uses.get(&ItemId(4)),
        Some(&2),
        "two stove rows in one list count once"
    );
    assert_eq!(uses.get(&ItemId(5)), Some(&1), "the pot has qty 0");
    assert_eq!(uses.get(&ItemId(2)), Some(&1));
    assert_eq!(uses.get(&ItemId(99)), None);
}
