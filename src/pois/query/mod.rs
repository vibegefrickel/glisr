//! The Overpass query of the POIs along a track, pure.
//!
//! Each tag statement carries its own `around` filter with the line of one segment of the track,
//! so Overpass looks only into the corridor, also for a long diagonal track with a large box.
//! The gap between two segments, for example a train ride between two days, is no corridor. Two
//! segments with a gap shorter than the corridor join first, so a recorder that starts a new
//! segment after each pause gives one line. Each line costs about 750 bytes over the six tag
//! statements of the default categories. Only when the separate lines do not fit `QUERY_LIMIT`,
//! the query takes one joined line: its chord over a gap is a corridor, but it needs fewer
//! bytes. The lines are the segments simplified with Visvalingam–Whyatt (`geo`), so the query
//! stays below `QUERY_LIMIT`, although each line repeats in each statement. The radius of `around` is the
//! corridor plus the largest distance of a point of the track from the simplified line. The
//! exact distance from the full track follows in `along`, which drops a POI outside the
//! corridor. Douglas–Peucker of `geo` recurses once per kept point and overflows the stack of a
//! task on a long track, so glisr does not use it.

#[cfg(test)]
mod tests;

use geo::{LineString, SimplifyVwIdx};

use super::categories;
use crate::{
    model::{Coordinate, PoiCategory},
    tracks::stats::distance,
};

/// The most bytes of the form-encoded query. glisr sends the query as the form field `data` of
/// a POST request, so the limit of a request line does not apply. Overpass tests each candidate
/// against each point of the line, so a longer line costs Overpass more time. 32 KiB keep about
/// 300 points per line with the default categories.
pub(crate) const QUERY_LIMIT: usize = 32 * 1024;

/// The metres per degree of latitude on the sphere of `geo::Haversine`.
const METRES_PER_DEGREE: f64 = 111_195.08;

/// The first tolerance of the simplification in metres. Each step multiplies it by √2, so the
/// query uses most of `QUERY_LIMIT`. Visvalingam–Whyatt takes its square, an area.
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

/// A query of the POIs and the radius of its `around`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Query {
    pub(crate) text: String,
    pub(crate) radius_m: u32,
}

/// The query of the POIs of `categories` within `corridor_m` of the track `lines`, or `None`
/// without a point or without a category.
pub(crate) fn build(
    lines: &[Vec<Coordinate>],
    categories: &[PoiCategory],
    corridor_m: u32,
) -> Option<Query> {
    let filters = categories::filters(categories);
    let segments = joined(lines, corridor_m);
    if segments.is_empty() || filters.is_empty() {
        return None;
    }
    let (separate, fits) = fitted(&segments, corridor_m, &filters);
    if fits || segments.len() == 1 {
        return Some(separate);
    }
    Some(fitted(&[segments.concat()], corridor_m, &filters).0)
}

/// The segments of `lines` with a point. A segment that starts closer than `corridor_m` to the
/// end of the one before it joins it.
fn joined(lines: &[Vec<Coordinate>], corridor_m: u32) -> Vec<Vec<Coordinate>> {
    let mut joined: Vec<Vec<Coordinate>> = Vec::new();
    for line in lines {
        let Some(&first) = line.first() else {
            continue;
        };
        match joined.last_mut() {
            Some(last)
                if last
                    .last()
                    .is_some_and(|&end| distance(end, first) < f64::from(corridor_m)) =>
            {
                last.extend_from_slice(line);
            }
            _ => joined.push(line.clone()),
        }
    }
    joined
}

