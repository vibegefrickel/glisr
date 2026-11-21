//! The edits of the lists and of the categories inside a list.

use anyhow::Result;
use rusqlite::Connection;

use super::positions::{CATEGORIES, LISTS};
use super::{Store, ensure_exists, expect_changed, lookup, now};
use crate::model::{CategoryId, ListId, ListKind};

impl Store {
    /// Adds an empty list at the end of the lists.
    pub(crate) fn add_list(&self, name: &str) -> Result<ListId> {
        self.edit(|connection| insert_list(connection, name))
    }

    /// Renames a list, so the maintainer can fix a name that the import made.
    pub(crate) fn rename_list(&self, id: ListId, name: &str) -> Result<()> {
        self.edit(|connection| {
            let changed = connection.execute(
                "UPDATE lists SET name = ?1, updated_at = ?2 WHERE id = ?3",
                (name, now(), id.0),
            )?;
            expect_changed(changed, &format!("list {}", id.0))
        })
    }

    /// Sets the free text of a list, because the import cannot read one.
    pub(crate) fn describe_list(&self, id: ListId, description: &str) -> Result<()> {
        self.edit(|connection| {
            let changed = connection.execute(
                "UPDATE lists SET description = ?1, updated_at = ?2 WHERE id = ?3",
                (description, now(), id.0),
            )?;
            expect_changed(changed, &format!("list {}", id.0))
        })
    }

    /// Sets or clears the star of a list, so the lists that the maintainer uses most stay easy to find.
    pub(crate) fn star_list(&self, id: ListId, starred: bool) -> Result<()> {
        self.edit(|connection| {
            let changed = connection.execute(
                "UPDATE lists SET starred = ?1, updated_at = ?2 WHERE id = ?3",
                (starred, now(), id.0),
            )?;
            expect_changed(changed, &format!("list {}", id.0))
        })
    }

    /// Sets the kind of a list, so the list shows the icon of its use or its season.
    pub(crate) fn set_list_kind(&self, id: ListId, kind: ListKind) -> Result<()> {
        self.edit(|connection| {
            let changed = connection.execute(
                "UPDATE lists SET kind = ?1, updated_at = ?2 WHERE id = ?3",
                (kind.key(), now(), id.0),
            )?;
            expect_changed(changed, &format!("list {}", id.0))
        })
    }

    /// Removes a list. SQLite removes its categories and rows with it.
    pub(crate) fn remove_list(&self, id: ListId) -> Result<()> {
        self.edit(|connection| {
            let changed = connection.execute("DELETE FROM lists WHERE id = ?1", [id.0])?;
            expect_changed(changed, &format!("list {}", id.0))?;
            LISTS.compact(connection, None)
        })
    }

    /// Moves a list to a new position and renumbers the other lists.
    pub(crate) fn reorder_list(&self, id: ListId, position: u32) -> Result<()> {
        self.edit(|connection| {
            ensure_exists(connection, "lists", id.0, "list")?;
            LISTS.place(connection, None, id.0, position)
        })
    }

    /// Adds an empty category at the end of a list.
    pub(crate) fn add_category(&self, list: ListId, name: &str) -> Result<CategoryId> {
        self.edit(|connection| {
            ensure_exists(connection, "lists", list.0, "list")?;
            insert_category(connection, list, name)
        })
    }

    /// Renames a category of a list, so the maintainer can tidy the names that the import made.
    pub(crate) fn rename_category(&self, id: CategoryId, name: &str) -> Result<()> {
        self.edit(|connection| {
            let changed = connection.execute(
                "UPDATE categories SET name = ?1 WHERE id = ?2",
                (name, id.0),
            )?;
            expect_changed(changed, &format!("category {}", id.0))
        })
    }

    /// Moves a category to a new position inside its list and renumbers the others.
    pub(crate) fn reorder_category(&self, id: CategoryId, position: u32) -> Result<()> {
        self.edit(|connection| {
            let list = category_list(connection, id)?;
            CATEGORIES.place(connection, Some(list), id.0, position)
        })
    }

    /// Removes a category of a list. SQLite removes its rows with it.
    pub(crate) fn remove_category(&self, id: CategoryId) -> Result<()> {
        self.edit(|connection| {
            let list = category_list(connection, id)?;
            connection.execute("DELETE FROM categories WHERE id = ?1", [id.0])?;
            CATEGORIES.compact(connection, Some(list))
        })
    }
}

/// Inserts an empty list at the end and gives back its id. The import calls it too, inside its
/// own transaction.
pub(super) fn insert_list(connection: &Connection, name: &str) -> Result<ListId> {
    let position = LISTS.next_position(connection, None)?;
    let timestamp = now();
    connection.execute(
        "INSERT INTO lists (name, position, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?3)",
        (name, position, &timestamp),
    )?;
    Ok(ListId(connection.last_insert_rowid()))
}

/// Inserts an empty category at the end of a list and gives back its id. The import calls it
/// too, inside its own transaction.
pub(super) fn insert_category(
    connection: &Connection,
    list: ListId,
    name: &str,
) -> Result<CategoryId> {
    let position = CATEGORIES.next_position(connection, Some(list.0))?;
    connection.execute(
        "INSERT INTO categories (list_id, name, position) VALUES (?1, ?2, ?3)",
        (list.0, name, position),
    )?;
    Ok(CategoryId(connection.last_insert_rowid()))
}

/// Finds the list of a category, because the order of the categories is per list.
fn category_list(connection: &Connection, id: CategoryId) -> Result<i64> {
    lookup(
        connection,
        "SELECT list_id FROM categories WHERE id = ?1",
        id.0,
        "category",
    )
}
