//! The tables of the offline file and the writer of a new file. Only `glisr data update` writes
//! the file, and it writes a new file each time.

use std::path::Path;

use anyhow::Context;
use geo::Rect;
use rusqlite::{Connection, params};

use super::{
    feature::{OsmArea, Place, Record},
    shape::{self, Rings},
};
use crate::model::{AreaSource, Poi};

/// The version of the tables. A file with another version needs a new `glisr data update`.
pub(crate) const VERSION: i64 = 1;

/// Each table with a box gets an R*Tree of the same id. A point has a box of zero size.
const TABLES: &str = "
CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE pois (
    id INTEGER PRIMARY KEY,
    osm_id TEXT NOT NULL,
    category TEXT NOT NULL,
    name TEXT,
    latitude REAL NOT NULL,
    longitude REAL NOT NULL,
    opening_hours TEXT,
    tags TEXT NOT NULL
);
CREATE VIRTUAL TABLE pois_index USING rtree(id, west, east, south, north);
CREATE TABLE areas (
    id INTEGER PRIMARY KEY,
    source TEXT NOT NULL CHECK (source IN ('osm', 'bfn')),
    class TEXT NOT NULL,
    name TEXT NOT NULL,
    area_id TEXT NOT NULL,
    shape TEXT NOT NULL
);
CREATE VIRTUAL TABLE areas_index USING rtree(id, west, east, south, north);
CREATE TABLE places (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    kind TEXT NOT NULL,
    latitude REAL NOT NULL,
    longitude REAL NOT NULL,
    population INTEGER NOT NULL
);
CREATE VIRTUAL TABLE places_index USING rtree(id, west, east, south, north);
CREATE INDEX places_name ON places (name COLLATE NOCASE);
CREATE TABLE coverage (region TEXT NOT NULL, shape TEXT NOT NULL);
";

/// A new offline file at `path`. The file is a temporary copy until the rename, so it skips the
/// journal and the syncs.
pub(crate) fn create(path: &Path) -> anyhow::Result<Connection> {
    let connection =
        Connection::open(path).with_context(|| format!("create {}", path.display()))?;
    connection.execute_batch("PRAGMA journal_mode = OFF; PRAGMA synchronous = OFF;")?;
    connection
        .execute_batch(TABLES)
        .context("create the tables of the offline file")?;
    set_meta(&connection, "schema_version", &VERSION.to_string())?;
    Ok(connection)
}

/// Writes one row of `meta`.
pub(crate) fn set_meta(connection: &Connection, key: &str, value: &str) -> anyhow::Result<()> {
    connection
        .execute(
            "INSERT OR REPLACE INTO meta (key, value) VALUES (?1, ?2)",
            params![key, value],
        )
        .with_context(|| format!("write {key} into the offline file"))?;
    Ok(())
}

/// Writes one record with its box.
pub(crate) fn insert(connection: &Connection, record: Record) -> anyhow::Result<()> {
    match record {
        Record::Poi(poi) => insert_poi(connection, &poi),
        Record::Area(area) => insert_area(connection, AreaSource::Osm, area),
        Record::Place(place) => insert_place(connection, &place),
    }
}

/// A POI row and its point in `pois_index`.
fn insert_poi(connection: &Connection, poi: &Poi) -> anyhow::Result<()> {
    connection
        .prepare_cached(
            "INSERT INTO pois (osm_id, category, name, latitude, longitude, opening_hours, tags)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        )?
        .execute(params![
            poi.osm_id,
            poi.category.key(),
            poi.name,
            poi.at.latitude,
            poi.at.longitude,
            poi.opening_hours,
            serde_json::to_string(&poi.tags)?,
        ])?;
    let at = [poi.at.longitude, poi.at.latitude];
    index(connection, "pois_index", Rect::new(at, at))
}

/// An area row of `source` and its box in `areas_index`. An area without a position gives no row.
pub(crate) fn insert_area(
    connection: &Connection,
    source: AreaSource,
    area: OsmArea,
) -> anyhow::Result<()> {
    let Some(rect) = bounds(&area.rings) else {
        return Ok(());
    };
    connection
        .prepare_cached(
            "INSERT INTO areas (source, class, name, area_id, shape)
             VALUES (?1, ?2, ?3, ?4, ?5)",
        )?
        .execute(params![
            source.key(),
            area.class.key(),
            area.name,
            area.area_id,
            shape::text(area.rings)?
        ])?;
    index(connection, "areas_index", rect)
}

/// A place row and its point in `places_index`.
fn insert_place(connection: &Connection, place: &Place) -> anyhow::Result<()> {
    connection
        .prepare_cached(
            "INSERT INTO places (name, kind, latitude, longitude, population)
             VALUES (?1, ?2, ?3, ?4, ?5)",
        )?
        .execute(params![
            place.name,
            place.kind,
            place.at.latitude,
            place.at.longitude,
            place.population
        ])?;
    let at = [place.at.longitude, place.at.latitude];
    index(connection, "places_index", Rect::new(at, at))
}

/// The box of all rings of a shape.
fn bounds(rings: &Rings) -> Option<Rect<f64>> {
    shape::bounds(rings.iter().flatten().flatten())
}

/// The box of the row that the last insert wrote.
fn index(connection: &Connection, table: &str, rect: Rect<f64>) -> anyhow::Result<()> {
    connection
        .prepare_cached(&format!(
            "INSERT INTO {table} (id, west, east, south, north) VALUES (?1, ?2, ?3, ?4, ?5)"
        ))?
        .execute(params![
            connection.last_insert_rowid(),
            rect.min().x,
            rect.max().x,
            rect.min().y,
            rect.max().y
        ])?;
    Ok(())
}

/// Writes the coverage of one region.
pub(crate) fn insert_coverage(
    connection: &Connection,
    region: &str,
    rings: Rings,
) -> anyhow::Result<()> {
    connection.execute(
        "INSERT INTO coverage (region, shape) VALUES (?1, ?2)",
        params![region, shape::text(rings)?],
    )?;
    Ok(())
}
