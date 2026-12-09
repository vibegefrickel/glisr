//! The open, the checks at the start and the transaction of an edit.

use rusqlite::Connection;

use super::Bench;
use crate::model::Library;
use crate::store::Store;
use crate::store::schema::{self, SCHEMA_VERSION};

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

/// Two glisr processes read the old version at the same time, and one migrates first. The
/// other then skips each step that the file has already, and runs only a newer one.
#[test]
fn a_step_that_another_process_did_runs_no_more() {
    let bench = Bench::new();
    let mut connection = Connection::open(&bench.path).unwrap();
    let ran = |_: &rusqlite::Transaction<'_>| anyhow::bail!("the step ran again");
    schema::apply(&mut connection, SCHEMA_VERSION, ran).unwrap();
    let next = |transaction: &rusqlite::Transaction<'_>| {
        transaction.execute_batch("CREATE TABLE next_step (id INTEGER PRIMARY KEY)")?;
        Ok(())
    };
    schema::apply(&mut connection, SCHEMA_VERSION + 1, next).unwrap();
    let version: u32 = connection
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(version, SCHEMA_VERSION + 1);
    assert_eq!(bench.count("next_step"), 0);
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
    schema::integrity_check(&connection).unwrap();
}

#[test]
fn a_connection_has_foreign_keys_on_and_the_full_syncs_work_and_the_file_is_in_wal_mode() {
    let bench = Bench::new();
    let connection = bench.store.connect().unwrap();
    let foreign_keys: i64 = connection
        .query_row("PRAGMA foreign_keys", [], |row| row.get(0))
        .unwrap();
    assert_eq!(foreign_keys, 1);
    // The tests skip the full syncs for speed, so the test runs the pragmas of the real store.
    connection.execute_batch(crate::store::FULL_SYNC).unwrap();
    for pragma in ["fullfsync", "checkpoint_fullfsync"] {
        let on: i64 = connection
            .query_row(&format!("PRAGMA {pragma}"), [], |row| row.get(0))
            .unwrap();
        assert_eq!(on, 1, "{pragma}");
    }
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

/// The copies of the store that the open of an older file wrote next to it.
fn migration_backups(bench: &Bench) -> usize {
    let prefix = format!("glisr-before-v{SCHEMA_VERSION}-");
    std::fs::read_dir(bench.path.parent().unwrap())
        .unwrap()
        .filter(|entry| {
            entry
                .as_ref()
                .unwrap()
                .file_name()
                .to_string_lossy()
                .starts_with(&prefix)
        })
        .count()
}

#[test]
fn an_older_file_gets_a_copy_before_the_migration() {
    let bench = Bench::new();
    bench.closet_category("Shelter");
    Connection::open(&bench.path)
        .unwrap()
        .execute_batch(&format!("{} PRAGMA user_version=18;", super::UNDO_V19))
        .unwrap();
    Store::open(&bench.path).unwrap();
    assert_eq!(migration_backups(&bench), 1);
    // The copy holds the data of the old file.
    let backup = std::fs::read_dir(bench.path.parent().unwrap())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| path.to_string_lossy().contains("before-v"))
        .unwrap();
    let version: u32 = Connection::open(&backup)
        .unwrap()
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(version, 18);
}

#[test]
fn a_new_file_and_a_current_file_get_no_copy() {
    let bench = Bench::new();
    Store::open(&bench.path).unwrap();
    assert_eq!(migration_backups(&bench), 0);
}
