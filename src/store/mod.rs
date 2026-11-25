//! The SQLite store. It holds the closet, the lists, the places and the adventures, and writes
//! every edit.
//!
//! The `Store` keeps the path of the database file, not a connection. Each method opens its own
//! connection. A method then needs only `&self`, a transaction needs no `&mut` borrow of shared
//! state, and a failed method leaves no half-open state. An open costs little next to an edit
//! that the maintainer types by hand.
//!
//! Each edit is one method and one transaction. The store does not keep a `Library`. `load`
//! reads the whole database, and the caller calls it again after an edit.

mod adventures;
mod drafts;
mod import;
mod items;
mod links;
mod lists;
mod load;
mod places;
mod positions;
mod rows;
mod schema;
#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use rusqlite::{Connection, OptionalExtension};

use crate::model::Place;

/// The path of the database file. Each method opens its own connection.
#[derive(Debug, Clone)]
pub(crate) struct Store {
    path: PathBuf,
    /// The schema version of the file before the open, so the caller can run a one-time step
    /// that belongs to a migration.
    migrated_from: u32,
}

impl Store {
    /// Opens the database, creates the file when it is missing and migrates it to the current
    /// schema. A damaged file or a file from a newer release is an error. The tests open a store
    /// without places.
    #[cfg(test)]
    pub(crate) fn open(path: impl AsRef<Path>) -> Result<Self> {
        Self::open_with_places(path, || Ok(Vec::new()))
    }

    /// `open`, and the migration that creates the table `places` fills it with the places of
    /// `seed`. The open runs `seed` at most once in the life of the file. If `seed` fails, the
    /// open fails, and the next open asks again.
    pub(crate) fn open_with_places(
        path: impl AsRef<Path>,
        mut seed: impl FnMut() -> Result<Vec<Place>>,
    ) -> Result<Self> {
        let path = path.as_ref().to_path_buf();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("cannot create {}", parent.display()))?;
        }
        let mut store = Self {
            path,
            migrated_from: schema::SCHEMA_VERSION,
        };
        let mut connection = store.connect()?;
        // The check comes before the migration, so glisr never writes into a damaged file.
        schema::integrity_check(&connection)?;
        store.migrated_from = schema::migrate(&mut connection, &mut seed)?;
        Ok(store)
    }

    /// `true` when this open created the table `places`, so the other files of wettr move in.
    pub(crate) const fn created_places(&self) -> bool {
        self.migrated_from < 6
    }

    /// Opens a connection with foreign keys on, because SQLite sets this per connection.
    fn connect(&self) -> Result<Connection> {
        let connection = Connection::open(&self.path)
            .with_context(|| format!("cannot open {}", self.path.display()))?;
        connection.execute_batch("PRAGMA foreign_keys=ON;")?;
        Ok(connection)
    }

    /// Runs one edit in one transaction, so a failed edit changes nothing. The transaction takes
    /// the write lock at once, so a second process cannot commit between the reads and the
    /// writes of an edit.
    fn edit<T>(&self, work: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
        let mut connection = self.connect()?;
        let transaction =
            connection.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let result = work(&transaction)?;
        transaction.commit()?;
        Ok(result)
    }
}

/// Gives the current time as RFC 3339 text, for `created_at` and `updated_at`.
fn now() -> String {
    jiff::Timestamp::now().to_string()
}

/// Makes sure that an update or a delete hit one row, so an unknown id is an error.
fn expect_changed(changed: usize, what: &str) -> Result<()> {
    anyhow::ensure!(changed == 1, "{what} does not exist");
    Ok(())
}

/// Reads one number of the row with `id`, so an unknown id is an error with a clear message.
fn lookup(connection: &Connection, sql: &str, id: i64, what: &str) -> Result<i64> {
    connection
        .query_row(sql, [id], |row| row.get(0))
        .optional()?
        .with_context(|| format!("{what} {id} does not exist"))
}

/// Makes sure that a row with `id` exists in `table`.
fn ensure_exists(connection: &Connection, table: &str, id: i64, what: &str) -> Result<()> {
    lookup(
        connection,
        &format!("SELECT id FROM {table} WHERE id = ?1"),
        id,
        what,
    )?;
    Ok(())
}
