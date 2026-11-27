//! The parts near a region, the simplification and its deviation, the fit to a limit, and the
//! encoded length.

use super::*;
use crate::tracks::stats::distance;

fn at(latitude: f64, longitude: f64) -> Coordinate {
    Coordinate {
        latitude,
        longitude,
    }
}

/// A line to the east at 50° north, one point per 0.1° from 10° to 10.9°.
fn eastward() -> Vec<Coordinate> {
    (0..10)
        .map(|step| at(50.0, 10.0 + f64::from(step) / 10.0))
        .collect()
}

/// The longitudes of the points of each part.
fn longitudes(parts: &[Vec<Coordinate>]) -> Vec<Vec<f64>> {
    parts
        .iter()
        .map(|part| {
            part.iter()
                .map(|point| (point.longitude * 10.0).round() / 10.0)
                .collect()
        })
        .collect()
}

#[test]
fn a_part_keeps_the_point_before_and_after_its_run() {
    let lines = vec![eastward()];
    let inside = |point: Coordinate| (10.3..10.55).contains(&point.longitude);
    assert_eq!(
        longitudes(&parts(&lines, inside)),
        [[10.2, 10.3, 10.4, 10.5, 10.6]]
    );
    // Two runs far apart give two parts, and one point between two runs joins them.
    let apart = |point: Coordinate| point.longitude < 10.15 || point.longitude > 10.75;
    assert_eq!(
        longitudes(&parts(&lines, apart)),
        [vec![10.0, 10.1, 10.2], vec![10.7, 10.8, 10.9]]
    );
    let close = |point: Coordinate| point.longitude < 10.15 || point.longitude > 10.25;
    assert_eq!(longitudes(&parts(&lines, close)).len(), 1);
}

#[test]
fn each_segment_gives_its_own_parts_and_a_line_outside_gives_none() {
    let lines = vec![eastward(), Vec::new(), eastward()];
    let all = parts(&lines, |_| true);
    assert_eq!(all, [eastward(), eastward()]);
    assert!(parts(&lines, |_| false).is_empty());
}

#[test]
fn a_straight_line_loses_its_middle_points() {
    let line: Vec<Coordinate> = (0..50)
        .map(|index| at(50.9, 10.0 + f64::from(index) * 0.01))
        .collect();
    let (kept, deviation) = simplified(&line, 10.0);
    assert_eq!(kept, [line[0], line[49]]);
    assert!(deviation < 0.01, "{deviation}");
}

#[test]
fn the_distance_from_the_line_holds_at_the_latitude_of_the_point() {
    // A meridian from Garmisch to Flensburg, and one point 0.05° east of it at 54.5° north.
    let mut line: Vec<Coordinate> = (0..=100)
        .map(|index| at(47.5 + f64::from(index) * 0.073, 10.0))
        .collect();
    let off = at(54.5, 10.05);
    line.insert(96, off);
    let (kept, deviation) = simplified(&line, 5000.0);
    assert_eq!(kept, [line[0], line[101]]);
    let exact = distance(off, at(54.5, 10.0));
    assert!(
        (deviation - exact).abs() < exact * 0.005,
        "{deviation} {exact}"
    );
}

#[test]
fn the_encoded_length_counts_three_bytes_for_a_special_byte() {
    assert_eq!(encoded_len("ab.-_* "), 7);
    assert_eq!(encoded_len("a,b"), 5);
    assert_eq!(encoded_len("ü"), 6);
}

#[test]
fn a_query_that_does_not_fit_takes_one_joined_line() {
    let text = |lines: &[Vec<Coordinate>], radius_m: u32| {
        let arounds: Vec<String> = lines
            .iter()
            .map(|line| format!("(around:{radius_m},{})", positions(line, ",", ",")))
            .collect();
        arounds.concat()
    };
    assert_eq!(fit(&[], 100, 1000, text), None);
    let near = vec![
        vec![at(50.0, 10.0), at(50.0, 10.1)],
        vec![at(50.0, 10.2), at(50.0, 10.3)],
    ];
    let separate = fit(&near, 100, 1000, text).unwrap();
    assert_eq!(separate.text.matches("(around:").count(), 2);
    assert_eq!(separate.radius_m, 105);
    // A limit below the two lines: the joined line keeps its two ends.
    let joined = fit(&near, 100, 70, text).unwrap();
    assert_eq!(joined.text.matches("(around:").count(), 1);
    assert!(
        joined
            .text
            .ends_with(",50.00000,10.00000,50.00000,10.30000)"),
        "{}",
        joined.text
    );
    // A limit below every query gives the last try.
    let (last, fits) = fitted(&near, 100, 10, text);
    assert!(!fits);
    assert_eq!(last.text.matches("(around:").count(), 2);
}

#[test]
fn the_positions_have_five_decimals_and_their_separators() {
    let line = [at(51.355, 12.27), at(-33.9, -180.0)];
    assert_eq!(
        positions(&line, " ", " "),
        "51.35500 12.27000 -33.90000 -180.00000"
    );
    assert_eq!(positions(&line[..1], ",", ","), "51.35500,12.27000");
}

#[test]
fn within_keeps_each_point_inside_the_tolerance_and_the_tip_of_a_spur() {
    assert!(within(&[], 50.0).is_empty());
    assert_eq!(within(&[at(50.0, 10.0)], 50.0), [at(50.0, 10.0)]);
    // A straight line keeps its ends.
    let straight = eastward();
    assert_eq!(within(&straight, 50.0), [straight[0], straight[9]]);
    // A spur of 1 km to the north and back on the same points: Visvalingam–Whyatt drops the tip,
    // Douglas–Peucker keeps it.
    let base = at(50.0, 10.0);
    let tip = at(50.009, 10.0);
    let spur = [base, at(50.004, 10.0), tip, at(50.004, 10.0), base];
    assert_eq!(within(&spur, 50.0), [base, tip, base]);
    let (dropped, deviation) = simplified(&spur, 50.0);
    assert!(!dropped.contains(&tip));
    assert!(deviation > 900.0, "{deviation}");
    // A bend of 40 m stays out at 50 m and in at 30 m.
    let bend = [at(50.0, 10.0), at(50.00036, 10.005), at(50.0, 10.01)];
    assert_eq!(within(&bend, 50.0).len(), 2);
    assert_eq!(within(&bend, 30.0).len(), 3);
}
