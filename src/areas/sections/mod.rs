//! The sections of a track inside the protected areas, pure: from which metre to which metre
//! along the track each area holds the track. The gap between two segments adds no distance,
//! as in the stats and the profile.

#[cfg(test)]
mod tests;

use geo::{BoundingRect, Intersects, MultiPolygon, Point, Polygon, Rect};

use crate::{
    model::{AreaClass, AreaSection, AreaSource, Coordinate},
    tracks::shape,
};

/// Two sections of one area closer than this join: a track along the border goes in and out.
const JOIN_GAP_M: f64 = 50.0;

/// An OSM section that the BfN sections cover by this share or more is the same area twice.
const SAME_AREA_SHARE: f64 = 0.5;

/// One protected area with its polygons. x is the longitude, y the latitude.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Area {
    pub(crate) source: AreaSource,
    pub(crate) class: AreaClass,
    pub(crate) name: String,
    /// The id of the area at its source, so two areas with one name stay two.
    pub(crate) id: String,
    pub(crate) shape: MultiPolygon<f64>,
}

/// One point of the track and its distance from the start in metres.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Along {
    pub(crate) point: Coordinate,
    pub(crate) metres: f64,
}

impl Along {
    /// The point for the tests of `geo`: x is the longitude.
    fn geo(self) -> Point<f64> {
        Point::new(self.point.longitude, self.point.latitude)
    }
}

/// The distance of each point of each segment from the start in metres, by the one rule of
/// `shape::along`: the gap between two segments adds no distance.
pub(crate) fn metres_along(lines: &[Vec<Coordinate>]) -> Vec<Vec<f64>> {
    let mut totals = shape::along(lines, |&point| point).map(|(_, metres)| metres);
    lines
        .iter()
        .map(|line| totals.by_ref().take(line.len()).collect())
        .collect()
}

/// The points of each segment with their distance from the start. The POIs share it.
pub(crate) fn along(lines: &[Vec<Coordinate>]) -> Vec<Vec<Along>> {
    lines
        .iter()
        .zip(metres_along(lines))
        .map(|(line, metres)| {
            line.iter()
                .zip(metres)
                .map(|(&point, metres)| Along { point, metres })
                .collect()
        })
        .collect()
}

/// The sections of the track `lines` inside each of `areas`, by the metre of their start. A
/// section starts and ends halfway between the last point outside and the first point inside.
/// Two sections of one area with a short gap join. A section of no length drops.
pub(crate) fn sections(lines: &[Vec<Coordinate>], areas: &[Area]) -> Vec<AreaSection> {
    let segments = along(lines);
    let mut found = Vec::new();
    for area in areas {
        let Some(bounds) = area.shape.bounding_rect() else {
            continue;
        };
        // A nature park can have thousands of vertices in several polygons, so a point meets
        // the box of each polygon before the polygon itself.
        let parts: Vec<BoxedPolygon<'_>> = area
            .shape
            .iter()
            .filter_map(|polygon| Some((polygon.bounding_rect()?, polygon)))
            .collect();
        let mut runs = Vec::new();
        for segment in &segments {
            runs.extend(inside_runs(segment, (bounds, &parts)));
        }
        found.extend(
            join(runs)
                .into_iter()
                .filter(|(from, to)| to > from)
                .map(|(from, to)| AreaSection {
                    source: area.source,
                    class: area.class,
                    name: area.name.clone(),
                    area_id: area.id.clone(),
                    from_m: metres(from),
                    to_m: metres(to),
                }),
        );
    }
    found.retain(|section| section.length_m() > 0);
    found.sort_by_key(|section| (section.from_m, section.to_m, section.class.key()));
    found
}

/// One polygon of an area with its box.
type BoxedPolygon<'a> = (Rect<f64>, &'a Polygon<f64>);

