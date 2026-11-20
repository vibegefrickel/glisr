//! The import of one list. The whole file is one transaction, so an error leaves the database
//! as it was.

use std::collections::HashMap;

use anyhow::Result;
use rusqlite::Connection;

use super::Store;
use super::items::{insert_closet_category, insert_item};
use super::lists::{insert_category, insert_list};
use super::rows::insert_row;
use crate::model::{
    CategoryId, ClosetCategoryId, Flags, Grams, ImportReport, ImportRow, ItemId, ListId,
};

/// The closet category of the items that an import creates. The user sorts them from there.
pub(crate) const UNSORTED_CATEGORY: &str = "Unsorted";

impl Store {
    /// Creates a list from the rows of a file and links each row to a closet item. A row that
    /// matches no item creates one. The method needs its own transaction, because the import
    /// makes many edits that must stand or fall together.
    pub(crate) fn import_list(&self, name: &str, rows: &[ImportRow]) -> Result<ImportReport> {
        self.edit(|connection| Importer::new(connection)?.run(name, rows))
    }
}

/// The lookup tables of one import. The keys of the categories ignore the case.
struct Importer<'a> {
    connection: &'a Connection,
    closet_categories: HashMap<String, ClosetCategoryId>,
    items: HashMap<(String, u32), ItemId>,
    categories: HashMap<String, CategoryId>,
    report: ImportReport,
}

impl<'a> Importer<'a> {
    /// Reads the closet once, so each row of the file needs no query to find its match.
    fn new(connection: &'a Connection) -> Result<Self> {
        let mut closet_categories = HashMap::new();
        let mut statement =
            connection.prepare("SELECT id, name FROM closet_categories ORDER BY position, id")?;
        for entry in statement.query_map([], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
        })? {
            let (id, name) = entry?;
            closet_categories
                .entry(name.to_lowercase())
                .or_insert(ClosetCategoryId(id));
        }
        let mut items = HashMap::new();
        let mut statement =
            connection.prepare("SELECT id, name, weight_g FROM items ORDER BY id")?;
        let entries = statement.query_map([], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, u32>(2)?,
            ))
        })?;
        for entry in entries {
            let (id, name, grams) = entry?;
            items
                .entry((name.trim().to_owned(), grams))
                .or_insert(ItemId(id));
        }
        Ok(Self {
            connection,
            closet_categories,
            items,
            categories: HashMap::new(),
            report: ImportReport {
                list: ListId(0),
                rows: 0,
                categories: 0,
                new_items: 0,
                linked: 0,
            },
        })
    }

    /// Adds the list, then each row in the order of the file.
    fn run(mut self, name: &str, rows: &[ImportRow]) -> Result<ImportReport> {
        let list = insert_list(self.connection, name)?;
        self.report.list = list;
        for row in rows {
            let item = self.item_for(row)?;
            let category = self.category_for(list, &row.category)?;
            self.add_row(category, item, row)?;
            self.report.rows += 1;
        }
        self.report.categories = self.categories.len();
        Ok(self.report)
    }

    /// Finds the closet item with the trimmed name and the grams of the row, or creates it.
    fn item_for(&mut self, row: &ImportRow) -> Result<ItemId> {
        let key = (row.name.trim().to_owned(), row.weight.value());
        if let Some(&id) = self.items.get(&key) {
            self.report.linked += 1;
            return Ok(id);
        }
        let closet_category = self.unsorted()?;
        let id = insert_item(
            self.connection,
            &key.0,
            &row.description,
            Grams::new(key.1),
            closet_category,
        )?;
        self.items.insert(key, id);
        self.report.new_items += 1;
        Ok(id)
    }

    /// Finds the closet category `Unsorted`, or creates it at the end. A list category names a
    /// place or a function in one list, not a kind of gear, so a new item waits there until the
    /// user sorts it.
    fn unsorted(&mut self) -> Result<ClosetCategoryId> {
        let key = UNSORTED_CATEGORY.to_lowercase();
        if let Some(&id) = self.closet_categories.get(&key) {
            return Ok(id);
        }
        let id = insert_closet_category(self.connection, UNSORTED_CATEGORY)?;
        self.closet_categories.insert(key, id);
        Ok(id)
    }

    /// Finds the category of the new list with the name, or creates it at the end.
    fn category_for(&mut self, list: ListId, name: &str) -> Result<CategoryId> {
        let key = name.trim().to_lowercase();
        if let Some(&id) = self.categories.get(&key) {
            return Ok(id);
        }
        let id = insert_category(self.connection, list, name.trim())?;
        self.categories.insert(key, id);
        Ok(id)
    }

    /// Adds a row at the end of its category.
    fn add_row(&self, category: CategoryId, item: ItemId, row: &ImportRow) -> Result<()> {
        let flags = Flags {
            worn: row.worn,
            consumable: row.consumable,
            ..Flags::default()
        };
        insert_row(self.connection, category, item, row.qty, flags)?;
        Ok(())
    }
}
