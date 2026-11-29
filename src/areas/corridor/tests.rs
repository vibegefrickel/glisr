//! The parts near a region, the simplification and its deviation, the fit to a limit, and the
//! encoded length.

use super::*;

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
fn a_line_across_the_antimeridian_stays_in_one_piece() {
    // From 179.80° east to 179.80° west along 16° south, about 43 km.
    let line: Vec<Coordinate> = (0..=40)
        .map(|index| at(-16.0, near(179.8 + f64::from(index) * 0.01, 0.0)))
        .collect();
    assert!(line[30].longitude < 0.0);
    let (kept, deviation) = simplified(&line, 10.0);
    assert_eq!(kept, [line[0], line[40]]);
    assert!(deviation < 0.01, "{deviation}");
    assert_eq!(within(&line, 10.0), [line[0], line[40]]);
    let continuous = unwrapped(&line);
    assert!((continuous[40].longitude - 180.2).abs() < 1e-9);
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

#[test]
fn the_halves_share_the_point_of_the_cut() {
    let morning = eastward();
    let evening = vec![at(51.0, 10.0), at(51.0, 10.1)];
    let (first, second) = halves(&[morning.clone(), evening.clone()], 4);
    assert_eq!(longitudes(&first), [[10.0, 10.1, 10.2, 10.3, 10.4]]);
    assert_eq!(
        longitudes(&second),
        [vec![10.4, 10.5, 10.6, 10.7, 10.8, 10.9], vec![10.0, 10.1]]
    );
    let (first, second) = halves(&[morning, evening], 10);
    assert_eq!((first.len(), second.len()), (1, 1));
    assert_eq!(longitudes(&second), [[10.0, 10.1]]);
}

#[test]
fn a_query_that_is_too_wide_splits_until_each_part_is_narrow() {
    // A zigzag of 4000 points to the east, 0.001° apart, with a swing of 0.01° (1.1 km) north.
    let zigzag: Vec<Coordinate> = (0..4000)
        .map(|index| {
            let north = if index % 2 == 0 { 0.0 } else { 0.01 };
            at(50.0 + north, 10.0 + f64::from(index) * 0.001)
        })
        .collect();
    let text = |lines: &[Vec<Coordinate>], radius_m: u32| {
        let line: Vec<String> = lines.iter().map(|line| positions(line, ",", ",")).collect();
        format!("{radius_m}:{}", line.join(";"))
    };
    let build = |lines: &[Vec<Coordinate>]| fit(lines, 0, 4000, text);
    let open = Widest {
        radius_m: u32::MAX,
        area_m2: f64::INFINITY,
    };
    let one = split(std::slice::from_ref(&zigzag), 1_000_000, open, &build);
    assert_eq!(one.len(), 1);
    assert!(one[0].radius_m > 1000, "{}", one[0].radius_m);
    let narrow = Widest {
        radius_m: 250,
        ..open
    };
    let queries = split(std::slice::from_ref(&zigzag), 4000, narrow, &build);
    assert!(queries.len() > 1);
    for query in &queries {
        assert!(query.radius_m <= 250, "{}", query.radius_m);
        assert!(encoded_len(&query.text) <= 4000);
    }
    let first = positions(&zigzag[..1], ",", ",");
    let last = positions(&zigzag[zigzag.len() - 1..], ",", ",");
    assert!(queries[0].text.contains(&first));
    assert!(queries.last().unwrap().text.ends_with(&last));
    assert!(split(&[], 4000, narrow, &build).is_empty());
}

#[test]
fn a_query_with_a_large_corridor_splits_until_each_corridor_is_small() {
    // 90 km to the east in steps of 0.01°, about 0.7 km each.
    let line: Vec<Coordinate> = (0..=128)
        .map(|step| at(50.0, 10.0 + f64::from(step) / 100.0))
        .collect();
    let text = |lines: &[Vec<Coordinate>], radius_m: u32| {
        format!("{radius_m}:{}", positions(&lines.concat(), ",", ","))
    };
    let build = |lines: &[Vec<Coordinate>]| fit(lines, 1000, 1_000_000, text);
    let small = Widest {
        radius_m: u32::MAX,
        area_m2: 50e6,
    };
    let queries = split(std::slice::from_ref(&line), 1_000_000, small, &build);
    // The corridor of 90 km is about 180 km², so it takes 4 queries of about 45 km².
    assert_eq!(queries.len(), 4, "{queries:?}");
    let lengths: Vec<f64> = queries
        .iter()
        .map(|query| {
            let points: Vec<f64> = query
                .text
                .split(':')
                .nth(1)
                .unwrap()
                .split(',')
                .map(|value| value.parse().unwrap())
                .collect();
            let longitudes: Vec<f64> = points.chunks(2).map(|pair| pair[1]).collect();
            longitudes.last().unwrap() - longitudes.first().unwrap()
        })
        .collect();
    assert!(lengths.iter().all(|&degrees| degrees < 0.4), "{lengths:?}");
}
