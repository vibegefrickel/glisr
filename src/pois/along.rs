//! The place of each POI along the full track, pure: the metre of the closest point of the track
//! from the start (`at_m`) and the distance from the track (`off_m`). The distances along the
//! track are those of `tracks::stats` (Haversine), and the gap between two segments adds no
//! distance, as in `areas::sections`.

use std::collections::HashSet;

use crate::{
    areas::{
        corridor::{near, off_segment, plane, share_on_segment},
        sections::{Along, along, metres},
    },
    model::{Coordinate, Poi},
};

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

/// The metre of the closest point of the track to `target` and the distance to it, both whole
/// metres. `None` for a track without a point.
fn closest(segments: &[Vec<Along>], target: Coordinate) -> Option<(u32, u32)> {
    // Each point moves to within 180° of the POI, so a track across the antimeridian keeps its
    // short segments.
    let flat = |point: Coordinate| {
        let longitude = near(point.longitude, target.longitude);
        plane(Coordinate { longitude, ..point }, target.latitude)
    };
    let here = flat(target);
    let mut best: Option<(f64, f64)> = None;
    let mut consider = |off: f64, at: f64| {
        if best.is_none_or(|(best_off, _)| off < best_off) {
            best = Some((off, at));
        }
    };
    for segment in segments {
        if let [lone] = segment.as_slice() {
            let at = flat(lone.point);
            consider(off_segment(here, at, at), lone.metres);
        }
        for pair in segment.windows(2) {
            let [from, to] = pair else { continue };
            let (start, end) = (flat(from.point), flat(to.point));
            let share = share_on_segment(here, start, end);
            consider(
                off_segment(here, start, end),
                share.mul_add(to.metres - from.metres, from.metres),
            );
        }
    }
    best.map(|(off, at)| (metres(at), metres(off)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::PoiCategory;
    use crate::tracks::stats::distance;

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
            tags: std::collections::BTreeMap::new(),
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

    #[test]
    fn a_poi_across_the_antimeridian_lies_near_the_track() {
        // The track crosses 180° on 50.9° north, and the POI lies 100 m north of the crossing.
        let track = vec![vec![at(50.9, 179.99), at(50.9, -179.99)]];
        let found = vec![poi("node/1", at(50.9009, 180.0 - 360.0))];
        let placed = place(&track, found, 500);
        assert_eq!(placed.len(), 1);
        near(placed[0].off_m, 100, 5);
    }
}
