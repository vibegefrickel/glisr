//! The lines of a track for a query along it, pure: the parts of the track near a region, the
//! simplification with Visvalingam–Whyatt (`geo`), the largest distance of the track from the
//! simplified line, and the fit of a query text to a limit of bytes. The query of the POIs, the
//! filter of the BfN and the query of the OSM areas share it.
//!
//! Visvalingam–Whyatt drops a point by the area of its triangle, not by its distance: the tip of
//! an out-and-back spur has a triangle of the area 0 and drops at any tolerance. The query of the
//! POIs and of the OSM areas widens its radius by the distance of the dropped points, so the tip
//! stays in the corridor. A filter without a radius takes `within`, a Douglas–Peucker that keeps
//! each point of the track within its tolerance. Douglas–Peucker of `geo` recurses once per kept
//! point and overflows the stack of a task on a long track, so `within` keeps its own stack.

#[cfg(test)]
mod tests;

use geo::{LineString, SimplifyVwIdx};

use crate::{http, model::Coordinate, tracks::stats::distance};

/// The metres per degree of latitude on the sphere of `geo::Haversine`.
pub(crate) const METRES_PER_DEGREE: f64 = 111_195.08;

/// The first tolerance of the simplification in metres. Each step multiplies it by √2, so the
/// query uses most of its limit. Visvalingam–Whyatt takes its square, an area.
const FIRST_TOLERANCE: f64 = 10.0;

/// The steps of the simplification. The last tolerance is about 5000 km, which leaves the two
/// ends of the line.
const STEPS: u32 = 40;

/// The margin of the radius in metres for the rounding of the coordinates to 5 decimals.
const ROUNDING_M: f64 = 5.0;

/// The margin of the radius for the plane of `simplified`. The plane at the latitude of each
/// point differs from the sphere of `geo::Haversine` by less than 1 % for a distance of a few
/// kilometres.
const STRETCH: f64 = 1.05;

/// A query along simplified lines, the radius around the lines that covers the track, and the
/// length of the lines.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Query {
    pub(crate) text: String,
    pub(crate) radius_m: u32,
    pub(crate) length_m: f64,
}

/// The parts of `lines` where `keep` holds: each run of points that `keep` holds, with the point
/// before and the point after the run, so a crossing of the border of the region stays in the
/// part.
pub(crate) fn parts(
    lines: &[Vec<Coordinate>],
    keep: impl Fn(Coordinate) -> bool,
) -> Vec<Vec<Coordinate>> {
    let mut parts = Vec::new();
    for line in lines {
        let held: Vec<bool> = line.iter().map(|&point| keep(point)).collect();
        let near = |index: usize| {
            index
                .checked_sub(1)
                .into_iter()
                .chain([index, index + 1])
                .any(|index| held.get(index).copied().unwrap_or(false))
        };
        let mut part = Vec::new();
        for (index, &point) in line.iter().enumerate() {
            if near(index) {
                part.push(point);
            } else if !part.is_empty() {
                parts.push(std::mem::take(&mut part));
            }
        }
        if !part.is_empty() {
            parts.push(part);
        }
    }
    parts
}

/// The query of `segments` that fits `limit` bytes after the form encoding: one simplified line
/// per segment, else one joined line, which needs fewer bytes. `text` writes the query of the
/// lines with a radius. `base_m` is the radius around the track itself. `None` without a
/// segment.
pub(crate) fn fit(
    segments: &[Vec<Coordinate>],
    base_m: u32,
    limit: usize,
    text: impl Fn(&[Vec<Coordinate>], u32) -> String,
) -> Option<Query> {
    if segments.is_empty() {
        return None;
    }
    let (separate, fits) = fitted(segments, base_m, limit, &text);
    if fits || segments.len() == 1 {
        return Some(separate);
    }
    Some(fitted(&[segments.concat()], base_m, limit, &text).0)
}

/// The query of `lines` with the smallest tolerance that fits `limit`, and `true` when it fits.
/// Without a fit after `STEPS` steps, the last query.
pub(crate) fn fitted(
    lines: &[Vec<Coordinate>],
    base_m: u32,
    limit: usize,
    text: impl Fn(&[Vec<Coordinate>], u32) -> String,
) -> (Query, bool) {
    let mut tolerance = FIRST_TOLERANCE;
    let mut query = Query {
        text: String::new(),
        radius_m: base_m,
        length_m: 0.0,
    };
    for _ in 0..STEPS {
        let mut deviation = 0.0_f64;
        let kept: Vec<Vec<Coordinate>> = lines
            .iter()
            .map(|line| {
                let (line, off) = simplified(line, tolerance);
                deviation = deviation.max(off);
                line
            })
            .collect();
        let radius_m = radius_m(base_m, deviation);
        let text = text(&kept, radius_m);
        let fits = encoded_len(&text) <= limit;
        query = Query {
            text,
            radius_m,
            length_m: length_m(&kept),
        };
        if fits {
            return (query, true);
        }
        tolerance *= std::f64::consts::SQRT_2;
    }
    (query, false)
}

