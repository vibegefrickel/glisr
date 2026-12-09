//! The GPX file of a track: the read, the points, the name, the missing elevations, the append
//! of a second tracked file and the write.
//!
//! The crate `gpx` reads no `<extensions>`, so a write drops them. The import keeps the bytes of
//! the file and writes the file again only after it changed the points.

use anyhow::{Context, Result};
use gpx::{Gpx, GpxVersion, TrackSegment, Waypoint};
use jiff::Timestamp;

use super::Point;
use crate::model::{Coordinate, TrackSource};

/// Parses a GPX file. A file without one point is an error, because a track needs a start.
pub(crate) fn read(bytes: &[u8]) -> Result<Gpx> {
    let gpx = gpx::read(bytes).context("read the GPX file")?;
    anyhow::ensure!(
        lines(&gpx).next().is_some(),
        "the GPX file has no track point and no route point"
    );
    Ok(gpx)
}

/// Writes the file as GPX. A file of an unknown version goes out as GPX 1.1.
pub(crate) fn write(gpx: &Gpx) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    if gpx.version == GpxVersion::Unknown {
        let gpx = Gpx {
            version: GpxVersion::Gpx11,
            ..gpx.clone()
        };
        gpx::write(&gpx, &mut bytes)
    } else {
        gpx::write(gpx, &mut bytes)
    }
    .context("write the GPX file")?;
    Ok(bytes)
}

/// The lines of the file with points: each track segment, then each route.
fn lines(gpx: &Gpx) -> impl Iterator<Item = &[Waypoint]> {
    gpx.tracks
        .iter()
        .flat_map(|track| {
            track
                .segments
                .iter()
                .map(|segment| segment.points.as_slice())
        })
        .chain(gpx.routes.iter().map(|route| route.points.as_slice()))
        .filter(|points| !points.is_empty())
}

/// Every point of the file that can take an elevation, in the order of `lines`.
fn points_mut(gpx: &mut Gpx) -> impl Iterator<Item = &mut Waypoint> {
    gpx.tracks
        .iter_mut()
        .flat_map(|track| track.segments.iter_mut())
        .flat_map(|segment| segment.points.iter_mut())
        .chain(
            gpx.routes
                .iter_mut()
                .flat_map(|route| route.points.iter_mut()),
        )
}

/// The segments of the track for the stats. A route counts as one segment.
pub(crate) fn segments(gpx: &Gpx) -> Vec<Vec<Point>> {
    lines(gpx)
        .map(|points| points.iter().map(point).collect())
        .collect()
}

fn point(waypoint: &Waypoint) -> Point {
    let position = waypoint.point();
    Point {
        coordinate: Coordinate {
            latitude: position.y(),
            longitude: position.x(),
        },
        // The crate `gpx` reads `NaN` and `inf` as numbers, and one of them spoils the sums.
        elevation: waypoint.elevation.filter(|elevation| elevation.is_finite()),
        time: waypoint.time.and_then(timestamp),
    }
}

/// The crate `gpx` keeps the time as a type of the crate `time`. Its ISO text is the one way to
/// jiff without a second time crate.
fn timestamp(time: gpx::Time) -> Option<Timestamp> {
    time.format().ok()?.parse().ok()
}

/// The name in the metadata, else the name of the first track or route. The file is untrusted,
/// so each run of control characters and white space becomes one space. A name that is empty
/// after that counts as no name.
pub(crate) fn name(gpx: &Gpx) -> Option<String> {
    let metadata = gpx
        .metadata
        .as_ref()
        .and_then(|metadata| metadata.name.clone());
    let track = gpx.tracks.first().and_then(|track| track.name.clone());
    let route = gpx.routes.first().and_then(|route| route.name.clone());
    [metadata, track, route]
        .into_iter()
        .flatten()
        .map(|name| one_line(&name))
        .find(|name| !name.is_empty())
}

