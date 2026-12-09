//! The rain bars: block characters `▁` to `█` in eighths of a cell, one column for each step of
//! time.

use super::steps_at;
use tuilibr::cells;

/// The blocks of one to eight eighths of a cell.
const EIGHTHS: [char; 8] = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];

/// The steps of the scale labels in mm, the smallest first.
const LABEL_STEPS: [f64; 6] = [0.5, 1.0, 2.0, 5.0, 10.0, 20.0];

/// The bars of the hourly `values`, `width` columns wide and `rows` rows high, top row first.
/// `full` is the value that fills all rows. Any rain above zero shows at least `▁`. A column that
/// covers more than one hour shows the most rain of its hours.
pub(crate) fn bars(values: &[f64], full: f64, width: usize, rows: usize) -> Vec<String> {
    let heights: Vec<usize> = column_values(values, width)
        .into_iter()
        .map(|value| eighths(value, full, rows))
        .collect();
    (0..rows)
        .rev()
        .map(|row| heights.iter().map(|&height| block(height, row)).collect())
        .collect()
}

/// The top of the scale rounded up to the step of its labels on bars `rows` rows high, so the
/// top is an even step too. A higher top can need a larger step, so the step grows until it
/// stays. A top without a step rounds up to a whole millimetre, so its label stays short.
pub(crate) fn rounded_top(full: f64, rows: usize) -> f64 {
    if label_step(full, rows).is_none() {
        return full.ceil();
    }
    let mut top = full;
    let mut step = 0.0_f64;
    for _ in 0..LABEL_STEPS.len() {
        let Some(next) = label_step(top, rows).map(|next| next.max(step)) else {
            return top;
        };
        if next <= step {
            break;
        }
        step = next;
        top = (full / step).ceil() * step;
    }
    top
}

/// The rows of the scale labels of bars `rows` rows high, top first: the top of the scale on
/// the top row and the multiples of an even step below it. A label marks the upper edge of its
/// row. The step is the smallest one that leaves an empty row between two labels.
pub(crate) fn scale_labels(full: f64, rows: usize) -> Vec<(usize, f64)> {
    if rows == 0 {
        return Vec::new();
    }
    let mut labels = vec![(0_usize, full)];
    if let Some(step) = label_step(full, rows) {
        let mut value = (full / step).ceil() * step - step;
        while value > 0.0 {
            let row = row_of(value, full, rows);
            if labels.iter().all(|&(taken, _)| taken.abs_diff(row) >= 2) {
                labels.push((row, value));
            }
            value -= step;
        }
    }
    labels
}

/// The row whose upper edge is `value` on bars `rows` rows high, top first.
pub(crate) fn row_of(value: f64, full: f64, rows: usize) -> usize {
    if full <= 0.0 {
        return 0;
    }
    let level = cells::trunc_to_usize((value / full * rows as f64).round().clamp(0.0, rows as f64));
    (rows - level).min(rows.saturating_sub(1))
}

/// The smallest step of the labels that leaves an empty row between two labels. When no step
/// does, `None`.
fn label_step(full: f64, rows: usize) -> Option<f64> {
    LABEL_STEPS
        .into_iter()
        .find(|step| full > 0.0 && step * rows as f64 / full >= 2.0)
}

/// The most rain of the hours of each column, for the height and the color of its bar.
pub(crate) fn column_values(values: &[f64], width: usize) -> Vec<f64> {
    (0..width)
        .map(|column| column_value(values, column, width))
        .collect()
}

/// The most rain of the hours that `column` covers.
fn column_value(values: &[f64], column: usize, width: usize) -> f64 {
    values
        .get(steps_at(column, values.len(), width))
        .map_or(0.0, |hours| hours.iter().copied().fold(0.0, f64::max))
}

/// The height of a bar in eighths of a cell.
fn eighths(value: f64, full: f64, rows: usize) -> usize {
    if value <= 0.0 || full <= 0.0 || rows == 0 {
        return 0;
    }
    let most = rows * 8;
    cells::trunc_to_usize((value / full * most as f64).round()).clamp(1, most)
}

