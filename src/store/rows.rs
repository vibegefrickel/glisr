//! The edits of the rows: the items of a list with their quantity and flags.

use anyhow::Result;
use rusqlite::Connection;

use super::positions::ROWS;
use super::{Store, ensure_exists, expect_changed, lookup};
use crate::model::{CategoryId, Flags, ItemId, RowId};

impl Store {
    /// Adds a row at the end of a category, with quantity 1 and no flag.
    pub(crate) fn add_row(&self, category: CategoryId, item: ItemId) -> Result<RowId> {
        self.edit(|connection| {
            ensure_exists(connection, "categories", category.0, "category")?;
            ensure_exists(connection, "items", item.0, "item")?;
            let position = ROWS.next_position(connection, Some(category.0))?;
            connection.execute(
                "INSERT INTO rows (category_id, item_id, position) VALUES (?1, ?2, ?3)",
                (category.0, item.0, position),
            )?;
            Ok(RowId(connection.last_insert_rowid()))
        })
    }

    /// Sets the quantity of a row. Quantity 0 is valid and counts 0 g.
    pub(crate) fn set_qty(&self, id: RowId, qty: u32) -> Result<()> {
        self.edit(|connection| {
            let changed =
                connection.execute("UPDATE rows SET qty = ?1 WHERE id = ?2", (qty, id.0))?;
            expect_changed(changed, &format!("row {}", id.0))
        })
    }

    /// Sets the six flags of a row at once, because the flag keys toggle one flag and keep the
    /// others.
    pub(crate) fn set_flags(&self, id: RowId, flags: Flags) -> Result<()> {
        self.edit(|connection| {
            let changed = connection.execute(
                "UPDATE rows
                 SET worn = ?1, consumable = ?2, partner = ?3, undecided = ?4, reweigh = ?5,
                     luxury = ?6
                 WHERE id = ?7",
                (
                    flags.worn,
                    flags.consumable,
                    flags.partner,
                    flags.undecided,
                    flags.reweigh,
                    flags.luxury,
                    id.0,
                ),
            )?;
            expect_changed(changed, &format!("row {}", id.0))
        })
    }

    /// Moves a row to a new position inside its category and renumbers the others.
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

/// Finds the category of a row, because the order of the rows is per category.
fn row_category(connection: &Connection, id: RowId) -> Result<i64> {
    lookup(
        connection,
        "SELECT category_id FROM rows WHERE id = ?1",
        id.0,
        "row",
    )
}
