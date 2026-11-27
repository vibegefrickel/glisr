//! The edits of the items: add, update, move, remove and merge.

use super::{Bench, dense, draft, draft_of, row_ids, row_positions};
use crate::model::{ClosetCategoryId, Grams, Item, ItemId};

#[test]
fn add_stores_every_field() {
    let bench = Bench::new();
    let shelter = bench.closet_category("Shelter");
    let id = bench
        .store
        .add_item_from(
            &draft("Tarp", "Silnylon, 2.4 x 3 m", Grams::new(217), shelter),
            None,
        )
        .unwrap()
        .0;
    assert_eq!(
        bench.library().items,
        [Item {
            id,
            name: "Tarp".to_owned(),
            description: "Silnylon, 2.4 x 3 m".to_owned(),
            weight: Grams::new(217),
            closet_category: shelter,
        }]
    );
}

#[test]
fn a_weight_above_the_range_of_i32_survives() {
    let bench = Bench::new();
    let shelter = bench.closet_category("Shelter");
    let id = bench
        .store
        .add_item_from(&draft("Anvil", "", Grams::new(u32::MAX), shelter), None)
        .unwrap()
        .0;
    assert_eq!(
        bench.library().item(id).unwrap().weight,
        Grams::new(u32::MAX)
    );
}

#[test]
fn an_item_with_an_unknown_closet_category_is_an_error() {
    let bench = Bench::new();
    bench
        .store
        .add_item_from(
            &draft("Tarp", "", Grams::new(217), ClosetCategoryId(99)),
            None,
        )
        .unwrap_err();
    assert!(bench.library().items.is_empty());
}

#[test]
fn update_writes_every_field() {
    let bench = Bench::new();
    let shelter = bench.closet_category("Shelter");
    let kitchen = bench.closet_category("Kitchen");
    let id = bench.item("Tarp", 217, shelter);
    let changed = Item {
        id,
        name: "Pot".to_owned(),
        description: "Titanium".to_owned(),
        weight: Grams::new(95),
        closet_category: kitchen,
    };
    bench
        .store
        .update_item_from(id, &draft_of(&changed))
        .unwrap();
    assert_eq!(bench.library().items, [changed]);
}

#[test]
fn update_of_an_unknown_item_is_an_error() {
    let bench = Bench::new();
    let shelter = bench.closet_category("Shelter");
    let ghost = Item {
        id: ItemId(99),
        name: "Ghost".to_owned(),
        description: String::new(),
        weight: Grams::new(1),
        closet_category: shelter,
    };
    let error = bench
        .store
        .update_item_from(ghost.id, &draft_of(&ghost))
        .unwrap_err();
    assert!(error.to_string().contains("99"), "{error}");
}

#[test]
fn move_changes_the_closet_category_and_keeps_the_rows() {
    let bench = Bench::new();
    let (_list, category, rows) = bench.filled_category("Weekend", 1);
    let kitchen = bench.closet_category("Kitchen");
    let item = bench.library().items[0].id;
    bench.store.move_item(item, kitchen).unwrap();
    let library = bench.library();
    assert_eq!(library.item(item).unwrap().closet_category, kitchen);
    assert_eq!(row_ids(&library.lists[0].categories[0]), rows);
    assert_eq!(library.lists[0].categories[0].id, category);
    bench.store.move_item(ItemId(99), kitchen).unwrap_err();
    bench
        .store
        .move_item(item, ClosetCategoryId(99))
        .unwrap_err();
}

#[test]
fn remove_deletes_the_item_and_all_its_rows_and_closes_the_gaps() {
    let bench = Bench::new();
    let (first, first_category, first_rows) = bench.filled_category("Weekend", 3);
    let (second, second_category, second_rows) = bench.filled_category("Trip", 2);
    let item = bench.library().items[1].id;
    let extra = bench.row(second_category, item);
    bench.store.remove_item(item).unwrap();
    let library = bench.library();
    assert!(library.item(item).is_none());
    let weekend = &library.list(first).unwrap().categories[0];
    assert_eq!(weekend.id, first_category);
    assert_eq!(row_ids(weekend), [first_rows[0], first_rows[2]]);
    assert_eq!(row_positions(weekend), dense(2));
    let trip = &library.list(second).unwrap().categories[0];
    assert_eq!(row_ids(trip), second_rows);
    assert!(!row_ids(trip).contains(&extra));
    assert_eq!(bench.count("rows"), 4);
}

#[test]
fn remove_of_an_unknown_item_is_an_error() {
    let bench = Bench::new();
    bench.store.remove_item(ItemId(99)).unwrap_err();
}

#[test]
fn merge_moves_every_row_and_removes_the_item() {
    let bench = Bench::new();
    let (list, category, rows) = bench.filled_category("Weekend", 3);
    let items = bench.library().items;
    let (from, into) = (items[0].id, items[2].id);
    bench.store.merge_item(from, into).unwrap();
    let library = bench.library();
    assert!(library.item(from).is_none());
    let merged = &library.list(list).unwrap().categories[0];
    assert_eq!(merged.id, category);
    assert_eq!(row_ids(merged), rows);
    let targets: Vec<ItemId> = merged.rows.iter().map(|row| row.item).collect();
    assert_eq!(targets, [into, items[1].id, into]);
    assert_eq!(row_positions(merged), dense(3));
}

