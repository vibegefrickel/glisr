//! The edits of the lists and of their categories.

use super::{Bench, dense};
use crate::model::{CategoryId, Library, List, ListId, ListKind};

fn list_names(library: &Library) -> Vec<&str> {
    library
        .lists
        .iter()
        .map(|list| list.name.as_str())
        .collect()
}

fn list_positions(library: &Library) -> Vec<u32> {
    library.lists.iter().map(|list| list.position).collect()
}

fn category_names(list: &List) -> Vec<&str> {
    list.categories
        .iter()
        .map(|category| category.name.as_str())
        .collect()
}

fn category_positions(list: &List) -> Vec<u32> {
    list.categories
        .iter()
        .map(|category| category.position)
        .collect()
}

#[test]
fn add_creates_an_empty_list_at_the_end() {
    let bench = Bench::new();
    let first = bench.store.add_list("Weekend").unwrap();
    let second = bench.store.add_list("Trip").unwrap();
    let library = bench.library();
    assert_eq!(list_names(&library), ["Weekend", "Trip"]);
    assert_eq!(list_positions(&library), dense(2));
    let weekend = library.list(first).unwrap();
    assert_eq!(weekend.description, "");
    assert!(!weekend.starred);
    assert_eq!(weekend.kind, ListKind::Gear);
    assert!(weekend.categories.is_empty());
    assert_eq!(library.list(second).unwrap().name, "Trip");
}

#[test]
fn rename_describe_and_star_change_one_field_each() {
    let bench = Bench::new();
    let id = bench.store.add_list("Weekend").unwrap();
    bench.store.rename_list(id, "Weekend away").unwrap();
    bench
        .store
        .describe_list(id, "Two nights, rain likely")
        .unwrap();
    bench.store.star_list(id, true).unwrap();
    let library = bench.library();
    let list = library.list(id).unwrap();
    assert_eq!(list.name, "Weekend away");
    assert_eq!(list.description, "Two nights, rain likely");
    assert!(list.starred);
    bench.store.star_list(id, false).unwrap();
    assert!(!bench.library().list(id).unwrap().starred);
}

#[test]
fn set_kind_stores_every_kind_and_keeps_the_other_lists() {
    let bench = Bench::new();
    let id = bench.store.add_list("Weekend").unwrap();
    let other = bench.store.add_list("Trip").unwrap();
    for kind in ListKind::ALL {
        bench.store.set_list_kind(id, kind).unwrap();
        assert_eq!(bench.library().list(id).unwrap().kind, kind);
    }
    assert_eq!(bench.library().list(other).unwrap().kind, ListKind::Gear);
}

#[test]
fn the_list_edits_refuse_an_unknown_list() {
    let bench = Bench::new();
    let ghost = ListId(99);
    bench.store.rename_list(ghost, "x").unwrap_err();
    bench.store.describe_list(ghost, "x").unwrap_err();
    bench.store.star_list(ghost, true).unwrap_err();
    bench
        .store
        .set_list_kind(ghost, ListKind::Bike)
        .unwrap_err();
    bench.store.remove_list(ghost).unwrap_err();
    bench.store.reorder_list(ghost, 0).unwrap_err();
    bench.store.add_category(ghost, "Shelter").unwrap_err();
}

#[test]
fn reorder_moves_a_list_and_renumbers_the_others() {
    let bench = Bench::new();
    let ids: Vec<ListId> = ["A", "B", "C", "D"]
        .iter()
        .map(|name| bench.store.add_list(name).unwrap())
        .collect();
    bench.store.reorder_list(ids[3], 1).unwrap();
    let library = bench.library();
    assert_eq!(list_names(&library), ["A", "D", "B", "C"]);
    assert_eq!(list_positions(&library), dense(4));
    bench.store.reorder_list(ids[0], 3).unwrap();
    assert_eq!(list_names(&bench.library()), ["D", "B", "C", "A"]);
    bench.store.reorder_list(ids[1], 99).unwrap();
    let library = bench.library();
    assert_eq!(list_names(&library), ["D", "C", "A", "B"]);
    assert_eq!(list_positions(&library), dense(4));
}

#[test]
fn remove_cascades_to_the_categories_and_rows_and_closes_the_gap() {
    let bench = Bench::new();
    let (first, _, _) = bench.filled_category("Weekend", 2);
    bench.filled_category("Trip", 3);
    let (third, _, _) = bench.filled_category("Day", 1);
    assert_eq!(bench.count("rows"), 6);
    bench.store.remove_list(first).unwrap();
    let library = bench.library();
    assert_eq!(list_names(&library), ["Trip", "Day"]);
    assert_eq!(list_positions(&library), dense(2));
    assert_eq!(bench.count("categories"), 2);
    assert_eq!(bench.count("rows"), 4);
    // The items stay in the closet.
    assert_eq!(library.items.len(), 6);
    bench.store.remove_list(third).unwrap();
    assert_eq!(bench.count("categories"), 1);
    assert_eq!(bench.count("rows"), 3);
}

#[test]
fn categories_append_and_rename() {
    let bench = Bench::new();
    let list = bench.store.add_list("Weekend").unwrap();
    let other = bench.store.add_list("Trip").unwrap();
    let shelter = bench.store.add_category(list, "Shelter").unwrap();
    bench.store.add_category(list, "Kitchen").unwrap();
    bench.store.add_category(other, "Clothes").unwrap();
    bench.store.rename_category(shelter, "Sleep").unwrap();
    let library = bench.library();
    let weekend = library.list(list).unwrap();
    assert_eq!(category_names(weekend), ["Sleep", "Kitchen"]);
    assert_eq!(category_positions(weekend), dense(2));
    assert_eq!(category_positions(library.list(other).unwrap()), dense(1));
    bench
        .store
        .rename_category(CategoryId(99), "x")
        .unwrap_err();
}

#[test]
fn reorder_category_works_inside_its_list_only() {
    let bench = Bench::new();
    let list = bench.store.add_list("Weekend").unwrap();
    let other = bench.store.add_list("Trip").unwrap();
    let ids: Vec<CategoryId> = ["A", "B", "C"]
        .iter()
        .map(|name| bench.store.add_category(list, name).unwrap())
        .collect();
    bench.store.add_category(other, "X").unwrap();
    bench.store.add_category(other, "Y").unwrap();
    bench.store.reorder_category(ids[2], 0).unwrap();
    let library = bench.library();
    let weekend = library.list(list).unwrap();
    assert_eq!(category_names(weekend), ["C", "A", "B"]);
    assert_eq!(category_positions(weekend), dense(3));
    let trip = library.list(other).unwrap();
    assert_eq!(category_names(trip), ["X", "Y"]);
    assert_eq!(category_positions(trip), dense(2));
    bench.store.reorder_category(CategoryId(99), 0).unwrap_err();
}

#[test]
fn remove_category_takes_its_rows_and_closes_the_gap() {
    let bench = Bench::new();
    let (list, first, _) = bench.filled_category("Weekend", 2);
    let second = bench.store.add_category(list, "Kitchen").unwrap();
    let third = bench.store.add_category(list, "Clothes").unwrap();
    bench.store.remove_category(first).unwrap();
    let library = bench.library();
    let weekend = library.list(list).unwrap();
    assert_eq!(category_names(weekend), ["Kitchen", "Clothes"]);
    assert_eq!(category_positions(weekend), dense(2));
    assert_eq!(weekend.categories[0].id, second);
    assert_eq!(weekend.categories[1].id, third);
    assert_eq!(bench.count("rows"), 0);
    bench.store.remove_category(first).unwrap_err();
}
