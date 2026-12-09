//! The POIs along the tracks: one row per POI of a track. The start of a fetch removes the rows
//! and the mark of its track. A complete fetch writes all rows of one track in one transaction
//! and marks the track in `poi_fetches`. A new import of the track removes
//! its rows and its mark through the cascade.

use std::collections::{BTreeMap, HashMap};

use anyhow::Result;
use rusqlite::Connection;

use super::areas::stamped_track;
use super::{Store, now};
use crate::areas::Stamp;
use crate::model::{AdventureId, Coordinate, Poi, PoiCategory, TrackKind};

impl Store {
    /// Replaces the POIs of the track of `kind` of the adventure `id`. When the track went away
    /// or changed during the fetch, it writes nothing, because the POIs belong to the track of
    /// `stamp`.
    pub(crate) fn replace_pois(
        &self,
        id: AdventureId,
        kind: TrackKind,
        stamp: &Stamp,
        pois: &[Poi],
    ) -> Result<()> {
        self.write_pois(id, kind, stamp, pois, true)
    }

    /// Like `replace_pois`, but writes no mark in `poi_fetches`: the POIs are those of the part
    /// of the track that the offline file covers, so `r` and the next start ask again.
    pub(crate) fn replace_partial_pois(
        &self,
        id: AdventureId,
        kind: TrackKind,
        stamp: &Stamp,
        pois: &[Poi],
    ) -> Result<()> {
        self.write_pois(id, kind, stamp, pois, false)
    }

    fn write_pois(
        &self,
        id: AdventureId,
        kind: TrackKind,
        stamp: &Stamp,
        pois: &[Poi],
        complete: bool,
    ) -> Result<()> {
        self.edit(|connection| {
            let Some(track) = stamped_track(connection, id, kind, stamp)? else {
                return Ok(());
            };
            connection.execute("DELETE FROM pois WHERE track_id = ?1", [track])?;
            let fetched_at = now();
            let mut insert = connection.prepare(
                "INSERT INTO pois (track_id, osm_id, category, name, latitude, longitude, at_m,
                     off_m, opening_hours, tags, fetched_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            )?;
            for poi in pois {
                let tags = serde_json::to_string(&poi.tags)?;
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
                    &tags,
                    &fetched_at,
                ))?;
            }
            // The mark keeps a track with 0 POIs from a new fetch at the next start.
            if complete {
                connection.execute(
                    "INSERT OR REPLACE INTO poi_fetches (track_id, fetched_at) VALUES (?1, ?2)",
                    (track, &fetched_at),
                )?;
            } else {
                connection.execute("DELETE FROM poi_fetches WHERE track_id = ?1", [track])?;
            }
            Ok(())
        })
    }

    /// Removes the POIs and the fetch mark of the track of `kind` of the adventure `id`, at the
    /// start of a fetch, so the map shows only what the new fetch finds.
    pub(crate) fn clear_pois(&self, id: AdventureId, kind: TrackKind) -> Result<()> {
        self.edit(|connection| {
            for table in ["pois", "poi_fetches"] {
                connection.execute(
                    &format!(
                        "DELETE FROM {table} WHERE track_id IN
                             (SELECT id FROM tracks WHERE adventure_id = ?1 AND kind = ?2)"
                    ),
                    (id.0, kind.key()),
                )?;
            }
            Ok(())
        })
    }

    /// Whether a complete fetch stored the POIs of the track of `kind` of the adventure `id`,
    /// also when it found none.
    pub(crate) fn pois_fetched(&self, id: AdventureId, kind: TrackKind) -> Result<bool> {
        Ok(self.connect()?.query_row(
            "SELECT EXISTS (SELECT 1 FROM poi_fetches JOIN tracks ON tracks.id = track_id
                 WHERE adventure_id = ?1 AND kind = ?2)",
            (id.0, kind.key()),
            |row| row.get(0),
        )?)
    }
}

/// The POIs of each track, or of the tracks of the adventure `only`, by the id of the track,
/// each by the metre of its closest point. A row of a category that this version does not know
/// drops.
pub(super) fn read_pois(
    connection: &Connection,
    only: Option<i64>,
) -> Result<HashMap<i64, Vec<Poi>>> {
    let mut statement = connection.prepare(
        "SELECT track_id, osm_id, category, name, latitude, longitude, at_m, off_m, opening_hours,
             tags
         FROM pois
         WHERE ?1 IS NULL OR track_id IN (SELECT id FROM tracks WHERE adventure_id = ?1)
         ORDER BY track_id, at_m, off_m, id",
    )?;
    let mut pois: HashMap<i64, Vec<Poi>> = HashMap::new();
    let mut rows = statement.query([only])?;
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
            tags: read_tags(row.get(9)?),
        });
    }
    Ok(pois)
}

/// The tags of a POI row. A row of an older fetch has none, and a broken text shows no facts.
fn read_tags(text: Option<String>) -> BTreeMap<String, String> {
    text.and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}
