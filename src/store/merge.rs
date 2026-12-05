//! The merge of two adventures: the tracks, the links, the fields and the transports of one
//! adventure go to the other one.

use std::hash::{DefaultHasher, Hash, Hasher};

use anyhow::{Result, bail};
use rusqlite::{Connection, OptionalExtension};

use super::{
    Store,
    adventure_edits::write_parts,
    adventures::{ensure_adventure, read_parts},
    now,
    tracks::{append_link, insert_track, update_adventure},
    trips::detach_all,
};
use crate::model::{AdventureId, AdventureMerge, MergeSeen, Status, TrackKind};

impl Store {
    /// Merges the adventure `from` into `into` in one transaction and returns the id of `into`.
    /// The tracks move or join, the links of `from` follow the links of `into`, and `from` goes
    /// away with the rest of its rows. A track, a note, a date or the status that changed after
    /// the read of the plan stops the merge, so no old snapshot overwrites a newer row.
    pub(crate) fn merge_adventures(&self, merge: &AdventureMerge) -> Result<AdventureId> {
        self.edit(|connection| {
            let (from, into) = (merge.from, merge.into);
            if from == into {
                bail!("the adventure {} cannot merge into itself", from.0);
            }
            ensure_adventure(connection, from)?;
            ensure_adventure(connection, into)?;
            ensure_unchanged(connection, from, &merge.seen_from)?;
            ensure_unchanged(connection, into, &merge.seen_into)?;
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
            move_transport(connection, from, into)?;
            connection.execute("DELETE FROM adventures WHERE id = ?1", [from.0])?;
            Ok(into)
        })
    }

    /// The hash of the stored GPX file of each track of the adventure `id`, for the plan of a
    /// merge.
    pub(crate) fn file_hashes(&self, id: AdventureId) -> Result<Vec<(TrackKind, u64)>> {
        Ok(stored_tracks(&self.connect()?, id)?.1)
    }

    /// The hash of a stored GPX file. Two reads compare it to find a write in between.
    pub(crate) fn file_hash(file: &[u8]) -> u64 {
        let mut hasher = DefaultHasher::new();
        file.hash(&mut hasher);
        hasher.finish()
    }
}

/// Stops the merge when the rows of the adventure `id` differ from the rows that the plan read,
/// because another glisr changed them in the meantime.
fn ensure_unchanged(connection: &Connection, id: AdventureId, seen: &MergeSeen) -> Result<()> {
    let (name, notes, post_notes, start_date, end_date, status): (
        String,
        String,
        String,
        Option<String>,
        Option<String>,
        String,
    ) = connection.query_row(
        "SELECT name, notes, post_notes, start_date, end_date, status FROM adventures
         WHERE id = ?1",
        [id.0],
        |row| {
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
                row.get(4)?,
                row.get(5)?,
            ))
        },
    )?;
    let (tracks, file_hashes) = stored_tracks(connection, id)?;
    let parts = read_parts(connection, Some(id))?
        .remove(&id)
        .unwrap_or_default();
    let date = |text: Option<String>| text.and_then(|text| text.parse().ok());
    let unchanged = Status::from_key(&status).is_some_and(|status| {
        let stored = MergeSeen {
            tracks,
            file_hashes,
            notes,
            post_notes,
            start_date: date(start_date),
            end_date: date(end_date),
            parts,
            status,
        };
        stored == *seen
    });
    if !unchanged {
        bail!("\"{name}\" changed after the read of the merge, nothing merged");
    }
    Ok(())
}

/// The kinds of the stored tracks of the adventure `id` with their file names, and the hash of
/// each GPX file.
fn stored_tracks(connection: &Connection, id: AdventureId) -> Result<StoredTracks> {
    let mut tracks = Vec::new();
    let mut hashes = Vec::new();
    for kind in TrackKind::ALL {
        let found: Option<(String, Vec<u8>)> = connection
            .query_row(
                "SELECT file_names, gpx FROM tracks WHERE adventure_id = ?1 AND kind = ?2",
                (id.0, kind.key()),
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        if let Some((names, file)) = found {
            tracks.push((kind, names.lines().map(str::to_owned).collect()));
            hashes.push((kind, Store::file_hash(&file)));
        }
    }
    Ok((tracks, hashes))
}

/// The file names and the file hashes of the tracks of one adventure, per kind.
type StoredTracks = (Vec<(TrackKind, Vec<String>)>, Vec<(TrackKind, u64)>);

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

/// The transport of `from` moves to `into` when `into` has none. Else the transport of `into`
/// stays, and the transport of `from` stays without a link.
fn move_transport(connection: &Connection, from: AdventureId, into: AdventureId) -> Result<()> {
    connection.execute(
        "UPDATE OR IGNORE transports SET adventure_id = ?2 WHERE adventure_id = ?1",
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

/// The notes, the dates and the status of the plan. The region and the packing list of `from`
/// fill only a gap of `into`. The Outdooractive page names a planned track, so it follows the
/// planned track that stays: the page of `from` when its planned track moves, else the page of
/// `into` when one of both has a planned track. Without a planned track, the page of `from`
/// fills a gap of `into`.
fn merge_fields(connection: &Connection, merge: &AdventureMerge) -> Result<()> {
    let page = if merge.moves.contains(&TrackKind::Planned) {
        "(SELECT outdooractive_url FROM adventures WHERE id = ?2)"
    } else if merge.seen_from.has(TrackKind::Planned) || merge.seen_into.has(TrackKind::Planned) {
        "outdooractive_url"
    } else {
        "COALESCE(outdooractive_url, (SELECT outdooractive_url FROM adventures WHERE id = ?2))"
    };
    connection.execute(
        &format!(
            "UPDATE adventures SET notes = ?3, post_notes = ?4, start_date = ?5, end_date = ?6,
             status = ?7,
             region = COALESCE(region, (SELECT region FROM adventures WHERE id = ?2)),
             outdooractive_url = {page},
             list_id = COALESCE(list_id, (SELECT list_id FROM adventures WHERE id = ?2)),
             updated_at = ?8
         WHERE id = ?1"
        ),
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
    write_parts(connection, merge.into, &merge.parts)
}
