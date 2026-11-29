//! The protected areas along the tracks: one row per section of a track, and one mark per
//! source whose sections of a track are complete. A fetch writes its complete sources in one
//! transaction. A new import of the track removes its rows and its marks through the cascade.

use std::collections::HashMap;

use anyhow::{Context, Result};
use rusqlite::Connection;

use super::{Store, now};
use crate::model::{AdventureId, AreaClass, AreaSection, AreaSource, AreaWrite, TrackKind};

impl Store {
    /// Writes the sections of the track of `kind` of the adventure `id`: each write replaces
    /// the sections of its source, and a write with `mark` sets the mark of its source. An
    /// unknown track is an error, so a track that went away during the fetch keeps no rows.
    pub(crate) fn replace_areas(
        &self,
        id: AdventureId,
        kind: TrackKind,
        writes: &[AreaWrite],
    ) -> Result<()> {
        self.edit(|connection| {
            let track = track_id(connection, id, kind)?;
            let fetched_at = now();
            let mut insert = connection.prepare(
                "INSERT INTO areas (track_id, source, class, name, area_id, from_m, to_m, fetched_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            )?;
            for write in writes {
                let source = write.source.key();
                connection.execute(
                    "DELETE FROM areas WHERE track_id = ?1 AND source = ?2",
                    (track, source),
                )?;
                for section in &write.sections {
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
                if write.mark {
                    connection.execute(
                        "INSERT INTO area_fetches (track_id, source, fetched_at) VALUES (?1, ?2, ?3)
                         ON CONFLICT (track_id, source) DO UPDATE SET fetched_at = excluded.fetched_at",
                        (track, source, &fetched_at),
                    )?;
                }
            }
            Ok(())
        })
    }
}

/// The id of the track of `kind` of the adventure `id`.
pub(super) fn track_id(connection: &Connection, id: AdventureId, kind: TrackKind) -> Result<i64> {
    connection
        .query_row(
            "SELECT id FROM tracks WHERE adventure_id = ?1 AND kind = ?2",
            (id.0, kind.key()),
            |row| row.get(0),
        )
        .with_context(|| format!("the {} track of the adventure {}", kind.key(), id.0))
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

/// The marked sources of each track, by the id of the track, the BfN first.
pub(super) fn read_area_marks(connection: &Connection) -> Result<HashMap<i64, Vec<AreaSource>>> {
    // The BfN sorts before OSM, as in `AreaSource::ALL`.
    let mut statement = connection
        .prepare("SELECT track_id, source FROM area_fetches ORDER BY track_id, source")?;
    let mut marks: HashMap<i64, Vec<AreaSource>> = HashMap::new();
    let mut rows = statement.query([])?;
    while let Some(row) = rows.next()? {
        let source: String = row.get(1)?;
        marks.entry(row.get(0)?).or_default().push(
            AreaSource::from_key(&source)
                .with_context(|| format!("an area mark has the source {source}"))?,
        );
    }
    Ok(marks)
}
