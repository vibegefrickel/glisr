//! The tests of the store. Each test opens its own database below a `tempfile::tempdir()`. The
//! gear is invented.

mod adventure_edits;
mod adventures;
mod areas;
mod broken;
mod closet;
mod drafts;
mod items;
mod links;
mod lists;
mod merge;
mod migration;
mod notes;
mod open;
mod packing;
mod parts;
mod places;
mod pois;
mod regions;
mod round_trip;
mod rows;
mod split;
mod tracks;
mod trips;
mod trips_migration;
mod trips_rules;

use std::path::PathBuf;

use tempfile::TempDir;

use super::Store;
use crate::model::{
    Category, CategoryId, ClosetCategoryId, ClosetPlace, Grams, Item, ItemDraft, ItemId, Library,
    ListId, RowId, RowPlace,
};

/// The text of `UNDO_V20`, for `concat!`.
macro_rules! undo_v20 {
    () => {
        "ALTER TABLE trips DROP COLUMN earlier; ALTER TABLE trips DROP COLUMN later; "
    };
}

/// The text of `UNDO_V19`, for `concat!`. It takes back step 20 first.
macro_rules! undo_v19 {
    () => {
        concat!(undo_v20!(), "DROP TABLE poi_fetches; ")
    };
}

/// Takes back steps 20 and 19: the neighbours of the saved ways and the marks of the POI
/// fetches go.
pub(super) const UNDO_V19: &str = undo_v19!();

/// The text of `UNDO_V18`, for `concat!`. It takes back step 19 first.
macro_rules! undo_v18 {
    () => {
        concat!(undo_v19!(), "ALTER TABLE pois DROP COLUMN tags; ")
    };
}

/// Takes back steps 20 to 18: the neighbours of the saved ways, the marks of the POI fetches and
/// the tags of the POIs go. Step 17 only removes rows and needs no undo.
pub(super) const UNDO_V18: &str = undo_v18!();

/// The text of `UNDO_V16`, for `concat!`. It takes back steps 20 to 18 first.
macro_rules! undo_v16 {
    () => {
        concat!(undo_v18!(), "DROP TABLE adventure_parts; ")
    };
}

/// Takes back steps 19, 18 and 16: the marks of the POI fetches, the tags of the POIs and the
/// date ranges of the adventures in parts go.
pub(super) const UNDO_V16: &str = undo_v16!();

/// The text of `UNDO_V15`, for `concat!`. It takes back step 16 first.
macro_rules! undo_v15 {
    () => {
        concat!(
            undo_v16!(),
            "DROP TABLE trips; DROP TABLE transports;
        CREATE TABLE trips (
            id INTEGER PRIMARY KEY,
            adventure_id INTEGER REFERENCES adventures(id) ON DELETE SET NULL,
            direction TEXT CHECK (direction IN ('outbound', 'return')),
            origin TEXT NOT NULL,
            destination TEXT NOT NULL,
            departure TEXT NOT NULL,
            arrival TEXT NOT NULL,
            transfers INTEGER NOT NULL,
            itinerary TEXT NOT NULL,
            fetched_at TEXT NOT NULL,
            CHECK (adventure_id IS NULL OR direction IS NOT NULL)
        );
        CREATE UNIQUE INDEX trips_attachment_idx ON trips(adventure_id, direction);"
        )
    };
}

/// Takes back steps 16 and 15: the trips get the table of version 14, without a row.
pub(super) const UNDO_V15: &str = undo_v15!();

/// Takes back steps 16, 15 and 14, so a test can roll a file with adventures back below version 14.
pub(super) const UNDO_V14: &str = concat!(
    undo_v15!(),
    " ALTER TABLE adventures DROP COLUMN activity; ALTER TABLE adventures DROP COLUMN group_trip;"
);

/// A store in a temporary directory. The directory goes away when the value drops.
pub(super) struct Bench {
    _directory: TempDir,
    pub(super) path: PathBuf,
    pub(super) store: Store,
}

