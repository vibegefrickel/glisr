//! The open, the migration, the checks at the start and the transaction of an edit.

use rusqlite::Connection;

use super::Bench;
use crate::model::{Flags, Library, ListKind};
use crate::store::Store;
use crate::store::schema::SCHEMA_VERSION;

#[test]
fn an_empty_file_migrates_to_the_current_version() {
    let bench = Bench::new();
    let connection = Connection::open(&bench.path).unwrap();
    let version: u32 = connection
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(version, SCHEMA_VERSION);
    assert_eq!(bench.library(), Library::default());
    for table in ["closet_categories", "items", "lists", "categories", "rows"] {
        assert_eq!(bench.count(table), 0, "{table}");
    }
}

#[test]
fn open_creates_the_missing_directory() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("a").join("b").join("glisr.sqlite3");
    Store::open(&path).unwrap();
    assert!(path.is_file());
}

#[test]
fn open_fails_when_the_directory_cannot_be_made() {
    let directory = tempfile::tempdir().unwrap();
    let blocker = directory.path().join("file");
    std::fs::write(&blocker, "x").unwrap();
    let error = Store::open(blocker.join("glisr.sqlite3")).unwrap_err();
    assert!(error.to_string().contains("cannot create"), "{error}");
}

#[test]
fn a_second_open_keeps_the_data() {
    let bench = Bench::new();
    bench.closet_category("Shelter");
    let reopened = Store::open(&bench.path).unwrap();
    assert_eq!(reopened.load().unwrap().closet_categories.len(), 1);
}

#[test]
fn a_newer_version_is_an_error_that_names_both_versions() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("glisr.sqlite3");
    Connection::open(&path)
        .unwrap()
        .execute_batch("PRAGMA user_version=99;")
        .unwrap();
    let message = Store::open(&path).unwrap_err().to_string();
    assert!(message.contains("99"), "{message}");
    assert!(message.contains(&SCHEMA_VERSION.to_string()), "{message}");
    // The refusal leaves the file untouched.
    let version: u32 = Connection::open(&path)
        .unwrap()
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(version, 99);
}

#[test]
fn a_file_that_is_not_a_database_is_an_error() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("glisr.sqlite3");
    std::fs::write(
        &path,
        "this is not a SQLite file, it only looks like data".repeat(200),
    )
    .unwrap();
    Store::open(&path).unwrap_err();
}

#[test]
fn the_integrity_check_passes_on_a_fresh_file() {
    let bench = Bench::new();
    let connection = bench.store.connect().unwrap();
    crate::store::schema::integrity_check(&connection).unwrap();
}

#[test]
fn a_connection_has_foreign_keys_on_and_the_file_is_in_wal_mode() {
    let bench = Bench::new();
    let connection = bench.store.connect().unwrap();
    let foreign_keys: i64 = connection
        .query_row("PRAGMA foreign_keys", [], |row| row.get(0))
        .unwrap();
    assert_eq!(foreign_keys, 1);
    let mode: String = connection
        .query_row("PRAGMA journal_mode", [], |row| row.get(0))
        .unwrap();
    assert_eq!(mode, "wal");
}

#[test]
fn a_failed_edit_changes_nothing() {
    let bench = Bench::new();
    let result: anyhow::Result<()> = bench.store.edit(|connection| {
        connection.execute(
            "INSERT INTO closet_categories (name, position) VALUES ('Shelter', 0)",
            [],
        )?;
        anyhow::bail!("stop after the insert")
    });
    result.unwrap_err();
    assert_eq!(bench.count("closet_categories"), 0);
}

#[test]
fn the_times_are_rfc_3339_texts() {
    let bench = Bench::new();
    let category = bench.closet_category("Shelter");
    bench.item("Tarp", 217, category);
    let list = bench.store.add_list("Weekend").unwrap();
    bench.store.rename_list(list, "Weekend away").unwrap();
    let connection = Connection::open(&bench.path).unwrap();
    for sql in [
        "SELECT created_at FROM items",
        "SELECT updated_at FROM items",
        "SELECT created_at FROM lists",
        "SELECT updated_at FROM lists",
    ] {
        let text: String = connection.query_row(sql, [], |row| row.get(0)).unwrap();
        text.parse::<jiff::Timestamp>().unwrap();
    }
}

#[test]
fn a_directory_is_not_a_database() {
    let directory = tempfile::tempdir().unwrap();
    Store::open(directory.path()).unwrap_err();
}

