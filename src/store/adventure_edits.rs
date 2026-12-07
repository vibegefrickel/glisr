//! The edits of the Routes tab on an adventure: the new adventure, the name, the dates, the
//! notes, the status, the activity, the group, the Outdooractive page, the map layer, the packing
//! list, and the removal of an adventure or of one track.
//! Each edit is one transaction and stamps `updated_at`.

use anyhow::Result;
use jiff::civil::Date;
use rusqlite::Connection;

use super::{
    Store,
    adventures::{ensure_adventure, insert_adventure},
    expect_changed,
    links::touch,
    now,
    tracks::{append_link, outdooractive_label},
    trips::detach_all,
};
use crate::model::{
    Activity, AdventureId, DateRange, ListId, MapLayer, NoteKind, Status, TrackKind,
};

impl Store {
    /// `a`: a new adventure with the status `planned`, no dates and no tracks.
    pub(crate) fn add_adventure(&self, name: &str) -> Result<AdventureId> {
        self.edit(|connection| insert_adventure(connection, name))
    }

    /// `R`: the new name of the adventure.
    pub(crate) fn rename_adventure(&self, id: AdventureId, name: &str) -> Result<()> {
        self.edit(|connection| set(connection, id, "name = ?2", name))
    }

    /// The save of a transport: the first and the last day of the adventure as one range, or no
    /// dates with `None`. A trip in parts refuses, because one range would replace its parts.
    /// The Transport tab checks its copy in memory, and this check covers a write of another
    /// process since its last load.
    pub(crate) fn set_dates(&self, id: AdventureId, days: Option<(Date, Date)>) -> Result<()> {
        self.edit(|connection| {
            let parts: i64 = connection.query_row(
                "SELECT COUNT(*) FROM adventure_parts WHERE adventure_id = ?1",
                [id.0],
                |row| row.get(0),
            )?;
            anyhow::ensure!(
                parts == 0,
                "the adventure {} is a trip in parts now, so its dates stay",
                id.0
            );
            write_ranges(connection, id, days.as_slice())
        })
    }

    /// `d`: the sorted ranges without overlap, or no dates with none. Two or more ranges make a
    /// trip in parts.
    pub(crate) fn set_ranges(&self, id: AdventureId, ranges: &[DateRange]) -> Result<()> {
        self.edit(|connection| write_ranges(connection, id, ranges))
    }

    /// `e`: the notes before or after the trip. `old` is the stored text that the edit started
    /// from. When the stored text differs, for example after `glisr route merge` in another
    /// terminal, the write fails and keeps the stored text.
    pub(crate) fn set_notes(
        &self,
        id: AdventureId,
        kind: NoteKind,
        old: &str,
        text: &str,
    ) -> Result<()> {
        let column = match kind {
            NoteKind::Before => "notes",
            NoteKind::After => "post_notes",
        };
        self.edit(|connection| {
            ensure_adventure(connection, id)?;
            let changed = connection.execute(
                &format!(
                    "UPDATE adventures SET {column} = ?2, updated_at = ?4
                     WHERE id = ?1 AND {column} = ?3"
                ),
                (id.0, text, old, now()),
            )?;
            anyhow::ensure!(changed == 1, "the notes changed outside this editor");
            Ok(())
        })
    }

    /// `D`: `planned` or `done`.
    pub(crate) fn set_status(&self, id: AdventureId, status: Status) -> Result<()> {
        self.edit(|connection| set(connection, id, "status = ?2", status.key()))
    }

    /// `oa`: the page of the planned tour on outdooractive.com. The URL also joins the links of
    /// the adventure one time, as the import of an Outdooractive file does. The caller checks
    /// the URL.
    pub(crate) fn set_outdooractive_url(&self, id: AdventureId, url: &str) -> Result<()> {
        self.edit(|connection| {
            set(connection, id, "outdooractive_url = ?2", url)?;
            append_link(
                connection,
                id,
                &outdooractive_label(TrackKind::Planned),
                url,
            )
        })
    }

    /// `oA` with the empty text: the adventure has no page on outdooractive.com. The link
    /// `Outdooractive planned` stays in the links.
    pub(crate) fn remove_outdooractive_url(&self, id: AdventureId) -> Result<()> {
        self.edit(|connection| {
            let changed = connection.execute(
                "UPDATE adventures SET outdooractive_url = NULL, updated_at = ?2 WHERE id = ?1",
                (id.0, now()),
            )?;
            expect_changed(changed, &format!("the adventure {}", id.0))
        })
    }

    /// `x`: removes the adventure. Its tracks and its links go with it, and its transports stay
    /// without a link.
    pub(crate) fn remove_adventure(&self, id: AdventureId) -> Result<()> {
        self.edit(|connection| {
            detach_all(connection, id)?;
            let changed = connection.execute("DELETE FROM adventures WHERE id = ?1", [id.0])?;
            expect_changed(changed, &format!("the adventure {}", id.0))
        })
    }

