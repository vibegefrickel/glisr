//! The round trip: build a library with two lists through the edits, load it, compare it.

use super::{Bench, draft};
use crate::model::{Category, ClosetCategory, Flags, Grams, Item, Library, List, ListKind, Row};

fn row(id: crate::model::RowId, item: crate::model::ItemId, position: u32, qty: u32) -> Row {
    Row {
        id,
        item,
        position,
        qty,
        flags: Flags::default(),
    }
}

#[test]
fn a_library_with_two_lists_round_trips() {
    let bench = Bench::new();
    let store = &bench.store;
    let shelter = bench.closet_category("Shelter");
    let kitchen = bench.closet_category("Kitchen");
    let tarp = store
        .add_item_from(
            &draft("Tarp", "Silnylon, 2.4 x 3 m", Grams::new(217), shelter),
            None,
        )
        .unwrap()
        .0;
    let pegs = bench.item("Pegs", 40, shelter);
    let pot = store
        .add_item_from(&draft("Pot", "Titanium", Grams::new(95), kitchen), None)
        .unwrap()
        .0;

    let weekend = store.add_list("Weekend").unwrap();
    store
        .describe_list(weekend, "Two nights, rain likely")
        .unwrap();
    store.star_list(weekend, true).unwrap();
    store.set_list_kind(weekend, ListKind::Hike).unwrap();
    let weekend_shelter = store.add_category(weekend, "Shelter").unwrap();
    let weekend_kitchen = store.add_category(weekend, "Kitchen").unwrap();
    let weekend_tarp = bench.row(weekend_shelter, tarp);
    let weekend_pegs = bench.row(weekend_shelter, pegs);
    store.set_qty(weekend_pegs, 6).unwrap();
    let weekend_pot = bench.row(weekend_kitchen, pot);
    let consumable = Flags {
        consumable: true,
        ..Flags::default()
    };
    store.set_flags(weekend_pot, consumable).unwrap();

    let trip = store.add_list("Trip").unwrap();
    let trip_kitchen = store.add_category(trip, "Kitchen").unwrap();
    let trip_shelter = store.add_category(trip, "Shelter").unwrap();
    let trip_pot = bench.row(trip_kitchen, pot);
    store.set_qty(trip_pot, 0).unwrap();
    let trip_tarp = bench.row(trip_shelter, tarp);
    store.set_qty(trip_tarp, 2).unwrap();
    let worn_luxury = Flags {
        worn: true,
        luxury: true,
        ..Flags::default()
    };
    store.set_flags(trip_tarp, worn_luxury).unwrap();

    let expected = Library {
        closet_categories: vec![
            ClosetCategory {
                id: shelter,
                name: "Shelter".to_owned(),
                position: 0,
            },
            ClosetCategory {
                id: kitchen,
                name: "Kitchen".to_owned(),
                position: 1,
            },
        ],
        items: vec![
            Item {
                id: tarp,
                name: "Tarp".to_owned(),
                description: "Silnylon, 2.4 x 3 m".to_owned(),
                weight: Grams::new(217),
                closet_category: shelter,
            },
            Item {
                id: pegs,
                name: "Pegs".to_owned(),
                description: String::new(),
                weight: Grams::new(40),
                closet_category: shelter,
            },
            Item {
                id: pot,
                name: "Pot".to_owned(),
                description: "Titanium".to_owned(),
                weight: Grams::new(95),
                closet_category: kitchen,
            },
        ],
        lists: vec![
            List {
                id: weekend,
                name: "Weekend".to_owned(),
                description: "Two nights, rain likely".to_owned(),
                starred: true,
                template: true,
                kind: ListKind::Hike,
                links: Vec::new(),
                position: 0,
                categories: vec![
                    Category {
                        id: weekend_shelter,
                        name: "Shelter".to_owned(),
                        position: 0,
                        rows: vec![row(weekend_tarp, tarp, 0, 1), row(weekend_pegs, pegs, 1, 6)],
                    },
                    Category {
                        id: weekend_kitchen,
                        name: "Kitchen".to_owned(),
                        position: 1,
                        rows: vec![Row {
                            flags: consumable,
                            ..row(weekend_pot, pot, 0, 1)
                        }],
                    },
                ],
            },
            List {
                id: trip,
                name: "Trip".to_owned(),
                description: String::new(),
                starred: false,
                template: true,
                kind: ListKind::Gear,
                links: Vec::new(),
                position: 1,
                categories: vec![
                    Category {
                        id: trip_kitchen,
                        name: "Kitchen".to_owned(),
                        position: 0,
                        rows: vec![row(trip_pot, pot, 0, 0)],
                    },
                    Category {
                        id: trip_shelter,
                        name: "Shelter".to_owned(),
                        position: 1,
                        rows: vec![Row {
                            flags: worn_luxury,
                            ..row(trip_tarp, tarp, 0, 2)
                        }],
                    },
                ],
            },
        ],
    };
    assert_eq!(bench.library(), expected);
}
