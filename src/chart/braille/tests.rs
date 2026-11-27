//! The dots of the curve, the column values, the range and the scale labels.

use super::*;

const TEN: Range = Range {
    lowest: 0.0,
    highest: 10.0,
};

#[test]
fn flat_values_draw_a_flat_line() {
    // 10 sits at the top edge of the row 0 and 0 at the top edge of the row 1, so 5 sits
    // half a row below the top edge of the row 0.
    assert_eq!(curve(&[5.0; 24], TEN, 4, 2), ["⠤⠤⠤⠤", "⠀⠀⠀⠀"]);
    assert_eq!(curve(&[0.0; 24], TEN, 2, 2), ["⠀⠀", "⠉⠉"]);
    assert_eq!(curve(&[10.0; 24], TEN, 3, 1), ["⠉⠉⠉"]);
    assert_eq!(curve(&[0.0; 24], TEN, 3, 1), ["⣀⣀⣀"]);
}

#[test]
fn a_range_without_a_span_puts_the_curve_in_the_middle() {
    let flat = Range {
        lowest: 4.0,
        highest: 4.0,
    };
    assert_eq!(curve(&[4.0; 24], flat, 2, 1), ["⠒⠒"]);
}

#[test]
fn a_rise_climbs_with_linear_steps() {
    let range = Range {
        lowest: 0.0,
        highest: 3.0,
    };
    assert_eq!(curve(&[0.0, 1.0, 2.0, 3.0], range, 4, 1), ["⡠⠔⠊⠉"]);
}

#[test]
fn a_fall_steps_down() {
    let range = Range {
        lowest: 0.0,
        highest: 3.0,
    };
    assert_eq!(curve(&[3.0, 2.0, 1.0, 0.0], range, 4, 1), ["⠉⠒⠤⣀"]);
}

#[test]
fn a_steep_step_fills_the_rows_between() {
    let range = Range {
        lowest: 0.0,
        highest: 7.0,
    };
    assert_eq!(curve(&[0.0, 7.0], range, 1, 2), ["⢸", "⠁"]);
    assert_eq!(curve(&[7.0, 0.0], range, 1, 2), ["⢱", "⠈"]);
}

#[test]
fn values_outside_the_range_stay_on_the_edge_rows() {
    assert_eq!(curve(&[-5.0, 15.0], TEN, 1, 1), ["⡸"]);
}

#[test]
fn no_values_or_no_room_draw_nothing() {
    assert_eq!(curve(&[], TEN, 2, 1), ["⠀⠀"]);
    assert!(curve(&[1.0], TEN, 2, 0).is_empty());
    assert_eq!(curve(&[1.0], TEN, 0, 1), [""]);
}

#[test]
fn a_day_with_23_hours_keeps_every_hour_on_its_column() {
    let values: Vec<f64> = (0..23).map(f64::from).collect();
    let range = Range {
        lowest: 0.0,
        highest: 22.0,
    };
    let rows = curve(&values, range, 23, 2);
    assert_eq!(rows, ["⠀⠀⠀⣀⣀⣀⣀⣀⡠⠤⠤⠤⠤⠤⠒⠒⠒⠒⠒⠊⠉⠉⠉", "⠉⠉⠉⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀"]);
}

#[test]
fn each_column_takes_the_value_at_its_middle() {
    assert_eq!(
        column_values(&[0.0, 4.0], 2),
        [1.0, 4.0],
        "the last hour stays flat"
    );
    assert_eq!(column_values(&[2.0; 24], 3), [2.0; 3]);
    assert!(column_values(&[], 3).is_empty());
}

#[test]
fn the_scale_labels_take_the_ends_and_even_steps_between() {
    let range = Range {
        lowest: 3.0,
        highest: 11.0,
    };
    assert_eq!(scale_labels(range, 4), [(0, 11.0), (3, 3.0)]);
    assert_eq!(
        scale_labels(range, 8),
        [(0, 11.0), (3, 8.0), (7, 3.0)],
        "steps of 4, without 4 next to the bottom"
    );
    assert_eq!(
        scale_labels(range, 12),
        [(0, 11.0), (4, 8.0), (7, 6.0), (11, 3.0)],
        "steps of 2, without 4 and 10 next to the ends"
    );
    let frost = Range {
        lowest: -5.0,
        highest: 15.0,
    };
    assert_eq!(
        scale_labels(frost, 8),
        [(0, 15.0), (2, 10.0), (5, 0.0), (7, -5.0)],
        "steps of 10 from 0"
    );
}

