//! The sections of a track inside the protected areas, pure: from which metre to which metre
//! along the track each area holds the track. The gap between two segments adds no distance,
//! as in the stats and the profile.

use geo::{BoundingRect, Intersects, MultiPolygon, Point, Rect};

use crate::{
    model::{AreaClass, AreaSection, AreaSource, Coordinate},
    tracks::stats::distance,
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
    pub(crate) shape: MultiPolygon<f64>,
}

/// One point of the track and its distance from the start in metres.
struct Along {
    point: Point<f64>,
    metres: f64,
}

/// The points of each segment with their distance from the start.
fn along(lines: &[Vec<Coordinate>]) -> Vec<Vec<Along>> {
    let mut metres = 0.0;
    lines
        .iter()
        .map(|line| {
            let mut previous: Option<Coordinate> = None;
            line.iter()
                .map(|&coordinate| {
                    if let Some(previous) = previous {
                        metres += distance(previous, coordinate);
                    }
                    previous = Some(coordinate);
                    Along {
                        point: Point::new(coordinate.longitude, coordinate.latitude),
                        metres,
                    }
                })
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
        let mut runs = Vec::new();
        for segment in &segments {
            runs.extend(inside_runs(segment, area, bounds));
        }
        found.extend(
            join(runs)
                .into_iter()
                .filter(|(from, to)| to > from)
                .map(|(from, to)| AreaSection {
                    source: area.source,
                    class: area.class,
                    name: area.name.clone(),
                    from_m: metres(from),
                    to_m: metres(to),
                }),
        );
    }
    found.retain(|section| section.length_m() > 0);
    found.sort_by_key(|section| (section.from_m, section.to_m, section.class.key()));
    found
}

/// The parts of one segment inside `area`, in metres.
fn inside_runs(segment: &[Along], area: &Area, bounds: Rect<f64>) -> Vec<(f64, f64)> {
    let inside: Vec<bool> = segment
        .iter()
        .map(|point| bounds.intersects(&point.point) && area.shape.intersects(&point.point))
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
fn metres(value: f64) -> u32 {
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
/// counts one time.
pub(crate) fn summary(sections: &[AreaSection]) -> (usize, u32) {
    let mut names: Vec<(AreaSource, AreaClass, &str)> = sections
        .iter()
        .map(|section| (section.source, section.class, section.name.as_str()))
        .collect();
    names.sort_by_key(|(source, class, name)| (source.key(), class.key(), *name));
    names.dedup();
    let inside = union_m(
        sections
            .iter()
            .map(|section| (section.from_m, section.to_m)),
    );
    (names.len(), inside)
}

/// The pieces of the track `lines` from `from_m` to `to_m` along it, for the map. A piece
/// starts and ends at the points closest inside the span, so it never leaves its section.
pub(crate) fn pieces(lines: &[Vec<Coordinate>], from_m: u32, to_m: u32) -> Vec<Vec<Coordinate>> {
    let (from, to) = (f64::from(from_m), f64::from(to_m));
    let mut metres = 0.0;
    let mut pieces = Vec::new();
    for line in lines {
        let mut piece = Vec::new();
        let mut previous: Option<Coordinate> = None;
        for &coordinate in line {
            if let Some(previous) = previous {
                metres += distance(previous, coordinate);
            }
            previous = Some(coordinate);
            if (from..=to).contains(&metres) {
                piece.push(coordinate);
            } else if !piece.is_empty() {
                pieces.push(std::mem::take(&mut piece));
            }
        }
        if !piece.is_empty() {
            pieces.push(piece);
        }
    }
    pieces
}

#[cfg(test)]
mod tests {
    use geo::{LineString, Polygon, polygon};

    use super::*;

    fn at(latitude: f64, longitude: f64) -> Coordinate {
        Coordinate {
            latitude,
            longitude,
        }
    }

    /// The square from 10.0° to 10.1° east and from 50.0° to 50.1° north.
    fn square() -> Polygon<f64> {
        polygon![
            (x: 10.0, y: 50.0),
            (x: 10.1, y: 50.0),
            (x: 10.1, y: 50.1),
            (x: 10.0, y: 50.1),
        ]
    }

    fn area(class: AreaClass, name: &str, shape: Polygon<f64>) -> Area {
        Area {
            source: AreaSource::Bfn,
            class,
            name: name.to_owned(),
            shape: MultiPolygon::new(vec![shape]),
        }
    }

    /// A line to the east at 50.05° north with a point every 0.01°.
    fn east(from: f64, points: u32) -> Vec<Coordinate> {
        (0..points)
            .map(|step| at(50.05, from + f64::from(step) / 100.0))
            .collect()
    }

    /// The metres from the first point of `line` to the point `index`.
    fn to_point(line: &[Coordinate], index: usize) -> f64 {
        line.windows(2)
            .take(index)
            .map(|pair| distance(pair[0], pair[1]))
            .sum()
    }

    fn section(source: AreaSource, from_m: u32, to_m: u32) -> AreaSection {
        AreaSection {
            source,
            class: AreaClass::Naturschutzgebiet,
            name: "Invented Moor".to_owned(),
            from_m,
            to_m,
        }
    }

    #[test]
    fn a_track_through_an_area_gets_one_section_with_halfway_edges() {
        let line = east(9.955, 21);
        let found = sections(
            std::slice::from_ref(&line),
            &[area(
                AreaClass::Naturschutzgebiet,
                "Invented Moor",
                square(),
            )],
        );
        let from = f64::midpoint(to_point(&line, 4), to_point(&line, 5));
        let to = f64::midpoint(to_point(&line, 14), to_point(&line, 15));
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name, "Invented Moor");
        assert_eq!(found[0].from_m, metres(from));
        assert_eq!(found[0].to_m, metres(to));
    }

    #[test]
    fn a_track_that_starts_inside_starts_its_section_at_zero() {
        let line = east(10.055, 10);
        let found = sections(
            std::slice::from_ref(&line),
            &[area(AreaClass::Nationalpark, "A", square())],
        );
        assert_eq!(found[0].from_m, 0);
        let to = f64::midpoint(to_point(&line, 4), to_point(&line, 5));
        assert_eq!(found[0].to_m, metres(to));
        let ends_inside = east(9.955, 10);
        let found = sections(
            std::slice::from_ref(&ends_inside),
            &[area(AreaClass::Nationalpark, "A", square())],
        );
        assert_eq!(found[0].to_m, metres(to_point(&ends_inside, 9)));
    }

    #[test]
    fn the_gap_between_two_segments_adds_no_distance() {
        let first = east(9.805, 5);
        let second = east(9.955, 8);
        let found = sections(
            &[first.clone(), second.clone()],
            &[area(AreaClass::Naturpark, "B", square())],
        );
        let offset = to_point(&first, 4);
        let from = offset + f64::midpoint(to_point(&second, 4), to_point(&second, 5));
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].from_m, metres(from));
        assert_eq!(found[0].to_m, metres(offset + to_point(&second, 7)));
    }

    #[test]
    fn a_hole_splits_the_section_and_a_short_gap_joins() {
        let hole = LineString::from(vec![
            (10.03, 50.0),
            (10.07, 50.0),
            (10.07, 50.1),
            (10.03, 50.1),
            (10.03, 50.0),
        ]);
        let with_hole = Polygon::new(square().exterior().clone(), vec![hole]);
        let line = east(9.955, 21);
        let found = sections(
            std::slice::from_ref(&line),
            &[area(AreaClass::Ffh, "C", with_hole)],
        );
        assert_eq!(found.len(), 2, "{found:?}");
        assert!(found[0].to_m < found[1].from_m);
        // A hole of 0.0004° is about 29 m wide, so the two runs join.
        let narrow = LineString::from(vec![
            (10.0498, 50.0),
            (10.0502, 50.0),
            (10.0502, 50.1),
            (10.0498, 50.1),
            (10.0498, 50.0),
        ]);
        let dense: Vec<Coordinate> = (0..=1000)
            .map(|step| at(50.05, 10.04 + f64::from(step) / 50_000.0))
            .collect();
        let with_narrow = Polygon::new(square().exterior().clone(), vec![narrow]);
        let found = sections(&[dense], &[area(AreaClass::Ffh, "C", with_narrow)]);
        assert_eq!(found.len(), 1, "{found:?}");
    }

    #[test]
    fn the_sections_of_several_areas_sort_by_their_start() {
        let west = polygon![
            (x: 9.96, y: 50.0), (x: 9.98, y: 50.0), (x: 9.98, y: 50.1), (x: 9.96, y: 50.1),
        ];
        let line = east(9.955, 21);
        let found = sections(
            &[line],
            &[
                area(AreaClass::Landschaftsschutz, "Late", square()),
                area(AreaClass::Naturschutzgebiet, "Early", west),
            ],
        );
        let names: Vec<&str> = found.iter().map(|section| section.name.as_str()).collect();
        assert_eq!(names, ["Early", "Late"]);
    }

    #[test]
    fn an_empty_area_and_a_lone_point_give_no_section() {
        let empty = Area {
            shape: MultiPolygon::new(Vec::new()),
            ..area(AreaClass::Ffh, "Empty", square())
        };
        let lone = vec![at(50.05, 10.05)];
        assert!(sections(&[lone], &[area(AreaClass::Ffh, "D", square()), empty]).is_empty());
        assert!(sections(&[east(9.0, 5)], &[area(AreaClass::Ffh, "D", square())]).is_empty());
        assert!(sections(&[], &[area(AreaClass::Ffh, "D", square())]).is_empty());
    }

    #[test]
    fn an_osm_section_that_the_bfn_covers_drops() {
        let bfn = section(AreaSource::Bfn, 1000, 3000);
        let double = section(AreaSource::Osm, 1200, 3100);
        let own = section(AreaSource::Osm, 2500, 9000);
        let kept = without_doubles(vec![bfn.clone(), double, own.clone()]);
        assert_eq!(kept, [bfn, own]);
    }

    #[test]
    fn the_pieces_of_a_section_keep_to_its_span_and_to_the_segments() {
        let first = east(9.955, 5);
        let second = east(10.005, 5);
        let along_first = to_point(&first, 4);
        let from = metres(to_point(&first, 2)) - 1;
        let to = metres(along_first + to_point(&second, 2)) + 1;
        let found = pieces(&[first.clone(), second.clone()], from, to);
        assert_eq!(found, [first[2..].to_vec(), second[..3].to_vec()]);
        assert!(pieces(&[first], 900_000, 900_100).is_empty());
    }

    #[test]
    fn the_summary_counts_an_area_and_an_overlap_one_time() {
        let mut other = section(AreaSource::Bfn, 2000, 5000);
        other.name = "Invented Heath".to_owned();
        let sections = [
            section(AreaSource::Bfn, 0, 1000),
            section(AreaSource::Bfn, 3000, 4000),
            other,
        ];
        assert_eq!(summary(&sections), (2, 4000));
        assert_eq!(summary(&[]), (0, 0));
    }
}
