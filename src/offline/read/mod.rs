//! The read of the offline file for the Routes tab and `glisr data status`, synchronous. The
//! R*Tree indexes give the rows in a box, and the exact checks follow in Rust.

use std::{
    collections::{BTreeMap, HashSet},
    path::Path,
};

use anyhow::{Context, bail};
use geo::{BoundingRect, Contains, Distance, Haversine, Intersects, MultiPolygon, Point, Rect};
use rusqlite::{Connection, OpenFlags, Row, params};

use super::{feature::Place, schema, shape};
use crate::{
    areas::sections::Area,
    model::{AreaClass, AreaSource, Coordinate, Poi, PoiCategory},
};

/// The open offline file with its coverage in memory.
#[derive(Debug)]
pub(crate) struct Offline {
    connection: Connection,
    /// Each region with its shape and the box of the shape. The box test is cheap and rejects
    /// most points before the test against about 1300 vertices.
    coverage: Vec<(String, MultiPolygon<f64>, Option<Rect<f64>>)>,
}

/// The rows of the three tables of `glisr data status`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Counts {
    pub(crate) pois: i64,
    pub(crate) areas: i64,
    pub(crate) places: i64,
}

impl Offline {
    /// Opens the file read-only. A missing file is `None`, a file of another version an error.
    pub(crate) fn open(path: &Path) -> anyhow::Result<Option<Self>> {
        if !path.exists() {
            return Ok(None);
        }
        let connection = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .with_context(|| format!("open {}", path.display()))?;
        let version: Option<String> = connection
            .query_row(
                "SELECT value FROM meta WHERE key = 'schema_version'",
                [],
                |row| row.get(0),
            )
            .ok();
        if version != Some(schema::VERSION.to_string()) {
            bail!(
                "{} has another version. Run `glisr data update`",
                path.display()
            );
        }
        let coverage = connection
            .prepare("SELECT region, shape FROM coverage ORDER BY rowid")?
            .query_map([], |row| Ok((row.get(0)?, row.get::<_, String>(1)?)))?
            .map(|row| {
                let (region, text) = row?;
                let shape = shape::multi_polygon(&shape::read(&text)?);
                let bounds = shape.bounding_rect();
                Ok((region, shape, bounds))
            })
            .collect::<anyhow::Result<_>>()?;
        Ok(Some(Self {
            connection,
            coverage,
        }))
    }

    /// The POIs inside any of the boxes, each once, in the order of the file.
    pub(crate) fn pois(&self, boxes: &[Rect<f64>]) -> anyhow::Result<Vec<Poi>> {
        let mut statement = self.connection.prepare_cached(
            "SELECT p.id, p.osm_id, p.category, p.name, p.latitude, p.longitude,
                    p.opening_hours, p.tags
             FROM pois_index AS i JOIN pois AS p ON p.id = i.id
             WHERE i.west <= ?2 AND i.east >= ?1 AND i.south <= ?4 AND i.north >= ?3
               AND p.longitude BETWEEN ?1 AND ?2 AND p.latitude BETWEEN ?3 AND ?4",
        )?;
        let mut found = BTreeMap::new();
        for rect in boxes {
            let mut rows = statement.query(corners(*rect))?;
            while let Some(row) = rows.next()? {
                if let Some(poi) = poi(row)? {
                    found.insert(row.get::<_, i64>(0)?, poi);
                }
            }
        }
        Ok(found.into_values().collect())
    }

    /// The areas of `source` whose box touches `rect`, in the order of the file. The filter by
    /// source runs in SQL, so the shapes of the other source stay unparsed.
    pub(crate) fn areas(&self, rect: Rect<f64>, source: AreaSource) -> anyhow::Result<Vec<Area>> {
        let mut areas = Vec::new();
        self.read_areas(rect, source, |_, _| true, &mut areas)?;
        Ok(areas)
    }

    /// The areas of `source` whose box touches any of the boxes, each area id once, in the order
    /// of the boxes. Only the first row of an area id gets its shape parsed, so a large area
    /// along many boxes costs one parse. An area without an id goes by its row, so two such
    /// areas both stay, as in the web read.
    pub(crate) fn areas_once(
        &self,
        boxes: &[Rect<f64>],
        source: AreaSource,
    ) -> anyhow::Result<Vec<Area>> {
        let mut known = HashSet::new();
        let mut areas = Vec::new();
        for rect in boxes {
            self.read_areas(
                *rect,
                source,
                |row, id| {
                    known.insert(if id.is_empty() {
                        Err(row)
                    } else {
                        Ok(id.to_owned())
                    })
                },
                &mut areas,
            )?;
        }
        Ok(areas)
    }

