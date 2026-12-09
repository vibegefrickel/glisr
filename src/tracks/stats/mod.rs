//! The stats of a track, pure: the distance, the ascent and the descent, the lowest and the
//! highest point, the start, the end and the bounding box, and for a tracked track the total time
//! and the moving time. The import calculates them one time and the store keeps them.

use ::geo::{Distance, Haversine, Point as GeoPoint};
use jiff::Timestamp;
use tuilibr::cells;

use super::Point;
use crate::{
    areas::corridor,
    model::{Coordinate, Stats},
};

/// The climb uses the mean elevation of the points within this length along the track. With
/// the threshold, it gives 3537 m up and 3666 m down for an Outdooractive tour, where
/// Outdooractive shows 3576 m and 3705 m. A raw threshold of 5 m gave 4299 m and 4429 m.
const SMOOTHING_M: f64 = 200.0;

/// A change of the smoothed elevation below this value is noise.
const ASCENT_THRESHOLD_M: f64 = 3.0;

/// A step between two points counts as moving from 1 km/h on. Real hikes then move at 4.5 to
/// 5 km/h, and a pause without points counts as a stop.
const MOVING_M_PER_S: f64 = 1000.0 / 3600.0;

/// The distance on the sphere in metres.
pub(crate) fn distance(from: Coordinate, to: Coordinate) -> f64 {
    let point = |coordinate: Coordinate| GeoPoint::new(coordinate.longitude, coordinate.latitude);
    Haversine.distance(point(from), point(to))
}

/// The stats of the segments. `None` without a point. With `timed`, the times of the points give
/// the total time and the moving time. A planned track has invented times, so it passes `false`.
pub(crate) fn of_segments(segments: &[Vec<Point>], timed: bool) -> Option<Stats> {
    let points = || segments.iter().flatten();
    let start = points().next()?.coordinate;
    let end = points().last()?.coordinate;
    let (ascent, descent) = segments
        .iter()
        .map(|segment| climb(segment))
        .fold((0.0, 0.0), |(up, down), (more_up, more_down)| {
            (up + more_up, down + more_down)
        });
    let elevations = || points().filter_map(|point| point.elevation);
    let (south_west, north_east) = bounds(points().map(|point| point.coordinate), start);
    let times = timed
        .then(|| times(segments))
        .flatten()
        .map(|(total, moving)| {
            (
                Some(cells::round_to_u32(total)),
                Some(cells::round_to_u32(moving)),
            )
        });
    let (total_s, moving_s) = times.unwrap_or_default();
    Some(Stats {
        distance_m: cells::round_to_u32(segments.iter().map(|segment| length(segment)).sum()),
        ascent_m: cells::round_to_u32(ascent),
        descent_m: cells::round_to_u32(descent),
        lowest_m: elevations().reduce(f64::min).map(height),
        highest_m: elevations().reduce(f64::max).map(height),
        total_s,
        moving_s,
        start,
        end,
        south_west,
        north_east,
    })
}

/// The steps between the neighbour points of one segment.
fn steps(segment: &[Point]) -> impl Iterator<Item = (&Point, &Point)> {
    segment.iter().zip(segment.iter().skip(1))
}

/// The length of one segment in metres. The gap between two segments does not count.
fn length(segment: &[Point]) -> f64 {
    steps(segment)
        .map(|(from, to)| distance(from.coordinate, to.coordinate))
        .sum()
}

/// The ascent and the descent of one segment. The smoothed elevation must change by the
/// threshold from the last counted point before it counts, so small noise adds nothing.
fn climb(segment: &[Point]) -> (f64, f64) {
    let points: Vec<(Coordinate, f64)> = segment
        .iter()
        .filter_map(|point| Some((point.coordinate, point.elevation?)))
        .collect();
    let mut elevations = smoothed(&points).into_iter();
    let Some(mut reference) = elevations.next() else {
        return (0.0, 0.0);
    };
    let (mut up, mut down) = (0.0, 0.0);
    for elevation in elevations {
        let change = elevation - reference;
        if change >= ASCENT_THRESHOLD_M {
            up += change;
            reference = elevation;
        } else if change <= -ASCENT_THRESHOLD_M {
            down -= change;
            reference = elevation;
        }
    }
    (up, down)
}