/// The parts of one segment inside an area, in metres: `bounds` is the box of the area, and
/// `parts` are its polygons, each with its box.
fn inside_runs(
    segment: &[Along],
    (bounds, parts): (Rect<f64>, &[BoxedPolygon<'_>]),
) -> Vec<(f64, f64)> {
    let inside: Vec<bool> = segment
        .iter()
        .map(|point| {
            let point = point.geo();
            bounds.intersects(&point)
                && parts
                    .iter()
                    .any(|(rect, polygon)| rect.intersects(&point) && polygon.intersects(&point))
        })
        .collect();
    let mut runs = Vec::new();
    let mut start = None;
    for index in 0..=segment.len() {
        let here = inside.get(index).copied().unwrap_or(false);
        match (start, here) {
            (None, true) => start = Some(index),
            (Some(first), false) => {
                runs.push((edge(segment, first, -1), edge(segment, index - 1, 1)));
                start = None;
            }
            _ => {}
        }
    }
    runs
}

/// The metre halfway between the point `index` and its neighbour in `step`, or the metre of the
/// point at the end of the segment.
fn edge(segment: &[Along], index: usize, step: isize) -> f64 {
    let here = segment.get(index).map_or(0.0, |point| point.metres);
    index
        .checked_add_signed(step)
        .and_then(|neighbour| segment.get(neighbour))
        .map_or(here, |neighbour| f64::midpoint(here, neighbour.metres))
}

/// Joins the runs of one area with a gap below `JOIN_GAP_M`.
fn join(mut runs: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
    runs.sort_by(|left, right| left.0.total_cmp(&right.0));
    let mut joined: Vec<(f64, f64)> = Vec::new();
    for (from, to) in runs {
        match joined.last_mut() {
            Some(last) if from - last.1 < JOIN_GAP_M => last.1 = last.1.max(to),
            _ => joined.push((from, to)),
        }
    }
    joined
}

/// A distance as whole metres.
pub(crate) fn metres(value: f64) -> u32 {
    u32::try_from(tuilibr::cells::trunc_to_i64(value.round())).unwrap_or(0)
}

/// Drops each OSM section that the BfN sections cover by half or more: the same area from two
/// sources. Outside Germany, the BfN has no sections, so every OSM section stays.
pub(crate) fn without_doubles(sections: Vec<AreaSection>) -> Vec<AreaSection> {
    let bfn: Vec<(u32, u32)> = sections
        .iter()
        .filter(|section| section.source == AreaSource::Bfn)
        .map(|section| (section.from_m, section.to_m))
        .collect();
    sections
        .into_iter()
        .filter(|section| {
            if section.source == AreaSource::Bfn {
                return true;
            }
            let covered = union_m(
                bfn.iter()
                    .map(|&(from, to)| (from.max(section.from_m), to.min(section.to_m)))
                    .filter(|(from, to)| to > from),
            );
            f64::from(covered) < SAME_AREA_SHARE * f64::from(section.length_m())
        })
        .collect()
}

/// The metres of the union of `parts`: an overlap counts one time.
fn union_m(parts: impl Iterator<Item = (u32, u32)>) -> u32 {
    let mut parts: Vec<(u32, u32)> = parts.collect();
    parts.sort_unstable();
    let mut total = 0;
    let mut reach = 0;
    for (from, to) in parts {
        let from = from.max(reach);
        if to > from {
            total += to - from;
        }
        reach = reach.max(to);
    }
    total
}

/// The stats of the header: the number of the areas, and the metres of the track inside at
/// least one area. An area with two sections counts one time, and an overlap of two areas
/// counts one time. Two areas with one name and two ids count two times. A section of an old
/// fetch without an id counts by its name.
pub(crate) fn summary(sections: &[AreaSection]) -> (usize, u32) {
    let mut names: Vec<(&str, &str, &str, &str)> = sections
        .iter()
        .map(|section| {
            let name = if section.area_id.is_empty() {
                section.name.as_str()
            } else {
                ""
            };
            (
                section.source.key(),
                section.class.key(),
                section.area_id.as_str(),
                name,
            )
        })
        .collect();
    names.sort_unstable();
    names.dedup();
    let inside = union_m(
        sections
            .iter()
            .map(|section| (section.from_m, section.to_m)),
    );
    (names.len(), inside)
}
