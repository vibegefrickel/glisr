//! The edits of the links of a list.

use anyhow::Result;
use rusqlite::Connection;

use super::positions::LINKS;
use super::{Store, ensure_exists, expect_changed, lookup};
use crate::model::{LinkId, ListId};

impl Store {
    /// Adds a link at the end of the links of a list.
    pub(crate) fn add_link(&self, list: ListId, label: &str, url: &str) -> Result<LinkId> {
        self.edit(|connection| {
            ensure_exists(connection, "lists", list.0, "list")?;
            let position = LINKS.next_position(connection, Some(list.0))?;
            connection.execute(
                "INSERT INTO list_links (list_id, position, label, url) VALUES (?1, ?2, ?3, ?4)",
                (list.0, position, label, url),
            )?;
            Ok(LinkId(connection.last_insert_rowid()))
        })
    }

    /// Sets the label and the URL of a link, so the maintainer can fix a typo.
    pub(crate) fn update_link(&self, id: LinkId, label: &str, url: &str) -> Result<()> {
        self.edit(|connection| {
            let changed = connection.execute(
                "UPDATE list_links SET label = ?1, url = ?2 WHERE id = ?3",
                (label, url, id.0),
            )?;
            expect_changed(changed, &format!("link {}", id.0))
        })
    }

    /// Moves a link to a new position inside its list and renumbers the others.
    pub(crate) fn reorder_link(&self, id: LinkId, position: u32) -> Result<()> {
        self.edit(|connection| {
            let list = link_list(connection, id)?;
            LINKS.place(connection, Some(list), id.0, position)
        })
    }

    /// Removes a link and closes the gap in the order of its list.
    pub(crate) fn remove_link(&self, id: LinkId) -> Result<()> {
        self.edit(|connection| {
            let list = link_list(connection, id)?;
            connection.execute("DELETE FROM list_links WHERE id = ?1", [id.0])?;
            LINKS.compact(connection, Some(list))
        })
    }
}

/// Finds the list of a link, because the order of the links is per list.
fn link_list(connection: &Connection, id: LinkId) -> Result<i64> {
    lookup(
        connection,
        "SELECT list_id FROM list_links WHERE id = ?1",
        id.0,
        "link",
    )
}
