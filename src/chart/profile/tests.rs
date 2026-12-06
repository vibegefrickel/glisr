//! The samples, the range, the scale and the chart of the elevation profile.

use super::*;

#[test]
fn the_samples_step_evenly_over_the_distance() {
    let series = [(0.0, 100.0), (1000.0, 200.0), (3000.0, 0.0)];
    let values = sample(&series, 4).unwrap();
    assert_eq!(values, [100.0, 200.0, 100.0, 0.0]);
}

#[test]
fn the_samples_stay_within_the_values() {
    let series: Vec<(f64, f64)> = (0..=100)
        .map(|metre| (f64::from(metre), f64::from(metre % 10)))
        .collect();
    let values = sample(&series, 11).unwrap();
    assert!(
        values.iter().all(|&value| (0.0..=9.0).contains(&value)),
        "{values:?}"
    );
}

#[test]
fn too_little_data_gives_no_profile() {
    assert_eq!(sample(&[], 10), None);
    assert_eq!(sample(&[(0.0, 100.0)], 10), None);
    assert_eq!(sample(&[(5.0, 100.0), (5.0, 120.0)], 10), None);
    assert_eq!(sample(&[(0.0, 100.0), (10.0, 120.0)], 0), None);
    assert_eq!(sample(&[(0.0, 100.0), (10.0, 120.0)], 1), Some(vec![100.0]));
}

#[test]
fn the_range_spans_the_values() {
    assert_eq!(
        range(&[300.0, 120.0, 770.0]),
        Some(Range {
            lowest: 120.0,
            highest: 770.0
        })
    );
    assert_eq!(range(&[]), None);
}

#[test]
fn two_points_at_one_distance_give_the_first_value() {
    let series = [(0.0, 5.0), (0.0, 6.0), (10.0, 7.0)];
    let values = sample(&series, 3).unwrap();
    assert_eq!(values[0], 5.0);
}

/// A range from `lowest` to `highest`.
fn span(lowest: f64, highest: f64) -> Range {
    Range { lowest, highest }
}

#[test]
fn the_scale_rounds_to_an_even_number_of_round_steps() {
    // 640 m on 10 rows take steps of 100 m. The odd count grows at the bottom, which is nearer.
    assert_eq!(scale(span(300.0, 940.0), 10), span(200.0, 1000.0));
    assert_eq!(scale(span(330.0, 990.0), 10), span(300.0, 1100.0));
    assert_eq!(scale(span(412.0, 538.0), 10), span(400.0, 560.0));
    assert_eq!(scale(span(412.0, 448.0), 10), span(410.0, 450.0));
    assert_eq!(scale(span(-12.0, 70.0), 4), span(-50.0, 150.0));
    // A high range on few rows takes a step above 100 m.
    assert_eq!(scale(span(100.0, 2950.0), 4), span(0.0, 4000.0));
}

#[test]
fn a_flat_range_grows_one_step_to_each_side() {
    assert_eq!(scale(span(1240.0, 1240.0), 10), span(1230.0, 1250.0));
    assert_eq!(scale(span(305.0, 305.0), 10), span(300.0, 320.0));
}

#[test]
fn the_chart_labels_the_top_the_middle_and_the_bottom() {
    let series: Vec<(f64, f64)> = (0..=10)
        .map(|step| (f64::from(step) * 340.0, 300.0 + f64::from(step) * 64.0))
        .collect();
    let chart = chart(&[&series], 48, 10).unwrap();
    assert_eq!(chart.axis.len(), 10);
    assert_eq!(chart.axis[0], "1000 m ┤");
    assert_eq!(chart.axis[1], "       │");
    assert_eq!(chart.axis[4], " 600 m ┤");
    assert_eq!(chart.axis[9], " 200 m ┤");
    assert_eq!(chart.curves[0].len(), 10);
    assert!(chart.curves[0].iter().all(|row| row.chars().count() == 40));
    assert!(chart.base.starts_with("       └┬"), "{}", chart.base);
    assert_eq!(chart.base.chars().count(), 48);
    assert!(
        chart.distances.starts_with("        0"),
        "{}",
        chart.distances
    );
    assert!(chart.distances.ends_with("3.4 km"), "{}", chart.distances);
    // The curve rises from 300 m at the left to 940 m at the right, above the bottom label.
    assert!(chart.curves[0][7].starts_with('⣀'), "{:?}", chart.curves[0]);
    assert!(chart.curves[0][0].ends_with('⣀'), "{:?}", chart.curves[0]);
    assert!(
        chart.curves[0][9].chars().all(|cell| cell == '⠀'),
        "{:?}",
        chart.curves[0]
    );
}