#[test]
fn a_damaged_b_tree_page_fails_the_integrity_check() {
    let bench = Bench::new();
    bench.filled_category("Weekend", 20);
    let mut bytes = std::fs::read(&bench.path).unwrap();
    // Page 1 holds the schema. Page 2 is the root page of the first table, a b-tree page.
    let page = 4096;
    for byte in &mut bytes[page + 8..page + 200] {
        *byte = 0xFF;
    }
    std::fs::write(&bench.path, bytes).unwrap();
    let error = Store::open(&bench.path).unwrap_err();
    assert!(error.to_string().contains("integrity check"), "{error}");
}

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
            "ALTER TABLE items DROP COLUMN position;
             ALTER TABLE rows DROP COLUMN review;
             ALTER TABLE lists DROP COLUMN kind;
             DROP TABLE list_links;
             DROP TABLE pois; DROP TABLE areas; DROP TABLE trips; DROP TABLE adventure_links; DROP TABLE tracks; DROP TABLE adventures; DROP TABLE places; PRAGMA user_version=1;",
        )
        .unwrap();
    Store::open(&bench.path).unwrap();
    assert_eq!(bench.item_order(shelter), [tarp, pegs]);
    assert_eq!(bench.item_order(kitchen), [pot]);
}

#[test]
fn a_version_2_file_keeps_every_row_and_gets_review_off() {
    let bench = Bench::new();
    let (list, _category, rows) = bench.filled_category("Weekend", 3);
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
            "ALTER TABLE rows DROP COLUMN review;
             ALTER TABLE lists DROP COLUMN kind;
             DROP TABLE list_links;
             DROP TABLE pois; DROP TABLE areas; DROP TABLE trips; DROP TABLE adventure_links; DROP TABLE tracks; DROP TABLE adventures; DROP TABLE places; PRAGMA user_version=2;",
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
    let (first, _category, _rows) = bench.filled_category("Weekend", 2);
    let second = bench.store.add_list("Alps").unwrap();
    bench.store.star_list(second, true).unwrap();
    bench.store.set_list_kind(second, ListKind::Winter).unwrap();
    let mut before = bench.library();
    Connection::open(&bench.path)
        .unwrap()
        .execute_batch(
            "ALTER TABLE lists DROP COLUMN kind; DROP TABLE list_links; DROP TABLE pois; DROP TABLE areas; DROP TABLE trips; DROP TABLE adventure_links; DROP TABLE tracks; DROP TABLE adventures; DROP TABLE places; PRAGMA user_version=3;",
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
    let (list, _category, _rows) = bench.filled_category("Weekend", 2);
    bench.store.set_list_kind(list, ListKind::Bike).unwrap();
    let before = bench.library();
    Connection::open(&bench.path)
        .unwrap()
        .execute_batch("DROP TABLE list_links; DROP TABLE pois; DROP TABLE areas; DROP TABLE trips; DROP TABLE adventure_links; DROP TABLE tracks; DROP TABLE adventures; DROP TABLE places; PRAGMA user_version=4;")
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
    bench.filled_category("Weekend", 2);
    let before = bench.library();
    Connection::open(&bench.path)
        .unwrap()
        .execute_batch("DROP TABLE pois; DROP TABLE areas; DROP TABLE trips; DROP TABLE adventure_links; DROP TABLE tracks; DROP TABLE adventures; DROP TABLE places; PRAGMA user_version=5;")
        .unwrap();
    let store = Store::open(&bench.path).unwrap();
    assert_eq!(store.load().unwrap(), before);
    assert!(store.places().unwrap().is_empty());
    assert!(store.adventures().unwrap().is_empty());
}

#[test]
fn a_version_6_file_keeps_its_places_and_gets_no_adventures() {
    let bench = Bench::new();
    bench.filled_category("Weekend", 2);
    let place = crate::model::Place::at(51.3396, 12.3713);
    bench.store.add_place(&place).unwrap();
    let before = bench.library();
    Connection::open(&bench.path)
        .unwrap()
        .execute_batch(
            "DROP TABLE pois; DROP TABLE areas; DROP TABLE trips; DROP TABLE adventure_links; DROP TABLE tracks; DROP TABLE adventures;
             PRAGMA user_version=6;",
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
    let (list, _, _) = bench.filled_category("Weekend", 2);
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
            "DROP TABLE pois; DROP TABLE areas; DROP TABLE trips; PRAGMA user_version=7;",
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
        .execute_batch("DROP TABLE pois; DROP TABLE areas; PRAGMA user_version=8;")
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