/// The largest distance in metres of the track from the simplified line of one query of the
/// areas. A long track splits into several queries, so `around` stays close to the track.
/// Overpass tests each candidate of the corridor.
pub(crate) const WIDEST_DEVIATION_M: u32 = 250;

/// The bounds of one query: the widest radius of `around`, and the largest area of its corridor
/// in square metres, the length of its lines times twice the radius.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Widest {
    pub(crate) radius_m: u32,
    pub(crate) area_m2: f64,
}

/// The queries of `segments` from `build`, each within `limit` bytes and within `widest`. A query
/// that misses one of the bounds splits its points into two halves.
pub(crate) fn split(
    segments: &[Vec<Coordinate>],
    limit: usize,
    widest: Widest,
    build: &impl Fn(&[Vec<Coordinate>]) -> Option<Query>,
) -> Vec<Query> {
    let Some(query) = build(segments) else {
        return Vec::new();
    };
    let points: usize = segments.iter().map(Vec::len).sum();
    let area_m2 = query.length_m * 2.0 * f64::from(query.radius_m);
    let narrow = query.radius_m <= widest.radius_m && area_m2 <= widest.area_m2;
    if points < 4 || (narrow && encoded_len(&query.text) <= limit) {
        return vec![query];
    }
    let (first, second) = halves(segments, points / 2);
    let mut queries = split(&first, limit, widest, build);
    queries.extend(split(&second, limit, widest, build));
    queries
}

/// The length of the lines in metres.
fn length_m(segments: &[Vec<Coordinate>]) -> f64 {
    segments
        .iter()
        .flat_map(|segment| segment.windows(2))
        .map(|pair| distance(pair[0], pair[1]))
        .sum()
}

/// The segments up to the point `cut` and the segments from it. The segment of `cut` splits, and
/// both halves keep its point, so the track has no gap.
fn halves(
    segments: &[Vec<Coordinate>],
    cut: usize,
) -> (Vec<Vec<Coordinate>>, Vec<Vec<Coordinate>>) {
    let (mut first, mut second) = (Vec::new(), Vec::new());
    let mut start = 0;
    for segment in segments {
        let end = start + segment.len();
        if end <= cut {
            first.push(segment.clone());
        } else if start >= cut {
            second.push(segment.clone());
        } else {
            let at = cut - start;
            first.push(segment[..=at].to_vec());
            second.push(segment[at..].to_vec());
        }
        start = end;
    }
    (first, second)
}

/// The radius around a simplified line that covers the track: `base_m` plus the largest
/// distance of a point of the track from the line, with the margins of the plane and of the
/// rounding.
fn radius_m(base_m: u32, deviation: f64) -> u32 {
    let radius = f64::from(base_m) + deviation * STRETCH + ROUNDING_M;
    u32::try_from(tuilibr::cells::trunc_to_i64(radius.ceil())).unwrap_or(u32::MAX)
}

/// The points of the line that Visvalingam–Whyatt keeps with the tolerance `tolerance_m`, and
/// the largest distance in metres of a point of the line from the kept line. The simplification
/// works in a plane in metres around the mean latitude. Each distance uses a plane at the
/// latitude of its point, because the plane of the mean latitude stretches a distance by 7 %
/// on a track from Flensburg to Garmisch.
pub(crate) fn simplified(points: &[Coordinate], tolerance_m: f64) -> (Vec<Coordinate>, f64) {
    let count = f64::from(u32::try_from(points.len()).unwrap_or(u32::MAX));
    let mean = points.iter().map(|point| point.latitude).sum::<f64>() / count;
    let continuous = unwrapped(points);
    let flat: Vec<(f64, f64)> = continuous.iter().map(|&point| plane(point, mean)).collect();
    let kept = LineString::from(flat).simplify_vw_idx(tolerance_m * tolerance_m);
    let deviation = kept
        .windows(2)
        .filter_map(|pair| {
            let (&from, &to) = (pair.first()?, pair.last()?);
            let (start, end) = (*continuous.get(from)?, *continuous.get(to)?);
            continuous.get(from + 1..to).map(|inside| {
                inside
                    .iter()
                    .map(|&point| {
                        let at = |coordinate| plane(coordinate, point.latitude);
                        off_segment(at(point), at(start), at(end))
                    })
                    .fold(0.0, f64::max)
            })
        })
        .fold(0.0, f64::max);
    let line = kept
        .into_iter()
        .filter_map(|index| points.get(index).copied())
        .collect();
    (line, deviation)
}

