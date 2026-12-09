//! The stats of invented tracks: with and without elevations, with and without times, with
//! several segments.

use super::*;

/// A point at `latitude`, 10° east, with an elevation and a time in minutes after 07:00 UTC.
fn point(latitude: f64, elevation: Option<f64>, minute: Option<i64>) -> Point {
    let start: Timestamp = "2026-05-18T07:00:00Z".parse().unwrap();
    Point {
        coordinate: Coordinate {
            latitude,
            longitude: 10.0,
        },
        elevation,
        time: minute.map(|minute| start + jiff::SignedDuration::from_mins(minute)),
    }
}

/// A segment north along 10° east: one point per 0.01° of latitude (about 1112 m).
fn walk(elevations: &[f64], minutes: Option<&[i64]>) -> Vec<Point> {
    elevations
        .iter()
        .enumerate()
        .map(|(index, &elevation)| {
            let minute = minutes.map(|minutes| minutes[index]);
            point(50.0 + index as f64 / 100.0, Some(elevation), minute)
        })
        .collect()
}

#[test]
fn no_point_gives_no_stats() {
    assert_eq!(of_segments(&[], true), None);
    assert_eq!(of_segments(&[Vec::new()], true), None);
}

#[test]
fn the_distance_follows_the_sphere() {
    let stats = of_segments(&[walk(&[0.0; 11], None)], false).unwrap();
    // 0.1° of latitude on a sphere with the mean radius of the earth is 11.12 km.
    assert_eq!(stats.distance_m, 11_120);
    assert_eq!(stats.start.latitude, 50.0);
    assert_eq!(stats.end.latitude, 50.1);
}

/// A segment north along 10° east with one point every 10 m.
fn dense(elevations: impl Iterator<Item = f64>) -> Vec<Point> {
    elevations
        .enumerate()
        .map(|(index, elevation)| point(50.0 + index as f64 * 0.00009, Some(elevation), None))
        .collect()
}

#[test]
fn small_steps_of_noise_add_no_climb() {
    let noisy = [300.0, 302.0, 299.0, 301.0, 302.0, 300.0];
    let stats = of_segments(&[walk(&noisy, None)], false).unwrap();
    assert_eq!((stats.ascent_m, stats.descent_m), (0, 0));
    assert_eq!((stats.lowest_m, stats.highest_m), (Some(299), Some(302)));
}

#[test]
fn the_smoothing_takes_the_noise_of_dense_points() {
    // ±4 m from one point to the next counts 8 m per step without the smoothing.
    let zigzag = (0..200).map(|index| if index % 2 == 0 { 296.0 } else { 304.0 });
    let stats = of_segments(&[dense(zigzag)], false).unwrap();
    assert_eq!((stats.ascent_m, stats.descent_m), (0, 0));
    assert_eq!((stats.lowest_m, stats.highest_m), (Some(296), Some(304)));
}

#[test]
fn a_steady_climb_loses_only_the_ends_of_the_window() {
    // 100 m up over 1 km. Each end of the segment has only half a window, so the smoothing
    // takes about 5 m from each end.
    let ramp = (0..=100).map(|index| 300.0 + f64::from(index));
    let stats = of_segments(&[dense(ramp)], false).unwrap();
    assert!((88..=92).contains(&stats.ascent_m), "{}", stats.ascent_m);
    assert_eq!(stats.descent_m, 0);
}

#[test]
fn a_climb_counts_from_the_last_counted_point() {
    // The points are 1112 m apart, so the smoothing keeps each elevation. 302 m stays below the
    // threshold, 306 m then counts from 300 m, and 340 m adds 34 m.
    let elevations = [300.0, 302.0, 306.0, 340.0, 333.0, 320.0];
    let stats = of_segments(&[walk(&elevations, None)], false).unwrap();
    assert_eq!(stats.ascent_m, 40);
    assert_eq!(stats.descent_m, 20);
}

#[test]
fn a_track_without_elevations_has_no_climb_and_no_heights() {
    let points = vec![point(50.0, None, None), point(50.01, None, None)];
    let stats = of_segments(&[points], false).unwrap();
    assert_eq!((stats.ascent_m, stats.descent_m), (0, 0));
    assert_eq!((stats.lowest_m, stats.highest_m), (None, None));
}