/// The mean elevation of the points within half the smoothing length before and after each
/// point. The window depends on the distance, so a file with dense points and a file with few
/// points give the same climb. A point farther away than half the length keeps its elevation.
fn smoothed(points: &[(Coordinate, f64)]) -> Vec<f64> {
    let mut along = Vec::with_capacity(points.len());
    let mut total = 0.0;
    for (index, (coordinate, _)) in points.iter().enumerate() {
        if let Some((previous, _)) = index
            .checked_sub(1)
            .and_then(|previous| points.get(previous))
        {
            total += distance(*previous, *coordinate);
        }
        along.push(total);
    }
    let half = SMOOTHING_M / 2.0;
    let (mut first, mut last, mut sum) = (0, 0, points.first().map_or(0.0, |point| point.1));
    let mut means = Vec::with_capacity(points.len());
    for position in &along {
        while position - along[first] > half {
            sum -= points[first].1;
            first += 1;
        }
        while last + 1 < points.len() && along[last + 1] - position <= half {
            last += 1;
            sum += points[last].1;
        }
        means.push(sum / (last - first + 1) as f64);
    }
    means
}

/// The south-west and the north-east corner of the coordinates. Each longitude stays within 180°
/// of the one before, so the box of a track across the antimeridian is narrow and a corner can
/// leave -180..=180.
pub(crate) fn bounds(
    coordinates: impl Iterator<Item = Coordinate>,
    first: Coordinate,
) -> (Coordinate, Coordinate) {
    let mut previous = first.longitude;
    coordinates.fold((first, first), |(south_west, north_east), coordinate| {
        previous = corridor::near(coordinate.longitude, previous);
        (
            Coordinate {
                latitude: south_west.latitude.min(coordinate.latitude),
                longitude: south_west.longitude.min(previous),
            },
            Coordinate {
                latitude: north_east.latitude.max(coordinate.latitude),
                longitude: north_east.longitude.max(previous),
            },
        )
    })
}

/// A gap this long between two times of one segment marks a fault of the device, for example
/// the GPS week rollover that gives a date years before the trip.
const STRAY_S: i64 = 7 * 24 * 3600;

/// The times of the points of `segment` in their order, without the stray times. The sorted
/// times split at each gap of more than `STRAY_S`, and only the largest group stays, the later
/// one on a tie. A recording of several weeks without such a gap keeps every time. The days and
/// the duration of an import use them, so one bad point gives no trip of several years.
pub(crate) fn trusted_times(segment: &[Point]) -> Vec<Timestamp> {
    let times: Vec<Timestamp> = segment.iter().filter_map(|point| point.time).collect();
    let mut sorted = times.clone();
    sorted.sort_unstable();
    // `max_by_key` gives the last of equal groups, so a tie keeps the later group.
    let Some(kept) = sorted
        .chunk_by(|earlier, later| later.as_second() - earlier.as_second() <= STRAY_S)
        .max_by_key(|group| group.len())
    else {
        return times;
    };
    let (Some(&first), Some(&last)) = (kept.first(), kept.last()) else {
        return times;
    };
    times
        .into_iter()
        .filter(|time| (first..=last).contains(time))
        .collect()
}

/// The total time and the moving time in seconds, summed over the segments. The night between
/// two segments of a trip of several days does not count, and neither does a stray time
/// (`trusted_times`). `None` without two timed points.
fn times(segments: &[Vec<Point>]) -> Option<(f64, f64)> {
    let mut timed = false;
    let (mut total, mut moving) = (0.0, 0.0);
    for segment in segments {
        let trusted = trusted_times(segment);
        let [first, .., last] = trusted.as_slice() else {
            continue;
        };
        timed = true;
        total += last.duration_since(*first).as_secs_f64();
        moving += steps(segment)
            .map(|(from, to)| (elapsed(from, to), distance(from.coordinate, to.coordinate)))
            .filter(|&(time, way)| time > 0.0 && way / time >= MOVING_M_PER_S)
            .map(|(time, _)| time)
            .sum::<f64>();
    }
    timed.then_some((total, moving))
}

/// The seconds from `from` to `to`. A point without a time gives 0.
fn elapsed(from: &Point, to: &Point) -> f64 {
    match (from.time, to.time) {
        (Some(from), Some(to)) => to.duration_since(from).as_secs_f64(),
        _ => 0.0,
    }
}

/// An elevation in whole metres. The Dead Sea and Mount Everest both fit.
fn height(value: f64) -> i32 {
    let whole = cells::trunc_to_i64(value.round()).clamp(i64::from(i32::MIN), i64::from(i32::MAX));
    i32::try_from(whole).unwrap_or_default()
}

#[cfg(test)]
mod tests;