#[test]
fn merge_refuses_itself_and_unknown_items() {
    let bench = Bench::new();
    let shelter = bench.closet_category("Shelter");
    let tarp = bench.item("Tarp", 217, shelter);
    bench.store.merge_item(tarp, tarp).unwrap_err();
    bench.store.merge_item(tarp, ItemId(99)).unwrap_err();
    bench.store.merge_item(ItemId(99), tarp).unwrap_err();
    assert_eq!(bench.library().items.len(), 1);
}

#[test]
fn add_puts_each_item_at_the_end_of_its_closet_category() {
    let bench = Bench::new();
    let shelter = bench.closet_category("Shelter");
    let kitchen = bench.closet_category("Kitchen");
    let tarp = bench.item("Tarp", 217, shelter);
    let pot = bench.item("Pot", 95, kitchen);
    let pegs = bench.item("Pegs", 40, shelter);
    assert_eq!(bench.item_order(shelter), [tarp, pegs]);
    assert_eq!(bench.item_order(kitchen), [pot]);
    let ids: Vec<ItemId> = bench.library().items.iter().map(|item| item.id).collect();
    assert_eq!(ids, [tarp, pegs, pot]);
}

#[test]
fn reorder_moves_an_item_inside_its_closet_category() {
    let bench = Bench::new();
    let shelter = bench.closet_category("Shelter");
    let tarp = bench.item("Tarp", 217, shelter);
    let pegs = bench.item("Pegs", 40, shelter);
    let bivy = bench.item("Bivy", 180, shelter);
    bench.store.reorder_item(bivy, 0).unwrap();
    assert_eq!(bench.item_order(shelter), [bivy, tarp, pegs]);
    bench.store.reorder_item(bivy, 99).unwrap();
    assert_eq!(bench.item_order(shelter), [tarp, pegs, bivy]);
    let ids: Vec<ItemId> = bench.library().items.iter().map(|item| item.id).collect();
    assert_eq!(ids, [tarp, pegs, bivy]);
    bench.store.reorder_item(ItemId(99), 0).unwrap_err();
}

#[test]
fn a_new_closet_category_puts_the_item_at_its_end_and_closes_the_gap() {
    let bench = Bench::new();
    let shelter = bench.closet_category("Shelter");
    let kitchen = bench.closet_category("Kitchen");
    let tarp = bench.item("Tarp", 217, shelter);
    let pegs = bench.item("Pegs", 40, shelter);
    let pot = bench.item("Pot", 95, kitchen);
    bench.store.move_item(tarp, kitchen).unwrap();
    assert_eq!(bench.item_order(shelter), [pegs]);
    assert_eq!(bench.item_order(kitchen), [pot, tarp]);
    let mut moved = bench.library().item(pegs).unwrap().clone();
    moved.closet_category = kitchen;
    bench
        .store
        .update_item_from(pegs, &draft_of(&moved))
        .unwrap();
    assert_eq!(bench.item_order(shelter), []);
    assert_eq!(bench.item_order(kitchen), [pot, tarp, pegs]);
    moved.name = "Stakes".to_owned();
    bench
        .store
        .update_item_from(pegs, &draft_of(&moved))
        .unwrap();
    assert_eq!(bench.item_order(kitchen), [pot, tarp, pegs]);
}

#[test]
fn remove_and_merge_close_the_gap_in_the_closet_category() {
    let bench = Bench::new();
    let shelter = bench.closet_category("Shelter");
    let tarp = bench.item("Tarp", 217, shelter);
    let pegs = bench.item("Pegs", 40, shelter);
    let bivy = bench.item("Bivy", 180, shelter);
    let stakes = bench.item("Stakes", 60, shelter);
    bench.store.remove_item(tarp).unwrap();
    assert_eq!(bench.item_order(shelter), [pegs, bivy, stakes]);
    bench.store.merge_item(pegs, stakes).unwrap();
    assert_eq!(bench.item_order(shelter), [bivy, stakes]);
}

#[test]
fn a_damaged_row_stops_the_removal_of_its_item_and_changes_nothing() {
    let bench = Bench::new();
    let (_list, _category, rows) = bench.filled_category("Weekend", 2);
    let item = bench.library().items[0].id;
    let connection = rusqlite::Connection::open(&bench.path).unwrap();
    connection
        .execute_batch("PRAGMA foreign_keys = OFF;")
        .unwrap();
    connection
        .execute(
            "UPDATE rows SET category_id = 'lost' WHERE id = ?1",
            [rows[0].0],
        )
        .unwrap();
    bench.store.remove_item(item).unwrap_err();
    assert_eq!(bench.count("items"), 2);
    assert_eq!(bench.count("rows"), 2);
}
