//! The export, `glisr list` and the round trip.

use super::{Bench, fixture};
use crate::import::{csv, export, list};
use crate::model::ImportRow;

const EXPECTED: &str = "\
Item Name,Category,desc,qty,weight,unit,url,price,worn,consumable
Bivy Bag,Shelter,\"Waterproof, breathable\",1,310,gram,,0,,
Tarp,Shelter,Silnylon 2.4 x 3 m,1,227,gram,,0,,
Stakes,Shelter,Titanium,6,14,gram,,0,,
Sleeping Bag,Sleep,Down 600 fill,1,1200,gram,,0,,
Foam Pad,Sleep,,0,350,gram,,0,,
Bandana,Worn Items,Cotton,1,28,gram,,0,Worn,
Rain Jacket,Worn Items,,1,181,gram,,0,Worn,
Sun Hat,Worn Items,,1,85,gram,,0,Worn,
Bandana,Small stuff,Cotton,1,28,gram,,0,,
Headlamp,Small stuff,,1,57,gram,,0,,
Gas Canister,Kitchen,230 g canister,2,230,gram,,0,,Consumable
Stove,Kitchen,Alcohol burner,1,35,gram,,0,,
";

fn exported(bench: &Bench, query: Option<&str>) -> String {
    let mut out = Vec::new();
    export(&bench.store, query, None, None, &mut out).unwrap();
    String::from_utf8(out).unwrap()
}

#[test]
fn the_export_of_the_import_is_the_input_in_grams() {
    let bench = Bench::new();
    bench.import_fixture();
    assert_eq!(exported(&bench, Some("EXAMPLE")), EXPECTED);
    let id = bench.library().lists[0].id.0.to_string();
    assert_eq!(exported(&bench, Some(&id)), EXPECTED);
}

#[test]
fn the_import_packs_no_row_and_the_export_writes_no_packed() {
    let bench = Bench::new();
    bench.import_fixture();
    let rows: Vec<_> = bench.library().lists[0]
        .categories
        .iter()
        .flat_map(|category| category.rows.clone())
        .collect();
    assert!(rows.iter().all(|row| !row.flags.packed));
    for row in &rows {
        let flags = crate::model::Flags {
            packed: true,
            ..row.flags
        };
        bench.store.set_flags(row.id, flags).unwrap();
    }
    assert_eq!(exported(&bench, Some("EXAMPLE")), EXPECTED);
}

#[test]
fn a_partner_row_exports_with_qty_0_so_the_totals_stay() {
    let bench = Bench::new();
    bench.import_fixture();
    let row = bench.library().lists[0].categories[0].rows[0].clone();
    let flags = crate::model::Flags {
        partner: true,
        ..row.flags
    };
    bench.store.set_flags(row.id, flags).unwrap();
    let expected = EXPECTED.replacen(
        "Bivy Bag,Shelter,\"Waterproof, breathable\",1,",
        "Bivy Bag,Shelter,\"Waterproof, breathable\",0,",
        1,
    );
    assert_ne!(expected, EXPECTED);
    assert_eq!(exported(&bench, Some("EXAMPLE")), expected);
}

/// Gives the fields that the round trip keeps, sorted, because the export orders the rows by
/// category.
fn keys(rows: &[ImportRow]) -> Vec<(String, String, u32, u32, bool, bool)> {
    let mut keys: Vec<_> = rows
        .iter()
        .map(|row| {
            (
                row.name.clone(),
                row.category.to_lowercase(),
                row.qty,
                row.weight.value(),
                row.worn,
                row.consumable,
            )
        })
        .collect();
    keys.sort();
    keys
}

#[test]
fn the_export_parses_back_to_the_input_except_for_the_merged_description() {
    let bench = Bench::new();
    bench.import_fixture();
    let before = csv::parse(&fixture()).unwrap();
    let after = csv::parse(&exported(&bench, Some("example"))).unwrap();
    assert_eq!(keys(&before), keys(&after));
    let spare = |rows: &[ImportRow]| {
        rows.iter()
            .find(|row| row.name == "Bandana" && row.category == "Small stuff")
            .map(|row| row.description.clone())
    };
    assert_eq!(spare(&before).as_deref(), Some("Spare"));
    assert_eq!(spare(&after).as_deref(), Some("Cotton"));
}

#[test]
fn the_out_option_writes_a_file() {
    let bench = Bench::new();
    bench.import_fixture();
    let path = bench.directory.path().join("backup.csv");
    let mut out = Vec::new();
    export(&bench.store, Some("example"), Some(&path), None, &mut out).unwrap();
    assert!(out.is_empty());
    assert_eq!(std::fs::read_to_string(path).unwrap(), EXPECTED);
}

