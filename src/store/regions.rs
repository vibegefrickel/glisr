//! `glisr route regions`: the new regions of many adventures in one transaction.

use anyhow::Result;

use super::{Store, now};
use crate::model::AdventureId;

impl Store {
    /// Writes each region of `(id, name, region)` in one transaction and gives the count of
    /// written rows. The lookups take minutes, so the write skips an adventure that the TUI
    /// removed meanwhile and gives no error. The name must match too, because SQLite reuses the id
    /// of the newest removed row for the next new adventure.
    pub(crate) fn set_regions(&self, regions: &[(AdventureId, &str, &str)]) -> Result<usize> {
        self.edit(|connection| {
            let updated_at = now();
            let mut update = connection.prepare(
                "UPDATE adventures SET region = ?2, updated_at = ?3 WHERE id = ?1 AND name = ?4",
            )?;
            let mut written = 0;
            for (id, name, region) in regions {
                written += update.execute((id.0, region, &updated_at, name))?;
            }
            Ok(written)
        })
    }
}
