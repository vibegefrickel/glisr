//! The split of an adventure: one track moves into a new adventure. The POIs, the areas and the
//! marks of the fetches hang on the track, so they move with it.

use anyhow::{Result, bail};
use rusqlite::Connection;

use super::{
    Store,
    adventure_edits::write_ranges,
    adventures::{ensure_adventure, insert_adventure, read_ranges, read_track_files},
    now,
    positions::ADVENTURE_LINKS,
    tracks::outdooractive_label,
};
use crate::model::{AdventureId, AdventureSplit, DateRange};

impl Store {
    /// Moves the track of `split.kind` into a new adventure in one transaction and returns the
    /// id of the new adventure. The link of the import of the track and a page that names the
    /// track move with it. The adventure must have both tracks, and the moved track must have
    /// the GPX file that the plan read.
    pub(crate) fn split_adventure(&self, split: &AdventureSplit) -> Result<AdventureId> {
        self.edit(|connection| {
            let from = split.from;
            ensure_adventure(connection, from)?;
            let tracks: i64 = connection.query_row(
                "SELECT COUNT(*) FROM tracks WHERE adventure_id = ?1",
                [from.0],
                |row| row.get(0),
            )?;
            // The kinds are unique per adventure, so 2 tracks are one of each kind.
            if tracks != 2 {
                bail!(
                    "the adventure {} has one track, a split needs a planned and a tracked track",
                    from.0
                );
            }
            ensure_unchanged(connection, split)?;
            let id = insert_adventure(connection, &split.name)?;
            fill_adventure(connection, id, split)?;
            connection.execute(
                "UPDATE tracks SET adventure_id = ?2 WHERE adventure_id = ?1 AND kind = ?3",
                (from.0, id.0, split.kind.key()),
            )?;
            move_links(connection, split, id)?;
            drop_moved_days(connection, split)?;
            connection.execute(
                "UPDATE adventures SET status = ?2,
                     outdooractive_url = CASE WHEN ?3 THEN NULL ELSE outdooractive_url END,
                     updated_at = ?4
                 WHERE id = ?1",
                (
                    from.0,
                    split.remaining_status.key(),
                    split.moves_page,
                    now(),
                ),
            )?;
            Ok(id)
        })
    }
}

/// Stops the split when the moved track, the status or the page differ from what the plan read,
/// because another glisr changed them in the meantime. The split writes the status and the page,
/// so no old snapshot overwrites a newer row.
fn ensure_unchanged(connection: &Connection, split: &AdventureSplit) -> Result<()> {
    let file = read_track_files(connection, split.from, split.kind)?;
    if file.is_none_or(|(_, file)| Store::file_hash(&file) != split.file_hash) {
        bail!(
            "the {} track changed after the read of the split, nothing split",
            split.kind.key()
        );
    }
    let (status, page): (String, Option<String>) = connection.query_row(
        "SELECT status, outdooractive_url FROM adventures WHERE id = ?1",
        [split.from.0],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    if status != split.seen_status.key() || page != split.seen_page {
        bail!("the adventure changed after the read of the split, nothing split");
    }
    Ok(())
}

/// The status, the dates, the region, the activity and the group of `from`, and the page that
/// moves.
fn fill_adventure(connection: &Connection, id: AdventureId, split: &AdventureSplit) -> Result<()> {
    connection.execute(
        "UPDATE adventures SET status = ?2,
             (region, activity, group_trip) =
                 (SELECT region, activity, group_trip FROM adventures WHERE id = ?3),
             outdooractive_url = CASE WHEN ?4
                 THEN (SELECT outdooractive_url FROM adventures WHERE id = ?3) END
         WHERE id = ?1",
        (id.0, split.status.key(), split.from.0, split.moves_page),
    )?;
    write_ranges(connection, id, &split.ranges)
}

/// The ranges of `from` that lie wholly inside the days of the moved track go with it, so the
/// planned adventure keeps no day of the recording.
fn drop_moved_days(connection: &Connection, split: &AdventureSplit) -> Result<()> {
    let ranges = read_ranges(connection, split.from)?;
    let moved = |(start, end): &DateRange| {
        split
            .ranges
            .iter()
            .any(|(from, to)| from <= start && end <= to)
    };
    if !ranges.iter().any(moved) {
        return Ok(());
    }
    let kept: Vec<DateRange> = ranges.into_iter().filter(|range| !moved(range)).collect();
    write_ranges(connection, split.from, &kept)
}

/// The links with the label of the import of the moved kind go to the new adventure in their
/// order. The link of the page follows the page: it moves with a moved page and stays with a
/// page that stays, whatever its label. Both adventures keep dense positions.
fn move_links(connection: &Connection, split: &AdventureSplit, id: AdventureId) -> Result<()> {
    connection.execute(
        "UPDATE adventure_links SET adventure_id = ?2
         WHERE adventure_id = ?1 AND CASE WHEN ?4
             THEN label = ?3 OR url = (SELECT outdooractive_url FROM adventures WHERE id = ?1)
             ELSE label = ?3
                 AND url IS NOT (SELECT outdooractive_url FROM adventures WHERE id = ?1) END",
        (
            split.from.0,
            id.0,
            outdooractive_label(split.kind),
            split.moves_page,
        ),
    )?;
    ADVENTURE_LINKS.compact(connection, Some(split.from.0))?;
    ADVENTURE_LINKS.compact(connection, Some(id.0))
}