#[test]
fn the_gap_between_two_segments_adds_no_distance_and_no_time() {
    let day_one = walk(&[300.0, 320.0], Some(&[0, 15]));
    let mut day_two = walk(&[400.0, 410.0], Some(&[1440, 1455]));
    for point in &mut day_two {
        point.coordinate.latitude += 1.0;
    }
    let stats = of_segments(&[day_one, day_two], true).unwrap();
    assert_eq!(stats.distance_m, 2 * 1112);
    // The climb of each segment counts, the jump from 320 m to 400 m does not.
    assert_eq!(stats.ascent_m, 30);
    assert_eq!(stats.total_s, Some(30 * 60));
}

#[test]
fn a_pause_counts_in_the_total_time_and_not_in_the_moving_time() {
    // 1112 m in 15 minutes moves, then 30 minutes without a step are a pause.
    let mut points = walk(&[300.0, 300.0], Some(&[0, 15]));
    points.push(point(50.01, Some(300.0), Some(45)));
    points.push(point(50.02, Some(300.0), Some(60)));
    let stats = of_segments(&[points], true).unwrap();
    assert_eq!(stats.total_s, Some(60 * 60));
    assert_eq!(stats.moving_s, Some(30 * 60));
}

#[test]
fn a_stray_time_years_before_the_trip_adds_no_time() {
    // The GPS week rollover gives the first point a time about 7 years early.
    let mut points = walk(&[300.0, 300.0, 300.0], Some(&[0, 15, 30]));
    points[0].time = Some("2019-04-07T07:00:00Z".parse().unwrap());
    let stats = of_segments(&[points.clone()], true).unwrap();
    assert_eq!(stats.total_s, Some(15 * 60));
    let kept = trusted_times(&points);
    assert_eq!(kept, [points[1].time.unwrap(), points[2].time.unwrap()]);
    // A recording of 20 days in one segment, one point a day, keeps every time.
    let days: Vec<i64> = (0..20).map(|day| day * 1440).collect();
    let long = walk(&[300.0; 20], Some(&days));
    assert_eq!(trusted_times(&long).len(), 20);
    // Two points 8 days apart: the later one stays.
    let pair = walk(&[300.0, 300.0], Some(&[0, 8 * 1440]));
    assert_eq!(trusted_times(&pair), [pair[1].time.unwrap()]);
    assert!(trusted_times(&[]).is_empty());
}

#[test]
fn a_planned_track_and_a_track_without_times_have_no_times() {
    let timed = walk(&[300.0, 310.0], Some(&[0, 15]));
    let planned = of_segments(std::slice::from_ref(&timed), false).unwrap();
    assert_eq!((planned.total_s, planned.moving_s), (None, None));
    let untimed = of_segments(&[walk(&[300.0, 310.0], None)], true).unwrap();
    assert_eq!((untimed.total_s, untimed.moving_s), (None, None));
}

#[test]
fn the_bounding_box_holds_every_point() {
    let points = vec![
        point(50.0, None, None),
        Point {
            coordinate: Coordinate {
                latitude: 49.5,
                longitude: 11.0,
            },
            ..point(0.0, None, None)
        },
        point(50.5, None, None),
    ];
    let stats = of_segments(&[points], false).unwrap();
    assert_eq!(
        (stats.south_west.latitude, stats.south_west.longitude),
        (49.5, 10.0)
    );
    assert_eq!(
        (stats.north_east.latitude, stats.north_east.longitude),
        (50.5, 11.0)
    );
}

#[test]
fn the_bounding_box_of_a_track_across_the_antimeridian_is_narrow() {
    let at = |longitude| Point {
        coordinate: Coordinate {
            latitude: -16.0,
            longitude,
        },
        ..point(0.0, None, None)
    };
    let stats = of_segments(&[vec![at(179.9), at(-179.95), at(-179.9)]], false).unwrap();
    let west = stats.south_west.longitude;
    let east = stats.north_east.longitude;
    assert!((west - 179.9).abs() < 1e-9, "{west}");
    assert!((east - 180.1).abs() < 1e-9, "{east}");
}

#[test]
fn an_elevation_rounds_to_whole_metres() {
    assert_eq!(height(-430.4), -430);
    assert_eq!(height(8848.6), 8849);
}

#[test]
fn a_point_without_a_time_between_timed_points_adds_no_moving_time() {
    let points = vec![
        point(50.00, Some(300.0), Some(0)),
        point(50.01, Some(300.0), None),
        point(50.02, Some(300.0), Some(30)),
    ];
    let stats = of_segments(&[points], true).unwrap();
    assert_eq!(stats.total_s, Some(30 * 60));
    assert_eq!(stats.moving_s, Some(0));
}
