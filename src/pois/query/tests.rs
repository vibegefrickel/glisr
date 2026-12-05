//! The joined and the simplified lines, the radius, and the text of the query against its limit.

use super::*;
use crate::{areas::corridor::encoded_len, http};

/// The separate lines of `lines` fitted to `QUERY_LIMIT`, and `true` when they fit.
fn fitted(
    lines: &[Vec<Coordinate>],
    corridor_m: u32,
    filters: &[(&str, Vec<&str>)],
) -> (Query, bool) {
    corridor::fitted(lines, corridor_m, QUERY_LIMIT, |lines, radius_m| {
        text(lines, radius_m, filters)
    })
}

fn at(latitude: f64, longitude: f64) -> Coordinate {
    Coordinate {
        latitude,
        longitude,
    }
}

/// A zigzag of `points` points to the east, 0.001° apart, with a step of `swing`° north and
/// back.
fn zigzag(points: u32, swing: f64) -> Vec<Coordinate> {
    (0..points)
        .map(|index| {
            let north = if index % 2 == 0 { 0.0 } else { swing };
            at(50.9 + north, 10.0 + f64::from(index) * 0.001)
        })
        .collect()
}

/// The query of `lines` with all of `categories` before a split, as `build` fits each part.
fn unsplit(lines: &[Vec<Coordinate>], categories: &[PoiCategory], corridor_m: u32) -> Query {
    let filters = categories::filters(categories);
    corridor::fit(
        &joined(lines, corridor_m),
        corridor_m,
        QUERY_LIMIT,
        |lines, radius_m| text(lines, radius_m, &filters),
    )
    .unwrap()
}

/// The one query of `build`.
fn one(lines: &[Vec<Coordinate>], categories: &[PoiCategory], corridor_m: u32) -> Query {
    let mut queries = build(lines, categories, corridor_m);
    assert_eq!(queries.len(), 1, "{queries:?}");
    queries.remove(0)
}

#[test]
fn a_short_track_keeps_its_points_and_the_corridor() {
    let line = vec![at(50.9, 10.3), at(50.91, 10.31), at(50.9, 10.32)];
    let query = one(&[line], &[PoiCategory::Bakery], 1000);
    assert_eq!(query.radius_m, 1005);
    assert_eq!(
        query.text,
        "[out:json][timeout:60];\
         (nwr[\"shop\"=\"bakery\"](around:1005,50.90000,10.30000,50.91000,10.31000,50.90000,10.32000);\
         );out center;"
    );
    let two = one(
        &[vec![at(50.9, 10.3)]],
        &[PoiCategory::Bakery, PoiCategory::TrainStation],
        1000,
    );
    assert_eq!(
        two.text,
        "[out:json][timeout:60];\
         (nwr[\"shop\"=\"bakery\"](around:1005,50.90000,10.30000);\
         nwr[\"railway\"~\"^(station|halt)$\"](around:1005,50.90000,10.30000););out center;"
    );
}

#[test]
fn a_long_track_simplifies_until_the_query_fits_and_the_radius_grows() {
    let lines = vec![zigzag(3000, 0.002), zigzag(1000, 0.001)];
    let query = unsplit(&lines, &PoiCategory::ALL, 1000);
    let encoded = http::url("http://x", "", &[("data", &query.text)]).unwrap();
    let value = encoded.query().unwrap().trim_start_matches("data=");
    assert_eq!(encoded_len(&query.text), value.len());
    assert!(value.len() <= QUERY_LIMIT, "{}", value.len());
    // The zigzag swings 222 m, so the simplified line leaves a point up to 222 m off.
    assert!(query.radius_m > 1200, "{}", query.radius_m);
    assert!(query.radius_m < 1300, "{}", query.radius_m);
    assert!(
        query
            .text
            .starts_with("[out:json][timeout:60];(nwr[\"shop\"~")
    );
    assert!(
        query
            .text
            .contains("nwr[\"railway\"~\"^(station|halt)$\"](around:")
    );
    // Nine keys and two segments, so each line is in the query nine times.
    assert_eq!(query.text.matches("(around:").count(), 18);
    assert!(query.text.ends_with(";);out center;"));
}

#[test]
fn each_segment_gets_its_own_around_so_the_gap_is_no_corridor() {
    let morning = vec![at(50.9, 10.3), at(50.91, 10.31)];
    let evening = vec![at(52.5, 13.4), at(52.51, 13.41)];
    let query = one(
        &[morning, Vec::new(), evening],
        &[PoiCategory::Bakery, PoiCategory::TrainStation],
        1000,
    );
    assert_eq!(
        query.text,
        "[out:json][timeout:60];(\
         nwr[\"shop\"=\"bakery\"](around:1005,50.90000,10.30000,50.91000,10.31000);\
         nwr[\"shop\"=\"bakery\"](around:1005,52.50000,13.40000,52.51000,13.41000);\
         nwr[\"railway\"~\"^(station|halt)$\"](around:1005,50.90000,10.30000,50.91000,10.31000);\
         nwr[\"railway\"~\"^(station|halt)$\"](around:1005,52.50000,13.40000,52.51000,13.41000);\
         );out center;"
    );
}

