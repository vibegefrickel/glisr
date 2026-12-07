//! The save of an imported track: the track replaces the track of its kind, and its days, its
//! region and its Outdooractive link go to the adventure.

use anyhow::Result;
use rusqlite::{Connection, OptionalExtension};

use super::{
    Store,
    adventure_edits::write_ranges,
    adventures::{ensure_adventure, insert_adventure, read_ranges},
    now,
    positions::ADVENTURE_LINKS,
};
use crate::model::{
    AdventureId, AdventureTarget, DateRange, Status, TrackDraft, TrackKind, joined,
};

impl Store {
    /// Writes an imported track in one transaction and returns the id of its adventure. The
    /// track replaces the track of the same kind. A tracked track sets the status `done` and
    /// widens the dates of the adventure to its days, or adds them as a new part after a gap.
    pub(crate) fn save_track(
        &self,
        target: &AdventureTarget,
        track: &TrackDraft,
    ) -> Result<AdventureId> {
        self.edit(|connection| {
            let id = match target {
                AdventureTarget::New(name) => insert_adventure(connection, name)?,
                AdventureTarget::Existing(id) => {
                    ensure_adventure(connection, *id)?;
                    *id
                }
            };
            connection.execute(
                "DELETE FROM tracks WHERE adventure_id = ?1 AND kind = ?2",
                (id.0, track.kind.key()),
            )?;
            insert_track(connection, id, track)?;
            update_adventure(connection, id, track)?;
            add_link(connection, id, track)?;
            Ok(id)
        })
    }
}

pub(super) fn insert_track(
    connection: &Connection,
    id: AdventureId,
    track: &TrackDraft,
) -> Result<()> {
    let stats = &track.stats;
    connection.execute(
        "INSERT INTO tracks (adventure_id, kind, source, file_names, gpx, distance_m, ascent_m,
             descent_m, min_ele_m, max_ele_m, total_s, moving_s, start_lat, start_lon, end_lat,
             end_lon, min_lat, min_lon, max_lat, max_lon, imported_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18,
             ?19, ?20, ?21)",
        rusqlite::params![
            id.0,
            track.kind.key(),
            track.source.key(),
            track.file_names.join("\n"),
            track.gpx,
            stats.distance_m,
            stats.ascent_m,
            stats.descent_m,
            stats.lowest_m,
            stats.highest_m,
            stats.total_s,
            stats.moving_s,
            stats.start.latitude,
            stats.start.longitude,
            stats.end.latitude,
            stats.end.longitude,
            stats.south_west.latitude,
            stats.south_west.longitude,
            stats.north_east.latitude,
            stats.north_east.longitude,
            now(),
        ],
    )?;
    Ok(())
}

/// The Outdooractive link of the file joins the links of the adventure, one time per URL. The
/// link of a planned track is also the Outdooractive page of the adventure, which `oa` opens.
fn add_link(connection: &Connection, id: AdventureId, track: &TrackDraft) -> Result<()> {
    let Some(url) = &track.link else {
        return Ok(());
    };
    if track.kind == TrackKind::Planned {
        connection.execute(
            "UPDATE adventures SET outdooractive_url = ?2 WHERE id = ?1",
            (id.0, url),
        )?;
    }
    append_link(connection, id, &outdooractive_label(track.kind), url)
}

/// The label of the link that the import of an Outdooractive file of `kind` adds.
pub(super) fn outdooractive_label(kind: TrackKind) -> String {
    format!("Outdooractive {}", kind.key())
}

/// A link goes to the end of the links of the adventure, unless the adventure has its URL.
pub(super) fn append_link(
    connection: &Connection,
    id: AdventureId,
    label: &str,
    url: &str,
) -> Result<()> {
    let known: Option<i64> = connection
        .query_row(
            "SELECT id FROM adventure_links WHERE adventure_id = ?1 AND url = ?2",
            (id.0, url),
            |row| row.get(0),
        )
        .optional()?;
    if known.is_some() {
        return Ok(());
    }
    let position = ADVENTURE_LINKS.next_position(connection, Some(id.0))?;
    connection.execute(
        "INSERT INTO adventure_links (adventure_id, label, url, position) VALUES (?1, ?2, ?3, ?4)",
        (id.0, label, url, position),
    )?;
    Ok(())
}

/// Joins `days` into the ranges of the adventure `id`. Days next to a range widen it, and days
/// after a gap become a new part.
pub(super) fn add_days(connection: &Connection, id: AdventureId, days: &[DateRange]) -> Result<()> {
    if days.is_empty() {
        return Ok(());
    }
    let mut ranges = read_ranges(connection, id)?;
    ranges.extend_from_slice(days);
    write_ranges(connection, id, &joined(ranges))
}

/// The status, the dates and the region that the track gives its adventure.
pub(super) fn update_adventure(
    connection: &Connection,
    id: AdventureId,
    track: &TrackDraft,
) -> Result<()> {
    if track.kind == TrackKind::Tracked {
        connection.execute(
            "UPDATE adventures SET status = ?2 WHERE id = ?1",
            (id.0, Status::Done.key()),
        )?;
    }
    add_days(connection, id, &track.days)?;
    connection.execute(
        "UPDATE adventures SET region = COALESCE(region, ?2), updated_at = ?3 WHERE id = ?1",
        (id.0, &track.region, now()),
    )?;
    Ok(())
}
