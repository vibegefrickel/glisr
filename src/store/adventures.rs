//! The adventures of the Routes tab and their tracks. The load leaves out the GPX files, so the
//! list stays small. `track_file` reads one file on request.

use std::collections::HashMap;

use anyhow::{Context, Result, bail};
use jiff::civil::Date;
use rusqlite::{Connection, OptionalExtension, Row};

use super::{
    Store,
    areas::read_areas,
    expect_changed,
    load::{Links, read_links},
    now,
    pois::read_pois,
    positions::ADVENTURE_LINKS,
};
use crate::model::{
    Adventure, AdventureId, AdventureMerge, AdventureTarget, Coordinate, ListId, MapLayer, Stats,
    Status, Track, TrackDraft, TrackKind,
};

impl Store {
    /// The adventures in the order of their ids, each with its tracks.
    pub(crate) fn adventures(&self) -> Result<Vec<Adventure>> {
        let connection = self.connect()?;
        let mut tracks = read_tracks(&connection)?;
        let mut links = read_links(&connection, Links::Adventures)?;
        let mut statement = connection.prepare(
            "SELECT id, name, status, start_date, end_date, region, notes, post_notes, map_layer,
                    list_id, outdooractive_url
             FROM adventures ORDER BY id",
        )?;
        let mut adventures = Vec::new();
        let mut cursor = statement.query([])?;
        while let Some(row) = cursor.next()? {
            let id = AdventureId(row.get(0)?);
            let status: String = row.get(2)?;
            let layer: String = row.get(8)?;
            let mut own = tracks.remove(&id).unwrap_or_default();
            own.sort_by_key(|track| track.kind == TrackKind::Tracked);
            adventures.push(Adventure {
                id,
                name: row.get(1)?,
                status: Status::from_key(&status)
                    .with_context(|| format!("the adventure {} has the status {status}", id.0))?,
                start_date: date(row.get::<_, Option<String>>(3)?.as_deref())?,
                end_date: date(row.get::<_, Option<String>>(4)?.as_deref())?,
                region: row.get(5)?,
                notes: row.get(6)?,
                post_notes: row.get(7)?,
                links: links.remove(&id.0).unwrap_or_default(),
                outdooractive_url: row.get(10)?,
                tracks: own,
                map_layer: layer_or_default(id, &layer),
                list_id: row.get::<_, Option<i64>>(9)?.map(ListId),
            });
        }
        Ok(adventures)
    }

    /// `gm`: stores the tile layer of the map of the adventure.
    pub(crate) fn set_map_layer(&self, id: AdventureId, layer: MapLayer) -> Result<()> {
        let connection = self.connect()?;
        let changed = connection.execute(
            "UPDATE adventures SET map_layer = ?2, updated_at = ?3 WHERE id = ?1",
            (id.0, layer.key(), now()),
        )?;
        expect_changed(changed, &format!("the adventure {}", id.0))
    }

    /// `p`: links the packing list to the adventure, or removes the link with `None`. One
    /// statement, so SQLite runs it as one transaction.
    pub(crate) fn set_packing_list(&self, id: AdventureId, list: Option<ListId>) -> Result<()> {
        let connection = self.connect()?;
        let changed = connection.execute(
            "UPDATE adventures SET list_id = ?2, updated_at = ?3 WHERE id = ?1",
            (id.0, list.map(|list| list.0), now()),
        )?;
        expect_changed(changed, &format!("the adventure {}", id.0))
    }

    /// The GPX file of the track of `kind`, if the adventure has one.
    pub(crate) fn track_file(&self, id: AdventureId, kind: TrackKind) -> Result<Option<Vec<u8>>> {
        let connection = self.connect()?;
        Ok(connection
            .query_row(
                "SELECT gpx FROM tracks WHERE adventure_id = ?1 AND kind = ?2",
                (id.0, kind.key()),
                |row| row.get(0),
            )
            .optional()?)
    }

