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
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Chart {
    /// The label and the tick of each row, top first: `1300 m ┤`. A row without a label has
    /// the axis line only.
    pub(crate) axis: Vec<String>,
    /// The braille curve of each series in the order of the call, each with its rows top first.
    /// A shorter series leaves its last columns blank.
    pub(crate) curves: Vec<Vec<String>>,
    /// The base line under the curve with a tick at each distance label.
    pub(crate) base: String,
    /// The distances in km under the ticks.
    pub(crate) distances: String,
    /// The first and the last distance of the axis, for the column of a distance.
    pub(crate) extent: (f64, f64),
}

impl Chart {
    /// The column of the curves at `distance`, for the marker of the profile. `None` outside the
    /// distance axis.
    pub(crate) fn column(&self, distance: f64) -> Option<usize> {
        let width = self.curves.first()?.first()?.chars().count();
        let (first, last) = self.extent;
        if width == 0 || last <= first || !(first..=last).contains(&distance) {
            return None;
        }
        let column = cells::trunc_to_usize((distance - first) / (last - first) * width as f64);
        Some(column.min(width - 1))
    }
}

/// The elevation of `series` at `distance`, linear between the two points around it. `None`
/// outside the series.
pub(crate) fn at(series: &[(f64, f64)], distance: f64) -> Option<f64> {
    let after = series.partition_point(|&(each, _)| each < distance);
    let &(next, high) = series.get(after)?;
    let Some(&(previous, low)) = after.checked_sub(1).and_then(|index| series.get(index)) else {
        // Before the first point, only its own distance has an elevation.
        return (distance >= next).then_some(high);
    };
    let span = next - previous;
    Some(low + (high - low) * ((distance - previous) / span).clamp(0.0, 1.0))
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

/// The first and the last distance of all `series`, for one distance axis. `None` when every
/// series is empty.
pub(crate) fn extent(series: &[&[(f64, f64)]]) -> Option<(f64, f64)> {
    let ends = series
        .iter()
        .filter_map(|points| Some((points.first()?.0, points.last()?.0)));
    let first = ends.clone().map(|(start, _)| start).reduce(f64::min)?;
    let last = ends.map(|(_, end)| end).reduce(f64::max)?;
    Some((first, last))
}

/// The points of `series` from the distance `from` to the distance `to`, both included. The
/// distance of `series` rises.
pub(crate) fn cut(series: &[(f64, f64)], (from, to): (f64, f64)) -> &[(f64, f64)] {
    let start = series.partition_point(|&(distance, _)| distance < from);
    let end = series.partition_point(|&(distance, _)| distance <= to);
    &series[start..end.max(start)]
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

/// The profile of each of `series` in `width` columns with curves of `rows` rows, on one
/// elevation axis at the left and one distance axis under the curves. `None` without two points
/// with elevations over a distance, or without room for the curves.
pub(crate) fn chart(series: &[&[(f64, f64)]], width: usize, rows: usize) -> Option<Chart> {
    let elevations: Vec<f64> = series
        .iter()
        .flat_map(|points| points.iter().map(|&(_, elevation)| elevation))
        .collect();
    let range = scale(range(&elevations)?, rows);
    let labels = labels(range, rows);
    let label_width = labels
        .iter()
        .map(|(_, label)| label.chars().count())
        .max()?;
    let curve_width = width
        .checked_sub(label_width + TICK_COLUMNS)
        .filter(|&columns| columns > 0 && rows > 0)?;
    let (first, last) = extent(series)?;
    let curves: Vec<Option<Vec<String>>> = series
        .iter()
        .map(|points| part_curve(points, (first, last), range, (curve_width, rows)))
        .collect();
    if curves.iter().all(Option::is_none) {
        return None;
    }
    let blank = vec![braille::braille(0).to_string().repeat(curve_width); rows];
    let axis = (0..rows)
        .map(|row| {
            labels.iter().find(|&&(at, _)| at == row).map_or_else(
                || format!("{:label_width$} │", ""),
                |(_, label)| format!("{label:>label_width$} ┤"),
            )
        })
        .collect();
    let (line, distances) = distance_rows(curve_width, (first, last));
    Some(Chart {
        axis,
        curves: curves
            .into_iter()
            .map(|curve| curve.unwrap_or_else(|| blank.clone()))
            .collect(),
        base: format!("{:label_width$} └{line}", ""),
        distances: format!(
            "{:indent$}{distances}",
            "",
            indent = label_width + TICK_COLUMNS
        ),
        extent: (first, last),
    })
}

/// The curve of `points` in its part of the `width` columns over the distances `span`, blank
/// before its first and after its last distance. `None` when `points` do not sample.
fn part_curve(
    points: &[(f64, f64)],
    (first, last): (f64, f64),
    range: Range,
    (width, rows): (usize, usize),
) -> Option<Vec<String>> {
    let length = last - first;
    let column = |distance: f64| {
        cells::trunc_to_usize(((distance - first) / length * width as f64).round()).min(width)
    };
    let start = column(points.first()?.0);
    let columns = column(points.last()?.0).saturating_sub(start).max(1);
    let start = start.min(width - columns);
    let values = sample(points, columns * 2)?;
    let blank = braille::braille(0);
    let curve = braille::curve(&values, range, columns, rows)
        .into_iter()
        .map(|row| {
            let mut line: String = std::iter::repeat_n(blank, start).collect();
            line.push_str(&row);
            line.extend(std::iter::repeat_n(blank, width - start - columns));
            line
        })
        .collect();
    Some(curve)
}
