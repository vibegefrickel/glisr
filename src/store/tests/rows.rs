//! The edits of the rows.

use super::{Bench, dense, row_ids, row_positions};
use crate::model::{CategoryId, Flags, ItemId, RowId, RowPlace};

#[test]
fn add_makes_a_row_with_quantity_1_and_no_flag_at_the_end() {
    let bench = Bench::new();
    let (list, category, rows) = bench.filled_category("Weekend", 2);
    let item = bench.library().items[0].id;
    let added = bench.row(category, item);
    let library = bench.library();
    let stored = &library.list(list).unwrap().categories[0];
    assert_eq!(row_ids(stored), [rows[0], rows[1], added]);
    assert_eq!(row_positions(stored), dense(3));
    let row = &stored.rows[2];
    assert_eq!((row.item, row.qty, row.flags), (item, 1, Flags::default()));
}

#[test]
fn add_refuses_an_unknown_category_or_item() {
    let bench = Bench::new();
    let (_list, category, _rows) = bench.filled_category("Weekend", 1);
    let item = bench.library().items[0].id;
    bench
        .store
        .add_row_in(&RowPlace::Category(CategoryId(99)), item)
        .unwrap_err();
    bench
        .store
        .add_row_in(&RowPlace::Category(category), ItemId(99))
        .unwrap_err();
    assert_eq!(bench.count("rows"), 1);
}

#[test]
fn the_same_item_can_sit_twice_in_a_category() {
    let bench = Bench::new();
    let (list, category, _rows) = bench.filled_category("Weekend", 1);
    let item = bench.library().items[0].id;
    bench.row(category, item);
    assert_eq!(
        bench.library().list(list).unwrap().categories[0].rows.len(),
        2
    );
}

#[test]
fn set_qty_accepts_zero() {
    let bench = Bench::new();
    let (list, _category, rows) = bench.filled_category("Weekend", 1);
    bench.store.set_qty(rows[0], 3).unwrap();
    assert_eq!(
        bench.library().list(list).unwrap().categories[0].rows[0].qty,
        3
    );
    bench.store.set_qty(rows[0], 0).unwrap();
    assert_eq!(
        bench.library().list(list).unwrap().categories[0].rows[0].qty,
        0
    );
    bench.store.set_qty(RowId(99), 1).unwrap_err();
}

#[test]
fn set_flags_stores_each_flag_and_the_mark_packed() {
    let bench = Bench::new();
    let (list, _category, rows) = bench.filled_category("Weekend", 1);
    let flags = Flags {
        worn: true,
        consumable: false,
        partner: true,
        undecided: false,
        reweigh: true,
        luxury: false,
        review: true,
        packed: false,
    };
    bench.store.set_flags(rows[0], flags).unwrap();
    assert_eq!(
        bench.library().list(list).unwrap().categories[0].rows[0].flags,
        flags
    );
    let other = Flags {
        worn: false,
        consumable: true,
        partner: false,
        undecided: true,
        reweigh: false,
        luxury: true,
        review: false,
        packed: true,
    };
    bench.store.set_flags(rows[0], other).unwrap();
    assert_eq!(
        bench.library().list(list).unwrap().categories[0].rows[0].flags,
        other
    );
    bench.store.set_flags(RowId(99), flags).unwrap_err();
}

#[test]
fn move_row_inside_a_category_keeps_dense_positions() {
    let bench = Bench::new();
    let (list, category, rows) = bench.filled_category("Weekend", 4);
    bench
        .store
        .move_row_to_category(rows[0], category, 2)
        .unwrap();
    let library = bench.library();
    let stored = &library.list(list).unwrap().categories[0];
    assert_eq!(row_ids(stored), [rows[1], rows[2], rows[0], rows[3]]);
    assert_eq!(row_positions(stored), dense(4));
    bench
        .store
        .move_row_to_category(rows[3], category, 0)
        .unwrap();
    let library = bench.library();
    let stored = &library.list(list).unwrap().categories[0];
    assert_eq!(row_ids(stored), [rows[3], rows[1], rows[2], rows[0]]);
    bench
        .store
        .move_row_to_category(rows[3], category, 99)
        .unwrap();
    let library = bench.library();
    let stored = &library.list(list).unwrap().categories[0];
    assert_eq!(row_ids(stored), [rows[1], rows[2], rows[0], rows[3]]);
    assert_eq!(row_positions(stored), dense(4));
    bench
        .store
        .move_row_to_category(RowId(99), category, 0)
        .unwrap_err();
}

