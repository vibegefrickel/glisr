//! The temperature curve in braille. One cell holds 2 × 4 dots, so a chart of `width` columns
//! and `height` rows has `2 * width` dot columns and `4 * height` dot rows.

#[cfg(test)]
mod tests;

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
    /// are even steps too. A range without a step stays as it is.
    pub(crate) fn rounded(self, height: usize) -> Self {
        self.rounded_by(height, &LABEL_STEPS).0
    }

    /// The range rounded out to the smallest step of `steps` (the smallest first) that gives each
    /// step one row at least on a curve `height` rows high, and that step. A wider range can need
    /// a larger step, so the step grows until it stays. A range without a step stays as it is,
    /// without a step. The weather curve and the elevation profile share it with their own steps.
    pub(crate) fn rounded_by(self, height: usize, steps: &[f64]) -> (Self, Option<f64>) {
        let mut range = self;
        let mut step = 0.0_f64;
        for _ in 0..steps.len() {
            let Some(next) = round_step(range, height, steps).map(|next| next.max(step)) else {
                break;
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
        (range, Some(step).filter(|&step| step > 0.0))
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

/// The step of `steps` that rounds the ends: the smallest one that gives each step one row at
/// least. When no step does, `None`.
fn round_step(range: Range, height: usize, steps: &[f64]) -> Option<f64> {
    let span = range.highest - range.lowest;
    let bottom = height.checked_sub(1)?;
    steps
        .iter()
        .copied()
        .find(|step| span > 0.0 && step * bottom as f64 / span >= 1.0)
}

/// The step of the labels: the step that rounds the ends, or twice that step, so an empty row
/// sits between two labels.
fn label_step(range: Range, height: usize) -> Option<f64> {
    let step = round_step(range, height, &LABEL_STEPS)?;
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
