//! The read of the adventures of the Routes tab and their tracks. The load leaves out the GPX
//! files, so the list stays small. `track_file` reads one file on request.

use std::collections::HashMap;

use anyhow::{Context, Result};
use jiff::civil::Date;
use rusqlite::{Connection, OptionalExtension, Row};

use super::{
    Store,
    areas::{read_area_marks, read_areas},
    ensure_exists,
    load::{Links, read_links},
    now,
    pois::read_pois,
};
use crate::{
    model::{
        Activity, Adventure, AdventureId, Coordinate, DateRange, ListId, MapLayer, Stats, Status,
        Track, TrackKind, ranges_of,
    },
    pois::facts,
};

impl Store {
    /// The adventures in the order of their ids, each with its tracks. The reads share one read
    /// transaction, so a merge of another process cannot land between them. Each track holds
    /// only the POIs that its activity and its group show (`facts::shows`).
    pub(crate) fn adventures(&self) -> Result<Vec<Adventure>> {
        self.read_adventures(None)
    }

    /// The adventure `id` with its tracks, as `adventures` gives it, or `None` when it is gone.
    /// It reads only the tracks, the POIs and the areas of that adventure.
    pub(crate) fn adventure(&self, id: AdventureId) -> Result<Option<Adventure>> {
        Ok(self.read_adventures(Some(id))?.pop())
    }

    /// The adventures of `adventures`, or only the adventure `only`.
    fn read_adventures(&self, only: Option<AdventureId>) -> Result<Vec<Adventure>> {
        let mut connection = self.connect()?;
        let connection = connection.transaction()?;
        let mut tracks = read_tracks(&connection, only)?;
        let mut links = read_links(&connection, Links::Adventures)?;
        let mut parts = read_parts(&connection, only)?;
        let mut statement = connection.prepare(
            "SELECT id, name, status, start_date, end_date, region, notes, post_notes, map_layer,
                    list_id, outdooractive_url, activity, group_trip
             FROM adventures WHERE ?1 IS NULL OR id = ?1 ORDER BY id",
        )?;
        let mut adventures = Vec::new();
        let mut cursor = statement.query([only.map(|id| id.0)])?;
        while let Some(row) = cursor.next()? {
            let id = AdventureId(row.get(0)?);
            let status: String = row.get(2)?;
            let layer: String = row.get(8)?;
            let activity: String = row.get(11)?;
            let activity = Activity::from_key(&activity)
                .with_context(|| format!("the adventure {} has the activity {activity}", id.0))?;
            let mut own = tracks.remove(&id).unwrap_or_default();
            let group: bool = row.get(12)?;
            for track in &mut own {
                track.pois.retain(|poi| facts::shows(activity, group, poi));
            }
            own.sort_by_key(|track| track.kind == TrackKind::Tracked);
            adventures.push(Adventure {
                id,
                name: row.get(1)?,
                status: Status::from_key(&status)
                    .with_context(|| format!("the adventure {} has the status {status}", id.0))?,
                start_date: date(row.get::<_, Option<String>>(3)?.as_deref())?,
                end_date: date(row.get::<_, Option<String>>(4)?.as_deref())?,
                parts: parts.remove(&id).unwrap_or_default(),
                region: row.get(5)?,
                notes: row.get(6)?,
                post_notes: row.get(7)?,
                links: links.remove(&id.0).unwrap_or_default(),
                outdooractive_url: row.get(10)?,
                tracks: own,
                map_layer: layer_or_default(id, &layer),
                list_id: row.get::<_, Option<i64>>(9)?.map(ListId),
                activity,
                group,
            });
        }
        Ok(adventures)
    }

    /// The GPX file of the track of `kind`, if the adventure has one.
    pub(crate) fn track_file(&self, id: AdventureId, kind: TrackKind) -> Result<Option<Vec<u8>>> {
        Ok(read_track_files(&self.connect()?, id, kind)?.map(|(_, gpx)| gpx))
    }
}

