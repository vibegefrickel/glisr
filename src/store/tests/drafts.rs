//! The edits that write more than one record in one transaction: a row in a new category, and an
//! item in a new closet category with its row. A failed step leaves no new category behind.

use super::{Bench, row_ids};
use crate::model::{ClosetPlace, Flags, Grams, ItemDraft, ItemId, ListId, RowPlace};

/// The draft of the item form for an item of 50 g.
fn draft(name: &str, closet_category: ClosetPlace) -> ItemDraft {
    ItemDraft {
        name: name.to_owned(),
        description: "spare".to_owned(),
        weight: Grams::new(50),
        closet_category,
    }
}

#[test]
fn a_row_in_a_new_category_adds_the_category_at_the_end_of_its_list() {
    let bench = Bench::new();
    let (list, category, _rows) = bench.filled_category("Weekend", 1);
    let item = bench.library().items[0].id;
    let place = RowPlace::NewCategory(list, "Kitchen".to_owned());
    let (new, row) = bench.store.add_row_in(&place, item).unwrap();
    let library = bench.library();
    let categories = &library.list(list).unwrap().categories;
    assert_eq!(
        categories.iter().map(|c| c.id).collect::<Vec<_>>(),
        [category, new]
    );
    assert_eq!(categories[1].name, "Kitchen");
    assert_eq!(row_ids(&categories[1]), [row]);
    let (same, _) = bench
        .store
        .add_row_in(&RowPlace::Category(category), item)
        .unwrap();
    assert_eq!(same, category);
}

#[test]
fn a_failed_row_leaves_no_new_category() {
    let bench = Bench::new();
    let (list, _category, _rows) = bench.filled_category("Weekend", 1);
    let place = RowPlace::NewCategory(list, "Kitchen".to_owned());
    bench.store.add_row_in(&place, ItemId(99)).unwrap_err();
    bench
        .store
        .put_row_in(&place, ItemId(99), 2, Flags::default(), 0)
        .unwrap_err();
    assert_eq!(bench.count("categories"), 1);
    let unknown = RowPlace::NewCategory(ListId(99), "Kitchen".to_owned());
    let item = bench.library().items[0].id;
    bench.store.add_row_in(&unknown, item).unwrap_err();
    assert_eq!(bench.count("categories"), 1);
}

#[test]
fn a_put_row_in_a_new_category_keeps_its_quantity_and_flags() {
    let bench = Bench::new();
    let (list, _category, _rows) = bench.filled_category("Weekend", 1);
    let item = bench.library().items[0].id;
    let flags = Flags {
        worn: true,
        ..Flags::default()
    };
    let place = RowPlace::NewCategory(list, "Worn".to_owned());
    let (category, row) = bench.store.put_row_in(&place, item, 3, flags, 0).unwrap();
    let library = bench.library();
    let stored = library
        .list(list)
        .unwrap()
        .categories
        .iter()
        .find(|c| c.id == category)
        .unwrap();
    assert_eq!(row_ids(stored), [row]);
    assert_eq!((stored.rows[0].qty, stored.rows[0].flags), (3, flags));
}

#[test]
fn an_item_in_a_new_closet_category_with_a_row_in_a_new_category_is_one_edit() {
    let bench = Bench::new();
    let (list, _category, _rows) = bench.filled_category("Weekend", 1);
    let place = RowPlace::NewCategory(list, "Repair".to_owned());
    let (item, row) = bench
        .store
        .add_item_from(
            &draft("Patch kit", ClosetPlace::New("Repair".to_owned())),
            Some(&place),
        )
        .unwrap();
    let library = bench.library();
    let stored = library.item(item).unwrap();
    assert_eq!(
        (stored.name.as_str(), stored.weight),
        ("Patch kit", Grams::new(50))
    );
    let closet = library
        .closet_categories
        .iter()
        .find(|c| c.id == stored.closet_category)
        .unwrap();
    assert_eq!(closet.name, "Repair");
    let (category, row) = row.unwrap();
    let categories = &library.list(list).unwrap().categories;
    let new = categories.iter().find(|c| c.id == category).unwrap();
    assert_eq!((new.name.as_str(), row_ids(new)), ("Repair", vec![row]));
}

#[test]
fn an_item_without_a_list_has_no_row_and_a_failed_item_leaves_nothing() {
    let bench = Bench::new();
    let closet = bench.closet_category("Repair");
    let (item, row) = bench
        .store
        .add_item_from(&draft("Patch kit", ClosetPlace::Existing(closet)), None)
        .unwrap();
    assert!(bench.library().item(item).is_some());
    assert_eq!(row, None);
    // The list 99 does not exist, so the new closet category and the item go away again.
    let place = RowPlace::NewCategory(ListId(99), "Repair".to_owned());
    let (items, closets) = (bench.count("items"), bench.count("closet_categories"));
    bench
        .store
        .add_item_from(
            &draft("Tape", ClosetPlace::New("Tools".to_owned())),
            Some(&place),
        )
        .unwrap_err();
    assert_eq!(
        (bench.count("items"), bench.count("closet_categories")),
        (items, closets)
    );
}

#[test]
fn an_update_moves_the_item_into_a_new_closet_category() {
    let bench = Bench::new();
    let closet = bench.closet_category("Repair");
    let item = bench.item("Patch kit", 20, closet);
    bench
        .store
        .update_item_from(
            item,
            &draft("Patch set", ClosetPlace::New("Tools".to_owned())),
        )
        .unwrap();
    let library = bench.library();
    let stored = library.item(item).unwrap();
    assert_eq!(stored.name, "Patch set");
    assert_ne!(stored.closet_category, closet);
    // A closet category name that exists fails, and the item stays where it is.
    bench
        .store
        .update_item_from(
            item,
            &draft("Patch set", ClosetPlace::New("repair".to_owned())),
        )
        .unwrap_err();
    assert_eq!(
        bench.library().item(item).unwrap().closet_category,
        stored.closet_category
    );
}
