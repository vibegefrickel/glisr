//! The edits of the lists and of the categories inside a list.

use anyhow::{Context, Result};
use rusqlite::Connection;

use super::adventures::{Shown, ensure_shown};
use super::positions::{CATEGORIES, LISTS};
use super::{Store, ensure_exists, expect_changed, lookup, now};
use crate::model::{Activity, CategoryId, ListId, ListKind};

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

    /// Sets or clears the star of a list, so the lists that the maintainer uses most stay easy to
    /// find.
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

    /// Marks a list as a template for the Packing list box of the Routes tab, or as a trip list.
    pub(crate) fn set_template(&self, id: ListId, template: bool) -> Result<()> {
        self.edit(|connection| {
            let changed = connection.execute(
                "UPDATE lists SET template = ?1, updated_at = ?2 WHERE id = ?3",
                (template, now(), id.0),
            )?;
            expect_changed(changed, &format!("list {}", id.0))
        })
    }

    /// `U`: takes the mark `packed` from every row of a list, so the list is ready for the next
    /// trip.
    pub(crate) fn unpack_list(&self, id: ListId) -> Result<()> {
        self.edit(|connection| {
            ensure_exists(connection, "lists", id.0, "list")?;
            connection.execute(
                "UPDATE rows SET packed = 0
                 WHERE category_id IN (SELECT id FROM categories WHERE list_id = ?1)",
                [id.0],
            )?;
            Ok(())
        })
    }

    /// The Packing list box of the Routes tab: copies a list with its description, categories and
    /// rows under `name`, and links the copy to the adventure. The copy takes its kind from the
    /// activity of the adventure. The copy has no star, is no template, and has no packed row. The
    /// links of the list stay with the original.
    pub(crate) fn copy_list_to_adventure(
        &self,
        list: ListId,
        name: &str,
        adventure: impl Into<Shown>,
    ) -> Result<ListId> {
        self.edit(|connection| {
            ensure_exists(connection, "lists", list.0, "list")?;
            let adventure = ensure_shown(connection, adventure.into())?;
            ensure_exists(connection, "adventures", adventure.0, "the adventure")?;
            let activity: String = connection.query_row(
                "SELECT activity FROM adventures WHERE id = ?1",
                [adventure.0],
                |row| row.get(0),
            )?;
            let kind = Activity::from_key(&activity)
                .with_context(|| {
                    format!("the adventure {} has the activity {activity}", adventure.0)
                })?
                .list_kind();
            let copy = insert_list(connection, name)?;
            connection.execute(
                "UPDATE lists
                 SET (description, kind, template) =
                     (SELECT description, ?3, 0 FROM lists WHERE id = ?2)
                 WHERE id = ?1",
                (copy.0, list.0, kind.key()),
            )?;
            copy_categories(connection, list, copy)?;
            let changed = connection.execute(
                "UPDATE adventures SET list_id = ?1, updated_at = ?2 WHERE id = ?3",
                (copy.0, now(), adventure.0),
            )?;
            expect_changed(changed, &format!("the adventure {}", adventure.0))?;
            Ok(copy)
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

/// Inserts an empty list at the end, with the template mark of its name, and gives back its id.
/// The import calls it too, inside its own transaction.
pub(super) fn insert_list(connection: &Connection, name: &str) -> Result<ListId> {
    let position = LISTS.next_position(connection, None)?;
    let timestamp = now();
    connection.execute(
        "INSERT INTO lists (name, template, position, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?4)",
        (name, is_template_name(name), position, &timestamp),
    )?;
    Ok(ListId(connection.last_insert_rowid()))
}

/// A list whose name holds no year from 1900 to 2099 is a template, because a trip list names
/// its date. The migration, `a` and the import share this rule.
pub(super) fn is_template_name(name: &str) -> bool {
    !name.as_bytes().windows(4).any(|window| {
        window.iter().all(u8::is_ascii_digit)
            && (window.starts_with(b"19") || window.starts_with(b"20"))
    })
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

/// Copies each category of `from` with its rows into `into`, in the same order. Each row keeps
/// its `qty` and its flags, without the mark `packed`.
fn copy_categories(connection: &Connection, from: ListId, into: ListId) -> Result<()> {
    let mut statement = connection.prepare(
        "SELECT id, name, position FROM categories WHERE list_id = ?1 ORDER BY position",
    )?;
    let categories = statement
        .query_map([from.0], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, u32>(2)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for (id, name, position) in categories {
        connection.execute(
            "INSERT INTO categories (list_id, name, position) VALUES (?1, ?2, ?3)",
            (into.0, &name, position),
        )?;
        connection.execute(
            "INSERT INTO rows
                 (category_id, item_id, position, qty, worn, consumable, partner, undecided,
                  reweigh, luxury, review, packed)
             SELECT ?1, item_id, position, qty, worn, consumable, partner, undecided, reweigh,
                  luxury, review, 0
             FROM rows WHERE category_id = ?2",
            (connection.last_insert_rowid(), id),
        )?;
    }
    Ok(())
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
