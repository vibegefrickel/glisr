//! The migration of the files of older schema versions, and an unknown list kind in a file.

use rusqlite::Connection;

use super::Bench;
use crate::model::{Flags, ListKind};
use crate::store::Store;
use crate::store::schema::SCHEMA_VERSION;

#[test]
fn a_version_1_file_gets_dense_item_positions_in_id_order() {
    let bench = Bench::new();
    let shelter = bench.closet_category("Shelter");
    let kitchen = bench.closet_category("Kitchen");
    let tarp = bench.item("Tarp", 217, shelter);
    let pot = bench.item("Pot", 95, kitchen);
    let pegs = bench.item("Pegs", 40, shelter);
    bench.store.reorder_item(pegs, 0).unwrap();
    Connection::open(&bench.path)
        .unwrap()
        .execute_batch(
            "DROP TABLE area_fetches; ALTER TABLE items DROP COLUMN position;
             ALTER TABLE rows DROP COLUMN review;
             ALTER TABLE lists DROP COLUMN kind;
             DROP TABLE list_links;
             DROP TABLE pois; DROP TABLE areas; DROP TABLE trips; DROP TABLE adventure_links; DROP TABLE tracks; DROP TABLE adventures; DROP TABLE places; ALTER TABLE rows DROP COLUMN packed; ALTER TABLE lists DROP COLUMN template; PRAGMA user_version=1;",
        )
        .unwrap();
    Store::open(&bench.path).unwrap();
    assert_eq!(bench.item_order(shelter), [tarp, pegs]);
    assert_eq!(bench.item_order(kitchen), [pot]);
}

#[test]
fn a_version_2_file_keeps_every_row_and_gets_review_off() {
    let bench = Bench::new();
    let (list, _category, rows) = bench.filled_category("Weekend 2026", 3);
    let flags = Flags {
        worn: true,
        reweigh: true,
        ..Flags::default()
    };
    bench.store.set_flags(rows[1], flags).unwrap();
    bench.store.set_qty(rows[2], 4).unwrap();
    let before = bench.library();
    Connection::open(&bench.path)
        .unwrap()
        .execute_batch(
            "DROP TABLE area_fetches; ALTER TABLE rows DROP COLUMN review;
             ALTER TABLE lists DROP COLUMN kind;
             DROP TABLE list_links;
             DROP TABLE pois; DROP TABLE areas; DROP TABLE trips; DROP TABLE adventure_links; DROP TABLE tracks; DROP TABLE adventures; DROP TABLE places; ALTER TABLE rows DROP COLUMN packed; ALTER TABLE lists DROP COLUMN template; PRAGMA user_version=2;",
        )
        .unwrap();
    Store::open(&bench.path).unwrap();
    assert_eq!(bench.library(), before);
    let library = bench.library();
    let stored = &library.list(list).unwrap().categories[0].rows;
    assert_eq!(stored.len(), 3);
    assert!(stored.iter().all(|row| !row.flags.review));
    assert_eq!(stored[1].flags, flags);
}

#[test]
fn a_version_3_file_keeps_every_list_and_makes_each_list_gear() {
    let bench = Bench::new();
    let (first, _category, _rows) = bench.filled_category("Weekend 2026", 2);
    let second = bench.store.add_list("Alps 2025").unwrap();
    bench.store.star_list(second, true).unwrap();
    bench.store.set_list_kind(second, ListKind::Winter).unwrap();
    let mut before = bench.library();
    Connection::open(&bench.path)
        .unwrap()
        .execute_batch(
            "DROP TABLE area_fetches; ALTER TABLE lists DROP COLUMN kind; DROP TABLE list_links; DROP TABLE pois; DROP TABLE areas; DROP TABLE trips; DROP TABLE adventure_links; DROP TABLE tracks; DROP TABLE adventures; DROP TABLE places; ALTER TABLE rows DROP COLUMN packed; ALTER TABLE lists DROP COLUMN template; PRAGMA user_version=3;",
        )
        .unwrap();
    Store::open(&bench.path).unwrap();
    let library = bench.library();
    assert_eq!(library.list(first).unwrap().kind, ListKind::Gear);
    assert_eq!(library.list(second).unwrap().kind, ListKind::Gear);
    for list in &mut before.lists {
        list.kind = ListKind::Gear;
    }
    assert_eq!(library, before);
    let version: u32 = Connection::open(&bench.path)
        .unwrap()
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(version, SCHEMA_VERSION);
}

#[test]
fn a_version_4_file_keeps_every_list_and_gives_each_list_no_links() {
    let bench = Bench::new();
    let (list, _category, _rows) = bench.filled_category("Weekend 2026", 2);
    bench.store.set_list_kind(list, ListKind::Bike).unwrap();
    let before = bench.library();
    Connection::open(&bench.path)
        .unwrap()
        .execute_batch("DROP TABLE area_fetches; DROP TABLE list_links; DROP TABLE pois; DROP TABLE areas; DROP TABLE trips; DROP TABLE adventure_links; DROP TABLE tracks; DROP TABLE adventures; DROP TABLE places; ALTER TABLE rows DROP COLUMN packed; ALTER TABLE lists DROP COLUMN template; PRAGMA user_version=4;")
        .unwrap();
    Store::open(&bench.path).unwrap();
    assert_eq!(bench.library(), before);
    let link = bench
        .store
        .add_link(list, "", "https://example.org")
        .unwrap();
    assert_eq!(bench.library().list(list).unwrap().links[0].id, link);
}

