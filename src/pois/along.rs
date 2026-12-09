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

/// The points of one block: `closest` skips a block whose box is farther than the best so far.
const BLOCK: usize = 256;

/// The slack in metres of the distance from the box, for the rounding of the floats.
const SLACK: f64 = 1e-3;

/// The POIs of `found` within `corridor_m` of the track `lines`, with their place, by their
/// metre. A second POI with the same OSM id drops. A POI that the track passes twice, as a spring
/// on an out-and-back trail, comes once for each pass, with the km of that pass.
pub(crate) fn place(lines: &[Vec<Coordinate>], found: Vec<Poi>, corridor_m: u32) -> Vec<Poi> {
    let segments = along(lines);
    let blocks = blocks(&segments);
    let mut seen = HashSet::new();
    let mut placed: Vec<Poi> = found
        .into_iter()
        .filter(|poi| seen.insert(poi.osm_id.clone()))
        .flat_map(|poi| {
            passes(&blocks, poi.at, corridor_m)
                .into_iter()
                .map(move |(at_m, off_m)| Poi {
                    at_m,
                    off_m,
                    ..poi.clone()
                })
        })
        .collect();
    placed.sort_by(|first, second| {
        (first.at_m, first.off_m, &first.osm_id).cmp(&(second.at_m, second.off_m, &second.osm_id))
    });
    placed
}

/// A run of at most `BLOCK` points of one segment, with the box of its latitudes and of its
/// longitudes, each longitude within 180° of the one before.
struct Block<'a> {
    points: &'a [Along],
    south: f64,
    north: f64,
    west: f64,
    east: f64,
}

/// The blocks of the segments in their order. Two blocks of a segment share a point, so each
/// pair of points lies in one block.
fn blocks(segments: &[Vec<Along>]) -> Vec<Block<'_>> {
    let mut blocks = Vec::new();
    for segment in segments {
        // Each pair starts a block once, and a lone point is a block of its own.
        let starts = if segment.len() == 1 {
            0..1
        } else {
            0..segment.len().saturating_sub(1)
        };
        for start in starts.step_by(BLOCK - 1) {
            blocks.push(Block::of(&segment[start..segment.len().min(start + BLOCK)]));
        }
    }
    blocks
}

impl<'a> Block<'a> {
    /// The block of `points`, which hold one point or more.
    fn of(points: &'a [Along]) -> Self {
        let first = points.first().map_or(0.0, |first| first.point.longitude);
        let mut block = Block {
            points,
            south: f64::INFINITY,
            north: f64::NEG_INFINITY,
            west: first,
            east: first,
        };
        let mut previous = first;
        for along in points {
            previous = near(along.point.longitude, previous);
            block.south = block.south.min(along.point.latitude);
            block.north = block.north.max(along.point.latitude);
            block.west = block.west.min(previous);
            block.east = block.east.max(previous);
        }
        block
    }

    /// The least distance in the plane of `closest` from `target` to a pair of the block. A
    /// block across the meridian opposite `target` gives 0, because `closest` moves its points
    /// to both sides of the plane.
    fn least(&self, target: Coordinate) -> f64 {
        let centre = f64::midpoint(self.west, self.east);
        if (self.west..=self.east).contains(&near(target.longitude + 180.0, centre)) {
            return 0.0;
        }
        let longitude = near(target.longitude, centre);
        let gap = Coordinate {
            latitude: (self.south - target.latitude)
                .max(target.latitude - self.north)
                .max(0.0),
            longitude: (self.west - longitude).max(longitude - self.east).max(0.0),
        };
        let (x, y) = plane(gap, target.latitude);
        x.hypot(y)
    }
}