#[test]
fn all_writes_one_file_per_list_and_writes_over_a_file() {
    let bench = Bench::new();
    bench.import_fixture();
    bench.store.add_list("Day/Trip\n2").unwrap();
    let directory = bench.directory.path().join("backup");
    std::fs::create_dir_all(&directory).unwrap();
    std::fs::write(directory.join("example.csv"), "old").unwrap();
    let mut out = Vec::new();
    export(&bench.store, None, None, Some(&directory), &mut out).unwrap();
    let report = String::from_utf8(out).unwrap();
    assert_eq!(report.lines().count(), 2);
    assert_eq!(
        std::fs::read_to_string(directory.join("example.csv")).unwrap(),
        EXPECTED
    );
    let empty = std::fs::read_to_string(directory.join("Day_Trip_2.csv")).unwrap();
    assert_eq!(empty.lines().count(), 1);
}

#[test]
fn lists_with_one_file_name_all_get_a_file() {
    let bench = Bench::new();
    let names = ["Weekend", "weekend", "Day/Trip", "Day_Trip", "Weekend"];
    for name in names {
        bench.store.add_list(name).unwrap();
    }
    let directory = bench.directory.path().join("backup");
    let mut out = Vec::new();
    export(&bench.store, None, None, Some(&directory), &mut out).unwrap();
    let report = String::from_utf8(out).unwrap();
    assert_eq!(report.lines().count(), names.len());
    let files = std::fs::read_dir(&directory).unwrap().count();
    assert_eq!(files, names.len());
}

#[test]
fn a_file_name_with_the_id_that_is_taken_too_gets_a_counter() {
    let bench = Bench::new();
    // The ids are 1, 2 and 3: the third list asks for `kit (3).csv`, the file of the first.
    for name in ["Kit (3)", "Kit", "kit"] {
        bench.store.add_list(name).unwrap();
    }
    let directory = bench.directory.path().join("backup");
    let mut out = Vec::new();
    export(&bench.store, None, None, Some(&directory), &mut out).unwrap();
    assert_eq!(std::fs::read_dir(&directory).unwrap().count(), 3);
    assert!(directory.join("kit (3-2).csv").exists());
}

#[test]
fn a_missing_list_or_no_list_is_an_error() {
    let bench = Bench::new();
    bench.import_fixture();
    let mut out = Vec::new();
    export(&bench.store, Some("nothing"), None, None, &mut out).unwrap_err();
    export(&bench.store, None, None, None, &mut out).unwrap_err();
}

#[test]
fn two_lists_with_one_name_are_an_error_that_names_both_ids() {
    let bench = Bench::new();
    let first = bench.store.add_list("Weekend").unwrap();
    let second = bench.store.add_list("weekend").unwrap();
    let error = export::find_list(&bench.library(), "WEEKEND")
        .unwrap_err()
        .to_string();
    assert!(error.contains(&first.0.to_string()), "{error}");
    assert!(error.contains(&second.0.to_string()), "{error}");
    let by_id = bench.library();
    let found = export::find_list(&by_id, &second.0.to_string()).unwrap();
    assert_eq!(found.id, second);
}

#[test]
fn a_row_with_a_missing_item_is_an_error() {
    let bench = Bench::new();
    bench.import_fixture();
    let mut library = bench.library();
    library.items.clear();
    export::csv_text(&library.lists[0], &library).unwrap_err();
}

#[test]
fn the_list_command_shows_the_starred_lists_first() {
    let bench = Bench::new();
    bench.import_fixture();
    let second = bench.store.add_list("Weekend").unwrap();
    bench.store.add_list("Empty").unwrap();
    bench.store.star_list(second, true).unwrap();
    let mut out = Vec::new();
    list(&bench.store, &mut out).unwrap();
    let text = String::from_utf8(out).unwrap();
    assert_eq!(
        text,
        "* Weekend  0 rows  0 g total  0 g base\n\
         \x20 example  12 rows  2695 g total  1941 g base\n\
         \x20 Empty  0 rows  0 g total  0 g base\n"
    );
}

#[test]
fn a_directory_that_cannot_be_made_or_a_file_that_cannot_be_written_is_an_error() {
    let bench = Bench::new();
    bench.import_fixture();
    let blocker = bench.directory.path().join("blocker");
    std::fs::write(&blocker, "file").unwrap();
    let error = export(
        &bench.store,
        None,
        None,
        Some(&blocker.join("backup")),
        &mut Vec::new(),
    )
    .unwrap_err();
    assert!(error.to_string().starts_with("cannot create "), "{error}");
    let error = export(
        &bench.store,
        Some("example"),
        Some(&blocker.join("backup.csv")),
        None,
        &mut Vec::new(),
    )
    .unwrap_err();
    assert!(error.to_string().starts_with("cannot write "), "{error}");
}