#[test]
fn a_version_5_file_keeps_its_data_and_gets_an_empty_table_of_places() {
    let bench = Bench::new();
    bench.filled_category("Weekend 2026", 2);
    let before = bench.library();
    Connection::open(&bench.path)
        .unwrap()
        .execute_batch("DROP TABLE area_fetches; DROP TABLE pois; DROP TABLE areas; DROP TABLE trips; DROP TABLE adventure_links; DROP TABLE tracks; DROP TABLE adventures; DROP TABLE places; ALTER TABLE rows DROP COLUMN packed; ALTER TABLE lists DROP COLUMN template; PRAGMA user_version=5;")
        .unwrap();
    let store = Store::open(&bench.path).unwrap();
    assert_eq!(store.load().unwrap(), before);
    assert!(store.places().unwrap().is_empty());
    assert!(store.adventures().unwrap().is_empty());
}

#[test]
fn a_version_6_file_keeps_its_places_and_gets_no_adventures() {
    let bench = Bench::new();
    bench.filled_category("Weekend 2026", 2);
    let place = crate::model::Place::at(51.3396, 12.3713);
    bench.store.add_place(&place).unwrap();
    let before = bench.library();
    Connection::open(&bench.path)
        .unwrap()
        .execute_batch(
            "DROP TABLE area_fetches; DROP TABLE pois; DROP TABLE areas; DROP TABLE trips; DROP TABLE adventure_links; DROP TABLE tracks; DROP TABLE adventures;
             ALTER TABLE rows DROP COLUMN packed; ALTER TABLE lists DROP COLUMN template; PRAGMA user_version=6;",
        )
        .unwrap();
    let store = Store::open(&bench.path).unwrap();
    assert_eq!(store.load().unwrap(), before);
    assert_eq!(store.places().unwrap(), [place]);
    assert!(store.adventures().unwrap().is_empty());
}

#[test]
fn a_version_7_file_keeps_its_adventures_tracks_and_links_and_gets_the_new_tables() {
    let bench = Bench::new();
    let (list, _, _) = bench.filled_category("Weekend 2026", 2);
    let id = bench
        .store
        .save_track(
            &crate::model::AdventureTarget::New("Ridge".to_owned()),
            &super::adventures::draft(crate::model::TrackKind::Planned, 9000),
        )
        .unwrap();
    bench
        .store
        .add_adventure_link(id, "Hut", "https://example.org/hut")
        .unwrap();
    bench.store.set_packing_list(id, Some(list)).unwrap();
    bench
        .store
        .add_link(list, "Shop", "https://example.org/shop")
        .unwrap();
    let library = bench.library();
    let before = bench.store.adventures().unwrap();
    Connection::open(&bench.path)
        .unwrap()
        .execute_batch(
            "DROP TABLE area_fetches; DROP TABLE pois; DROP TABLE areas; DROP TABLE trips; ALTER TABLE rows DROP COLUMN packed; ALTER TABLE lists DROP COLUMN template; PRAGMA user_version=7;",
        )
        .unwrap();
    let store = Store::open(&bench.path).unwrap();
    let version: u32 = Connection::open(&bench.path)
        .unwrap()
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(version, SCHEMA_VERSION);
    assert_eq!(store.load().unwrap(), library);
    let after = store.adventures().unwrap();
    assert_eq!(after, before);
    assert_eq!(after[0].list_id, Some(list));
    assert_eq!(after[0].links.len(), 1);
    assert!(after[0].track(crate::model::TrackKind::Planned).is_some());
    for table in ["trips", "areas", "pois"] {
        assert_eq!(bench.count(table), 0, "{table}");
    }
}

#[test]
fn a_version_8_file_keeps_its_adventures_and_gets_empty_areas() {
    let bench = Bench::new();
    let id = bench
        .store
        .save_track(
            &crate::model::AdventureTarget::New("Ridge".to_owned()),
            &super::adventures::draft(crate::model::TrackKind::Planned, 9000),
        )
        .unwrap();
    let before = bench.store.adventures().unwrap();
    Connection::open(&bench.path)
        .unwrap()
        .execute_batch(
            "DROP TABLE area_fetches; DROP TABLE pois; DROP TABLE areas; ALTER TABLE rows DROP COLUMN packed; ALTER TABLE lists DROP COLUMN template; PRAGMA user_version=8;",
        )
        .unwrap();
    let store = Store::open(&bench.path).unwrap();
    assert_eq!(store.adventures().unwrap(), before);
    assert_eq!(bench.count("areas"), 0);
    assert_eq!(bench.count("pois"), 0);
    assert_eq!(bench.count("trips"), 0);
    assert_eq!(before[0].id, id);
}

#[test]
fn an_unknown_kind_in_the_file_loads_as_gear() {
    let bench = Bench::new();
    let list = bench.store.add_list("Canoe trip").unwrap();
    Connection::open(&bench.path)
        .unwrap()
        .execute("UPDATE lists SET kind = 'canoe' WHERE id = ?1", [list.0])
        .unwrap();
    assert_eq!(bench.library().list(list).unwrap().kind, ListKind::Gear);
}
