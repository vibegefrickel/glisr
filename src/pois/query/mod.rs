//! The Overpass query of the POIs along a track, pure.
//!
//! Each tag statement carries its own `around` filter with the line of one segment of the track,
//! so Overpass looks only into the corridor, also for a long diagonal track with a large box.
//! The gap between two segments, for example a train ride between two days, is no corridor. Two
//! segments with a gap shorter than the corridor join first, so a recorder that starts a new
//! segment after each pause gives one line. Each line costs about 750 bytes over the six tag
//! statements of the default categories. Only when the separate lines do not fit `QUERY_LIMIT`,
//! the query takes one joined line: its chord over a gap is a corridor, but it needs fewer
//! bytes. The lines are the segments simplified with `areas::corridor`, so the query stays below
//! `QUERY_LIMIT`, although each line repeats in each statement. The radius of `around` is the
//! corridor plus the largest distance of a point of the track from the simplified line. The
//! exact distance from the full track follows in `along`, which drops a POI outside the
//! corridor.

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
/// 300 points per line with the default categories.
pub(crate) const QUERY_LIMIT: usize = 32 * 1024;

/// The query of the POIs of `categories` within `corridor_m` of the track `lines`, or `None`
/// without a point or without a category.
pub(crate) fn build(
    lines: &[Vec<Coordinate>],
    categories: &[PoiCategory],
    corridor_m: u32,
) -> Option<Query> {
    let filters = categories::filters(categories);
    if filters.is_empty() {
        return None;
    }
    corridor::fit(
        &joined(lines, corridor_m),
        corridor_m,
        QUERY_LIMIT,
        |lines, radius_m| text(lines, radius_m, &filters),
    )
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
