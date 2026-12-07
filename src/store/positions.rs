//! The order of siblings. Every `position` column counts from 0 without gaps inside its parent.
//! Each edit that adds, moves or removes a sibling calls one function of this file.

use anyhow::Result;
use rusqlite::{Connection, params_from_iter};

/// One table with a `position` column and the column that names its parent, if it has one.
#[derive(Debug, Clone, Copy)]
pub(super) struct Siblings {
    pub(super) table: &'static str,
    pub(super) parent_column: Option<&'static str>,
}

/// The closet categories have no parent, glisr orders all of them together.
pub(super) const CLOSET_CATEGORIES: Siblings = Siblings {
    table: "closet_categories",
    parent_column: None,
};

/// The items of one closet category.
pub(super) const ITEMS: Siblings = Siblings {
    table: "items",
    parent_column: Some("closet_category_id"),
};

/// The lists have no parent.
pub(super) const LISTS: Siblings = Siblings {
    table: "lists",
    parent_column: None,
};

/// The categories of one list.
pub(super) const CATEGORIES: Siblings = Siblings {
    table: "categories",
    parent_column: Some("list_id"),
};

/// The links of one list.
pub(super) const LINKS: Siblings = Siblings {
    table: "list_links",
    parent_column: Some("list_id"),
};

/// The places of the Weather tab have no parent.
pub(super) const PLACES: Siblings = Siblings {
    table: "places",
    parent_column: None,
};

/// The links of one adventure.
pub(super) const ADVENTURE_LINKS: Siblings = Siblings {
    table: "adventure_links",
    parent_column: Some("adventure_id"),
};

/// The rows of one category.
pub(super) const ROWS: Siblings = Siblings {
    table: "rows",
    parent_column: Some("category_id"),
};

impl Siblings {
    /// Lists the ids of the siblings in their order, because every other step works on this list.
    fn ids(self, connection: &Connection, parent: Option<i64>) -> Result<Vec<i64>> {
        let filter = self
            .parent_column
            .map_or_default(|column| format!("WHERE {column} = ?1"));
        let mut statement = connection.prepare(&format!(
            "SELECT id FROM {} {filter} ORDER BY position, id",
            self.table
        ))?;
        let ids = statement
            .query_map(params_from_iter(parent), |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(ids)
    }

    /// Writes the dense positions, so the order in `ids` becomes the order in the table.
    fn write(self, connection: &Connection, ids: &[i64]) -> Result<()> {
        let mut statement = connection.prepare(&format!(
            "UPDATE {} SET position = ?1 WHERE id = ?2",
            self.table
        ))?;
        for (index, id) in ids.iter().enumerate() {
            statement.execute((i64::try_from(index)?, id))?;
        }
        Ok(())
    }

    /// Gives the position for a new sibling at the end.
    pub(super) fn next_position(self, connection: &Connection, parent: Option<i64>) -> Result<u32> {
        Ok(u32::try_from(self.ids(connection, parent)?.len())?)
    }

    /// Closes the gap that a removed or moved-away sibling leaves.
    pub(super) fn compact(self, connection: &Connection, parent: Option<i64>) -> Result<()> {
        let ids = self.ids(connection, parent)?;
        self.write(connection, &ids)
    }

    /// Puts one sibling at `position` and shifts the others. A position past the end means the
    /// end. The sibling must already belong to `parent`.
    pub(super) fn place(
        self,
        connection: &Connection,
        parent: Option<i64>,
        id: i64,
        position: u32,
    ) -> Result<()> {
        let mut ids = self.ids(connection, parent)?;
        ids.retain(|other| *other != id);
        let index = usize::try_from(position)?.min(ids.len());
        ids.insert(index, id);
        self.write(connection, &ids)
    }
}