/// The text on one line: each run of control characters and white space becomes one space.
fn one_line(text: &str) -> String {
    let is_gap = |character: char| character.is_control() || character.is_whitespace();
    text.split(is_gap)
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// The page of the tour on outdooractive.com, from the `<link>` of the metadata, of the first
/// track or of the first route. The file is untrusted, so only an `http` or `https` URL on
/// `outdooractive.com` counts.
pub(crate) fn outdooractive_link(gpx: &Gpx) -> Option<String> {
    let metadata = gpx.metadata.iter().flat_map(|metadata| &metadata.links);
    let tracks = gpx.tracks.iter().take(1).flat_map(|track| &track.links);
    let routes = gpx.routes.iter().take(1).flat_map(|route| &route.links);
    metadata
        .chain(tracks)
        .chain(routes)
        .find_map(|link| outdooractive_url(&link.href))
}

/// The URL in `href`, if it is a page of outdooractive.com.
pub(crate) fn outdooractive_url(href: &str) -> Option<String> {
    let url = reqwest::Url::parse(href.trim()).ok()?;
    let host = url.host_str()?;
    let on_site = host == "outdooractive.com" || host.ends_with(".outdooractive.com");
    (matches!(url.scheme(), "http" | "https") && on_site).then(|| url.to_string())
}

/// The service that wrote the file.
pub(crate) fn source(gpx: &Gpx) -> TrackSource {
    TrackSource::of_creator(gpx.creator.as_deref())
}

/// Tells if the point has no usable elevation: none, or one that is no finite number, as `point`
/// reads it.
fn lacks_elevation(waypoint: &Waypoint) -> bool {
    !waypoint.elevation.is_some_and(f64::is_finite)
}

/// The coordinates of the points without an elevation, in the order of the file.
pub(crate) fn missing_elevations(gpx: &Gpx) -> Vec<Coordinate> {
    lines(gpx)
        .flatten()
        .filter(|waypoint| lacks_elevation(waypoint))
        .map(|waypoint| point(waypoint).coordinate)
        .collect()
}

/// Gives the points without an elevation the values of `elevations`, in the order of
/// `missing_elevations`. A `None` leaves its point without an elevation.
pub(crate) fn fill_elevations(gpx: &mut Gpx, elevations: &[Option<f64>]) {
    let missing = points_mut(gpx).filter(|waypoint| lacks_elevation(waypoint));
    for (waypoint, &elevation) in missing.zip(elevations) {
        waypoint.elevation = elevation;
    }
}

/// The time of the first and of the last point of a line.
pub(crate) type Span = (Option<Timestamp>, Option<Timestamp>);

/// The span of each line, in the order of `segments`. The import compares them with the stored
/// segments to find the days that a track has already.
pub(crate) fn spans(gpx: &Gpx) -> Vec<Span> {
    lines(gpx).map(span).collect()
}

/// The time of the first and of the last timed point of a line. A device writes the first
/// points before it has a fix, often without a time, and the import, the sort and the stats
/// must all name the same start of the segment.
fn span(points: &[Waypoint]) -> Span {
    let time = |point: &Waypoint| point.time.and_then(timestamp);
    (
        points.iter().find_map(time),
        points.iter().rev().find_map(time),
    )
}

/// Keeps the lines whose span `keep` accepts. The import drops the segments that the stored
/// track has already. An empty line goes too.
pub(crate) fn retain_lines(mut gpx: Gpx, mut keep: impl FnMut(Span) -> bool) -> Gpx {
    let mut wanted = |points: &[Waypoint]| !points.is_empty() && keep(span(points));
    for track in &mut gpx.tracks {
        track.segments.retain(|segment| wanted(&segment.points));
    }
    gpx.routes.retain(|route| wanted(&route.points));
    gpx
}

/// The tracks and the routes of `stored` and of `added` join the first track of `stored` as
/// segments. The segments then sort by their first timestamp, and a segment without a time goes
/// last. The waypoints of `added` join those of `stored`, without a copy of a stored waypoint.
pub(crate) fn append(mut stored: Gpx, added: Gpx) -> Gpx {
    for waypoint in added.waypoints {
        if !stored.waypoints.contains(&waypoint) {
            stored.waypoints.push(waypoint);
        }
    }
    let mut tracks = std::mem::take(&mut stored.tracks).into_iter();
    let mut first = tracks.next().unwrap_or_default();
    let routes = std::mem::take(&mut stored.routes)
        .into_iter()
        .chain(added.routes)
        .map(|route| {
            let mut segment = TrackSegment::new();
            segment.points = route.points;
            segment
        });
    let mut segments: Vec<TrackSegment> = std::mem::take(&mut first.segments)
        .into_iter()
        .chain(tracks.flat_map(|track| track.segments))
        .chain(added.tracks.into_iter().flat_map(|track| track.segments))
        .chain(routes)
        .filter(|segment| !segment.points.is_empty())
        .collect();
    segments.sort_by_cached_key(|segment| {
        let (time, _) = span(&segment.points);
        (time.is_none(), time)
    });
    first.segments = segments;
    stored.tracks = vec![first];
    stored
}

#[cfg(test)]
mod tests;
