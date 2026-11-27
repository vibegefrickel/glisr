//! The elevation profile of a track, pure: the elevation at equal steps of the distance, the
//! scale with round labels, and the chart as text with its two axes.

#[cfg(test)]
mod tests;

use tuilibr::cells;

use super::{
    axis::distance_rows,
    braille::{self, Range},
};

/// The steps of the elevation labels in metres, the smallest first. The steps above 100 m
/// keep the labels round on a high range in few rows.
const ELEVATION_STEPS: [f64; 9] = [
    10.0, 20.0, 50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0,
];

/// The columns between a label and the curve: a space and the tick.
const TICK_COLUMNS: usize = 2;

/// The profile as text, without colours. Each row has its part of the elevation axis and its
/// part of the curve, so the draw gives each part its own style.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Chart {
    /// The label and the tick of each row, top first: `1300 m ┤`. A row without a label has
    /// the axis line only.
    pub(crate) axis: Vec<String>,
    /// The braille curve of each row, top first.
    pub(crate) curve: Vec<String>,
    /// The base line under the curve with a tick at each distance label.
    pub(crate) base: String,
    /// The distances in km under the ticks.
    pub(crate) distances: String,
}

/// The elevation at `count` equal steps from the first to the last distance of `series`, with
/// linear steps between the points. `series` holds the distance along the track and the
/// elevation of each point, the distance rising. `None` without two points or without a
/// distance.
pub(crate) fn sample(series: &[(f64, f64)], count: usize) -> Option<Vec<f64>> {
    let (&(first, _), &(last, _)) = (series.first()?, series.last()?);
    let length = last - first;
    if series.len() < 2 || length <= 0.0 || count == 0 {
        return None;
    }
    let mut next = 0;
    let values = (0..count)
        .map(|step| {
            let at = if count == 1 {
                first
            } else {
                first + length * step as f64 / (count - 1) as f64
            };
            while next + 1 < series.len() && series[next + 1].0 < at {
                next += 1;
            }
            let (before, after) = (series[next], series[(next + 1).min(series.len() - 1)]);
            let span = after.0 - before.0;
            if span <= 0.0 {
                before.1
            } else {
                before.1 + (after.1 - before.1) * ((at - before.0) / span).clamp(0.0, 1.0)
            }
        })
        .collect();
    Some(values)
}

/// The lowest and the highest elevation of `values`, for the scale of the curve.
pub(crate) fn range(values: &[f64]) -> Option<Range> {
    let lowest = values.iter().copied().reduce(f64::min)?;
    let highest = values.iter().copied().reduce(f64::max)?;
    Some(Range { lowest, highest })
}

/// The range of the elevations, rounded out to an even number of label steps, so the labels at
/// the top, the middle and the bottom are round numbers. The step comes from
/// `Range::rounded_by` with `ELEVATION_STEPS`, as for the weather curve. A flat range has no
/// step there: it takes the smallest step and grows one step to each side, so the curve runs
/// through the middle. An odd number of steps grows by one step at the end nearer to the data,
/// so the curve stays near the middle.
pub(crate) fn scale(range: Range, rows: usize) -> Range {
    let (rounded, step) = range.rounded_by(rows, &ELEVATION_STEPS);
    let step = step.unwrap_or(ELEVATION_STEPS[0]);
    let mut lowest = (rounded.lowest / step).floor() * step;
    let mut highest = (rounded.highest / step).ceil() * step;
    if highest - lowest < step {
        lowest -= step;
        highest += step;
    }
    if cells::trunc_to_i64(((highest - lowest) / step).round()) % 2 == 1 {
        if highest - range.highest <= range.lowest - lowest {
            highest += step;
        } else {
            lowest -= step;
        }
    }
    Range { lowest, highest }
}

/// The labels of the elevation axis on `rows` rows: the highest elevation on the top row, the
/// lowest on the bottom row and the middle on its row, if that row is free.
fn labels(range: Range, rows: usize) -> Vec<(usize, String)> {
    let bottom = rows.saturating_sub(1);
    let middle = f64::midpoint(range.lowest, range.highest);
    let middle_row = braille::row_of(middle, range, rows);
    let mut labels = vec![(0, range.highest), (bottom, range.lowest)];
    if middle_row != 0 && middle_row != bottom {
        labels.push((middle_row, middle));
    }
    labels
        .into_iter()
        .map(|(row, metres)| (row, format!("{} m", cells::trunc_to_i64(metres.round()))))
        .collect()
}

/// The profile of `series` in `width` columns with a curve of `rows` rows: the elevation axis
/// at the left, the curve in the rest of the width and the distance axis under it. `None`
/// without two points with elevations over a distance, or without room for the curve.
pub(crate) fn chart(series: &[(f64, f64)], width: usize, rows: usize) -> Option<Chart> {
    let elevations: Vec<f64> = series.iter().map(|&(_, elevation)| elevation).collect();
    let range = scale(range(&elevations)?, rows);
    let labels = labels(range, rows);
    let label_width = labels
        .iter()
        .map(|(_, label)| label.chars().count())
        .max()?;
    let curve_width = width
        .checked_sub(label_width + TICK_COLUMNS)
        .filter(|&columns| columns > 0 && rows > 0)?;
    let values = sample(series, curve_width * 2)?;
    let axis = (0..rows)
        .map(|row| {
            labels.iter().find(|&&(at, _)| at == row).map_or_else(
                || format!("{:label_width$} │", ""),
                |(_, label)| format!("{label:>label_width$} ┤"),
            )
        })
        .collect();
    let (first, last) = (series.first()?.0, series.last()?.0);
    let (line, distances) = distance_rows(curve_width, (first, last));
    Some(Chart {
        axis,
        curve: braille::curve(&values, range, curve_width, rows),
        base: format!("{:label_width$} └{line}", ""),
        distances: format!(
            "{:indent$}{distances}",
            "",
            indent = label_width + TICK_COLUMNS
        ),
    })
}
