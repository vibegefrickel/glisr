//! The packing: the mark `packed` of a row, the template of a list, and the copy of the Packing
//! list box.

use rusqlite::Connection;

use super::Bench;
use crate::model::{Activity, Flags, ListKind};
use crate::store::Store;
use crate::store::lists::is_template_name;

#[test]
fn the_copy_has_every_category_and_row_and_links_to_the_adventure() {
    let bench = Bench::new();
    let (template, shelter, rows) = bench.filled_category("Winter Overnighter", 2);
    let kitchen = bench.store.add_category(template, "Kitchen").unwrap();
    let stove = bench.item("Stove", 80, bench.closet_category("Kitchen"));
    let stove_row = bench.row(kitchen, stove);
    let flags = Flags {
        worn: true,
        review: true,
        packed: true,
        ..Flags::default()
    };
    bench.store.set_flags(rows[1], flags).unwrap();
    bench.store.set_qty(stove_row, 3).unwrap();
    bench.store.star_list(template, true).unwrap();
    bench.store.set_template(template, true).unwrap();
    bench
        .store
        .set_list_kind(template, ListKind::Winter)
        .unwrap();
    bench.store.describe_list(template, "below -10 °C").unwrap();
    bench
        .store
        .add_link(template, "", "https://example.org")
        .unwrap();
    let adventure = bench.store.add_adventure("Elbe Valley").unwrap();
    bench.store.set_activity(adventure, Activity::Bike).unwrap();
    let copy = bench
        .store
        .copy_list_to_adventure(template, "Elbe Valley, 1.12.2026", adventure)
        .unwrap();
    let library = bench.library();
    let original = library.list(template).unwrap();
    let copied = library.list(copy).unwrap();
    assert_eq!(copied.name, "Elbe Valley, 1.12.2026");
    assert_eq!(copied.description, "below -10 °C");
    assert_eq!(copied.kind, ListKind::Bike);
    assert_eq!(original.kind, ListKind::Winter);
    assert!(!copied.starred && !copied.template);
    assert!(copied.links.is_empty(), "the links stay with the template");
    let names = |list: &crate::model::List| -> Vec<String> {
        list.categories
            .iter()
            .map(|category| category.name.clone())
            .collect()
    };
    assert_eq!(names(copied), names(original));
    for (from, into) in original.categories.iter().zip(&copied.categories) {
        assert_ne!(from.id, into.id);
        let shape = |category: &crate::model::Category| -> Vec<_> {
            category
                .rows
                .iter()
                .map(|row| {
                    let flags = Flags {
                        packed: false,
                        ..row.flags
                    };
                    (row.item, row.position, row.qty, flags)
                })
                .collect()
        };
        assert_eq!(shape(into), shape(from));
        assert!(into.rows.iter().all(|row| !row.flags.packed));
    }
    assert!(
        original.categories[0].rows[1].flags.packed,
        "the template keeps its marks"
    );
    assert_eq!(original.categories[0].id, shelter);
    let adventures = bench.store.adventures().unwrap();
    assert_eq!(adventures[0].list_id, Some(copy));
    // A copy without a date in its name is no template either.
    let undated = bench
        .store
        .copy_list_to_adventure(template, "Elbe Valley", adventure)
        .unwrap();
    assert!(!bench.library().list(undated).unwrap().template);
}

#[test]
fn a_failed_copy_leaves_no_list() {
    let bench = Bench::new();
    let (template, _category, _rows) = bench.filled_category("Winter Overnighter", 2);
    let missing = crate::model::AdventureId(99);
    let error = bench
        .store
        .copy_list_to_adventure(template, "Copy", missing)
        .unwrap_err();
    assert!(error.to_string().contains("does not exist"), "{error}");
    let adventure = bench.store.add_adventure("Elbe Valley").unwrap();
    let error = bench
        .store
        .copy_list_to_adventure(crate::model::ListId(99), "Copy", adventure)
        .unwrap_err();
    assert!(error.to_string().contains("list 99"), "{error}");
    // An activity that this release does not know gives no kind for the copy.
    let connection = Connection::open(&bench.path).unwrap();
    connection
        .execute_batch("PRAGMA ignore_check_constraints = ON;")
        .unwrap();
    connection
        .execute(
            "UPDATE adventures SET activity = 'ski' WHERE id = ?1",
            [adventure.0],
        )
        .unwrap();
    let error = bench
        .store
        .copy_list_to_adventure(template, "Copy", adventure)
        .unwrap_err();
    assert_eq!(
        error.to_string(),
        format!("the adventure {} has the activity ski", adventure.0)
    );
    assert_eq!(bench.library().lists.len(), 1);
    assert_eq!(bench.count("categories"), 1);
    assert_eq!(bench.count("rows"), 2);
}

