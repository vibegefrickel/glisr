//! The edits of the closet: its categories and its items.

use anyhow::Result;
use rusqlite::{Connection, OptionalExtension};

use super::positions::{CLOSET_CATEGORIES, ITEMS, ROWS};
use super::{Store, ensure_exists, expect_changed, lookup, now};
use crate::model::{ClosetCategoryId, Grams, Item, ItemId};

/// The closet category that takes the items of a removed closet category.
const FALLBACK_CATEGORY: &str = "Miscellaneous";

impl Store {
    /// Adds a closet category at the end, so the maintainer can sort items into it.
    pub(crate) fn add_closet_category(&self, name: &str) -> Result<ClosetCategoryId> {
        self.edit(|connection| insert_closet_category(connection, name))
    }

    /// Renames a closet category. A name that exists already is an error, because names are
    /// unique without regard to case.
    pub(crate) fn rename_closet_category(&self, id: ClosetCategoryId, name: &str) -> Result<()> {
        self.edit(|connection| {
            let changed = connection.execute(
                "UPDATE closet_categories SET name = ?1 WHERE id = ?2",
                (name, id.0),
            )?;
            expect_changed(changed, &format!("closet category {}", id.0))
        })
    }

    /// Removes a closet category. Its items move to `Miscellaneous`, which the store creates
    /// when it is missing.
    pub(crate) fn remove_closet_category(&self, id: ClosetCategoryId) -> Result<()> {
        self.edit(|connection| {
            ensure_exists(connection, "closet_categories", id.0, "closet category")?;
            let has_items: bool = connection.query_row(
                "SELECT EXISTS(SELECT 1 FROM items WHERE closet_category_id = ?1)",
                [id.0],
                |row| row.get(0),
            )?;
            if has_items {
                let fallback = fallback_category(connection)?;
                anyhow::ensure!(
                    fallback != id.0,
                    "the closet category {FALLBACK_CATEGORY} keeps its items, move them first"
                );
                reassign_items(connection, id.0, fallback)?;
            }
            delete_closet_category(connection, id.0)
        })
    }

    /// Merges a closet category into another one. Every item moves, then the category goes away.
    pub(crate) fn merge_closet_category(
        &self,
        from: ClosetCategoryId,
        into: ClosetCategoryId,
    ) -> Result<()> {
        anyhow::ensure!(from != into, "cannot merge a closet category into itself");
        self.edit(|connection| {
            ensure_exists(connection, "closet_categories", from.0, "closet category")?;
            ensure_exists(connection, "closet_categories", into.0, "closet category")?;
            reassign_items(connection, from.0, into.0)?;
            delete_closet_category(connection, from.0)
        })
    }

    /// Adds an item to the closet, so a list can use it. The TUI uses `add_item_from`. The tests
    /// build their closet with this method.
    #[cfg(test)]
    pub(crate) fn add_item(
        &self,
        name: &str,
        description: &str,
        weight: Grams,
        closet_category: ClosetCategoryId,
    ) -> Result<ItemId> {
        self.edit(|connection| insert_item(connection, name, description, weight, closet_category))
    }

    /// Writes every field of an item, because the edit dialog saves all fields at once. An item
    /// in a new closet category goes to its end. The TUI uses `update_item_from`.
    #[cfg(test)]
    pub(crate) fn update_item(&self, item: &Item) -> Result<()> {
        self.edit(|connection| write_item(connection, item))
    }

    /// Removes an item and all its rows, so no row points to a missing item.
    pub(crate) fn remove_item(&self, id: ItemId) -> Result<()> {
        self.edit(|connection| {
            let closet_category = item_closet_category(connection, id)?;
            let categories = categories_of_rows(connection, id.0)?;
            connection.execute("DELETE FROM rows WHERE item_id = ?1", [id.0])?;
            let changed = connection.execute("DELETE FROM items WHERE id = ?1", [id.0])?;
            expect_changed(changed, &format!("item {}", id.0))?;
            for category in categories {
                ROWS.compact(connection, Some(category))?;
            }
            ITEMS.compact(connection, Some(closet_category))
        })
    }

    /// Moves an item to the end of another closet category, so the closet stays sorted. The rows
    /// of the item stay where they are.
    pub(crate) fn move_item(&self, id: ItemId, closet_category: ClosetCategoryId) -> Result<()> {
        self.edit(|connection| {
            relocate_item(connection, id, closet_category)?;
            let changed = connection.execute(
                "UPDATE items SET updated_at = ?1 WHERE id = ?2",
                (now(), id.0),
            )?;
            expect_changed(changed, &format!("item {}", id.0))
        })
    }

    /// Moves an item to a new position inside its closet category and renumbers the others.
    pub(crate) fn reorder_item(&self, id: ItemId, position: u32) -> Result<()> {
        self.edit(|connection| {
            let closet_category = item_closet_category(connection, id)?;
            ITEMS.place(connection, Some(closet_category), id.0, position)
        })
    }

    /// Moves a closet category to a new position and renumbers the others.
    pub(crate) fn reorder_closet_category(
        &self,
        id: ClosetCategoryId,
        position: u32,
    ) -> Result<()> {
        self.edit(|connection| {
            ensure_exists(connection, "closet_categories", id.0, "closet category")?;
            CLOSET_CATEGORIES.place(connection, None, id.0, position)
        })
    }

