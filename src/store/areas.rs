//! The protected areas along the tracks: one row per section of a track, and one mark per
//! source whose sections of a track are complete. A fetch writes its complete sources in one
//! transaction. A new import of the track removes its rows and its marks through the cascade.

use std::collections::HashMap;

use anyhow::{Context, Result};
use rusqlite::{Connection, OptionalExtension};

use super::{Store, now};
use crate::areas::Stamp;
use crate::model::{
    AdventureId, AreaClass, AreaMark, AreaSection, AreaSource, AreaWrite, TrackKind,
};

impl Store {
    /// Writes the sections of the track of `kind` of the adventure `id`: each write replaces
    /// the sections of its source. `AreaMark::Set` sets the mark of the source, `Drop` removes it
    /// because the sections can be incomplete, and `Keep` leaves the stored mark. When
    /// the track went away or changed during the fetch, it writes nothing, because the sections
    /// belong to the track of `stamp`.
    pub(crate) fn replace_areas(
        &self,
        id: AdventureId,
        kind: TrackKind,
        stamp: &Stamp,
        writes: &[AreaWrite],
    ) -> Result<()> {
        self.edit(|connection| {
            let Some(track) = stamped_track(connection, id, kind, stamp)? else {
                return Ok(());
            };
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
                match write.mark {
                    AreaMark::Set => connection.execute(
                        "INSERT INTO area_fetches (track_id, source, fetched_at) VALUES (?1, ?2, ?3)
                         ON CONFLICT (track_id, source) DO UPDATE SET fetched_at = excluded.fetched_at",
                        (track, source, &fetched_at),
                    )?,
                    AreaMark::Keep => 0,
                    AreaMark::Drop => connection.execute(
                        "DELETE FROM area_fetches WHERE track_id = ?1 AND source = ?2",
                        (track, source),
                    )?,
                };
            }
            Ok(())
        })
    }
}

/// The id of the track of `kind` of the adventure `id` while it still has the files and the
/// distance of `stamp`, so a fetch result never lands on a track that an import replaced.
pub(super) fn stamped_track(
    connection: &Connection,
    id: AdventureId,
    kind: TrackKind,
    stamp: &Stamp,
) -> Result<Option<i64>> {
    let track = connection
        .query_row(
            "SELECT id FROM tracks
             WHERE adventure_id = ?1 AND kind = ?2 AND file_names = ?3 AND distance_m = ?4",
            (
                id.0,
                kind.key(),
                stamp.file_names.join("\n"),
                stamp.distance_m,
            ),
            |row| row.get(0),
        )
        .optional()?;
    if track.is_none() {
        tracing::debug!(
            adventure = id.0,
            kind = kind.key(),
            "the track changed during the fetch, its result drops"
        );
    }
    Ok(track)
}

/// The sections of each track, by the id of the track, each by the metre of its start.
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
            class: AreaClass::from_key(&class)
                .with_context(|| format!("an area has the class {class}"))?,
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

#[cfg(test)]
impl Store {
    /// The stamp of the track of `kind` of the adventure `id` as it loads, or an empty stamp
    /// without that track, so a test can write a fetch result as the session does.
    pub(crate) fn stamp(&self, id: AdventureId, kind: TrackKind) -> Stamp {
        self.adventures()
            .ok()
            .and_then(|adventures| {
                adventures
                    .iter()
                    .find(|adventure| adventure.id == id)
                    .and_then(|adventure| adventure.track(kind))
                    .map(Stamp::of)
            })
            .unwrap_or(Stamp {
                file_names: Vec::new(),
                distance_m: 0,
            })
    }
}
