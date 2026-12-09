//! The map pages of a sheet, pure: the track splits into sections of about the same length, one
//! map page each. More pages follow while a map is coarser than `FINEST_SCALE`, up to
//! `MAX_PAGES` (`docs/SHEET-PLAN.md`). The lists follow the maps on pages of their own.

use crate::{areas::corridor::METRES_PER_DEGREE, model::Coordinate, tracks::shape::Shape};

/// The most map pages of a sheet: two sheets of paper, printed on both sides.
pub(crate) const MAX_PAGES: usize = 4;

/// The finest scale of a map: more pages stop once each map shows its section at this scale.
pub(crate) const FINEST_SCALE: f64 = 50_000.0;

/// The width of a map on paper in millimetres, the full width of the page.
pub(crate) const MAP_WIDTH_MM: f64 = 190.0;

/// One page: the part of the track from `from_m` to `to_m`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Section {
    pub(crate) from_m: f64,
    pub(crate) to_m: f64,
}

impl Section {
    /// `true` when `at_m` lies on this section. The last section keeps its end.
    pub(crate) fn holds(self, at_m: f64, last: bool) -> bool {
        at_m >= self.from_m && (at_m < self.to_m || last && at_m <= self.to_m)
    }
}

/// The sections of `shape`, one map page each. `heights` gives the height in millimetres of the
/// map of each page by its index: the first page holds the head, the transport and the notes too.
pub(crate) fn plan(shape: &Shape, heights: impl Fn(usize) -> f64) -> Vec<Section> {
    let length = shape.metres.last().copied().unwrap_or_default().max(1.0);
    (1..=MAX_PAGES)
        .map(|count| split(length, count))
        .find(|sections| {
            sections.iter().enumerate().all(|(index, &section)| {
                scale(&points(shape, section), heights(index)) <= FINEST_SCALE
            })
        })
        .unwrap_or_else(|| split(length, MAX_PAGES))
}

/// `count` sections of the same length over `length` metres.
fn split(length: f64, count: usize) -> Vec<Section> {
    let step = length / count as f64;
    (0..count)
        .map(|index| Section {
            from_m: step * index as f64,
            to_m: step * (index + 1) as f64,
        })
        .collect()
}

/// The points of `shape` on `section`, with the ends of the section.
pub(crate) fn points(shape: &Shape, section: Section) -> Vec<Coordinate> {
    part(shape, section).into_iter().flatten().collect()
}

/// The lines of `shape` cut to `section`: each line from its point at the start of the section
/// to its point at the end, linear between two track points. A sparse route with a point every
/// 60 km thus still gives the whole line of each section, and the map shows it. The metres of a
/// line only grow, so each line gives one run.
pub(crate) fn part(shape: &Shape, section: Section) -> Vec<Vec<Coordinate>> {
    let mut metres = shape.metres.iter().copied();
    let mut parts = Vec::new();
    for line in &shape.lines {
        let along: Vec<(Coordinate, f64)> = line.iter().copied().zip(metres.by_ref()).collect();
        let mut run: Vec<Coordinate> = Vec::new();
        if let [(point, at)] = along.as_slice()
            && (section.from_m..=section.to_m).contains(at)
        {
            run.push(*point);
        }
        for pair in along.windows(2) {
            let &[(from, from_m), (to, to_m)] = pair else {
                continue;
            };
            let (start, end) = (from_m.max(section.from_m), to_m.min(section.to_m));
            if start > end {
                continue;
            }
            for at in [start, end] {
                let point = between((from, from_m), (to, to_m), at);
                if run.last() != Some(&point) {
                    run.push(point);
                }
            }
        }
        if !run.is_empty() {
            parts.push(run);
        }
    }
    parts
}

/// The point at `at` metres on the step from `from` to `to`, linear in the degrees.
fn between(
    (from, from_m): (Coordinate, f64),
    (to, to_m): (Coordinate, f64),
    at: f64,
) -> Coordinate {
    let share = if to_m > from_m {
        (at - from_m) / (to_m - from_m)
    } else {
        0.0
    };
    Coordinate {
        latitude: share.mul_add(to.latitude - from.latitude, from.latitude),
        longitude: share.mul_add(to.longitude - from.longitude, from.longitude),
    }
}

/// The scale number of a map of `MAP_WIDTH_MM` × `height_mm` that shows `points`: 50 000 for
/// 1:50,000.
pub(crate) fn scale(points: &[Coordinate], height_mm: f64) -> f64 {
    let Some((south_west, north_east)) = bounds(points) else {
        return 0.0;
    };
    let (width_m, height_m) = extent_m(south_west, north_east);
    (width_m / (MAP_WIDTH_MM / 1000.0)).max(height_m / (height_mm.max(1.0) / 1000.0))
}

/// The south-west and the north-east corner of `points`.
pub(crate) fn bounds(points: &[Coordinate]) -> Option<(Coordinate, Coordinate)> {
    let first = *points.first()?;
    Some(crate::tracks::stats::bounds(points.iter().copied(), first))
}

/// The width and the height of a box in metres, flat at its middle latitude.
fn extent_m(south_west: Coordinate, north_east: Coordinate) -> (f64, f64) {
    let middle = f64::midpoint(south_west.latitude, north_east.latitude).to_radians();
    (
        (north_east.longitude - south_west.longitude) * METRES_PER_DEGREE * middle.cos(),
        (north_east.latitude - south_west.latitude) * METRES_PER_DEGREE,
    )
}

/// The box of `points` grown around its middle to a map of `MAP_WIDTH_MM` × `height_mm` at
/// `FINEST_SCALE`, so a short section shows its surroundings and never a finer map.
pub(crate) fn map_box(points: &[Coordinate], height_mm: f64) -> Option<(Coordinate, Coordinate)> {
    let (south_west, north_east) = bounds(points)?;
    let (width_m, height_m) = extent_m(south_west, north_east);
    let least = (
        MAP_WIDTH_MM / 1000.0 * FINEST_SCALE,
        height_mm / 1000.0 * FINEST_SCALE,
    );
    let middle = Coordinate {
        latitude: f64::midpoint(south_west.latitude, north_east.latitude),
        longitude: f64::midpoint(south_west.longitude, north_east.longitude),
    };
    let cos = middle.latitude.to_radians().cos().max(0.01);
    let half_latitude = height_m.max(least.1) / 2.0 / METRES_PER_DEGREE;
    let half_longitude = width_m.max(least.0) / 2.0 / METRES_PER_DEGREE / cos;
    Some((
        Coordinate {
            latitude: middle.latitude - half_latitude,
            longitude: middle.longitude - half_longitude,
        },
        Coordinate {
            latitude: middle.latitude + half_latitude,
            longitude: middle.longitude + half_longitude,
        },
    ))
}

#[cfg(test)]
mod tests;