    /// Merges an item into another one. Every row moves, then the item goes away.
    pub(crate) fn merge_item(&self, from: ItemId, into: ItemId) -> Result<()> {
        anyhow::ensure!(from != into, "cannot merge an item into itself");
        self.edit(|connection| {
            ensure_exists(connection, "items", into.0, "item")?;
            let closet_category = item_closet_category(connection, from)?;
            connection.execute(
                "UPDATE rows SET item_id = ?1 WHERE item_id = ?2",
                (into.0, from.0),
            )?;
            connection.execute("DELETE FROM items WHERE id = ?1", [from.0])?;
            ITEMS.compact(connection, Some(closet_category))
        })
    }
}

/// Inserts an item at the end of its closet category and gives back its id. The import calls
/// it too, inside its own transaction.
pub(super) fn insert_item(
    connection: &Connection,
    name: &str,
    description: &str,
    weight: Grams,
    closet_category: ClosetCategoryId,
) -> Result<ItemId> {
    let timestamp = now();
    let position = ITEMS.next_position(connection, Some(closet_category.0))?;
    connection.execute(
        "INSERT INTO items
             (name, description, weight_g, closet_category_id, position, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
        (
            name,
            description,
            weight.value(),
            closet_category.0,
            position,
            &timestamp,
        ),
    )?;
    Ok(ItemId(connection.last_insert_rowid()))
}

/// `update_item` on the connection of a transaction.
pub(super) fn write_item(connection: &Connection, item: &Item) -> Result<()> {
    relocate_item(connection, item.id, item.closet_category)?;
    let changed = connection.execute(
        "UPDATE items
         SET name = ?1, description = ?2, weight_g = ?3, closet_category_id = ?4,
             updated_at = ?5
         WHERE id = ?6",
        (
            &item.name,
            &item.description,
            item.weight.value(),
            item.closet_category.0,
            now(),
            item.id.0,
        ),
    )?;
    expect_changed(changed, &format!("item {}", item.id.0))
}

/// Inserts a closet category at the end and gives back its id.
pub(super) fn insert_closet_category(
    connection: &Connection,
    name: &str,
) -> Result<ClosetCategoryId> {
    let position = CLOSET_CATEGORIES.next_position(connection, None)?;
    connection.execute(
        "INSERT INTO closet_categories (name, position) VALUES (?1, ?2)",
        (name, position),
    )?;
    Ok(ClosetCategoryId(connection.last_insert_rowid()))
}

/// Finds the fallback closet category and creates it when it is missing.
fn fallback_category(connection: &Connection) -> Result<i64> {
    let existing = connection
        .query_row(
            "SELECT id FROM closet_categories WHERE name = ?1",
            [FALLBACK_CATEGORY],
            |row| row.get(0),
        )
        .optional()?;
    match existing {
        Some(id) => Ok(id),
        None => Ok(insert_closet_category(connection, FALLBACK_CATEGORY)?.0),
    }
}

/// Moves every item of one closet category to the end of another one, in their order.
fn reassign_items(connection: &Connection, from: i64, into: i64) -> Result<()> {
    let offset = ITEMS.next_position(connection, Some(into))?;
    connection.execute(
        "UPDATE items SET closet_category_id = ?1, position = position + ?2, updated_at = ?3
         WHERE closet_category_id = ?4",
        (into, offset, now(), from),
    )?;
    ITEMS.compact(connection, Some(into))
}

/// Puts an item at the end of a new closet category and closes the gap in the old one. An item
/// that keeps its closet category keeps its place.
fn relocate_item(
    connection: &Connection,
    id: ItemId,
    closet_category: ClosetCategoryId,
) -> Result<()> {
    let old = item_closet_category(connection, id)?;
    if old == closet_category.0 {
        return Ok(());
    }
    ensure_exists(
        connection,
        "closet_categories",
        closet_category.0,
        "closet category",
    )?;
    let position = ITEMS.next_position(connection, Some(closet_category.0))?;
    connection.execute(
        "UPDATE items SET closet_category_id = ?1, position = ?2 WHERE id = ?3",
        (closet_category.0, position, id.0),
    )?;
    ITEMS.compact(connection, Some(old))
}

/// Finds the closet category of an item, because the order of the items is per closet category.
fn item_closet_category(connection: &Connection, id: ItemId) -> Result<i64> {
    lookup(
        connection,
        "SELECT closet_category_id FROM items WHERE id = ?1",
        id.0,
        "item",
    )
}

/// Deletes an empty closet category and closes the gap in the order.
fn delete_closet_category(connection: &Connection, id: i64) -> Result<()> {
    connection.execute("DELETE FROM closet_categories WHERE id = ?1", [id])?;
    CLOSET_CATEGORIES.compact(connection, None)
}

/// Lists the categories that hold a row of an item, so the caller can close the gaps later.
fn categories_of_rows(connection: &Connection, item: i64) -> Result<Vec<i64>> {
    let mut statement =
        connection.prepare("SELECT DISTINCT category_id FROM rows WHERE item_id = ?1")?;
    let categories = statement
        .query_map([item], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(categories)
}