    /// The file names and the GPX file of the track of `kind`, if the adventure has one. One
    /// query, so `i` compares the stored track without a load of all adventures.
    pub(crate) fn track_files(
        &self,
        id: AdventureId,
        kind: TrackKind,
    ) -> Result<Option<(Vec<String>, Vec<u8>)>> {
        let connection = self.connect()?;
        let found: Option<(String, Vec<u8>)> = connection
            .query_row(
                "SELECT file_names, gpx FROM tracks WHERE adventure_id = ?1 AND kind = ?2",
                (id.0, kind.key()),
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        Ok(found.map(|(names, gpx)| (names.lines().map(str::to_owned).collect(), gpx)))
    }

    /// Writes an imported track in one transaction and returns the id of its adventure. The
    /// track replaces the track of the same kind. A tracked track sets the status `done` and
    /// widens the dates of the adventure to its days.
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

/// A trip of `from` fills a missing direction of `into`, so the cascade of the removal of
/// `from` drops only the trips that `into` already has.
fn move_trips(connection: &Connection, from: AdventureId, into: AdventureId) -> Result<()> {
    connection.execute(
        "UPDATE OR IGNORE trips SET adventure_id = ?2 WHERE adventure_id = ?1",
        (from.0, into.0),
    )?;
    Ok(())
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

/// A new adventure with the status `planned`, the default map layer and no dates. The column
/// default of `map_layer` names a retired layer, so the insert writes the layer.
pub(super) fn insert_adventure(connection: &Connection, name: &str) -> Result<AdventureId> {
    let time = now();
    connection.execute(
        "INSERT INTO adventures (name, status, map_layer, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?4)",
        (
            name,
            Status::Planned.key(),
            MapLayer::default().key(),
            &time,
        ),
    )?;
    Ok(AdventureId(connection.last_insert_rowid()))
}

/// An id that the user typed can name an adventure that another process removed.
pub(super) fn ensure_adventure(connection: &Connection, id: AdventureId) -> Result<()> {
    let known: Option<i64> = connection
        .query_row("SELECT id FROM adventures WHERE id = ?1", [id.0], |row| {
            row.get(0)
        })
        .optional()?;
    if known.is_none() {
        bail!("the adventure {} does not exist", id.0);
    }
    Ok(())
}

fn insert_track(connection: &Connection, id: AdventureId, track: &TrackDraft) -> Result<()> {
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
    append_link(
        connection,
        id,
        &format!("Outdooractive {}", track.kind.key()),
        url,
    )
}

/// The label of the link of a planned Outdooractive tour, from the import or from `oa`.
pub(super) const OUTDOORACTIVE_PLANNED: &str = "Outdooractive planned";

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

/// The status, the dates and the region that the track gives its adventure.
fn update_adventure(connection: &Connection, id: AdventureId, track: &TrackDraft) -> Result<()> {
    if track.kind == TrackKind::Tracked {
        connection.execute(
            "UPDATE adventures SET status = ?2 WHERE id = ?1",
            (id.0, Status::Done.key()),
        )?;
    }
    if let Some((first, last)) = track.days {
        // ISO dates sort as text, so MIN and MAX compare the days.
        connection.execute(
            "UPDATE adventures SET start_date = MIN(COALESCE(start_date, ?2), ?2),
                 end_date = MAX(COALESCE(end_date, ?3), ?3)
             WHERE id = ?1",
            (id.0, first.to_string(), last.to_string()),
        )?;
    }
    connection.execute(
        "UPDATE adventures SET region = COALESCE(region, ?2), updated_at = ?3 WHERE id = ?1",
        (id.0, &track.region, now()),
    )?;
    Ok(())
}

/// The tracks of all adventures, without their GPX files.
fn read_tracks(connection: &Connection) -> Result<HashMap<AdventureId, Vec<Track>>> {
    let mut statement = connection.prepare(
        "SELECT adventure_id, kind, file_names, distance_m, ascent_m, descent_m, min_ele_m,
             max_ele_m, total_s, moving_s, start_lat, start_lon, end_lat, end_lon, min_lat,
             min_lon, max_lat, max_lon, id
         FROM tracks",
    )?;
    let mut areas = read_areas(connection)?;
    let mut pois = read_pois(connection)?;
    let mut tracks: HashMap<AdventureId, Vec<Track>> = HashMap::new();
    let rows = statement.query_map([], |row| {
        Ok((AdventureId(row.get(0)?), row.get::<_, i64>(18)?, track(row)))
    })?;
    for row in rows {
        let (id, track_id, track) = row?;
        let mut track = track?;
        track.areas = areas.remove(&track_id).unwrap_or_default();
        track.pois = pois.remove(&track_id).unwrap_or_default();
        tracks.entry(id).or_default().push(track);
    }
    Ok(tracks)
}

/// One row of `read_tracks`.
fn track(row: &Row<'_>) -> Result<Track> {
    let kind: String = row.get(1)?;
    let file_names: String = row.get(2)?;
    let coordinate = |latitude: usize| -> rusqlite::Result<Coordinate> {
        Ok(Coordinate {
            latitude: row.get(latitude)?,
            longitude: row.get(latitude + 1)?,
        })
    };
    Ok(Track {
        kind: TrackKind::from_key(&kind).with_context(|| format!("a track has the kind {kind}"))?,
        file_names: file_names.lines().map(str::to_owned).collect(),
        stats: Stats {
            distance_m: row.get(3)?,
            ascent_m: row.get(4)?,
            descent_m: row.get(5)?,
            lowest_m: row.get(6)?,
            highest_m: row.get(7)?,
            total_s: row.get(8)?,
            moving_s: row.get(9)?,
            start: coordinate(10)?,
            end: coordinate(12)?,
            south_west: coordinate(14)?,
            north_east: coordinate(16)?,
        },
        areas: Vec::new(),
        pois: Vec::new(),
    })
}

/// An ISO date of the store.
fn date(text: Option<&str>) -> Result<Option<Date>> {
    text.map(|text| {
        text.parse()
            .with_context(|| format!("the store holds the date {text}"))
    })
    .transpose()
}

/// The tile layer of the column `map_layer`. An unknown key reads as the default layer with a
/// warning, so one bad row does not stop the load of all adventures.
fn layer_or_default(id: AdventureId, key: &str) -> MapLayer {
    MapLayer::from_key(key).unwrap_or_else(|| {
        tracing::warn!(
            id = id.0,
            layer = key,
            "an unknown map layer reads as the default"
        );
        MapLayer::default()
    })
}
