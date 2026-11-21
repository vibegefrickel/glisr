//! The edits of the rows: the items of a list with their quantity and flags.

use anyhow::Result;
use rusqlite::Connection;

use super::positions::ROWS;
use super::{Store, ensure_exists, expect_changed, lookup};
use crate::model::{CategoryId, Flags, ItemId, RowId};

impl Store {
    /// Adds a row at the end of a category, with quantity 1 and no flag. The TUI uses
    /// `add_row_in`. The tests build their lists with this method.
    #[cfg(test)]
    pub(crate) fn add_row(&self, category: CategoryId, item: ItemId) -> Result<RowId> {
        self.edit(|connection| add_row_on(connection, category, item))
    }

    /// Puts a row at `position` of a category with its quantity and flags, for `p` and `P` of
    /// the buffer. A position past the end means the end. The TUI uses `put_row_in`.
    #[cfg(test)]
    pub(crate) fn put_row(
        &self,
        category: CategoryId,
        item: ItemId,
        qty: u32,
        flags: Flags,
        position: u32,
    ) -> Result<RowId> {
        self.edit(|connection| put_row_on(connection, category, item, qty, flags, position))
    }

    /// Sets the quantity of a row. Quantity 0 is valid and counts 0 g.
    pub(crate) fn set_qty(&self, id: RowId, qty: u32) -> Result<()> {
        self.edit(|connection| {
            let changed =
                connection.execute("UPDATE rows SET qty = ?1 WHERE id = ?2", (qty, id.0))?;
            expect_changed(changed, &format!("row {}", id.0))
        })
    }

    /// Sets the seven flags of a row at once, because the flag keys toggle one flag and keep the
    /// others.
    pub(crate) fn set_flags(&self, id: RowId, flags: Flags) -> Result<()> {
        self.edit(|connection| {
            let changed = connection.execute(
                "UPDATE rows
                 SET worn = ?1, consumable = ?2, partner = ?3, undecided = ?4, reweigh = ?5,
                     luxury = ?6, review = ?7
                 WHERE id = ?8",
                (
                    flags.worn,
                    flags.consumable,
                    flags.partner,
                    flags.undecided,
                    flags.reweigh,
                    flags.luxury,
                    flags.review,
                    id.0,
                ),
            )?;
            expect_changed(changed, &format!("row {}", id.0))
        })
    }

    /// Moves a row to a new position inside its category and renumbers the others. The TUI uses
    /// `move_row_to_category` with the category of the row.
    #[cfg(test)]
    pub(crate) fn move_row(&self, id: RowId, position: u32) -> Result<()> {
        self.edit(|connection| {
            let category = row_category(connection, id)?;
            ROWS.place(connection, Some(category), id.0, position)
        })
    }

    /// Moves a row to a position in another category and renumbers both categories.
    pub(crate) fn move_row_to_category(
        &self,
        id: RowId,
        category: CategoryId,
        position: u32,
    ) -> Result<()> {
        self.edit(|connection| {
            ensure_exists(connection, "categories", category.0, "category")?;
            let old = row_category(connection, id)?;
            connection.execute(
                "UPDATE rows SET category_id = ?1 WHERE id = ?2",
                (category.0, id.0),
            )?;
            ROWS.compact(connection, Some(old))?;
            ROWS.place(connection, Some(category.0), id.0, position)
        })
    }

    /// Removes a row from its list and closes the gap in its category.
    pub(crate) fn remove_row(&self, id: RowId) -> Result<()> {
        self.edit(|connection| {
            let category = row_category(connection, id)?;
            connection.execute("DELETE FROM rows WHERE id = ?1", [id.0])?;
            ROWS.compact(connection, Some(category))
        })
    }
}

/// Inserts a row at the end of a category and gives back its id. The import calls it too,
/// inside its own transaction.
/// `add_row` on the connection of a transaction.
pub(super) fn add_row_on(
    connection: &Connection,
    category: CategoryId,
    item: ItemId,
) -> Result<RowId> {
    ensure_exists(connection, "categories", category.0, "category")?;
    ensure_exists(connection, "items", item.0, "item")?;
    insert_row(connection, category, item, 1, Flags::default())
}

/// `put_row` on the connection of a transaction.
pub(super) fn put_row_on(
    connection: &Connection,
    category: CategoryId,
    item: ItemId,
    qty: u32,
    flags: Flags,
    position: u32,
) -> Result<RowId> {
    ensure_exists(connection, "categories", category.0, "category")?;
    ensure_exists(connection, "items", item.0, "item")?;
    let id = insert_row(connection, category, item, qty, flags)?;
    ROWS.place(connection, Some(category.0), id.0, position)?;
    Ok(id)
}

pub(super) fn insert_row(
    connection: &Connection,
    category: CategoryId,
    item: ItemId,
    qty: u32,
    flags: Flags,
) -> Result<RowId> {
    let position = ROWS.next_position(connection, Some(category.0))?;
    connection.execute(
        "INSERT INTO rows
             (category_id, item_id, position, qty, worn, consumable, partner, undecided,
              reweigh, luxury, review)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        (
            category.0,
            item.0,
            position,
            qty,
            flags.worn,
            flags.consumable,
            flags.partner,
            flags.undecided,
            flags.reweigh,
            flags.luxury,
            flags.review,
        ),
    )?;
    Ok(RowId(connection.last_insert_rowid()))
}

/// Finds the category of a row, because the order of the rows is per category.
fn row_category(connection: &Connection, id: RowId) -> Result<i64> {
    lookup(
        connection,
        "SELECT category_id FROM rows WHERE id = ?1",
        id.0,
        "row",
    )
}
