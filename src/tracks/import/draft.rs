//! The last step of the import before the save: the stats, the days and the region of the
//! track.

use std::sync::atomic::Ordering;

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
    // A planned track always names the region, as `glisr route regions` does. A tracked track
    // only fills a missing region.
    let needs_region =
        kind == TrackKind::Planned || existing.is_none_or(|adventure| adventure.region.is_none());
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
    joined(
        segments
            .iter()
            .filter_map(|segment| segment_days(segment, zone))
            .collect(),
    )
}

/// The day of the earliest and of the latest time of one segment, in `zone`, without a stray
/// time (`stats::trusted_times`). The question and the note of a second file name these days
/// too. `None` for a segment without a time.
pub(super) fn segment_days(segment: &[Point], zone: &TimeZone) -> Option<DateRange> {
    let day = |time: Timestamp| time.to_zoned_datetime(zone.clone()).date();
    let mut times = stats::trusted_times(segment).into_iter();
    let first = times.next()?;
    let (earliest, latest) = times.fold((first, first), |(earliest, latest), time| {
        (earliest.min(time), latest.max(time))
    });
    Some((day(earliest), day(latest)))
}

/// The closest name of the start from the offline file, else from Nominatim. Without an
/// answer, the adventure has no region, and the log says why.
async fn region(services: &Services<'_>, start: Coordinate) -> Option<String> {
    let local = reverse::offline_reverse(services.offline, start.latitude, start.longitude).await;
    if let Ok(Some(closest)) = local {
        return Some(closest.name);
    }
    services.asked_web.store(true, Ordering::Relaxed);
    match reverse::reverse(
        services.client,
        services.reverse,
        start.latitude,
        start.longitude,
        None,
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

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    /// A point at `time`.
    fn at(time: &str) -> Point {
        Point {
            coordinate: Coordinate {
                latitude: 50.9,
                longitude: 10.3,
            },
            elevation: None,
            time: time.parse().ok(),
        }
    }

    #[test]
    fn the_days_take_the_earliest_and_the_latest_time_in_the_zone() {
        // Berlin is UTC+2 in May. The points are out of order, and the segment crosses the local
        // midnight: 23:30 on the 18th to 00:30 on the 19th. In UTC, both lie on the 18th.
        let zone = TimeZone::get("Europe/Berlin").unwrap();
        let night = vec![
            at("2026-05-18T22:00:00Z"),
            at("2026-05-18T21:30:00Z"),
            at("2026-05-18T22:30:00Z"),
            at("2026-05-18T21:45:00Z"),
        ];
        let segments = [night];
        assert_eq!(
            days(&segments, &zone),
            [(date(2026, 5, 18), date(2026, 5, 19))]
        );
        assert_eq!(
            days(&segments, &TimeZone::UTC),
            [(date(2026, 5, 18), date(2026, 5, 18))]
        );
    }
}
