//! The last step of the import before the save: the stats, the days and the region of the
//! track.

use anyhow::{Context, Result};
use jiff::{Timestamp, tz::TimeZone};

use super::{Prepared, Services};
use crate::{
    geo::reverse,
    model::{Adventure, Coordinate, DateRange, TrackDraft, TrackKind, joined},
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
        days: if timed {
            days(&segments, zone)
        } else {
            Vec::new()
        },
        region,
        link: prepared.link,
    })
}

/// The date ranges of the points with a time, in `zone`: the first and the last day of each
/// segment, joined. A gap between two segments keeps the parts of a trip apart.
pub(crate) fn days(segments: &[Vec<Point>], zone: &TimeZone) -> Vec<DateRange> {
    let day = |time: Timestamp| time.to_zoned_datetime(zone.clone()).date();
    joined(
        segments
            .iter()
            .filter_map(|segment| {
                let mut times = segment.iter().filter_map(|point| point.time);
                let first = times.next()?;
                let (earliest, latest) = times.fold((first, first), |(earliest, latest), time| {
                    (earliest.min(time), latest.max(time))
                });
                Some((day(earliest), day(latest)))
            })
            .collect(),
    )
}

/// The closest name of the start from Nominatim. Without an answer, the adventure has no region,
/// and the log says why.
async fn region(services: &Services<'_>, start: Coordinate) -> Option<String> {
    match reverse::reverse(
        services.client,
        services.reverse,
        start.latitude,
        start.longitude,
        services.offline,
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
