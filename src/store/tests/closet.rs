//! The edits of the closet categories.

use super::{Bench, dense};
use crate::model::{ClosetCategory, ClosetCategoryId};

fn names(categories: &[ClosetCategory]) -> Vec<&str> {
    categories
        .iter()
        .map(|category| category.name.as_str())
        .collect()
}

fn positions(categories: &[ClosetCategory]) -> Vec<u32> {
    categories
        .iter()
        .map(|category| category.position)
        .collect()
}

#[test]
fn add_appends_with_dense_positions() {
    let bench = Bench::new();
    bench.closet_category("Shelter");
    bench.closet_category("Kitchen");
    let library = bench.library();
    assert_eq!(names(&library.closet_categories), ["Shelter", "Kitchen"]);
    assert_eq!(positions(&library.closet_categories), dense(2));
}

#[test]
fn a_name_is_unique_without_regard_to_case() {
    let bench = Bench::new();
    bench.closet_category("Worn Items");
    bench.store.add_closet_category("Worn items").unwrap_err();
    assert_eq!(bench.library().closet_categories.len(), 1);
}

#[test]
fn rename_changes_the_name() {
    let bench = Bench::new();
    let id = bench.closet_category("Shelter");
    bench.store.rename_closet_category(id, "Sleep").unwrap();
    assert_eq!(names(&bench.library().closet_categories), ["Sleep"]);
}

#[test]
fn rename_to_an_existing_name_and_rename_of_an_unknown_id_fail() {
    let bench = Bench::new();
    let shelter = bench.closet_category("Shelter");
    bench.closet_category("Kitchen");
    bench
        .store
        .rename_closet_category(shelter, "kitchen")
        .unwrap_err();
    let error = bench
        .store
        .rename_closet_category(ClosetCategoryId(99), "Sleep")
        .unwrap_err();
    assert!(error.to_string().contains("99"), "{error}");
}

#[test]
fn remove_of_an_empty_category_closes_the_gap_and_makes_no_fallback() {
    let bench = Bench::new();
    bench.closet_category("Shelter");
    let kitchen = bench.closet_category("Kitchen");
    bench.closet_category("Clothes");
    bench.store.remove_closet_category(kitchen).unwrap();
    let library = bench.library();
    assert_eq!(names(&library.closet_categories), ["Shelter", "Clothes"]);
    assert_eq!(positions(&library.closet_categories), dense(2));
}

#[test]
fn remove_moves_the_items_to_a_new_miscellaneous() {
    let bench = Bench::new();
    let shelter = bench.closet_category("Shelter");
    let tarp = bench.item("Tarp", 217, shelter);
    bench.store.remove_closet_category(shelter).unwrap();
    let library = bench.library();
    assert_eq!(names(&library.closet_categories), ["Miscellaneous"]);
    assert_eq!(
        library.item(tarp).unwrap().closet_category,
        library.closet_categories[0].id
    );
}

#[test]
fn remove_moves_the_items_to_an_existing_miscellaneous() {
    let bench = Bench::new();
    let miscellaneous = bench.closet_category("miscellaneous");
    let shelter = bench.closet_category("Shelter");
    let tarp = bench.item("Tarp", 217, shelter);
    bench.store.remove_closet_category(shelter).unwrap();
    let library = bench.library();
    assert_eq!(library.closet_categories.len(), 1);
    assert_eq!(library.item(tarp).unwrap().closet_category, miscellaneous);
}

#[test]
fn miscellaneous_keeps_its_items_and_an_unknown_id_fails() {
    let bench = Bench::new();
    let miscellaneous = bench.closet_category("Miscellaneous");
    bench.item("Cord", 12, miscellaneous);
    bench
        .store
        .remove_closet_category(miscellaneous)
        .unwrap_err();
    bench
        .store
        .remove_closet_category(ClosetCategoryId(99))
        .unwrap_err();
    assert_eq!(bench.library().items.len(), 1);
}

#[test]
fn merge_moves_every_item_and_removes_the_category() {
    let bench = Bench::new();
    let shelter = bench.closet_category("Shelter");
    let sleep = bench.closet_category("Sleep");
    let kitchen = bench.closet_category("Kitchen");
    let tarp = bench.item("Tarp", 217, shelter);
    let pegs = bench.item("Pegs", 40, shelter);
    let pot = bench.item("Pot", 95, kitchen);
    bench.store.merge_closet_category(shelter, sleep).unwrap();
    let library = bench.library();
    assert_eq!(names(&library.closet_categories), ["Sleep", "Kitchen"]);
    assert_eq!(positions(&library.closet_categories), dense(2));
    assert_eq!(library.item(tarp).unwrap().closet_category, sleep);
    assert_eq!(library.item(pegs).unwrap().closet_category, sleep);
    assert_eq!(library.item(pot).unwrap().closet_category, kitchen);
}

#[test]
fn merge_refuses_itself_and_unknown_ids() {
    let bench = Bench::new();
    let shelter = bench.closet_category("Shelter");
    bench
        .store
        .merge_closet_category(shelter, shelter)
        .unwrap_err();
    bench
        .store
        .merge_closet_category(shelter, ClosetCategoryId(99))
        .unwrap_err();
    bench
        .store
        .merge_closet_category(ClosetCategoryId(99), shelter)
        .unwrap_err();
    assert_eq!(bench.library().closet_categories.len(), 1);
}

#[test]
fn reorder_moves_a_closet_category_and_its_items_follow_in_the_load() {
    let bench = Bench::new();
    let shelter = bench.closet_category("Shelter");
    let kitchen = bench.closet_category("Kitchen");
    let clothing = bench.closet_category("Clothing");
    let tarp = bench.item("Tarp", 217, shelter);
    let pot = bench.item("Pot", 95, kitchen);
    bench.store.reorder_closet_category(clothing, 0).unwrap();
    bench.store.reorder_closet_category(shelter, 99).unwrap();
    let library = bench.library();
    assert_eq!(
        names(&library.closet_categories),
        ["Clothing", "Kitchen", "Shelter"]
    );
    assert_eq!(positions(&library.closet_categories), dense(3));
    let items: Vec<_> = library.items.iter().map(|item| item.id).collect();
    assert_eq!(items, [pot, tarp]);
    bench
        .store
        .reorder_closet_category(ClosetCategoryId(99), 0)
        .unwrap_err();
}

#[test]
fn merged_items_go_to_the_end_in_their_order() {
    let bench = Bench::new();
    let shelter = bench.closet_category("Shelter");
    let sleep = bench.closet_category("Sleep");
    let tarp = bench.item("Tarp", 217, shelter);
    let pegs = bench.item("Pegs", 40, shelter);
    let quilt = bench.item("Quilt", 610, sleep);
    bench.store.reorder_item(pegs, 0).unwrap();
    bench.store.merge_closet_category(shelter, sleep).unwrap();
    assert_eq!(bench.item_order(sleep), [quilt, pegs, tarp]);
    let kitchen = bench.closet_category("Kitchen");
    let pot = bench.item("Pot", 95, kitchen);
    bench.store.remove_closet_category(kitchen).unwrap();
    let misc = bench.library().item(pot).unwrap().closet_category;
    assert_eq!(bench.item_order(misc), [pot]);
}