    /// `:kind`: the only track of the adventure gets `kind`. An adventure with both tracks is an
    /// error, because the two kinds are unique per adventure.
    pub(crate) fn set_track_kind(
        &self,
        id: AdventureId,
        kind: TrackKind,
        (total_s, moving_s): (Option<u32>, Option<u32>),
        days: &[DateRange],
    ) -> Result<()> {
        self.edit(|connection| {
            ensure_adventure(connection, id)?;
            let count: i64 = connection.query_row(
                "SELECT COUNT(*) FROM tracks WHERE adventure_id = ?1",
                [id.0],
                |row| row.get(0),
            )?;
            anyhow::ensure!(
                count == 1,
                "the adventure {} has {count} tracks, and :kind needs one",
                id.0
            );
            connection.execute(
                "UPDATE tracks SET kind = ?2, total_s = ?3, moving_s = ?4 WHERE adventure_id = ?1",
                (id.0, kind.key(), total_s, moving_s),
            )?;
            // The only track decides the status, and a recording gives its days.
            let status = match kind {
                TrackKind::Tracked => Status::Done,
                TrackKind::Planned => Status::Planned,
            };
            connection.execute(
                "UPDATE adventures SET status = ?2 WHERE id = ?1",
                (id.0, status.key()),
            )?;
            super::tracks::add_days(connection, id, days)?;
            touch(connection, id.0)
        })
    }

    /// `x` with `p` or `t`: removes that track. The adventure keeps its other track.
    pub(crate) fn remove_track(&self, id: AdventureId, kind: TrackKind) -> Result<()> {
        self.edit(|connection| {
            ensure_adventure(connection, id)?;
            let changed = connection.execute(
                "DELETE FROM tracks WHERE adventure_id = ?1 AND kind = ?2",
                (id.0, kind.key()),
            )?;
            expect_changed(
                changed,
                &format!("the {} track of the adventure {}", kind.key(), id.0),
            )?;
            touch(connection, id.0)
        })
    }

    /// `zm`: stores the tile layer of the map of the adventure.
    pub(crate) fn set_map_layer(&self, id: AdventureId, layer: MapLayer) -> Result<()> {
        let connection = self.connect()?;
        let changed = connection.execute(
            "UPDATE adventures SET map_layer = ?2, updated_at = ?3 WHERE id = ?1",
            (id.0, layer.key(), now()),
        )?;
        expect_changed(changed, &format!("the adventure {}", id.0))
    }

    /// `t`: stores the activity of the adventure and sets the kind of a linked trip list. A linked
    /// template keeps its kind.
    pub(crate) fn set_activity(&self, id: AdventureId, activity: Activity) -> Result<()> {
        self.edit(|connection| {
            set(connection, id, "activity = ?2", activity.key())?;
            connection.execute(
                "UPDATE lists SET kind = ?1, updated_at = ?2
                 WHERE id = (SELECT list_id FROM adventures WHERE id = ?3) AND template = 0",
                (activity.list_kind().key(), now(), id.0),
            )?;
            Ok(())
        })
    }

    /// `:group`: stores whether the adventure is a group trip.
    pub(crate) fn set_group(&self, id: AdventureId, group: bool) -> Result<()> {
        set(&self.connect()?, id, "group_trip = ?2", group)
    }

    /// The Packing list box: links the packing list to the adventure, or removes the link with
    /// `None`. One statement, so SQLite runs it as one transaction.
    pub(crate) fn set_packing_list(&self, id: AdventureId, list: Option<ListId>) -> Result<()> {
        let connection = self.connect()?;
        let changed = connection.execute(
            "UPDATE adventures SET list_id = ?2, updated_at = ?3 WHERE id = ?1",
            (id.0, list.map(|list| list.0), now()),
        )?;
        expect_changed(changed, &format!("the adventure {}", id.0))
    }
}

/// Sets one text column of the adventure with `assignment`, which uses `?2` for `value`.
fn set(
    connection: &Connection,
    id: AdventureId,
    assignment: &str,
    value: impl rusqlite::ToSql,
) -> Result<()> {
    let changed = connection.execute(
        &format!("UPDATE adventures SET {assignment}, updated_at = ?3 WHERE id = ?1"),
        (id.0, value, now()),
    )?;
    expect_changed(changed, &format!("the adventure {}", id.0))
}

/// Writes the span of `ranges` into the adventure row, and the ranges into `adventure_parts`
/// only for 2 or more, and stamps `updated_at`. The caller holds the transaction and sorts the
/// ranges.
pub(super) fn write_ranges(
    connection: &Connection,
    id: AdventureId,
    ranges: &[DateRange],
) -> Result<()> {
    let start = ranges.first().map(|(start, _)| start.to_string());
    let end = ranges.last().map(|(_, end)| end.to_string());
    let changed = connection.execute(
        "UPDATE adventures SET start_date = ?2, end_date = ?3, updated_at = ?4 WHERE id = ?1",
        (id.0, start, end, now()),
    )?;
    expect_changed(changed, &format!("the adventure {}", id.0))?;
    write_parts(connection, id, ranges)
}

/// Replaces the parts of the adventure: the ranges for 2 or more, else none.
pub(super) fn write_parts(
    connection: &Connection,
    id: AdventureId,
    ranges: &[DateRange],
) -> Result<()> {
    connection.execute(
        "DELETE FROM adventure_parts WHERE adventure_id = ?1",
        [id.0],
    )?;
    if ranges.len() > 1 {
        let mut insert = connection.prepare(
            "INSERT INTO adventure_parts (adventure_id, start_date, end_date) VALUES (?1, ?2, ?3)",
        )?;
        for (start, end) in ranges {
            insert.execute((id.0, start.to_string(), end.to_string()))?;
        }
    }
    Ok(())
}
