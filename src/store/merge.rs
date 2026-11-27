//! The merge of two adventures: the tracks, the links, the fields and the transports of one
//! adventure go to the other one.

use anyhow::{Result, bail};
use rusqlite::Connection;

use super::{
    Store,
    adventures::ensure_adventure,
    now,
    tracks::{append_link, insert_track, update_adventure},
    trips::detach_all,
};
use crate::model::{AdventureId, AdventureMerge, TrackKind};

impl Store {
    /// Merges the adventure `from` into `into` in one transaction and returns the id of `into`.
    /// The tracks move or join, the links of `from` follow the links of `into`, and `from` goes
    /// away with the rest of its rows.
    pub(crate) fn merge_adventures(&self, merge: &AdventureMerge) -> Result<AdventureId> {
        self.edit(|connection| {
            let (from, into) = (merge.from, merge.into);
            if from == into {
                bail!("the adventure {} cannot merge into itself", from.0);
            }
            ensure_adventure(connection, from)?;
            ensure_adventure(connection, into)?;
            for kind in &merge.moves {
                move_track(connection, from, into, *kind)?;
            }
            move_links(connection, from, into)?;
            merge_fields(connection, merge)?;
            if let Some(joined) = &merge.joined {
                connection.execute(
                    "DELETE FROM tracks WHERE adventure_id = ?1 AND kind = ?2",
                    (into.0, joined.kind.key()),
                )?;
                insert_track(connection, into, joined)?;
                update_adventure(connection, into, joined)?;
            }
            move_trips(connection, from, into)?;
            connection.execute("DELETE FROM adventures WHERE id = ?1", [from.0])?;
            Ok(into)
        })
    }
}

/// The track of `kind` of `from` replaces the track of `into`.
fn move_track(
    connection: &Connection,
    from: AdventureId,
    into: AdventureId,
    kind: TrackKind,
) -> Result<()> {
    connection.execute(
        "DELETE FROM tracks WHERE adventure_id = ?1 AND kind = ?2",
        (into.0, kind.key()),
    )?;
    connection.execute(
        "UPDATE tracks SET adventure_id = ?2 WHERE adventure_id = ?1 AND kind = ?3",
        (from.0, into.0, kind.key()),
    )?;
    Ok(())
}

/// A transport of `from` fills a missing direction of `into`. A direction that `into` already
/// has keeps the transport of `into`, and the transport of `from` stays without a link.
fn move_trips(connection: &Connection, from: AdventureId, into: AdventureId) -> Result<()> {
    connection.execute(
        "UPDATE OR IGNORE trips SET adventure_id = ?2 WHERE adventure_id = ?1",
        (from.0, into.0),
    )?;
    detach_all(connection, from)
}

/// The links of `from` follow the links of `into` in their order, one time per URL.
fn move_links(connection: &Connection, from: AdventureId, into: AdventureId) -> Result<()> {
    let mut statement = connection.prepare(
        "SELECT label, url FROM adventure_links WHERE adventure_id = ?1 ORDER BY position, id",
    )?;
    let links = statement
        .query_map([from.0], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<Vec<(String, String)>>>()?;
    for (label, url) in links {
        append_link(connection, into, &label, &url)?;
    }
    Ok(())
}

/// The notes, the dates and the status of the plan. The region, the Outdooractive page and the
/// packing list of `from` fill only a gap of `into`.
fn merge_fields(connection: &Connection, merge: &AdventureMerge) -> Result<()> {
    connection.execute(
        "UPDATE adventures SET notes = ?3, post_notes = ?4, start_date = ?5, end_date = ?6,
             status = ?7,
             region = COALESCE(region, (SELECT region FROM adventures WHERE id = ?2)),
             outdooractive_url = COALESCE(outdooractive_url,
                 (SELECT outdooractive_url FROM adventures WHERE id = ?2)),
             list_id = COALESCE(list_id, (SELECT list_id FROM adventures WHERE id = ?2)),
             updated_at = ?8
         WHERE id = ?1",
        rusqlite::params![
            merge.into.0,
            merge.from.0,
            merge.notes,
            merge.post_notes,
            merge.start_date.map(|day| day.to_string()),
            merge.end_date.map(|day| day.to_string()),
            merge.status.key(),
            now(),
        ],
    )?;
    Ok(())
}