impl Bench {
    /// Opens a new empty store.
    pub(super) fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("glisr.sqlite3");
        let store = Store::open(&path).unwrap();
        Self {
            _directory: directory,
            path,
            store,
        }
    }

    /// Loads the library, which every test uses to read the result of an edit.
    pub(super) fn library(&self) -> Library {
        self.store.load().unwrap()
    }

    /// Adds a closet category.
    pub(super) fn closet_category(&self, name: &str) -> ClosetCategoryId {
        self.store.add_closet_category(name).unwrap()
    }

    /// Adds an item of the given weight in grams.
    pub(super) fn item(&self, name: &str, grams: u32, category: ClosetCategoryId) -> ItemId {
        self.store
            .add_item_from(&draft(name, "", Grams::new(grams), category), None)
            .unwrap()
            .0
    }

    /// Adds a row of `item` at the end of `category`.
    pub(super) fn row(&self, category: CategoryId, item: ItemId) -> RowId {
        self.store
            .add_row_in(&RowPlace::Category(category), item)
            .unwrap()
            .1
    }

    /// Adds a list with one category and `count` rows. The list, the category and the closet
    /// category share the name. The rows sit at the positions 0 to `count - 1`.
    pub(super) fn filled_category(
        &self,
        name: &str,
        count: u32,
    ) -> (ListId, CategoryId, Vec<RowId>) {
        let closet_category = self.closet_category(name);
        let list = self.store.add_list(name).unwrap();
        let category = self.store.add_category(list, name).unwrap();
        let rows = (0..count)
            .map(|index| {
                let item = self.item(&format!("{name} {index}"), 100 + index, closet_category);
                self.row(category, item)
            })
            .collect();
        (list, category, rows)
    }

    /// Gives the items of a closet category in their order. The positions must be dense from 0.
    pub(super) fn item_order(&self, category: ClosetCategoryId) -> Vec<ItemId> {
        let connection = rusqlite::Connection::open(&self.path).unwrap();
        let mut statement = connection
            .prepare(
                "SELECT id, position FROM items WHERE closet_category_id = ?1
                 ORDER BY position, id",
            )
            .unwrap();
        let order: Vec<(i64, u32)> = statement
            .query_map([category.0], |row| Ok((row.get(0)?, row.get(1)?)))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        let positions: Vec<u32> = order.iter().map(|(_, position)| *position).collect();
        assert_eq!(positions, dense(u32::try_from(order.len()).unwrap()));
        order.into_iter().map(|(id, _)| ItemId(id)).collect()
    }

    /// Counts the rows of a table with a plain connection, to read what SQLite holds.
    pub(super) fn count(&self, table: &str) -> i64 {
        rusqlite::Connection::open(&self.path)
            .unwrap()
            .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| {
                row.get(0)
            })
            .unwrap()
    }
}

/// The form of the edit dialog for an item in an existing closet category.
pub(super) fn draft(
    name: &str,
    description: &str,
    weight: Grams,
    closet_category: ClosetCategoryId,
) -> ItemDraft {
    ItemDraft {
        name: name.to_owned(),
        description: description.to_owned(),
        weight,
        closet_category: ClosetPlace::Existing(closet_category),
    }
}

/// The form of the edit dialog that writes every field of `item`.
pub(super) fn draft_of(item: &Item) -> ItemDraft {
    draft(
        &item.name,
        &item.description,
        item.weight,
        item.closet_category,
    )
}

/// Gives the ids of the rows of a category in their order.
pub(super) fn row_ids(category: &Category) -> Vec<RowId> {
    category.rows.iter().map(|row| row.id).collect()
}

/// Gives the positions of the rows of a category in their order.
pub(super) fn row_positions(category: &Category) -> Vec<u32> {
    category.rows.iter().map(|row| row.position).collect()
}

/// Gives the dense positions `0..count` that every order must have.
pub(super) fn dense(count: u32) -> Vec<u32> {
    (0..count).collect()
}
