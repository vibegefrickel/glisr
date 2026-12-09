//! The SQLite store. It holds the closet, the lists, the places, the adventures and their trips,
//! and writes every edit.
//!
//! The `Store` keeps the path of the database file, not a connection. Each method opens its own
//! connection. A method then needs only `&self`, a transaction needs no `&mut` borrow of shared
//! state, and a failed method leaves no half-open state. An open costs little next to an edit
//! that the maintainer types by hand.
//!
//! Each edit is one method and one transaction. The store does not keep a `Library`. `load`
//! reads the whole database, and the caller calls it again after an edit.

mod adventure_edits;
mod adventures;
mod areas;
mod drafts;
mod import;
mod items;
mod links;
mod lists;
mod load;
mod merge;
mod places;
mod pois;
mod positions;
mod regions;
mod rows;
mod schema;
mod split;
#[cfg(test)]
mod tests;
mod tracks;
mod trips;

pub(crate) use adventures::Shown;
pub(crate) use tracks::Seen;

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use rusqlite::{Connection, OptionalExtension};

/// The pragmas that make a commit wait for the drive. On macOS, a plain fsync leaves the commit
/// in the cache of the drive, and the store is the only copy of the data.
const FULL_SYNC: &str = "PRAGMA fullfsync=ON; PRAGMA checkpoint_fullfsync=ON;";

/// The path of the database file. Each method opens its own connection.
#[derive(Debug, Clone)]
pub(crate) struct Store {
    path: PathBuf,
}

impl Store {
    /// Opens the database, creates the file when it is missing and migrates it to the current
    /// schema. A damaged file or a file from a newer release is an error.
    pub(crate) fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref().to_path_buf();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("cannot create {}", parent.display()))?;
        }
        let store = Self { path };
        let mut connection = store.connect()?;
        // The check comes before the migration, so glisr never writes into a damaged file.
        schema::integrity_check(&connection)?;
        // A file of an older release gets a copy first, so a failed or wrong migration loses no
        // data. A new file has version 0 and needs no copy.
        if (1..schema::SCHEMA_VERSION).contains(&schema::version(&connection)?) {
            store.backup(&format!("v{}", schema::SCHEMA_VERSION))?;
        }
        schema::migrate(&mut connection)?;
        Ok(store)
    }

    /// Writes a copy of the database next to it, before a command that changes many rows. The
    /// name holds `label` and the UTC time: `glisr-before-regions-2026-12-05-143000.000.sqlite3`.
    pub(crate) fn backup(&self, label: &str) -> Result<PathBuf> {
        let path = self.beside(&format!("before-{label}"));
        self.backup_to(&path)?;
        Ok(path)
    }

    /// The file `glisr-<name>-<UTC time>.sqlite3` next to the database, so the copies sort by
    /// their time.
    pub(crate) fn beside(&self, name: &str) -> PathBuf {
        let stamp = jiff::Timestamp::now().strftime("%Y-%m-%d-%H%M%S%.3f");
        self.path
            .with_file_name(format!("glisr-{name}-{stamp}.sqlite3"))
    }

    /// Writes a consistent copy of the database to `path` with `VACUUM INTO`, which refuses a
    /// file that exists.
    pub(crate) fn backup_to(&self, path: &Path) -> Result<()> {
        let target = path
            .to_str()
            .with_context(|| format!("{} is not UTF-8", path.display()))?;
        self.connect()?
            .execute("VACUUM INTO ?1", [target])
            .with_context(|| format!("cannot write the backup {target}"))?;
        // `VACUUM INTO` does not sync its output. `sync_all` uses F_FULLFSYNC on macOS.
        std::fs::File::open(path)
            .and_then(|file| file.sync_all())
            .with_context(|| format!("cannot sync the backup {target}"))
    }

    /// Opens a connection with foreign keys and full syncs on, because SQLite sets them per
    /// connection. On macOS, a plain fsync leaves a commit in the cache of the drive.
    fn connect(&self) -> Result<Connection> {
        let connection = Connection::open(&self.path)
            .with_context(|| format!("cannot open {}", self.path.display()))?;
        connection.execute_batch("PRAGMA foreign_keys=ON;")?;
        // The tests skip the full syncs, because the syncs make the suite 15 times slower.
        if !cfg!(test) {
            connection.execute_batch(FULL_SYNC)?;
        }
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

/// Reads one number of the row with `id`, so an unknown id is an error.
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