/// The block of a bar of `height` eighths in the row `row` from the bottom.
fn block(height: usize, row: usize) -> char {
    match height.saturating_sub(row * 8).min(8) {
        0 => ' ',
        filled => EIGHTHS[filled - 1],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_row_shows_the_eighths() {
        let values: Vec<f64> = (1..=8).map(|eighth| f64::from(eighth) / 8.0).collect();
        assert_eq!(bars(&values, 1.0, 8, 1), ["▁▂▃▄▅▆▇█"]);
    }

    #[test]
    fn two_rows_stack_the_eighths() {
        assert_eq!(bars(&[0.5, 1.0, 0.25], 1.0, 3, 2), [" █ ", "██▄"]);
        assert_eq!(bars(&[3.0], 1.0, 1, 2), ["█", "█"]);
    }

    #[test]
    fn zero_rain_shows_no_bar_and_a_drizzle_shows_the_lowest_block() {
        assert_eq!(bars(&[0.0; 24], 1.0, 6, 2), ["      ", "      "]);
        assert_eq!(bars(&[0.01, 0.0], 1.0, 2, 1), ["▁ "]);
        assert_eq!(bars(&[0.5], 0.0, 1, 1), [" "]);
    }

    #[test]
    fn a_wide_chart_repeats_each_hour_and_a_narrow_one_keeps_the_most_rain() {
        assert_eq!(bars(&[1.0, 0.0, 0.5], 1.0, 6, 1), ["██  ▄▄"]);
        assert_eq!(bars(&[1.0, 0.0, 0.0, 0.5], 1.0, 2, 1), ["█▄"]);
    }

    #[test]
    fn each_bar_sits_on_the_column_of_its_hour() {
        let mut values = vec![0.0; 24];
        values[4] = 1.0;
        assert_eq!(
            bars(&values, 1.0, 20, 1),
            [format!("   █{}", " ".repeat(16))]
        );
    }

    #[test]
    fn a_day_with_23_hours_fills_the_width() {
        let mut values = vec![0.0; 23];
        values[22] = 1.0;
        assert_eq!(bars(&values, 1.0, 23, 1), [format!("{}█", " ".repeat(22))]);
    }

    #[test]
    fn no_values_or_no_room_draw_nothing() {
        assert_eq!(bars(&[], 1.0, 2, 1), ["  "]);
        assert!(bars(&[1.0], 1.0, 2, 0).is_empty());
    }

    #[test]
    fn the_top_rounds_up_to_the_step_of_its_labels() {
        let top = |full, rows| (rounded_top(full, rows) * 10.0).round() / 10.0;
        assert_eq!(top(1.0, 4), 1.0, "a dry scale");
        assert_eq!(top(3.4, 14), 3.5, "steps of 0.5");
        assert_eq!(top(3.4, 4), 4.0, "steps of 2");
        assert_eq!(top(3.4, 9), 4.0, "steps of 1");
        assert_eq!(top(3.4, 2), 5.0, "steps of 5");
        assert_eq!(top(19.0, 4), 20.0, "steps of 10");
        assert_eq!(top(80.0, 2), 80.0, "no step fits");
        assert_eq!(top(21.4, 2), 22.0, "no step fits: a whole millimetre");
        assert_eq!(top(10.3, 1), 11.0, "no step fits on one row");
    }

    #[test]
    fn the_scale_labels_take_the_top_and_even_steps_below_it() {
        assert_eq!(scale_labels(1.0, 4), [(0, 1.0), (2, 0.5)]);
        assert_eq!(
            scale_labels(4.0, 14),
            [(0, 4.0), (3, 3.0), (7, 2.0), (10, 1.0)]
        );
        assert_eq!(
            scale_labels(4.5, 9),
            [(0, 4.5), (3, 3.0), (5, 2.0), (7, 1.0)],
            "4 is too close to the top"
        );
        assert_eq!(scale_labels(5.0, 3), [(0, 5.0)], "the step is the top");
        assert!(scale_labels(1.0, 0).is_empty());
    }

    #[test]
    fn a_value_sits_on_the_row_of_its_upper_edge() {
        assert_eq!(row_of(1.0, 1.0, 4), 0);
        assert_eq!(row_of(0.5, 1.0, 4), 2);
        assert_eq!(row_of(0.0, 1.0, 4), 3, "the bottom row");
        assert_eq!(row_of(9.0, 1.0, 4), 0, "above the top");
        assert_eq!(row_of(1.0, 0.0, 4), 0);
    }

    #[test]
    fn each_column_keeps_the_most_rain_of_its_hours() {
        assert_eq!(column_values(&[1.0, 0.0, 0.0, 0.5], 2), [1.0, 0.5]);
        assert_eq!(column_values(&[], 2), [0.0, 0.0]);
    }
}
