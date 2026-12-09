//! The read of the offline file along a track, with the invented export of the fixtures.

use super::*;
use crate::offline::testing;

fn at(latitude: f64, longitude: f64) -> Coordinate {
    Coordinate {
        latitude,
        longitude,
    }
}

fn ids(local: &Local) -> Vec<&str> {
    local.found.iter().map(|poi| poi.osm_id.as_str()).collect()
}

fn read_with(lines: &[Vec<Coordinate>], categories: &[PoiCategory]) -> Local {
    let dir = tempfile::tempdir().unwrap();
    let offline = testing::source(dir.path()).open().unwrap();
    read(&offline, lines, categories, 500).unwrap()
}

#[test]
fn a_track_inside_the_coverage_reads_its_pois_and_has_no_part_outside() {
    let lines = vec![vec![at(50.2, 10.2), at(50.21, 10.21)]];
    let local = read_with(&lines, &PoiCategory::ALL);
    assert_eq!(ids(&local), ["node/101", "node/102"]);
    assert!(local.outside.is_empty());
}

#[test]
fn only_the_wanted_categories_stay() {
    let lines = vec![vec![at(50.2, 10.2), at(50.21, 10.21)]];
    let local = read_with(&lines, &[PoiCategory::Bakery]);
    assert_eq!(ids(&local), ["node/102"]);
}

#[test]
fn the_part_south_of_the_coverage_is_outside_and_keeps_the_crossing() {
    let lines = vec![vec![
        at(50.2, 10.2),
        at(50.21, 10.21),
        at(49.9, 10.21),
        at(49.5, 10.21),
    ]];
    let local = read_with(&lines, &PoiCategory::ALL);
    assert_eq!(ids(&local), ["node/101", "node/102"]);
    assert_eq!(
        local.outside,
        [vec![at(50.21, 10.21), at(49.9, 10.21), at(49.5, 10.21)]]
    );
}

#[test]
fn a_track_closer_to_the_border_than_the_corridor_reads_the_file_and_is_outside_too() {
    // 0.03° is about 3.3 km inside the south border of the coverage, less than the 25 km corridor,
    // which still reaches node/101 at 50.2° from the track.
    let lines = vec![vec![at(50.03, 10.2), at(50.03, 10.21)]];
    let dir = tempfile::tempdir().unwrap();
    let offline = testing::source(dir.path()).open().unwrap();
    let local = read(&offline, &lines, &PoiCategory::ALL, 25_000).unwrap();
    assert_eq!(ids(&local), ["node/101", "node/102"]);
    assert_eq!(local.outside, lines);
}

#[test]
fn a_track_wholly_outside_reads_nothing_and_stays_whole() {
    let lines = vec![vec![at(40.0, 5.0), at(40.1, 5.1)]];
    let local = read_with(&lines, &PoiCategory::ALL);
    assert!(local.found.is_empty());
    assert_eq!(local.outside, lines);
}

#[test]
fn a_long_track_gets_boxes_that_hold_every_step_with_the_corridor() {
    let part: Vec<Coordinate> = (0..=30)
        .map(|step| at(50.0 + f64::from(step) * 0.01, 10.0 + f64::from(step) * 0.01))
        .collect();
    let boxes = boxes(std::slice::from_ref(&part), 1000);
    assert!(boxes.len() > 2);
    for pair in part.windows(2) {
        assert!(boxes.iter().any(|rect| pair.iter().all(|point| {
            (rect.min().x..=rect.max().x).contains(&point.longitude)
                && (rect.min().y..=rect.max().y).contains(&point.latitude)
        })));
    }
    let first = boxes[0];
    assert!((50.0 - first.min().y - 1000.0 / corridor::METRES_PER_DEGREE).abs() < 1e-9);
    assert!(first.min().x < 10.0 - 1000.0 / corridor::METRES_PER_DEGREE);
}

#[test]
fn an_empty_part_gives_no_box_and_a_single_point_gives_one() {
    assert!(boxes(&[Vec::new()], 500).is_empty());
    assert_eq!(boxes(&[vec![at(50.0, 10.0)]], 500).len(), 1);
}

/// The corridor box grows by the corridor on each side. Near a pole a degree of longitude is
/// short, so the box takes every longitude, as `shape::around` does.
#[test]
fn the_corridor_box_grows_by_the_corridor_and_takes_every_longitude_near_a_pole() {
    let rect = pad((at(50.0, 10.0), at(50.1, 10.2)), 1000);
    let degree = corridor::METRES_PER_DEGREE;
    assert!((rect.min().y - (50.0 - 1000.0 / degree)).abs() < 1e-9);
    let longitude = 1000.0 / (degree * 50.1_f64.to_radians().cos());
    assert!((rect.max().x - (10.2 + longitude)).abs() < 1e-9);
    let polar = pad((at(89.9, 10.0), at(89.9, 10.0)), 300);
    assert!(rect.max().x < polar.max().x);
    assert!((polar.max().x - 190.0).abs() < 1e-9);
}