/// The place of `target` on each pass of the track within `corridor_m`, by the metre: the metre
/// of the closest point of the pass and the distance to it, both whole metres. A pass is a run of
/// pairs within the corridor. Two passes lie more than twice the corridor apart along the track,
/// so a switchback near the POI stays one pass. The blocks far from `target` give no pair, and of
/// two equal distances in a pass the first pair of the track wins.
fn passes(blocks: &[Block<'_>], target: Coordinate, corridor_m: u32) -> Vec<(u32, u32)> {
    // Each point moves to within 180° of the POI, so a track across the antimeridian keeps its
    // short segments.
    let flat = |point: Coordinate| {
        let longitude = near(point.longitude, target.longitude);
        plane(Coordinate { longitude, ..point }, target.latitude)
    };
    let here = flat(target);
    let corridor = f64::from(corridor_m);
    let mut pairs: Vec<(f64, f64)> = Vec::new();
    for block in blocks
        .iter()
        .filter(|block| block.least(target) - SLACK <= corridor)
    {
        if let [lone] = block.points {
            let at = flat(lone.point);
            pairs.push((lone.metres, off_segment(here, at, at)));
        }
        for window in block.points.windows(2) {
            let [from, to] = window else { continue };
            let (start, end) = (flat(from.point), flat(to.point));
            let share = share_on_segment(here, start, end);
            let at = share.mul_add(to.metres - from.metres, from.metres);
            pairs.push((at, off_segment(here, start, end)));
        }
    }
    pairs.retain(|&(_, off)| metres(off) <= corridor_m);
    pairs.sort_by(|first, second| first.0.total_cmp(&second.0));
    let mut passes: Vec<(f64, f64)> = Vec::new();
    let mut previous = f64::NEG_INFINITY;
    for (at, off) in pairs {
        match passes.last_mut() {
            Some(best) if at - previous <= 2.0 * corridor => {
                if off < best.1 {
                    *best = (at, off);
                }
            }
            _ => passes.push((at, off)),
        }
        previous = at;
    }
    passes
        .into_iter()
        .map(|(at, off)| (metres(at), metres(off)))
        .collect()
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

    /// The place of the POI against every pair of the track, without the blocks.
    fn every_pair(segments: &[Vec<Along>], target: Coordinate) -> Option<(u32, u32)> {
        let flat = |point: Coordinate| {
            let longitude = super::near(point.longitude, target.longitude);
            plane(Coordinate { longitude, ..point }, target.latitude)
        };
        let here = flat(target);
        let mut best: Option<(f64, f64)> = None;
        for segment in segments {
            let pairs: Vec<(Along, Along)> = match segment.as_slice() {
                [lone] => vec![(*lone, *lone)],
                points => points.windows(2).map(|pair| (pair[0], pair[1])).collect(),
            };
            for (from, to) in pairs {
                let (start, end) = (flat(from.point), flat(to.point));
                let share = share_on_segment(here, start, end);
                let off = off_segment(here, start, end);
                if best.is_none_or(|(best_off, _)| off < best_off) {
                    best = Some((off, share.mul_add(to.metres - from.metres, from.metres)));
                }
            }
        }
        best.map(|(off, at)| (metres(at), metres(off)))
    }

    #[test]
    fn the_blocks_give_the_place_of_every_pair() {
        // A winding track of 2000 points in 3 segments with a lone point, and one across 180°.
        let winding: Vec<Coordinate> = (0..2000)
            .map(|index| {
                let step = f64::from(index);
                at(50.9 + (step / 40.0).sin() * 0.05, 10.0 + step * 0.0004)
            })
            .collect();
        let lines = vec![
            winding[..700].to_vec(),
            vec![winding[700]],
            winding[701..].to_vec(),
            vec![at(-16.0, 179.7), at(-16.1, 179.95), at(-16.05, -179.8)],
        ];
        let segments = along(&lines);
        let blocks = blocks(&segments);
        let mut seed: u64 = 7;
        let mut next = || {
            seed = seed
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            f64::from(u32::try_from(seed >> 40).unwrap()) / f64::from(1_u32 << 24)
        };
        for index in 0..400 {
            let target = if index % 4 == 0 {
                at(
                    -16.3 + next() * 0.5,
                    179.5 + next() - 360.0 * next().round(),
                )
            } else {
                at(50.7 + next() * 0.4, 9.9 + next())
            };
            // Without a corridor, the whole track is one pass, and its place is the closest pair.
            assert_eq!(
                passes(&blocks, target, u32::MAX),
                Vec::from_iter(every_pair(&segments, target)),
                "{target:?}"
            );
        }
    }

    /// An out-and-back trail passes the spring twice, and the spring gets the km of each pass.
    /// A switchback that leaves the corridor for a few metres stays one pass.
    #[test]
    fn a_poi_that_the_track_passes_twice_comes_once_for_each_pass() {
        let out = east(10.0, 11);
        let back: Vec<Coordinate> = out.iter().rev().copied().collect();
        let lines = vec![[out.clone(), back[1..].to_vec()].concat()];
        let spring = poi("node/1", at(50.9001, 10.02));
        let placed = place(&lines, vec![spring], 300);
        let kms: Vec<u32> = placed.iter().map(|poi| poi.at_m).collect();
        let length = distance(out[0], out[10]);
        let first = distance(out[0], out[2]);
        assert_eq!(kms.len(), 2, "{kms:?}");
        near(kms[0], metres(first), 2);
        near(kms[1], metres(2.0 * length - first), 2);
        assert!(placed.iter().all(|poi| poi.off_m.abs_diff(11) <= 1));
        // A spur of 100 m beside the spring and back is one pass.
        let spur = vec![vec![
            at(50.9, 10.0),
            at(50.9, 10.02),
            at(50.9009, 10.02),
            at(50.9, 10.02),
            at(50.9, 10.04),
        ]];
        let placed = place(&spur, vec![poi("node/2", at(50.9001, 10.02))], 300);
        assert_eq!(placed.len(), 1);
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