#[test]
fn unpack_clears_the_mark_on_each_row_of_one_list_only() {
    let bench = Bench::new();
    let (list, _category, rows) = bench.filled_category("Weekend 2026", 3);
    let (other, _category, other_rows) = bench.filled_category("Alps 2025", 1);
    let packed = Flags {
        packed: true,
        luxury: true,
        ..Flags::default()
    };
    for row in rows.iter().chain(&other_rows) {
        bench.store.set_flags(*row, packed).unwrap();
    }
    bench.store.unpack_list(list).unwrap();
    let library = bench.library();
    let unpacked = Flags {
        packed: false,
        ..packed
    };
    let flags = |id| -> Vec<Flags> {
        library.list(id).unwrap().categories[0]
            .rows
            .iter()
            .map(|row| row.flags)
            .collect()
    };
    assert_eq!(flags(list), [unpacked; 3]);
    assert_eq!(flags(other), [packed]);
    assert!(bench.store.unpack_list(crate::model::ListId(99)).is_err());
}

#[test]
fn set_template_marks_a_list_and_takes_the_mark_again() {
    let bench = Bench::new();
    let list = bench.store.add_list("Kelten, April 2026").unwrap();
    assert!(
        !bench.library().lists[0].template,
        "a dated list is a trip list"
    );
    bench.store.set_template(list, true).unwrap();
    assert!(bench.library().lists[0].template);
    bench.store.set_template(list, false).unwrap();
    assert!(!bench.library().lists[0].template);
    assert!(
        bench
            .store
            .set_template(crate::model::ListId(99), true)
            .is_err()
    );
}

#[test]
fn a_new_list_without_a_year_in_its_name_is_a_template() {
    let bench = Bench::new();
    let template = bench
        .store
        .add_list("> -10 °C, Winter Overnighter")
        .unwrap();
    let trip = bench.store.add_list("Alps 1999").unwrap();
    let library = bench.library();
    assert!(library.list(template).unwrap().template);
    assert!(!library.list(trip).unwrap().template);
}

#[test]
fn the_template_rule_looks_for_a_year_from_1900_to_2099() {
    for name in [
        "Winter Overnighter",
        "Kelten 1899",
        "Tour 2100",
        "Hut 19",
        "",
        "Ridge 2O26",
    ] {
        assert!(is_template_name(name), "{name}");
    }
    for name in ["Kelten, April 2026", "1999 Alps", "Elbe 20261201", "x1900y"] {
        assert!(!is_template_name(name), "{name}");
    }
}

#[test]
fn a_version_12_file_packs_no_row_and_guesses_the_templates() {
    let bench = Bench::new();
    let (trip, _category, rows) = bench.filled_category("Kelten, April 2026", 2);
    let old = bench.store.add_list("Alps 1999").unwrap();
    let template = bench
        .store
        .add_list("> -10 °C, Winter Overnighter")
        .unwrap();
    let flags = Flags {
        worn: true,
        ..Flags::default()
    };
    bench.store.set_flags(rows[0], flags).unwrap();
    Connection::open(&bench.path)
        .unwrap()
        .execute_batch(&format!(
            "{} ALTER TABLE rows DROP COLUMN packed; ALTER TABLE lists DROP COLUMN template;
             PRAGMA user_version=12;",
            super::UNDO_V14
        ))
        .unwrap();
    Store::open(&bench.path).unwrap();
    let library = bench.library();
    let stored = &library.list(trip).unwrap().categories[0].rows;
    assert_eq!(stored[0].flags, flags);
    assert!(stored.iter().all(|row| !row.flags.packed));
    assert!(!library.list(trip).unwrap().template);
    assert!(!library.list(old).unwrap().template);
    assert!(library.list(template).unwrap().template);
}