#[test]
fn a_range_with_0_always_labels_it_in_place_of_the_labels_next_to_it() {
    let frost = Range {
        lowest: -5.0,
        highest: 15.0,
    };
    assert_eq!(
        scale_labels(frost, 6),
        [(0, 15.0), (4, 0.0)],
        "0 replaces the bottom label one row under it"
    );
    let thaw = Range {
        lowest: -0.6,
        highest: 9.4,
    };
    assert_eq!(
        scale_labels(thaw, 4),
        [(0, 9.4), (3, 0.0)],
        "0 replaces the label -0.6 on its row"
    );
    let top = Range {
        lowest: -9.0,
        highest: 0.0,
    };
    assert_eq!(scale_labels(top, 4).first(), Some(&(0, 0.0)));
}

#[test]
fn a_wide_span_takes_a_larger_step() {
    let range = Range {
        lowest: -12.0,
        highest: 31.0,
    };
    let labels = scale_labels(range, 12);
    assert_eq!(labels.first(), Some(&(0, 31.0)));
    assert_eq!(labels.last(), Some(&(11, -12.0)));
    let between: Vec<f64> = labels[1..labels.len() - 1].iter().map(|l| l.1).collect();
    assert_eq!(between, [20.0, 10.0, 0.0]);
    assert!(labels.windows(2).all(|pair| pair[1].0 >= pair[0].0 + 2));
}

#[test]
fn the_range_rounds_out_to_the_step_of_its_labels() {
    let range = |lowest, highest| Range { lowest, highest };
    let padded = range(2.0, 10.0);
    assert_eq!(padded.rounded(20), padded, "steps of 1");
    assert_eq!(padded.rounded(8), padded, "steps of 2");
    assert_eq!(padded.rounded(4), range(0.0, 10.0), "steps of 5");
    assert_eq!(range(1.4, 9.2).rounded(12), range(1.0, 10.0));
    let wide = range(-12.0, 31.0);
    let rounded = range(-15.0, 35.0);
    assert_eq!(wide.rounded(12), rounded);
    assert_eq!(wide.rounded(1), wide, "one row has no step");
    assert_eq!(
        scale_labels(rounded, 12),
        [(0, 35.0), (3, 20.0), (5, 10.0), (8, 0.0), (11, -15.0)],
        "0 first, then steps of 10"
    );
}

#[test]
fn a_label_value_draws_on_the_top_dot_row_of_its_row() {
    // 5 rows: 10, 5 and 0 sit exactly at the top edges of the rows 0, 2 and 4.
    let labels = scale_labels(TEN, 5);
    assert_eq!(labels, [(0, 10.0), (2, 5.0), (4, 0.0)]);
    for (row, value) in labels {
        assert_eq!(row_of(value, TEN, 5), row);
        assert_eq!(curve(&[value; 4], TEN, 1, 5)[row], "⠉", "{value}");
    }
}

#[test]
fn a_value_sits_on_the_row_with_the_nearest_top_edge() {
    assert_eq!(row_of(10.0, TEN, 4), 0);
    assert_eq!(row_of(0.0, TEN, 4), 3);
    assert_eq!(row_of(5.0, TEN, 4), 1);
    assert_eq!(row_of(5.0, TEN, 0), 0, "no rows");
}

#[test]
fn a_low_curve_or_a_flat_range_labels_only_its_ends() {
    assert!(scale_labels(TEN, 0).is_empty());
    assert_eq!(scale_labels(TEN, 1), [(0, 10.0)]);
    assert_eq!(scale_labels(TEN, 2), [(0, 10.0), (1, 0.0)]);
    let flat = Range {
        lowest: 4.0,
        highest: 4.0,
    };
    assert_eq!(scale_labels(flat, 6), [(0, 4.0), (5, 4.0)]);
}

#[test]
fn a_scale_without_a_span_puts_each_label_on_the_middle_row() {
    let flat = Range {
        lowest: 4.0,
        highest: 4.0,
    };
    assert_eq!(row_of(4.0, flat, 9), 4);
    assert_eq!(row_of(100.0, flat, 9), 4);
}
