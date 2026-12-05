//! The elevation profile below the map: its rows on a narrow and a wide pane, the elevation
//! axis, the distance axis and the legend, for a short, a long, a flat track and a track
//! without elevations.

use super::*;
use crate::tracks::shape::Shape;

/// The ridge with a tracked shape of `series` and no planned shape.
fn with_series(series: Vec<(f64, f64)>) -> App {
    let mut app = on_ridge();
    let id = app.selected().unwrap().id;
    let shape = Shape {
        lines: shape(10, 0.0).lines,
        series,
    };
    app.store_shapes(
        id,
        Shapes {
            tracked: Some(shape),
            ..Shapes::default()
        },
    );
    app
}

/// A track of `length_m` that climbs from 300 m by `climb_m` in 10 steps.
fn climb(length_m: f64, climb_m: f64) -> Vec<(f64, f64)> {
    (0..=10)
        .map(|step| {
            let share = f64::from(step) / 10.0;
            (share * length_m, share.mul_add(climb_m, 300.0))
        })
        .collect()
}

/// The rows of the profile on the screen, from the legend to the distances, without the border
/// of the pane.
pub(super) fn profile_rows(terminal: &Terminal<TestBackend>) -> Vec<String> {
    let rows = rows(terminal);
    let start = rows
        .iter()
        .position(|row| row.contains("━━ ↑"))
        .unwrap_or_else(|| panic!("{}", rows.join("\n")));
    let base = start
        + rows[start..]
            .iter()
            .position(|row| row.contains("└┬"))
            .unwrap_or_else(|| panic!("{}", rows.join("\n")));
    rows[start..=base + 1]
        .iter()
        .map(|row| {
            let pane = row.rsplit_once("│ ").map_or(row.as_str(), |(_, pane)| pane);
            pane.trim_end_matches(['│', ' ']).to_owned()
        })
        .collect()
}

#[test]
fn a_wide_pane_gives_the_profile_10_rows_and_one_legend_line() {
    let mut app = with_series(climb(23_400.0, 640.0));
    let rows = profile_rows(&drawn(&mut app, 200, 60));
    assert_eq!(rows[0], "━━ ↑ 640 m ↓ 610 m · 300–940 m");
    assert_eq!(rows.len(), 1 + 10 + 2, "{rows:#?}");
    assert!(rows[1].starts_with("1000 m ┤"), "{rows:#?}");
    assert!(rows[5].starts_with(" 600 m ┤"), "{rows:#?}");
    assert!(rows[10].starts_with(" 200 m ┤"), "{rows:#?}");
    assert!(rows[2].starts_with("       │"), "{rows:#?}");
    assert!(rows[11].starts_with("       └┬─"), "{rows:#?}");
    let distances = &rows[12];
    assert!(distances.starts_with("        0 "), "{distances}");
    assert!(distances.ends_with(" 23.4 km"), "{distances}");
    for label in [" 5 ", " 10 ", " 15 ", " 20 "] {
        assert!(distances.contains(label), "{distances}");
    }
}

#[test]
fn both_tracks_share_one_legend_line_on_a_wide_pane_and_split_on_a_narrow_one() {
    let mut app = on_ridge();
    let rows = profile_rows(&drawn(&mut app, 200, 60));
    assert_eq!(rows[0].matches("━━ ↑").count(), 2, "{rows:#?}");
    assert!(
        rows[0].ends_with("   ━━ ↑ 640 m ↓ 610 m · 300–940 m"),
        "{rows:#?}"
    );
    let rows = profile_rows(&drawn(&mut app, 80, 44));
    assert!(rows[0].starts_with("━━ ↑"), "{rows:#?}");
    assert_eq!(rows[1], "━━ ↑ 640 m ↓ 610 m · 300–940 m");
    assert!(rows[2].contains(" ┤"), "{rows:#?}");
    assert_eq!(rows.len(), 2 + 10 + 2, "{rows:#?}");
}

#[test]
fn a_short_pane_shrinks_the_profile_and_keeps_the_map() {
    let mut app = on_ridge();
    // The legend of both tracks takes two lines and the distance axis two, the rest is the
    // curve.
    // The header of 4 rows and its rule take 3 rows more than a header of text, and the borders
    // of the boxes of the map and of the profile take 4 rows.
    for (height, curve) in [(25, 4), (29, 4), (33, 6), (39, 10)] {
        let terminal = drawn(&mut app, 80, height);
        assert_eq!(profile_rows(&terminal).len(), 2 + curve + 2, "{height}");
        let rows = rows(&terminal);
        assert!(box_rows(&rows, "Map").is_some(), "{rows:#?}");
    }
}

#[test]
fn the_rows_of_the_profile_follow_the_rows_below_the_map() {
    assert_eq!(below::profile_rows(0, 1), 4);
    assert_eq!(below::profile_rows(7, 1), 4);
    assert_eq!(below::profile_rows(9, 1), 6);
    assert_eq!(below::profile_rows(9, 2), 5);
    assert_eq!(below::profile_rows(13, 1), 10);
    assert_eq!(below::profile_rows(40, 2), 10);
}

#[test]
fn a_short_and_a_long_track_take_their_own_steps() {
    let mut app = with_series(climb(3400.0, 40.0));
    let rows = profile_rows(&drawn(&mut app, 200, 90));
    let distances = rows.last().unwrap();
    assert!(
        distances.contains(" 1 ") && distances.contains(" 2 "),
        "{distances}"
    );
    assert!(distances.ends_with(" 3.4 km"), "{distances}");
    assert!(rows[1].starts_with("340 m ┤"), "{rows:#?}");
    let mut app = with_series(climb(123_400.0, 2100.0));
    let rows = profile_rows(&drawn(&mut app, 200, 90));
    let distances = rows.last().unwrap();
    assert!(distances.ends_with(" 123.4 km"), "{distances}");
    assert!(!distances.contains(" 1 "), "{distances}");
    // 2100 m on 10 rows take steps of 500 m: 0 m to 2500 m are 5 steps, so the top grows.
    assert!(rows[1].starts_with("3000 m ┤"), "{rows:#?}");
}

#[test]
fn a_flat_track_runs_through_the_middle_label() {
    let mut app = with_series(vec![(0.0, 510.0), (5000.0, 510.0), (10_000.0, 510.0)]);
    let rows = profile_rows(&drawn(&mut app, 200, 90));
    let labelled: Vec<&str> = rows
        .iter()
        .filter(|row| row.contains(" m ┤"))
        .map(|row| row.split_once('┤').unwrap().0.trim())
        .collect();
    assert_eq!(labelled, ["520 m", "510 m", "500 m"]);
    let middle = rows.iter().find(|row| row.starts_with("510 m ┤")).unwrap();
    assert!(!middle.contains('⠀'), "{middle}");
}

#[test]
fn a_track_without_elevations_has_no_axes() {
    let mut app = with_series(Vec::new());
    let text = screen(&drawn(&mut app, 200, 90));
    assert!(
        text.contains("The tracked track has no elevations."),
        "{text}"
    );
    assert!(!text.contains("└┬"), "{text}");
    assert!(!text.contains("━━ Elevation"), "{text}");
}
