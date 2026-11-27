//! The protected areas along the tracks: one row per section of a track. A fetch replaces all
//! rows of one track in one transaction. A new import of the track removes its rows through
//! the cascade.

use std::collections::HashMap;

use anyhow::{Context, Result};
use rusqlite::Connection;

use super::{Store, now};
use crate::model::{AdventureId, AreaClass, AreaSection, AreaSource, TrackKind};

impl Store {
    /// Replaces the sections of the track of `kind` of the adventure `id`. An unknown track is
    /// an error, so a track that went away during the fetch keeps no rows.
    pub(crate) fn replace_areas(
        &self,
        id: AdventureId,
        kind: TrackKind,
        sections: &[AreaSection],
    ) -> Result<()> {
        self.edit(|connection| {
            let track: i64 = connection
                .query_row(
                    "SELECT id FROM tracks WHERE adventure_id = ?1 AND kind = ?2",
                    (id.0, kind.key()),
                    |row| row.get(0),
                )
                .with_context(|| format!("the {} track of the adventure {}", kind.key(), id.0))?;
            connection.execute("DELETE FROM areas WHERE track_id = ?1", [track])?;
            let fetched_at = now();
            let mut insert = connection.prepare(
                "INSERT INTO areas (track_id, source, class, name, area_id, from_m, to_m, fetched_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            )?;
            for section in sections {
                insert.execute((
                    track,
                    section.source.key(),
                    section.class.key(),
                    &section.name,
                    &section.area_id,
                    section.from_m,
                    section.to_m,
                    &fetched_at,
                ))?;
            }
            Ok(())
        })
    }
}

/// The sections of each track, by the id of the track, each by the metre of its start. An
/// unknown class reads as a plain protected area.
pub(super) fn read_areas(connection: &Connection) -> Result<HashMap<i64, Vec<AreaSection>>> {
    let mut statement = connection.prepare(
        "SELECT track_id, source, class, name, area_id, from_m, to_m FROM areas
         ORDER BY track_id, from_m, id",
    )?;
    let mut areas: HashMap<i64, Vec<AreaSection>> = HashMap::new();
    let mut rows = statement.query([])?;
    while let Some(row) = rows.next()? {
        let source: String = row.get(1)?;
        let class: String = row.get(2)?;
        areas.entry(row.get(0)?).or_default().push(AreaSection {
            source: AreaSource::from_key(&source)
                .with_context(|| format!("an area has the source {source}"))?,
            class: AreaClass::from_key(&class).unwrap_or(AreaClass::ProtectedArea),
            name: row.get(3)?,
            area_id: row.get(4)?,
            from_m: row.get(5)?,
            to_m: row.get(6)?,
        });
    }
    Ok(areas)
}
