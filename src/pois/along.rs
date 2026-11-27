//! The place of each POI along the full track, pure: the metre of the closest point of the track
//! from the start (`at_m`) and the distance from the track (`off_m`). The distances along the
//! track are those of `tracks::stats` (Haversine), and the gap between two segments adds no
//! distance, as in `areas::sections`.

use std::collections::HashSet;

use crate::{
    model::{Coordinate, Poi},
    tracks::stats::distance,
};

/// The metres per degree of latitude on the sphere of `geo::Haversine`.
const METRES_PER_DEGREE: f64 = 111_195.08;

/// A point of the track with its distance from the start.
#[derive(Debug, Clone, Copy)]
struct Along {
    point: Coordinate,
    metres: f64,
}

/// The POIs of `found` within `corridor_m` of the track `lines`, with their place, by their
/// metre. A second POI with the same OSM id drops.
pub(crate) fn place(lines: &[Vec<Coordinate>], found: Vec<Poi>, corridor_m: u32) -> Vec<Poi> {
    let segments = along(lines);
    let mut seen = HashSet::new();
    let mut placed: Vec<Poi> = found
        .into_iter()
        .filter(|poi| seen.insert(poi.osm_id.clone()))
        .filter_map(|mut poi| {
            let (at_m, off_m) = closest(&segments, poi.at)?;
            (off_m <= corridor_m).then(|| {
                poi.at_m = at_m;
                poi.off_m = off_m;
                poi
            })
        })
        .collect();
    placed.sort_by(|first, second| {
        (first.at_m, first.off_m, &first.osm_id).cmp(&(second.at_m, second.off_m, &second.osm_id))
    });
    placed
}

/// The points of each segment with their distance from the start.
fn along(lines: &[Vec<Coordinate>]) -> Vec<Vec<Along>> {
    let mut metres = 0.0;
    lines
        .iter()
        .map(|line| {
            let mut previous: Option<Coordinate> = None;
            line.iter()
                .map(|&point| {
                    if let Some(previous) = previous {
                        metres += distance(previous, point);
                    }
                    previous = Some(point);
                    Along { point, metres }
                })
                .collect()
        })
        .collect()
}

/// The metre of the closest point of the track to `target` and the distance to it, both whole
/// metres. `None` for a track without a point.
fn closest(segments: &[Vec<Along>], target: Coordinate) -> Option<(u32, u32)> {
    let scale = target.latitude.to_radians().cos() * METRES_PER_DEGREE;
    // The plane around `target` in metres, x to the east.
    let flat = |point: Coordinate| {
        (
            (point.longitude - target.longitude) * scale,
            (point.latitude - target.latitude) * METRES_PER_DEGREE,
        )
    };
    let mut best: Option<(f64, f64)> = None;
    let mut consider = |off: f64, at: f64| {
        if best.is_none_or(|(best_off, _)| off < best_off) {
            best = Some((off, at));
        }
    };
    for segment in segments {
        if let [lone] = segment.as_slice() {
            let (x, y) = flat(lone.point);
            consider(x.hypot(y), lone.metres);
        }
        for pair in segment.windows(2) {
            let [from, to] = pair else { continue };
            let (from_x, from_y) = flat(from.point);
            let (to_x, to_y) = flat(to.point);
            let (step_x, step_y) = (to_x - from_x, to_y - from_y);
            let length = step_x.mul_add(step_x, step_y * step_y);
            let share = if length > 0.0 {
                (-from_x.mul_add(step_x, from_y * step_y) / length).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let off = share
                .mul_add(step_x, from_x)
                .hypot(share.mul_add(step_y, from_y));
            consider(off, share.mul_add(to.metres - from.metres, from.metres));
        }
    }
    best.map(|(off, at)| (metres(at), metres(off)))
}

/// A distance as whole metres.
fn metres(value: f64) -> u32 {
    u32::try_from(tuilibr::cells::trunc_to_i64(value.round())).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::PoiCategory;

    fn at(latitude: f64, longitude: f64) -> Coordinate {
        Coordinate {
            latitude,
            longitude,
        }
    }

    fn poi(osm_id: &str, point: Coordinate) -> Poi {
        Poi {
            osm_id: osm_id.to_owned(),
            category: PoiCategory::WaterTap,
            name: None,
            at: point,
            at_m: 0,
            off_m: 0,
            opening_hours: None,
        }
    }

    /// A line to the east along 50.9° north, 0.01° a step: about 701 m a step.
    fn east(from: f64, points: u32) -> Vec<Coordinate> {
        (0..points)
            .map(|index| at(50.9, from + f64::from(index) * 0.01))
            .collect()
    }

    fn near(value: u32, expected: u32, slack: u32) {
        assert!(
            value.abs_diff(expected) <= slack,
            "{value} is not {expected} ± {slack}"
        );
    }

    #[test]
    fn a_poi_beside_a_segment_gets_the_metre_of_its_foot_and_its_distance() {
        let step = distance(at(50.9, 10.0), at(50.9, 10.01));
        let lines = vec![east(10.0, 5)];
        // 0.005° north is about 556 m, and 10.025° east is the middle of the third segment.
        let placed = place(&lines, vec![poi("node/1", at(50.905, 10.025))], 1000);
        let [only] = placed.as_slice() else {
            panic!("{placed:?}")
        };
        near(only.at_m, metres(2.5 * step), 2);
        near(only.off_m, 556, 2);
    }

    #[test]
    fn the_pois_sort_by_their_metre_and_a_double_or_a_far_poi_drops() {
        let lines = vec![east(10.0, 5)];
        let found = vec![
            poi("node/3", at(50.9, 10.035)),
            poi("way/2", at(50.901, 10.005)),
            poi("way/2", at(50.9, 10.03)),
            poi("node/4", at(50.95, 10.02)),
        ];
        let placed = place(&lines, found, 1000);
        let ids: Vec<&str> = placed.iter().map(|poi| poi.osm_id.as_str()).collect();
        assert_eq!(ids, ["way/2", "node/3"]);
        near(placed[1].off_m, 0, 1);
    }

    #[test]
    fn beyond_the_end_the_poi_takes_the_end_and_the_gap_adds_no_distance() {
        let first = east(10.0, 3);
        let second = east(10.1, 3);
        let first_length = distance(first[0], first[2]);
        let second_length = distance(second[0], second[2]);
        let lines = vec![first, second];
        let placed = place(
            &lines,
            vec![
                poi("node/1", at(50.9, 10.125)),
                poi("node/2", at(50.9, 9.995)),
            ],
            1000,
        );
        near(placed[0].at_m, 0, 1);
        near(placed[0].off_m, 351, 2);
        near(placed[1].at_m, metres(first_length + second_length), 1);
        near(placed[1].off_m, 351, 2);
    }

    #[test]
    fn a_lone_point_and_a_repeated_point_still_place_a_poi() {
        let lines = vec![vec![at(50.9, 10.0)], vec![at(50.9, 10.01), at(50.9, 10.01)]];
        let placed = place(&lines, vec![poi("node/1", at(50.9, 10.0))], 100);
        assert_eq!((placed[0].at_m, placed[0].off_m), (0, 0));
        let placed = place(&lines, vec![poi("node/2", at(50.9, 10.011))], 100);
        near(placed[0].off_m, 70, 1);
        assert!(place(&[], vec![poi("node/3", at(50.9, 10.0))], 100).is_empty());
    }
}