    /// Adds the areas of `source` in `rect` to `areas`, in the order of the file. A row whose
    /// row id and area id `wanted` refuses stays unparsed.
    fn read_areas(
        &self,
        rect: Rect<f64>,
        source: AreaSource,
        mut wanted: impl FnMut(i64, &str) -> bool,
        areas: &mut Vec<Area>,
    ) -> anyhow::Result<()> {
        let mut statement = self.connection.prepare_cached(
            "SELECT a.source, a.class, a.name, a.area_id, a.shape, a.id
             FROM areas_index AS i JOIN areas AS a ON a.id = i.id
             WHERE i.west <= ?2 AND i.east >= ?1 AND i.south <= ?4 AND i.north >= ?3
               AND a.source = ?5
             ORDER BY a.id",
        )?;
        let [west, east, south, north] = corners(rect);
        let mut rows = statement.query(params![west, east, south, north, source.key()])?;
        while let Some(row) = rows.next()? {
            let (Some(source), Some(class)) = (
                AreaSource::from_key(&row.get::<_, String>(0)?),
                AreaClass::from_key(&row.get::<_, String>(1)?),
            ) else {
                continue;
            };
            let id: String = row.get(3)?;
            if !wanted(row.get(5)?, &id) {
                continue;
            }
            areas.push(Area {
                source,
                class,
                name: row.get(2)?,
                id,
                shape: shape::multi_polygon(&shape::read(&row.get::<_, String>(4)?)?),
            });
        }
        Ok(())
    }

    /// The places within `radius_m` of `at`, the nearest first.
    pub(crate) fn places_near(&self, at: Coordinate, radius_m: f64) -> anyhow::Result<Vec<Place>> {
        let mut statement = self.connection.prepare_cached(
            "SELECT p.name, p.kind, p.latitude, p.longitude, p.population
             FROM places_index AS i JOIN places AS p ON p.id = i.id
             WHERE i.west <= ?2 AND i.east >= ?1 AND i.south <= ?4 AND i.north >= ?3",
        )?;
        let centre = point(at);
        let mut near: Vec<(f64, Place)> = statement
            .query_map(corners(shape::around(at, radius_m)), place)?
            .map(|row| {
                let place = row?;
                Ok((Haversine.distance(centre, point(place.at)), place))
            })
            .filter(|row| row.as_ref().map_or(true, |(metres, _)| *metres <= radius_m))
            .collect::<rusqlite::Result<_>>()?;
        near.sort_by(|(left, _), (right, _)| left.total_cmp(right));
        Ok(near.into_iter().map(|(_, place)| place).collect())
    }

    /// At most `limit` places whose name starts with `start`, without regard to the case of the
    /// ASCII letters, the largest population first.
    pub(crate) fn places_named(&self, start: &str, limit: usize) -> anyhow::Result<Vec<Place>> {
        let pattern = format!(
            "{}%",
            start
                .replace('\\', "\\\\")
                .replace('%', "\\%")
                .replace('_', "\\_")
        );
        let limit = i64::try_from(limit).unwrap_or(i64::MAX);
        let places = self
            .connection
            .prepare_cached(
                "SELECT name, kind, latitude, longitude, population FROM places
                 WHERE name LIKE ?1 ESCAPE '\\' ORDER BY population DESC, name LIMIT ?2",
            )?
            .query_map(params![pattern, limit], place)?
            .collect::<rusqlite::Result<_>>()?;
        Ok(places)
    }

    /// Whether `at` lies inside the coverage of a region.
    pub(crate) fn covers(&self, at: Coordinate) -> bool {
        let at = point(at);
        self.coverage.iter().any(|(_, shape, bounds)| {
            bounds.is_some_and(|bounds| bounds.intersects(&at)) && shape.contains(&at)
        })
    }

    /// The regions of the coverage, in the order of the update.
    pub(crate) fn regions(&self) -> impl Iterator<Item = &str> {
        self.coverage.iter().map(|(region, ..)| region.as_str())
    }

    /// The rows of `meta`, ordered by the key.
    pub(crate) fn meta(&self) -> anyhow::Result<Vec<(String, String)>> {
        let rows = self
            .connection
            .prepare("SELECT key, value FROM meta ORDER BY key")?
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(rows)
    }

    /// The number of POIs, areas and places.
    pub(crate) fn counts(&self) -> anyhow::Result<Counts> {
        let count = |table: &str| -> anyhow::Result<i64> {
            Ok(self
                .connection
                .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| {
                    row.get(0)
                })?)
        };
        Ok(Counts {
            pois: count("pois")?,
            areas: count("areas")?,
            places: count("places")?,
        })
    }
}

/// A POI of a row of `pois`. A category that glisr does not know gives `None`.
fn poi(row: &Row<'_>) -> rusqlite::Result<Option<Poi>> {
    let Some(category) = PoiCategory::from_key(&row.get::<_, String>(2)?) else {
        return Ok(None);
    };
    let tags: String = row.get(7)?;
    Ok(Some(Poi {
        osm_id: row.get(1)?,
        category,
        name: row.get(3)?,
        at: Coordinate {
            latitude: row.get(4)?,
            longitude: row.get(5)?,
        },
        at_m: 0,
        off_m: 0,
        opening_hours: row.get(6)?,
        tags: serde_json::from_str(&tags).unwrap_or_default(),
    }))
}

/// A place of a row with the name, the kind, the point and the population.
fn place(row: &Row<'_>) -> rusqlite::Result<Place> {
    Ok(Place {
        name: row.get(0)?,
        kind: row.get(1)?,
        at: Coordinate {
            latitude: row.get(2)?,
            longitude: row.get(3)?,
        },
        population: row.get(4)?,
    })
}

/// The `geo` point of a coordinate.
fn point(at: Coordinate) -> Point<f64> {
    Point::new(at.longitude, at.latitude)
}

/// The west, east, south and north edge of a box.
fn corners(rect: Rect<f64>) -> [f64; 4] {
    [rect.min().x, rect.max().x, rect.min().y, rect.max().y]
}

#[cfg(test)]
mod tests;
