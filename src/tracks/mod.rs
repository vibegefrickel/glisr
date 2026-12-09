//! The tracks of the Routes tab: the GPX file (`file`), the stats (`stats`), the elevations of
//! Open-Meteo (`elevation`), the match of a tracked track with a planned adventure (`matching`),
//! the lines and the elevation series of the tab (`shape`), the merge of two adventures (`merge`)
//! and the commands `glisr route import`, `glisr route export`, `glisr route merge` and
//! `glisr route list`.

pub(crate) mod brouter;
pub(crate) mod elevation;
pub(crate) mod export;
pub(crate) mod file;
pub(crate) mod import;
pub(crate) mod list;
mod matching;
pub(crate) mod merge;
pub(crate) mod regions;
pub(crate) mod shape;
pub(crate) mod split;
pub(crate) mod stats;

use anyhow::{Context, Result};
use jiff::Timestamp;

use crate::{
    model::{Adventure, AdventureId, Coordinate, Stats, TrackKind, find_named},
    store::Store,
};

/// One point of a track.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Point {
    pub(crate) coordinate: Coordinate,
    /// The elevation in metres. A file without `ele` has none.
    pub(crate) elevation: Option<f64>,
    pub(crate) time: Option<Timestamp>,
}

/// The coordinates of each segment, for the overlap of two tracks and the shapes of the map.
fn lines(segments: &[Vec<Point>]) -> Vec<Vec<Coordinate>> {
    segments
        .iter()
        .map(|segment| segment.iter().map(|point| point.coordinate).collect())
        .collect()
}

/// The lines of the stored track of `kind`. `None` when the adventure has no such track.
fn stored_lines(
    store: &Store,
    id: AdventureId,
    kind: TrackKind,
) -> Result<Option<Vec<Vec<Coordinate>>>> {
    let Some(bytes) = store.track_file(id, kind)? else {
        return Ok(None);
    };
    Ok(Some(lines(&file::segments(&file::read(&bytes)?))))
}

/// Finds an adventure by name without regard to case, or by id. Two adventures with one name are
/// an error that names both ids.
pub(crate) fn find_adventure<'a>(
    adventures: &'a [Adventure],
    query: &str,
) -> Result<&'a Adventure> {
    let query = query.trim();
    find_named(adventures, query, "adventures", |adventure| {
        (&adventure.name, adventure.id.0)
    })?
    .with_context(|| {
        format!("no adventure is named or numbered \"{query}\". `glisr route list` shows them")
    })
}

/// The report of a split or a merge on stdout: `headline` with the adventure `id`, then the
/// stats of each of its tracks.
pub(crate) fn report(
    store: &Store,
    id: AdventureId,
    headline: &str,
    output: &mut impl std::io::Write,
) -> Result<()> {
    let adventure = store
        .adventure(id)?
        .with_context(|| format!("the adventure {} is gone", id.0))?;
    writeln!(output, "{headline} {} \"{}\".", id.0, adventure.name)?;
    for track in &adventure.tracks {
        writeln!(output, "  {}: {}", track.kind.key(), summary(&track.stats))?;
    }
    Ok(())
}

/// The stats in one line: `169.3 km · ↑3420 m ↓3180 m · 210–970 m · 41:20 h, moving 33:05 h`.
pub(crate) fn summary(stats: &Stats) -> String {
    let mut parts = vec![
        kilometres(stats.distance_m),
        format!("↑{} m ↓{} m", stats.ascent_m, stats.descent_m),
    ];
    if let (Some(lowest), Some(highest)) = (stats.lowest_m, stats.highest_m) {
        parts.push(format!("{lowest}–{highest} m"));
    }
    if let (Some(total), Some(moving)) = (stats.total_s, stats.moving_s) {
        parts.push(format!("{}, moving {}", hours(total), hours(moving)));
    }
    parts.join(" · ")
}

/// Metres as km with one decimal: `6.1 km`.
pub(crate) fn kilometres(metres: u32) -> String {
    format!("{} km", km_number(metres))
}

/// Metres as km with one decimal, without the unit, for a range or a table column: `6.1`.
pub(crate) fn km_number(metres: u32) -> String {
    format!("{:.1}", f64::from(metres) / 1000.0)
}

/// Seconds as hours and minutes: `41:20 h`.
pub(crate) fn hours(seconds: u32) -> String {
    let minutes = seconds / 60;
    format!("{}:{:02} h", minutes / 60, minutes % 60)
}

#[cfg(test)]
mod tests;
