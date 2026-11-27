//! A file with damaged values or a missing table gives an error and no panic.

use rusqlite::Connection;

use super::Bench;
use crate::store::Store;

/// Runs `sql` on the file of the bench, with the CHECK constraints off.
fn damage(bench: &Bench, sql: &str) {
    Connection::open(&bench.path)
        .unwrap()
        .execute_batch(&format!("PRAGMA ignore_check_constraints = ON; {sql}"))
        .unwrap();
}

#[test]
fn a_directory_that_cannot_be_created_is_an_error_of_the_open() {
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("file");
    std::fs::write(&file, "no directory").unwrap();
    let error = Store::open(file.join("below/glisr.sqlite3")).unwrap_err();
    assert!(format!("{error:#}").contains("cannot create"), "{error:#}");
}

#[test]
fn a_closet_category_with_a_damaged_name_stops_the_load() {
    let bench = Bench::new();
    bench.closet_category("Shelter");
    damage(&bench, "UPDATE closet_categories SET name = x'ff';");
    bench.store.load().unwrap_err();
}

#[test]
fn an_item_with_a_damaged_weight_stops_the_load() {
    let bench = Bench::new();
    let category = bench.closet_category("Shelter");
    bench.item("Tent", 900, category);
    damage(&bench, "UPDATE items SET weight_g = 'heavy';");
    bench.store.load().unwrap_err();
}

#[test]
fn a_place_with_a_damaged_latitude_stops_the_read() {
    let bench = Bench::new();
    bench
        .store
        .add_place(&crate::model::Place {
            latitude: 50.0,
            longitude: 10.0,
            name: Some("Ashford".to_owned()),
            country: None,
            starred: false,
        })
        .unwrap();
    damage(&bench, "UPDATE places SET latitude = 'north';");
    bench.store.places().unwrap_err();
}

#[test]
fn a_missing_items_table_stops_the_removal_of_a_closet_category() {
    let bench = Bench::new();
    let category = bench.closet_category("Shelter");
    damage(&bench, "DROP TABLE rows; DROP TABLE items;");
    bench.store.remove_closet_category(category).unwrap_err();
}