/// The file names and the GPX file of the track of `kind`, if the adventure has one. The import,
/// the check of a merge and the check of a split share it.
pub(super) fn read_track_files(
    connection: &Connection,
    id: AdventureId,
    kind: TrackKind,
) -> Result<Option<(Vec<String>, Vec<u8>)>> {
    let found: Option<(String, Vec<u8>)> = connection
        .query_row(
            "SELECT file_names, gpx FROM tracks WHERE adventure_id = ?1 AND kind = ?2",
            (id.0, kind.key()),
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    Ok(found.map(|(names, gpx)| (names.lines().map(str::to_owned).collect(), gpx)))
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
    ensure_exists(connection, "adventures", id.0, "the adventure")
}

/// An adventure as the TUI showed it. SQLite gives the id of the newest removed row to the next
/// new adventure, so a write with the shown name refuses a row with another name. A bare id
/// writes without this check.
#[derive(Debug, Clone)]
pub(crate) struct Shown {
    pub(crate) id: AdventureId,
    pub(crate) name: Option<String>,
}

impl From<AdventureId> for Shown {
    fn from(id: AdventureId) -> Self {
        Self { id, name: None }
    }
}

/// Makes sure that the shown adventure still has its name, and gives its id. The caller holds
/// the transaction, so no other write lands between the check and the write.
pub(super) fn ensure_shown(connection: &Connection, shown: Shown) -> Result<AdventureId> {
    let Some(name) = shown.name else {
        return Ok(shown.id);
    };
    let stored: Option<String> = connection
        .query_row(
            "SELECT name FROM adventures WHERE id = ?1",
            [shown.id.0],
            |row| row.get(0),
        )
        .optional()?;
    anyhow::ensure!(
        stored.as_ref() == Some(&name),
        "the adventure {name} changed outside glisr"
    );
    Ok(shown.id)
}

/// Makes sure that the shown adventure exists and still has its name, and gives its id.
pub(super) fn shown_adventure(connection: &Connection, shown: Shown) -> Result<AdventureId> {
    ensure_adventure(connection, shown.id)?;
    ensure_shown(connection, shown)
}

/// The tracks of all adventures, or of the adventure `only`, without their GPX files.
fn read_tracks(
    connection: &Connection,
    only: Option<AdventureId>,
) -> Result<HashMap<AdventureId, Vec<Track>>> {
    let mut statement = connection.prepare(
        "SELECT adventure_id, kind, file_names, distance_m, ascent_m, descent_m, min_ele_m,
             max_ele_m, total_s, moving_s, start_lat, start_lon, end_lat, end_lon, min_lat,
             min_lon, max_lat, max_lon, id
         FROM tracks WHERE ?1 IS NULL OR adventure_id = ?1",
    )?;
    let only = only.map(|id| id.0);
    let mut areas = read_areas(connection, only)?;
    let mut marks = read_area_marks(connection)?;
    let mut pois = read_pois(connection, only)?;
    let mut tracks: HashMap<AdventureId, Vec<Track>> = HashMap::new();
    let rows = statement.query_map([only], |row| {
        Ok((AdventureId(row.get(0)?), row.get::<_, i64>(18)?, track(row)))
    })?;
    for row in rows {
        let (id, track_id, track) = row?;
        let mut track = track?;
        track.areas = areas.remove(&track_id).unwrap_or_default();
        track.area_marks = marks.remove(&track_id).unwrap_or_default();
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
        area_marks: Vec::new(),
        pois: Vec::new(),
    })
}

/// The date ranges of each adventure in parts, or of the adventure `only`, sorted by their start.
pub(super) fn read_parts(
    connection: &Connection,
    only: Option<AdventureId>,
) -> Result<HashMap<AdventureId, Vec<DateRange>>> {
    let mut statement = connection.prepare(
        "SELECT adventure_id, start_date, end_date FROM adventure_parts
         WHERE ?1 IS NULL OR adventure_id = ?1 ORDER BY adventure_id, start_date",
    )?;
    let mut parts: HashMap<AdventureId, Vec<DateRange>> = HashMap::new();
    let mut cursor = statement.query([only.map(|id| id.0)])?;
    while let Some(row) = cursor.next()? {
        let start: String = row.get(1)?;
        let end: String = row.get(2)?;
        let range = (day(&start)?, day(&end)?);
        parts
            .entry(AdventureId(row.get(0)?))
            .or_default()
            .push(range);
    }
    Ok(parts)
}

/// The date ranges of one adventure, as `Adventure::ranges` gives them.
pub(super) fn read_ranges(connection: &Connection, id: AdventureId) -> Result<Vec<DateRange>> {
    let parts = read_parts(connection, Some(id))?
        .remove(&id)
        .unwrap_or_default();
    let (start, end): (Option<String>, Option<String>) = connection.query_row(
        "SELECT start_date, end_date FROM adventures WHERE id = ?1",
        [id.0],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    Ok(ranges_of(
        &parts,
        date(start.as_deref())?,
        date(end.as_deref())?,
    ))
}

/// An ISO date of the store.
fn date(text: Option<&str>) -> Result<Option<Date>> {
    text.map(day).transpose()
}

/// One ISO date of the store that must be there, as in a part.
fn day(text: &str) -> Result<Date> {
    text.parse()
        .with_context(|| format!("the store holds the date {text}"))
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
