//! The edits of the links of a list and of an adventure. Both tables have the same columns, so
//! one set of statements serves both. An edit of an adventure link also stamps `updated_at` of
//! its adventure.

use anyhow::Result;
use rusqlite::Connection;

use super::positions::{ADVENTURE_LINKS, LINKS, Siblings};
use super::{
    Store,
    adventures::{Shown, ensure_shown},
    ensure_exists, expect_changed, lookup, now,
};
use crate::model::{LinkId, ListId};

/// A table of links: its owner and the order of the links, which names the table and the column
/// of the owner.
#[derive(Debug, Clone, Copy)]
struct LinkTable {
    owner_table: &'static str,
    owner: &'static str,
    siblings: Siblings,
}

impl LinkTable {
    /// The table of the links.
    const fn table(self) -> &'static str {
        self.siblings.table
    }

    /// The column of the owner. Both link tables have one.
    fn owner_column(self) -> &'static str {
        self.siblings.parent_column.unwrap_or_default()
    }
}

/// The links of the lists of the Gear tab.
const LIST_LINKS: LinkTable = LinkTable {
    owner_table: "lists",
    owner: "list",
    siblings: LINKS,
};

/// The links of the adventures of the Routes tab.
const ADVENTURE_LINK_TABLE: LinkTable = LinkTable {
    owner_table: "adventures",
    owner: "the adventure",
    siblings: ADVENTURE_LINKS,
};

impl Store {
    /// Adds a link at the end of the links of a list.
    pub(crate) fn add_link(&self, list: ListId, label: &str, url: &str) -> Result<LinkId> {
        self.edit(|connection| insert(connection, LIST_LINKS, list.0, label, url))
    }

    /// Sets the label and the URL of a link, so the maintainer can fix a typo.
    pub(crate) fn update_link(&self, id: LinkId, label: &str, url: &str) -> Result<()> {
        self.edit(|connection| update(connection, LIST_LINKS, id, label, url))
    }

    /// Moves a link to a new position inside its list and renumbers the others.
    pub(crate) fn reorder_link(&self, id: LinkId, position: u32) -> Result<()> {
        self.edit(|connection| place(connection, LIST_LINKS, id, position).map(drop))
    }

    /// Removes a link and closes the gap in the order of its list.
    pub(crate) fn remove_link(&self, id: LinkId) -> Result<()> {
        self.edit(|connection| remove(connection, LIST_LINKS, id).map(drop))
    }

    /// Adds a link at the end of the links of an adventure.
    pub(crate) fn add_adventure_link(
        &self,
        adventure: impl Into<Shown>,
        label: &str,
        url: &str,
    ) -> Result<LinkId> {
        self.edit(|connection| {
            let adventure = ensure_shown(connection, adventure.into())?;
            let id = insert(connection, ADVENTURE_LINK_TABLE, adventure.0, label, url)?;
            touch(connection, adventure.0)?;
            Ok(id)
        })
    }

    /// Sets the label and the URL of a link of the shown adventure.
    pub(crate) fn update_adventure_link(
        &self,
        adventure: impl Into<Shown>,
        id: LinkId,
        label: &str,
        url: &str,
    ) -> Result<()> {
        self.edit(|connection| {
            let adventure = link_owner(connection, adventure.into(), id)?;
            update(connection, ADVENTURE_LINK_TABLE, id, label, url)?;
            touch(connection, adventure)
        })
    }

    /// Moves a link of the shown adventure to a new position and renumbers the others.
    pub(crate) fn reorder_adventure_link(
        &self,
        adventure: impl Into<Shown>,
        id: LinkId,
        position: u32,
    ) -> Result<()> {
        self.edit(|connection| {
            link_owner(connection, adventure.into(), id)?;
            let adventure = place(connection, ADVENTURE_LINK_TABLE, id, position)?;
            touch(connection, adventure)
        })
    }

    /// Removes a link of the shown adventure and closes the gap in the order of its links.
    pub(crate) fn remove_adventure_link(
        &self,
        adventure: impl Into<Shown>,
        id: LinkId,
    ) -> Result<()> {
        self.edit(|connection| {
            link_owner(connection, adventure.into(), id)?;
            let adventure = remove(connection, ADVENTURE_LINK_TABLE, id)?;
            touch(connection, adventure)
        })
    }
}

/// Makes sure that the link belongs to the shown adventure, because SQLite gives the id of a
/// removed link to the next new link. Gives the id of the adventure.
fn link_owner(connection: &Connection, shown: Shown, id: LinkId) -> Result<i64> {
    let adventure = ensure_shown(connection, shown)?;
    let owner = owner(connection, ADVENTURE_LINK_TABLE, id)?;
    anyhow::ensure!(
        owner == adventure.0,
        "the link {} belongs to another adventure",
        id.0
    );
    Ok(owner)
}

/// Inserts a link after the last link of its owner.
fn insert(
    connection: &Connection,
    links: LinkTable,
    owner: i64,
    label: &str,
    url: &str,
) -> Result<LinkId> {
    ensure_exists(connection, links.owner_table, owner, links.owner)?;
    let position = links.siblings.next_position(connection, Some(owner))?;
    connection.execute(
        &format!(
            "INSERT INTO {} ({}, position, label, url) VALUES (?1, ?2, ?3, ?4)",
            links.table(),
            links.owner_column()
        ),
        (owner, position, label, url),
    )?;
    Ok(LinkId(connection.last_insert_rowid()))
}

/// Sets the label and the URL of a link.
fn update(
    connection: &Connection,
    links: LinkTable,
    id: LinkId,
    label: &str,
    url: &str,
) -> Result<()> {
    let changed = connection.execute(
        &format!(
            "UPDATE {} SET label = ?1, url = ?2 WHERE id = ?3",
            links.table()
        ),
        (label, url, id.0),
    )?;
    expect_changed(changed, &format!("link {}", id.0))
}

/// Moves a link inside the links of its owner and returns the owner.
fn place(connection: &Connection, links: LinkTable, id: LinkId, position: u32) -> Result<i64> {
    let owner = owner(connection, links, id)?;
    links
        .siblings
        .place(connection, Some(owner), id.0, position)?;
    Ok(owner)
}

/// Removes a link, closes the gap and returns the owner.
fn remove(connection: &Connection, links: LinkTable, id: LinkId) -> Result<i64> {
    let owner = owner(connection, links, id)?;
    connection.execute(
        &format!("DELETE FROM {} WHERE id = ?1", links.table()),
        [id.0],
    )?;
    links.siblings.compact(connection, Some(owner))?;
    Ok(owner)
}

/// Finds the owner of a link, because the order of the links is per owner.
fn owner(connection: &Connection, links: LinkTable, id: LinkId) -> Result<i64> {
    lookup(
        connection,
        &format!(
            "SELECT {} FROM {} WHERE id = ?1",
            links.owner_column(),
            links.table()
        ),
        id.0,
        "link",
    )
}

/// A link edit changes its adventure, so `updated_at` moves on.
pub(super) fn touch(connection: &Connection, adventure: i64) -> Result<()> {
    connection.execute(
        "UPDATE adventures SET updated_at = ?2 WHERE id = ?1",
        (adventure, now()),
    )?;
    Ok(())
}
