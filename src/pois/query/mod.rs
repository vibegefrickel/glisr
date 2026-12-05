//! The Overpass query of the POIs along a track, pure.
//!
//! Each tag statement carries its own `around` filter with the line of one segment of the track,
//! so Overpass looks only into the corridor, also for a long diagonal track with a large box.
//! The gap between two segments, for example a train ride between two days, is no corridor. Two
//! segments with a gap shorter than the corridor join first, so a recorder that starts a new
//! segment after each pause gives one line. Each line costs about 1000 bytes over the nine tag
//! statements of the default categories. Only when the separate lines do not fit `QUERY_LIMIT`,
//! the query takes one joined line: its chord over a gap is a corridor, but it needs fewer
//! bytes. The lines are the segments simplified with `areas::corridor`, so the query stays below
//! `QUERY_LIMIT`, although each line repeats in each statement. The radius of `around` is the
//! corridor plus the largest distance of a point of the track from the simplified line. A track
//! that needs a radius wider than twice the corridor, or a corridor larger than
//! `WIDEST_AREA_M2`, splits into several queries. The exact distance from the full track follows
//! in `along`, which drops a POI outside the corridor.

#[cfg(test)]
mod tests;

use super::categories;
pub(crate) use crate::areas::corridor::Query;
use crate::{
    areas::corridor,
    model::{Coordinate, PoiCategory},
    tracks::stats::distance,
};

/// The most bytes of the form-encoded query. glisr sends the query as the form field `data` of
/// a POST request, so the limit of a request line does not apply. Overpass tests each candidate
/// against each point of the line, so a longer line costs Overpass more time. 32 KiB keep about
/// 160 points per line with the default categories.
pub(crate) const QUERY_LIMIT: usize = 32 * 1024;

/// The largest corridor of one query in square metres. On 2026-11-28, a query of 139 km² took 40 s,
/// and queries of 556 km² and 893 km² ran past the 60 s of the query.
const WIDEST_AREA_M2: f64 = 150e6;

/// The queries of the POIs of `categories` within `corridor_m` of the track `lines`, each with a
/// radius of at most twice `corridor_m`, and at least `corridor_m` plus
/// `corridor::WIDEST_DEVIATION_M`, and a corridor of at most `WIDEST_AREA_M2`. No query without a
/// point or without a category.
pub(crate) fn build(
    lines: &[Vec<Coordinate>],
    categories: &[PoiCategory],
    corridor_m: u32,
) -> Vec<Query> {
    let filters = categories::filters(categories);
    if filters.is_empty() {
        return Vec::new();
    }
    let build = |chunk: &[Vec<Coordinate>]| {
        corridor::fit(chunk, corridor_m, QUERY_LIMIT, |lines, radius_m| {
            text(lines, radius_m, &filters)
        })
    };
    // Each query costs Overpass about 30 s, so the POIs accept a deviation up to the corridor.
    let widest = corridor::Widest {
        radius_m: corridor_m.saturating_add(corridor_m.max(corridor::WIDEST_DEVIATION_M)),
        area_m2: WIDEST_AREA_M2,
    };
    corridor::split(&joined(lines, corridor_m), QUERY_LIMIT, widest, &build)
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

/// The text of the query: one tag statement per key and per line, each with `around` along
/// its line. A way or a relation gives its centre.
fn text(lines: &[Vec<Coordinate>], radius_m: u32, filters: &[(&str, Vec<&str>)]) -> String {
    let arounds: Vec<String> = lines
        .iter()
        .map(|line| {
            format!(
                "(around:{radius_m},{})",
                corridor::positions(line, ",", ",")
            )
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