/// The points of the line that Douglas–Peucker keeps with the tolerance `tolerance_m`: each
/// point of the line lies within `tolerance_m` of the kept line, measured in the plane at the
/// latitude of the point, as in `simplified`. The ends of the line stay.
pub(crate) fn within(points: &[Coordinate], tolerance_m: f64) -> Vec<Coordinate> {
    let Some(last) = points.len().checked_sub(1) else {
        return Vec::new();
    };
    let mut kept = vec![false; points.len()];
    kept[0] = true;
    kept[last] = true;
    let continuous = unwrapped(points);
    let mut stack = vec![(0, last)];
    while let Some((from, to)) = stack.pop() {
        let (start, end) = (continuous[from], continuous[to]);
        let farthest = (from + 1..to)
            .map(|index| {
                let point = continuous[index];
                let at = |coordinate| plane(coordinate, point.latitude);
                (index, off_segment(at(point), at(start), at(end)))
            })
            .max_by(|one, other| one.1.total_cmp(&other.1));
        if let Some((index, distance)) = farthest
            && distance > tolerance_m
        {
            kept[index] = true;
            stack.push((from, index));
            stack.push((index, to));
        }
    }
    points
        .iter()
        .zip(kept)
        .filter_map(|(&point, kept)| kept.then_some(point))
        .collect()
}

/// `longitude` moved by whole turns to within 180° of `reference`.
pub(crate) fn near(longitude: f64, reference: f64) -> f64 {
    longitude - 360.0 * ((longitude - reference) / 360.0).round()
}

/// The points of `line` with each longitude within 180° of the one before, so a line across the
/// antimeridian stays in one piece in a plane. A longitude can leave -180..=180.
pub(crate) fn unwrapped(line: &[Coordinate]) -> Vec<Coordinate> {
    let mut previous = line.first().map(|point| point.longitude);
    line.iter()
        .map(|&point| {
            let longitude =
                previous.map_or(point.longitude, |before| near(point.longitude, before));
            previous = Some(longitude);
            Coordinate { longitude, ..point }
        })
        .collect()
}

/// The position of `point` in metres in the plane that keeps the distances at `latitude`.
pub(crate) fn plane(point: Coordinate, latitude: f64) -> (f64, f64) {
    let scale = latitude.to_radians().cos() * METRES_PER_DEGREE;
    (point.longitude * scale, point.latitude * METRES_PER_DEGREE)
}

/// The share from 0 to 1 of the segment from `from` to `to` at the point of the segment closest
/// to `point`, in the plane. A segment of length 0 gives 0.
pub(crate) fn share_on_segment(point: (f64, f64), from: (f64, f64), to: (f64, f64)) -> f64 {
    let (step_x, step_y) = (to.0 - from.0, to.1 - from.1);
    let (rest_x, rest_y) = (point.0 - from.0, point.1 - from.1);
    let length = step_x.mul_add(step_x, step_y * step_y);
    if length > 0.0 {
        (rest_x.mul_add(step_x, rest_y * step_y) / length).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// The distance of `point` from the segment from `from` to `to`, in the plane.
pub(crate) fn off_segment(point: (f64, f64), from: (f64, f64), to: (f64, f64)) -> f64 {
    let (step_x, step_y) = (to.0 - from.0, to.1 - from.1);
    let (rest_x, rest_y) = (point.0 - from.0, point.1 - from.1);
    let share = share_on_segment(point, from, to);
    share
        .mul_add(-step_x, rest_x)
        .hypot(share.mul_add(-step_y, rest_y))
}

/// The coordinates of `points` with 5 decimals, about 1 m: each point as `latitude` `separator`
/// `longitude`, the points joined by `between`.
pub(crate) fn positions(points: &[Coordinate], separator: &str, between: &str) -> String {
    points
        .iter()
        .map(|point| format!("{:.5}{separator}{:.5}", point.latitude, point.longitude))
        .collect::<Vec<String>>()
        .join(between)
}

/// The length of `text` as a value of the form that `http` sends.
pub(crate) fn encoded_len(text: &str) -> usize {
    http::form_encoded(text).len()
}
