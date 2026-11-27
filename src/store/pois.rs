//! The POIs along the tracks: one row per POI of a track. A fetch replaces all rows of one track
//! in one transaction. A new import of the track removes its rows through the cascade.

use std::collections::HashMap;

use anyhow::{Context, Result};
use rusqlite::Connection;

use super::{Store, now};
use crate::model::{AdventureId, Coordinate, Poi, PoiCategory, TrackKind};

impl Store {
    /// Replaces the POIs of the track of `kind` of the adventure `id`. An unknown track is an
    /// error, so a track that went away during the fetch keeps no rows.
    pub(crate) fn replace_pois(
        &self,
        id: AdventureId,
        kind: TrackKind,
        pois: &[Poi],
    ) -> Result<()> {
        self.edit(|connection| {
            let track: i64 = connection
                .query_row(
                    "SELECT id FROM tracks WHERE adventure_id = ?1 AND kind = ?2",
                    (id.0, kind.key()),
                    |row| row.get(0),
                )
                .with_context(|| format!("the {} track of the adventure {}", kind.key(), id.0))?;
            connection.execute("DELETE FROM pois WHERE track_id = ?1", [track])?;
            let fetched_at = now();
            let mut insert = connection.prepare(
                "INSERT INTO pois (track_id, osm_id, category, name, latitude, longitude, at_m,
                     off_m, opening_hours, fetched_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            )?;
            for poi in pois {
                insert.execute((
                    track,
                    &poi.osm_id,
                    poi.category.key(),
                    &poi.name,
                    poi.at.latitude,
                    poi.at.longitude,
                    poi.at_m,
                    poi.off_m,
                    &poi.opening_hours,
                    &fetched_at,
                ))?;
            }
            Ok(())
        })
    }
}

/// The POIs of each track, by the id of the track, each by the metre of its closest point. A row
/// of a category that this version does not know drops.
pub(super) fn read_pois(connection: &Connection) -> Result<HashMap<i64, Vec<Poi>>> {
    let mut statement = connection.prepare(
        "SELECT track_id, osm_id, category, name, latitude, longitude, at_m, off_m, opening_hours
         FROM pois ORDER BY track_id, at_m, off_m, id",
    )?;
    let mut pois: HashMap<i64, Vec<Poi>> = HashMap::new();
    let mut rows = statement.query([])?;
    while let Some(row) = rows.next()? {
        let category: String = row.get(2)?;
        let Some(category) = PoiCategory::from_key(&category) else {
            continue;
        };
        pois.entry(row.get(0)?).or_default().push(Poi {
            osm_id: row.get(1)?,
            category,
            name: row.get(3)?,
            at: Coordinate {
                latitude: row.get(4)?,
                longitude: row.get(5)?,
            },
            at_m: row.get(6)?,
            off_m: row.get(7)?,
            opening_hours: row.get(8)?,
        });
    }
    Ok(pois)
}
