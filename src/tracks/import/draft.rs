//! The last step of the import before the save: the stats, the days and the region of the
//! track.

use anyhow::{Context, Result};
use jiff::{Timestamp, civil::Date, tz::TimeZone};

use super::{Prepared, Services};
use crate::{
    geo::reverse,
    model::{Adventure, Coordinate, TrackDraft, TrackKind},
    tracks::{Point, file, stats},
};

/// The stats, the days and the region of the track. The days of a tracked track are in `zone`.
pub(crate) async fn draft(
    services: &Services<'_>,
    existing: Option<&Adventure>,
    kind: TrackKind,
    zone: &TimeZone,
    prepared: Prepared,
) -> Result<TrackDraft> {
    let segments = file::segments(&prepared.gpx);
    let timed = kind == TrackKind::Tracked;
    let stats = stats::of_segments(&segments, timed).context("the track has no points")?;
    let needs_region = existing.is_none_or(|adventure| adventure.region.is_none());
    let region = if needs_region {
        region(services, stats.start).await
    } else {
        None
    };
    Ok(TrackDraft {
        kind,
        source: file::source(&prepared.gpx),
        file_names: prepared.file_names,
        gpx: prepared.bytes,
        stats,
        days: timed.then(|| days(&segments, zone)).flatten(),
        region,
        link: prepared.link,
    })
}

/// The first and the last day of the points with a time, in `zone`.
pub(super) fn days(segments: &[Vec<Point>], zone: &TimeZone) -> Option<(Date, Date)> {
    let mut times = segments.iter().flatten().filter_map(|point| point.time);
    let first = times.next()?;
    let (earliest, latest) = times.fold((first, first), |(earliest, latest), time| {
        (earliest.min(time), latest.max(time))
    });
    let day = |time: Timestamp| time.to_zoned_datetime(zone.clone()).date();
    Some((day(earliest), day(latest)))
}

/// The closest name of the start from Nominatim. Without an answer, the adventure has no region,
/// and the log says why.
async fn region(services: &Services<'_>, start: Coordinate) -> Option<String> {
    match reverse::reverse(
        services.client,
        services.reverse,
        start.latitude,
        start.longitude,
    )
    .await
    {
        Ok(closest) => Some(closest.name),
        Err(error) => {
            tracing::warn!(error = format!("{error:#}"), "find the name of the start");
            None
        }
    }
}
