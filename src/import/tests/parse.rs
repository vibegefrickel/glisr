//! The parse of the CSV text: the units, the columns, the flags and the list name.

use std::path::Path;

use super::fixture;
use crate::import::csv::{list_name, parse};

const HEADER: &str = "Item Name,Category,desc,qty,weight,unit,url,price,worn,consumable\n";

/// Parses one row with the given qty, weight and unit and gives back its grams.
fn grams(weight: &str, unit: &str) -> u32 {
    let text = format!("{HEADER}Tarp,Shelter,,1,{weight},{unit},,0,,\n");
    parse(&text).unwrap()[0].weight.value()
}

#[test]
fn every_unit_converts_to_rounded_grams() {
    assert_eq!(grams("310", "gram"), 310);
    assert_eq!(grams("0.5", "lb"), 227);
    assert_eq!(grams("0.5", "oz"), 14);
    assert_eq!(grams("2", "oz"), 57);
    assert_eq!(grams("1.2", "kg"), 1200);
    assert_eq!(grams("1.2", "KG"), 1200);
    // lighterpack writes the full names.
    assert_eq!(grams("0.5", "pound"), 227);
    assert_eq!(grams("2", "ounce"), 57);
    assert_eq!(grams("1.2", "kilogram"), 1200);
    assert_eq!(grams("310", "g"), 310);
}

#[test]
fn an_empty_weight_is_zero_and_an_empty_unit_is_grams() {
    assert_eq!(grams("", "gram"), 0);
    assert_eq!(grams("12", ""), 12);
}

#[test]
fn a_bad_weight_or_unit_is_an_error() {
    for (weight, unit) in [
        ("heavy", "gram"),
        ("5", "stone"),
        ("-5", "gram"),
        ("1e12", "kg"),
    ] {
        let text = format!("{HEADER}Tarp,Shelter,,1,{weight},{unit},,0,,\n");
        parse(&text).unwrap_err();
    }
}

#[test]
fn the_fixture_has_twelve_rows() {
    let rows = parse(&fixture()).unwrap();
    assert_eq!(rows.len(), 12);
    assert_eq!(rows[0].description, "Waterproof, breathable");
    assert_eq!(rows[4].qty, 0);
    assert_eq!(rows[8].qty, 2);
    assert!(rows[8].consumable && !rows[8].worn);
    assert!(rows[5].worn && !rows[5].consumable);
}

#[test]
fn a_bom_and_the_case_of_the_header_are_ignored() {
    let text = "\u{feff}item name,CATEGORY,Weight\nTarp,Shelter,217\n";
    let rows = parse(text).unwrap();
    assert_eq!(rows[0].name, "Tarp");
    assert_eq!(rows[0].qty, 1);
    assert_eq!(rows[0].weight.value(), 217);
}

#[test]
fn a_missing_required_column_is_an_error() {
    for text in [
        "Category,weight\nShelter,5\n",
        "Item Name,weight\nTarp,5\n",
        "Item Name,Category\nTarp,Shelter\n",
    ] {
        let error = parse(text).unwrap_err().to_string();
        assert!(error.contains("column"), "{error}");
    }
}

#[test]
fn an_empty_qty_is_one_and_qty_zero_stays_zero() {
    let text = format!("{HEADER}Tarp,Shelter,,,217,gram,,0,,\nPad,Sleep,,0,350,gram,,0,,\n");
    let rows = parse(&text).unwrap();
    assert_eq!((rows[0].qty, rows[1].qty), (1, 0));
}

#[test]
fn a_flag_column_takes_its_word_in_any_case_and_refuses_other_text() {
    let text = format!("{HEADER}Hat,Worn,,1,85,gram,,0,worn,CONSUMABLE\n");
    let rows = parse(&text).unwrap();
    assert!(rows[0].worn && rows[0].consumable);
    let error = parse(&format!("{HEADER}Tarp,Shelter,,1,217,gram,,0,FALSE,\n")).unwrap_err();
    assert!(format!("{error:#}").contains("line 2"), "{error:#}");
    parse(&format!("{HEADER}Tarp,Shelter,,1,217,gram,,0,,0\n")).unwrap_err();
}

#[test]
fn a_bad_qty_or_a_broken_record_names_the_line() {
    let error = parse(&format!("{HEADER}Tarp,Shelter,,two,217,gram,,0,,\n")).unwrap_err();
    assert!(format!("{error:#}").contains("line 2"), "{error:#}");
    parse(&format!("{HEADER}Tarp,Shelter,,1,217,gram\nA,B\n")).unwrap_err();
    parse("").unwrap_err();
    // The description of the first row takes two lines, so the bad row is on line 4.
    let text = format!(
        "{HEADER}Tarp,Shelter,\"two\nlines\",1,217,gram,,0,,\nPad,Sleep,,two,350,gram,,0,,\n"
    );
    let error = parse(&text).unwrap_err();
    assert!(format!("{error:#}").contains("line 4"), "{error:#}");
    // Excel ends each line with CRLF.
    let error = parse(&text.replace('\n', "\r\n")).unwrap_err();
    assert!(format!("{error:#}").contains("line 4"), "{error:#}");
    let error = parse(&format!("{HEADER}Tarp,Shelter,,two,217,gram,,0,,\n").replace('\n', "\r\n"))
        .unwrap_err();
    assert!(format!("{error:#}").contains("line 2"), "{error:#}");
}

#[test]
fn the_list_name_comes_from_the_option_or_the_file_stem() {
    let name = |file: &str, option: Option<&str>| list_name(Path::new(file), option).unwrap();
    assert_eq!(name("Kelten__April_2026.csv", None), "Kelten April 2026");
    assert_eq!(name("__-10__C__Winter_.csv", None), "-10 C Winter");
    assert_eq!(name("a/b/Trip.csv", Some("  Weekend ")), "Weekend");
    list_name(Path::new("___.csv"), None).unwrap_err();
    list_name(Path::new("x.csv"), Some("  ")).unwrap_err();
}

#[test]
fn a_path_without_a_file_name_gives_no_list_name() {
    let error = list_name(Path::new("/"), None).unwrap_err();
    assert!(
        error.to_string().contains("has no usable file name"),
        "{error}"
    );
}
