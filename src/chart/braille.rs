//! The temperature curve in braille. One cell holds 2 × 4 dots, so a chart of `width` columns
//! and `height` rows has `2 * width` dot columns and `4 * height` dot rows.

use tuilibr::cells;

/// The empty braille cell. A cell is this code point plus the bits of its dots.
const BLANK: u32 = 0x2800;

/// The bit of each dot of a braille cell, by the dot row from the top and the dot column.
pub(super) const DOTS: [[u8; 2]; 4] = [[0x01, 0x08], [0x02, 0x10], [0x04, 0x20], [0x40, 0x80]];

/// The steps of the scale labels in degrees, the smallest first.
const LABEL_STEPS: [f64; 5] = [1.0, 2.0, 5.0, 10.0, 20.0];

/// The scale of a curve: the value at the top edge of the bottom row and the value at the top
/// edge of the top row. A scale value sits on the top dot row of its cell, so a mark at the top
/// edge of a row agrees with the curve.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Range {
    pub(crate) lowest: f64,
    pub(crate) highest: f64,
}

/// The curve of the hourly `values` on `range`, `width` columns wide and `height` rows high, with
/// linear steps between the hours. The rows come top first. A dot column that jumps more than
/// one dot row fills the rows between, so the curve has no gaps.
pub(crate) fn curve(values: &[f64], range: Range, width: usize, height: usize) -> Vec<String> {
    let mut cells = vec![vec![0_u8; width]; height];
    let dot_rows = height * 4;
    if !values.is_empty() && dot_rows > 0 {
        let mut previous = None;
        for x in 0..width * 2 {
            let row = dot_row(value_at(values, x, width * 2), range, height);
            let (top, bottom) = match previous {
                Some(above) if above < row => (above + 1, row),
                Some(below) if below > row => (row, below - 1),
                _ => (row, row),
            };
            for y in top..=bottom {
                cells[y / 4][x / 2] |= DOTS[y % 4][x % 2];
            }
            previous = Some(row);
        }
    }
    cells
        .iter()
        .map(|line| line.iter().map(|&bits| braille(bits)).collect())
        .collect()
}

/// The value at the middle of each of the `width` columns, for the color of its cells.
pub(crate) fn column_values(values: &[f64], width: usize) -> Vec<f64> {
    if values.is_empty() {
        return Vec::new();
    }
    (0..width)
        .map(|column| {
            let left = value_at(values, column * 2, width * 2);
            f64::midpoint(left, value_at(values, column * 2 + 1, width * 2))
        })
        .collect()
}

impl Range {
    /// The range rounded out to the step of its labels on a curve `height` rows high, so the ends
    /// are even steps too. A wider range can need a larger step, so the step grows until it
    /// stays. A range without a step stays as it is.
    pub(crate) fn rounded(self, height: usize) -> Self {
        let mut range = self;
        let mut step = 0.0_f64;
        for _ in 0..LABEL_STEPS.len() {
            let Some(next) = round_step(range, height).map(|next| next.max(step)) else {
                return range;
            };
            if next <= step {
                break;
            }
            step = next;
            range = Self {
                lowest: (self.lowest / step).floor() * step,
                highest: (self.highest / step).ceil() * step,
            };
        }
        range
    }
}

/// The rows of the scale labels of a curve `height` rows high, top first: the highest value on
/// the top row, the lowest value on the bottom row, and the multiples of an even step between
/// them, the ones next to 0 first. A label keeps an empty row to each other label. A range that
/// holds 0 always labels it: 0 replaces the labels next to its row, the ends included.
pub(crate) fn scale_labels(range: Range, height: usize) -> Vec<(usize, f64)> {
    let Some(bottom) = height.checked_sub(1) else {
        return Vec::new();
    };
    let mut labels = vec![(0, range.highest)];
    if bottom == 0 {
        return labels;
    }
    labels.push((bottom, range.lowest));
    if let Some(step) = label_step(range, height) {
        let first = cells::trunc_to_i64((range.lowest / step).ceil());
        let last = cells::trunc_to_i64((range.highest / step).floor());
        let mut multiples: Vec<i64> = (first..=last).collect();
        multiples.sort_by_key(|multiple| multiple.abs());
        for multiple in multiples {
            let value = multiple as f64 * step;
            let row = row_of(value, range, height);
            if labels.iter().all(|&(taken, _)| taken.abs_diff(row) >= 2) {
                labels.push((row, value));
            }
        }
    }
    if range.lowest <= 0.0 && 0.0 <= range.highest {
        let zero = row_of(0.0, range, height);
        if !labels
            .iter()
            .any(|&(row, value)| row == zero && value.abs() < 0.5)
        {
            labels.retain(|&(row, _)| row.abs_diff(zero) >= 2);
            labels.push((zero, 0.0));
        }
    }
    labels.sort_by_key(|&(row, _)| row);
    labels
}

/// The row whose top edge is nearest to `value` on a curve `height` rows high, top first. The
/// label and the tick of a scale value sit on this row.
pub(crate) fn row_of(value: f64, range: Range, height: usize) -> usize {
    let bottom = height.saturating_sub(1);
    let span = range.highest - range.lowest;
    if span <= 0.0 {
        return bottom / 2;
    }
    let level = ((value - range.lowest) / span * bottom as f64).round();
    bottom - cells::trunc_to_usize(level.clamp(0.0, bottom as f64))
}

/// The step that rounds the ends: the smallest one that gives each step one row at least, if
/// one does.
fn round_step(range: Range, height: usize) -> Option<f64> {
    let span = range.highest - range.lowest;
    let bottom = height.checked_sub(1)?;
    LABEL_STEPS
        .into_iter()
        .find(|step| span > 0.0 && step * bottom as f64 / span >= 1.0)
}

/// The step of the labels: the step that rounds the ends, or twice that step, so an empty row
/// sits between two labels.
fn label_step(range: Range, height: usize) -> Option<f64> {
    let step = round_step(range, height)?;
    let rows = step * height.saturating_sub(1) as f64 / (range.highest - range.lowest);
    Some(if rows >= 2.0 { step } else { step * 2.0 })
}

/// The value at the dot column `x`, between the two hours around it. The last hour stays flat
/// to the right edge.
fn value_at(values: &[f64], x: usize, dot_columns: usize) -> f64 {
    let time = x as f64 * values.len() as f64 / dot_columns as f64;
    let hour = cells::trunc_to_usize(time.floor());
    let last = values.len() - 1;
    let before = values[hour.min(last)];
    let after = values[(hour + 1).min(last)];
    before + (after - before) * (time - hour as f64)
}

/// The dot row of `value` from the top on a curve `height` rows high. The highest value is the
/// top dot row of the top cell, the lowest value the top dot row of the bottom cell, so each
/// scale value sits at the top edge of a row. A range without a span puts the curve in the
/// middle. One row holds 4 dot rows.
fn dot_row(value: f64, range: Range, height: usize) -> usize {
    let last = (height * 4).saturating_sub(1);
    let span = range.highest - range.lowest;
    if span <= 0.0 {
        return last / 2;
    }
    // A curve of one row has no second top edge, so its scale spans the dot rows of the row.
    let scale = (height.saturating_sub(1) * 4).max(3);
    let level = ((value - range.lowest) / span * scale as f64).round();
    let dots = scale as f64 - level;
    cells::trunc_to_usize(dots.clamp(0.0, last as f64))
}

/// The braille character with the dots of `bits`.
pub(crate) fn braille(bits: u8) -> char {
    char::from_u32(BLANK + u32::from(bits)).unwrap_or(' ')
}

#[cfg(test)]
mod tests {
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
}