#[test]
fn move_row_to_another_category_renumbers_both() {
    let bench = Bench::new();
    let (list, source, rows) = bench.filled_category("Weekend", 3);
    let target = bench.store.add_category(list, "Kitchen").unwrap();
    let item = bench.library().items[0].id;
    let first = bench.row(target, item);
    let second = bench.row(target, item);
    bench
        .store
        .move_row_to_category(rows[0], target, 1)
        .unwrap();
    let library = bench.library();
    let categories = &library.list(list).unwrap().categories;
    assert_eq!(categories[0].id, source);
    assert_eq!(row_ids(&categories[0]), [rows[1], rows[2]]);
    assert_eq!(row_positions(&categories[0]), dense(2));
    assert_eq!(row_ids(&categories[1]), [first, rows[0], second]);
    assert_eq!(row_positions(&categories[1]), dense(3));
}

#[test]
fn move_row_to_another_category_accepts_the_end_and_the_same_category() {
    let bench = Bench::new();
    let (list, source, rows) = bench.filled_category("Weekend", 2);
    let target = bench.store.add_category(list, "Kitchen").unwrap();
    bench
        .store
        .move_row_to_category(rows[1], target, 99)
        .unwrap();
    bench
        .store
        .move_row_to_category(rows[0], source, 0)
        .unwrap();
    let library = bench.library();
    let categories = &library.list(list).unwrap().categories;
    assert_eq!(row_ids(&categories[0]), [rows[0]]);
    assert_eq!(row_ids(&categories[1]), [rows[1]]);
    bench
        .store
        .move_row_to_category(rows[0], CategoryId(99), 0)
        .unwrap_err();
    bench
        .store
        .move_row_to_category(RowId(99), source, 0)
        .unwrap_err();
}

#[test]
fn remove_row_closes_the_gap() {
    let bench = Bench::new();
    let (list, _category, rows) = bench.filled_category("Weekend", 3);
    bench.store.remove_row(rows[1]).unwrap();
    let library = bench.library();
    let stored = &library.list(list).unwrap().categories[0];
    assert_eq!(row_ids(stored), [rows[0], rows[2]]);
    assert_eq!(row_positions(stored), dense(2));
    assert_eq!(library.items.len(), 3);
    bench.store.remove_row(rows[1]).unwrap_err();
}

#[test]
fn put_row_places_the_row_with_its_qty_and_flags() {
    let bench = Bench::new();
    let (_list, category, rows) = bench.filled_category("Weekend", 2);
    let item = bench.library().items[0].id;
    let flags = Flags {
        worn: true,
        luxury: true,
        review: true,
        ..Flags::default()
    };
    let (_, first) = bench
        .store
        .put_row_in(&RowPlace::Category(category), item, 3, flags, 0)
        .unwrap();
    let (_, middle) = bench
        .store
        .put_row_in(&RowPlace::Category(category), item, 1, Flags::default(), 2)
        .unwrap();
    let (_, last) = bench
        .store
        .put_row_in(&RowPlace::Category(category), item, 2, Flags::default(), 99)
        .unwrap();
    let library = bench.library();
    let stored = &library.lists[0].categories[0];
    assert_eq!(row_ids(stored), [first, rows[0], middle, rows[1], last]);
    assert_eq!(row_positions(stored), dense(5));
    assert_eq!((stored.rows[0].qty, stored.rows[0].flags), (3, flags));
    bench
        .store
        .put_row_in(
            &RowPlace::Category(CategoryId(99)),
            item,
            1,
            Flags::default(),
            0,
        )
        .unwrap_err();
    bench
        .store
        .put_row_in(
            &RowPlace::Category(category),
            ItemId(99),
            1,
            Flags::default(),
            0,
        )
        .unwrap_err();
}