#[test]
fn a_flat_track_runs_through_the_middle_label() {
    let series = [(0.0, 512.0), (800.0, 512.0), (1600.0, 512.0)];
    let chart = chart(&[&series], 30, 4).unwrap();
    assert_eq!(chart.axis, ["520 m ┤", "510 m ┤", "      │", "500 m ┤"]);
    assert!(
        chart.curves[0][1].chars().all(|cell| cell != '⠀'),
        "{:?}",
        chart.curves[0]
    );
    assert!(
        chart.curves[0][0].chars().all(|cell| cell == '⠀'),
        "{:?}",
        chart.curves[0]
    );
}

#[test]
fn a_chart_needs_elevations_a_distance_and_room() {
    assert_eq!(chart(&[], 40, 10), None);
    assert_eq!(chart(&[&[(0.0, 300.0)]], 40, 10), None);
    assert_eq!(chart(&[&[(0.0, 300.0), (0.0, 310.0)]], 40, 10), None);
    let series = [(0.0, 300.0), (1000.0, 310.0)];
    assert_eq!(
        chart(&[&series], 7, 4),
        None,
        "the labels take the whole width"
    );
    assert_eq!(chart(&[&series], 40, 0), None);
    assert!(chart(&[&series], 8, 4).is_some());
}

#[test]
fn two_series_share_the_axes_and_the_shorter_one_ends_early() {
    let long: Vec<(f64, f64)> = (0..=10)
        .map(|step| (f64::from(step) * 1000.0, 300.0))
        .collect();
    let short: Vec<(f64, f64)> = (0..=5)
        .map(|step| (f64::from(step) * 1000.0, 900.0))
        .collect();
    let chart = chart(&[&long, &short], 48, 10).unwrap();
    // One elevation axis spans both series.
    assert_eq!(
        (chart.axis[0].as_str(), chart.axis[9].as_str()),
        ("900 m ┤", "300 m ┤")
    );
    assert_eq!(chart.curves.len(), 2);
    // The labels take 7 of the 48 columns.
    let width = |curve: &[String]| curve.iter().all(|row| row.chars().count() == 41);
    assert!(width(&chart.curves[0]) && width(&chart.curves[1]));
    let blank = |row: &String, from: usize| row.chars().skip(from).all(|cell| cell == '⠀');
    let short_rows = &chart.curves[1];
    // The short series covers half of the 41 columns.
    assert!(
        short_rows.iter().all(|row| blank(row, 21)),
        "{short_rows:?}"
    );
    assert!(
        short_rows.iter().any(|row| !blank(row, 0)),
        "{short_rows:?}"
    );
    let full = |row: &String| row.chars().all(|cell| cell != '⠀');
    assert!(chart.curves[0].iter().any(full), "{:?}", chart.curves[0]);
    assert!(chart.distances.contains("10"), "{}", chart.distances);
}

#[test]
fn a_series_without_points_stays_blank_beside_another_one() {
    let series = [(0.0, 300.0), (1000.0, 310.0)];
    let profile = chart(&[&[], &series], 40, 4).unwrap();
    assert!(
        profile.curves[0]
            .iter()
            .all(|row| row.chars().all(|cell| cell == '⠀'))
    );
    assert_eq!(chart(&[&[], &[]], 40, 4), None);
}

#[test]
fn a_cut_keeps_the_points_of_its_distances_and_the_extent_joins_the_series() {
    let series = [
        (0.0, 300.0),
        (1000.0, 320.0),
        (2000.0, 350.0),
        (3000.0, 310.0),
    ];
    assert_eq!(cut(&series, (1000.0, 2500.0)), &series[1..3]);
    assert!(cut(&series, (3500.0, 4000.0)).is_empty());
    let other = [(500.0, 400.0), (3500.0, 420.0)];
    assert_eq!(extent(&[&series[1..3], &other]), Some((500.0, 3500.0)));
    assert_eq!(extent(&[&[]]), None);
}

#[test]
fn the_elevation_at_a_distance_is_linear_between_two_points() {
    let series = [(0.0, 300.0), (1000.0, 400.0), (3000.0, 200.0)];
    assert_eq!(at(&series, 0.0), Some(300.0));
    assert_eq!(at(&series, 500.0), Some(350.0));
    assert_eq!(at(&series, 2000.0), Some(300.0));
    assert_eq!(at(&series, 3000.0), Some(200.0));
    assert_eq!(at(&series, 3001.0), None);
    assert_eq!(at(&series, -1.0), None);
    assert_eq!(at(&[], 0.0), None);
}

#[test]
fn the_column_of_a_distance_follows_the_distance_axis() {
    let series = [(2000.0, 300.0), (6000.0, 500.0)];
    let chart = chart(&[&series], 40, 4).unwrap();
    let width = chart.curves[0][0].chars().count();
    assert_eq!(chart.extent, (2000.0, 6000.0));
    assert_eq!(chart.column(2000.0), Some(0));
    assert_eq!(chart.column(4000.0), Some(width / 2));
    assert_eq!(chart.column(6000.0), Some(width - 1));
    assert_eq!(chart.column(1999.0), None);
    assert_eq!(chart.column(6001.0), None);
}
