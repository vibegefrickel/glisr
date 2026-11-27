//! The import of the fixture into a store.

use super::{Bench, fixture_path};
use crate::model::Totals;
use crate::model::{ClosetPlace, Grams, ItemDraft, Library, List};

/// Gives the names of the categories of a list.
fn category_names(list: &List) -> Vec<&str> {
    list.categories
        .iter()
        .map(|category| category.name.as_str())
        .collect()
}

fn totals(library: &Library) -> Totals {
    Totals::of_list(&library.lists[0], library)
}

#[test]
fn the_fixture_gives_the_hand_computed_totals() {
    let bench = Bench::new();
    let report = bench.import_fixture();
    assert_eq!(
        report,
        "imported \"example\": 12 rows in 5 categories, 11 new items, 1 linked\n"
    );
    let library = bench.library();
    let totals = totals(&library);
    assert_eq!(totals.total, Grams::new(2695));
    assert_eq!(totals.worn, Grams::new(294));
    assert_eq!(totals.consumable, Grams::new(460));
    assert_eq!(totals.base, Grams::new(1941));
    assert_eq!(totals.pack, Grams::new(2401));
    assert_eq!(totals.rows, 12);
}

#[test]
fn the_categories_keep_the_order_of_the_first_row_and_ignore_the_case() {
    let bench = Bench::new();
    bench.import_fixture();
    let library = bench.library();
    assert_eq!(
        category_names(&library.lists[0]),
        ["Shelter", "Sleep", "Worn Items", "Small stuff", "Kitchen"]
    );
    let names: Vec<_> = library
        .closet_categories
        .iter()
        .map(|c| c.name.as_str())
        .collect();
    assert_eq!(
        names,
        ["Unsorted"],
        "a list category never becomes a closet category"
    );
    let worn = &library.lists[0].categories[2];
    assert_eq!(worn.rows.len(), 3);
    assert_eq!(
        worn.rows.iter().map(|row| row.position).collect::<Vec<_>>(),
        [0, 1, 2]
    );
}

#[test]
fn the_duplicate_name_is_one_item_with_two_rows() {
    let bench = Bench::new();
    bench.import_fixture();
    let library = bench.library();
    let bandanas: Vec<_> = library
        .items
        .iter()
        .filter(|item| item.name == "Bandana")
        .collect();
    assert_eq!(bandanas.len(), 1);
    assert_eq!(bandanas[0].description, "Cotton");
    assert_eq!(library.items.len(), 11);
    let uses = library.lists[0]
        .categories
        .iter()
        .flat_map(|category| &category.rows)
        .filter(|row| row.item == bandanas[0].id)
        .count();
    assert_eq!(uses, 2);
}

#[test]
fn a_second_import_links_the_known_items() {
    let bench = Bench::new();
    bench.import_fixture();
    let report = bench.import_file(&fixture_path(), Some("Again"));
    assert_eq!(
        report,
        "imported \"Again\": 12 rows in 5 categories, 0 new items, 12 linked\n"
    );
    let library = bench.library();
    assert_eq!(library.items.len(), 11);
    assert_eq!(library.lists.len(), 2);
    assert_eq!(library.lists[1].name, "Again");
}

#[test]
fn a_known_item_keeps_its_description_and_a_new_weight_makes_a_new_item() {
    let bench = Bench::new();
    let closet = bench.store.add_closet_category("Gear").unwrap();
    let draft = ItemDraft {
        name: "Tarp".to_owned(),
        description: "My own text".to_owned(),
        weight: Grams::new(217),
        closet_category: ClosetPlace::Existing(closet),
    };
    bench.store.add_item_from(&draft, None).unwrap();
    let file = bench.write(
        "trip.csv",
        "Item Name,Category,desc,qty,weight\n Tarp ,Gear,Other text,1,217\nTarp,Gear,Heavy,1,300\n",
    );
    let report = bench.import_file(&file, None);
    assert!(report.ends_with("1 new items, 1 linked\n"), "{report}");
    let library = bench.library();
    assert_eq!(library.items.len(), 2);
    assert_eq!(library.items[0].description, "My own text");
    assert_eq!(library.items[1].description, "Heavy");
    let names: Vec<_> = library
        .closet_categories
        .iter()
        .map(|c| c.name.as_str())
        .collect();
    assert_eq!(names, ["Gear", "Unsorted"]);
    assert_eq!(library.items[0].closet_category, closet);
}

#[test]
fn an_error_leaves_the_database_as_it_was() {
    let bench = Bench::new();
    let file = bench.write(
        "broken.csv",
        "Item Name,Category,qty,weight\nTarp,Shelter,1,217\nPad,Sleep,1,heavy\n",
    );
    let mut out = Vec::new();
    crate::import::import(&bench.store, &file, None, &mut out).unwrap_err();
    assert!(bench.library().lists.is_empty());
    let missing = bench.directory.path().join("missing.csv");
    crate::import::import(&bench.store, &missing, None, &mut out).unwrap_err();
}

#[test]
fn a_new_item_goes_into_the_unsorted_category_that_exists_in_any_case() {
    let bench = Bench::new();
    bench.store.add_closet_category("Gear").unwrap();
    let unsorted = bench.store.add_closet_category("unsorted").unwrap();
    let file = bench.write(
        "trip.csv",
        "Item Name,Category,desc,qty,weight\nTarp,Gear,,1,217\nStakes,Gear,,1,66\n",
    );
    bench.import_file(&file, None);
    let library = bench.library();
    assert_eq!(
        library.closet_categories.len(),
        2,
        "no second unsorted category"
    );
    assert!(
        library
            .items
            .iter()
            .all(|item| item.closet_category == unsorted)
    );
}

#[test]
fn a_closed_output_is_an_error_of_the_import() {
    let bench = Bench::new();
    let error = crate::import::import(
        &bench.store,
        &fixture_path(),
        None,
        &mut crate::test_support::FailingWriter("imported"),
    )
    .unwrap_err();
    assert!(
        error.to_string().contains("the output is closed"),
        "{error}"
    );
}