/// The query of `lines` with the smallest tolerance that fits `QUERY_LIMIT`, and `true` when it
/// fits. Without a fit after `STEPS` steps, the last query.
fn fitted(
    lines: &[Vec<Coordinate>],
    corridor_m: u32,
    filters: &[(&str, Vec<&str>)],
) -> (Query, bool) {
    let mut tolerance = FIRST_TOLERANCE;
    let mut query = Query {
        text: String::new(),
        radius_m: corridor_m,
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
        let radius = f64::from(corridor_m) + deviation * STRETCH + ROUNDING_M;
        let radius_m =
            u32::try_from(tuilibr::cells::trunc_to_i64(radius.ceil())).unwrap_or(u32::MAX);
        let text = text(&kept, radius_m, filters);
        let fits = encoded_len(&text) <= QUERY_LIMIT;
        query = Query { text, radius_m };
        if fits {
            return (query, true);
        }
        tolerance *= std::f64::consts::SQRT_2;
    }
    (query, false)
}

/// The points of the line that Visvalingam–Whyatt keeps with the tolerance `tolerance_m`, and
/// the largest distance in metres of a point of the line from the kept line. The simplification
/// works in a plane in metres around the mean latitude. Each distance uses a plane at the
/// latitude of its point, because the plane of the mean latitude stretches a distance by 7 %
/// on a track from Flensburg to Garmisch.
fn simplified(points: &[Coordinate], tolerance_m: f64) -> (Vec<Coordinate>, f64) {
    let count = f64::from(u32::try_from(points.len()).unwrap_or(u32::MAX));
    let mean = points.iter().map(|point| point.latitude).sum::<f64>() / count;
    let flat: Vec<(f64, f64)> = points.iter().map(|&point| plane(point, mean)).collect();
    let kept = LineString::from(flat).simplify_vw_idx(tolerance_m * tolerance_m);
    let deviation = kept
        .windows(2)
        .filter_map(|pair| {
            let (&from, &to) = (pair.first()?, pair.last()?);
            let (start, end) = (*points.get(from)?, *points.get(to)?);
            points.get(from + 1..to).map(|inside| {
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

/// The position of `point` in metres in the plane that keeps the distances at `latitude`.
fn plane(point: Coordinate, latitude: f64) -> (f64, f64) {
    let scale = latitude.to_radians().cos() * METRES_PER_DEGREE;
    (point.longitude * scale, point.latitude * METRES_PER_DEGREE)
}

/// The distance of `point` from the segment from `from` to `to`, in the plane.
fn off_segment(point: (f64, f64), from: (f64, f64), to: (f64, f64)) -> f64 {
    let (step_x, step_y) = (to.0 - from.0, to.1 - from.1);
    let (rest_x, rest_y) = (point.0 - from.0, point.1 - from.1);
    let length = step_x.mul_add(step_x, step_y * step_y);
    let share = if length > 0.0 {
        (rest_x.mul_add(step_x, rest_y * step_y) / length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    share
        .mul_add(-step_x, rest_x)
        .hypot(share.mul_add(-step_y, rest_y))
}

/// The text of the query: one tag statement per key and per line, each with `around` along
/// its line. A way or a relation gives its centre.
fn text(lines: &[Vec<Coordinate>], radius_m: u32, filters: &[(&str, Vec<&str>)]) -> String {
    let arounds: Vec<String> = lines
        .iter()
        .map(|line| {
            let coordinates: Vec<String> = line
                .iter()
                .map(|point| format!("{:.5},{:.5}", point.latitude, point.longitude))
                .collect();
            format!("(around:{radius_m},{})", coordinates.join(","))
        })
        .collect();
    let statements: String = filters
        .iter()
        .flat_map(|(key, values)| {
            let filter = match values.as_slice() {
                [value] => format!("[\"{key}\"=\"{value}\"]"),
                _ => format!("[\"{key}\"~\"^({})$\"]", values.join("|")),
            };
            arounds
                .iter()
                .map(move |around| format!("nwr{filter}{around};"))
        })
        .collect();
    format!("[out:json][timeout:60];({statements});out center;")
}

/// The length of `text` as a form-encoded parameter value: a letter, a digit and `*-._` stay, a
/// space becomes `+`, and every other byte takes 3 bytes.
fn encoded_len(text: &str) -> usize {
    text.bytes()
        .map(|byte| {
            if byte.is_ascii_alphanumeric() || b"*-._ ".contains(&byte) {
                1
            } else {
                3
            }
        })
        .sum()
}