#[test]
fn a_segment_that_starts_within_the_corridor_joins_the_one_before() {
    let morning = vec![at(50.9, 10.3), at(50.91, 10.31)];
    // A pause: the next segment starts about 110 m from the end of the morning.
    let afternoon = vec![at(50.911, 10.31), at(50.92, 10.32)];
    let query = one(&[morning, afternoon], &[PoiCategory::Bakery], 1000);
    assert_eq!(query.text.matches("(around:").count(), 1, "{}", query.text);
    assert_eq!(
        joined(&[vec![at(50.9, 10.3)], vec![at(50.9, 10.3)]], 0).len(),
        2
    );
}

#[test]
fn many_segments_far_apart_fall_back_to_one_line() {
    // 35 short zigzags, each 0.1° east of the one before. One line each costs more than
    // `QUERY_LIMIT` at any tolerance, the joined line fits with all its points, and the chord of
    // a zigzag is about 600 m off.
    let segments: Vec<Vec<Coordinate>> = (0..35)
        .map(|day| {
            let west = 10.0 + f64::from(day) * 0.1;
            [(0.0, 0.0), (0.01, 0.005), (0.0, 0.01), (0.01, 0.015)]
                .iter()
                .map(|&(north, east)| at(50.9 + north, west + east))
                .collect()
        })
        .collect();
    let filters = categories::filters(&PoiCategory::ALL);
    let (separate, fits) = fitted(&segments, 1000, &filters);
    assert!(!fits);
    assert!(separate.radius_m > 1500, "{}", separate.radius_m);
    let query = unsplit(&segments, &PoiCategory::ALL, 1000);
    assert_eq!(query.text.matches("(around:").count(), 9);
    assert!(encoded_len(&query.text) <= QUERY_LIMIT);
    assert_eq!(query.radius_m, 1005);
}

#[test]
fn separate_lines_that_fit_stay_separate_although_one_line_has_a_smaller_radius() {
    // Two days apart, the second 3° east of the start of the first. The joined line saves the
    // tag statements of the second line, so its radius is smaller, but its chord over the gap is
    // a corridor.
    let wave = |points: u32, west: f64| -> Vec<Coordinate> {
        (0..points)
            .map(|index| {
                let x = f64::from(index);
                let north = 0.01 * (x * 0.37).sin() + 0.003 * (x * 1.3).sin();
                at(50.9 + north, west + x * 0.0005)
            })
            .collect()
    };
    let segments = vec![wave(2875, 10.0), wave(50, 13.0)];
    let filters = categories::filters(&PoiCategory::ALL);
    let (separate, fits) = fitted(&segments, 1000, &filters);
    let (single, _) = fitted(&[segments.concat()], 1000, &filters);
    assert!(fits);
    assert!(single.radius_m < separate.radius_m, "{single:?}");
    let query = corridor::fit(&segments, 1000, QUERY_LIMIT, |lines, radius_m| {
        text(lines, radius_m, &filters)
    })
    .unwrap();
    assert_eq!(query, separate);
    assert_eq!(query.text.matches("(around:").count(), 18);
}

#[test]
fn a_track_that_needs_more_than_twice_the_corridor_splits() {
    // The zigzag swings 2.2 km over 42 km, so a simplified line leaves points up to 2.2 km off.
    let lines = vec![zigzag(600, 0.02)];
    let queries = build(&lines, &PoiCategory::ALL, 1000);
    assert!(queries.len() > 1);
    for query in &queries {
        assert!(query.radius_m <= 2000, "{}", query.radius_m);
        assert!(query.length_m * 2.0 * f64::from(query.radius_m) <= WIDEST_AREA_M2);
        assert!(encoded_len(&query.text) <= QUERY_LIMIT);
    }
}

#[test]
fn a_long_straight_track_splits_into_corridors_of_at_most_150_square_km() {
    // 200 km to the east at 50° north, one point per 0.01°.
    let line: Vec<Coordinate> = (0..280)
        .map(|step| at(50.0, 10.0 + f64::from(step) / 100.0))
        .collect();
    let queries = build(&[line], &[PoiCategory::Bakery], 1000);
    // 200 km times 2 km is 400 km², so the track takes 4 queries of about 100 km².
    assert_eq!(queries.len(), 4);
    assert!(
        queries.iter().all(|query| query.radius_m < 1100),
        "{queries:?}"
    );
}

#[test]
fn no_point_or_no_category_gives_no_query() {
    assert_eq!(build(&[Vec::new()], &PoiCategory::ALL, 1000), Vec::new());
    assert_eq!(build(&[vec![at(50.9, 10.3)]], &[], 1000), Vec::new());
    let lone = one(&[vec![at(50.9, 10.3)]], &[PoiCategory::Shelter], 500);
    assert!(
        lone.text.contains("(around:505,50.90000,10.30000);"),
        "{}",
        lone.text
    );
}
