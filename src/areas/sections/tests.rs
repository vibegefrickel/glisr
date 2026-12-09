//! The sections, the doubles and the summary on invented tracks and squares.

use geo::{LineString, polygon};

use super::*;
use crate::tracks::stats::distance;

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
        id: format!("id-{name}"),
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
        area_id: "NSG01".to_owned(),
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
        &[area(AreaClass::Nationalpark, "B", square())],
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
        &[area(AreaClass::Naturschutzgebiet, "C", with_hole)],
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
    let found = sections(
        &[dense],
        &[area(AreaClass::Naturschutzgebiet, "C", with_narrow)],
    );
    assert_eq!(found.len(), 1, "{found:?}");
}

/// An area of two polygons: the track between them lies inside the box of the area but in no
/// polygon, so each polygon gives its own section.
#[test]
fn an_area_of_two_polygons_gives_a_section_in_each() {
    let east_square = polygon![
        (x: 10.2, y: 50.0),
        (x: 10.3, y: 50.0),
        (x: 10.3, y: 50.1),
        (x: 10.2, y: 50.1),
    ];
    let mut park = area(AreaClass::Nationalpark, "Invented Park", square());
    park.shape.0.push(east_square);
    let line = east(9.955, 41);
    let found = sections(std::slice::from_ref(&line), &[park]);
    let spans: Vec<(u32, u32)> = found
        .iter()
        .map(|section| (section.from_m, section.to_m))
        .collect();
    let edge = |index: usize| {
        metres(f64::midpoint(
            to_point(&line, index),
            to_point(&line, index + 1),
        ))
    };
    assert_eq!(spans, [(edge(4), edge(14)), (edge(24), edge(34))]);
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
            area(AreaClass::NatureReserve, "Late", square()),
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
        ..area(AreaClass::Naturschutzgebiet, "Empty", square())
    };
    let lone = vec![at(50.05, 10.05)];
    assert!(
        sections(
            &[lone],
            &[area(AreaClass::Naturschutzgebiet, "D", square()), empty]
        )
        .is_empty()
    );
    assert!(
        sections(
            &[east(9.0, 5)],
            &[area(AreaClass::Naturschutzgebiet, "D", square())]
        )
        .is_empty()
    );
    assert!(sections(&[], &[area(AreaClass::Naturschutzgebiet, "D", square())]).is_empty());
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
fn the_metres_along_count_within_the_segments_only() {
    let first = east(9.955, 5);
    let second = east(10.005, 5);
    let distances = metres_along(&[first.clone(), second.clone()]);
    assert_eq!(distances[1][0], distances[0][4], "the gap adds no distance");
    assert_eq!(metres(distances[0][2]), metres(to_point(&first, 2)));
    assert_eq!(
        metres(distances[1][2]),
        metres(to_point(&first, 4) + to_point(&second, 2))
    );
}

#[test]
fn the_summary_counts_an_area_and_an_overlap_one_time() {
    let mut other = section(AreaSource::Bfn, 2000, 5000);
    other.name = "Invented Heath".to_owned();
    other.area_id = "NSG02".to_owned();
    let sections = [
        section(AreaSource::Bfn, 0, 1000),
        section(AreaSource::Bfn, 3000, 4000),
        other,
    ];
    assert_eq!(summary(&sections), (2, 4000));
    assert_eq!(summary(&[]), (0, 0));
}

#[test]
fn the_summary_counts_two_unnamed_areas_by_their_ids() {
    let unnamed = |area_id: &str, from_m: u32| AreaSection {
        source: AreaSource::Osm,
        class: AreaClass::NatureReserve,
        name: "unnamed area".to_owned(),
        area_id: area_id.to_owned(),
        from_m,
        to_m: from_m + 100,
    };
    let two = [unnamed("way/1", 0), unnamed("way/2", 500)];
    assert_eq!(summary(&two), (2, 200));
    let one = [unnamed("way/1", 0), unnamed("way/1", 500)];
    assert_eq!(summary(&one), (1, 200));
    // A section of schema version 9 has no id, so its name counts.
    let old = [unnamed("", 0), unnamed("", 500)];
    assert_eq!(summary(&old), (1, 200));
}

#[test]
fn a_section_keeps_the_id_of_its_area() {
    let line = east(9.955, 21);
    let found = sections(
        &[line],
        &[area(AreaClass::Naturschutzgebiet, "Moor", square())],
    );
    assert_eq!(found[0].area_id, "id-Moor");
}
