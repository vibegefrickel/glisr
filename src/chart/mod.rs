//! The charts as text, pure code without ratatui, so the tests compare plain text. The weight
//! bars of a packing list are one bar per category. The weather bands have the braille curve,
//! the rain bars, the hour axis and their colors, as xterm indexes. The Routes tab has the map
//! of the tracks in braille dots, the fit that it shares with the tile map, and the elevation
//! profile.
//!
//! All charts of the weather bands share one mapping of time to columns: `steps` hours share
//! `width` columns, and the hour `step` starts at the column `step * width / steps`. A column
//! shows the hours that start on it. The curve, the bars, the axis and the mark of the current
//! hour thus line up.

use std::ops::Range;

pub(crate) mod axis;
mod bars;
pub(crate) mod braille;
pub(crate) mod colors;
pub(crate) mod fit;
pub(crate) mod profile;
pub(crate) mod rain;
pub(crate) mod track;

pub(crate) use bars::bars;

/// The first column of the hour `step` when `steps` hours share `width` columns.
pub(crate) const fn column_of(step: usize, steps: usize, width: usize) -> usize {
    if steps == 0 {
        return 0;
    }
    step * width / steps
}

/// The rows of the half steps between two neighbour labels, for the short ticks of the scale.
/// `row_of` gives the row of a value. A half step without a free row between its labels gets no
/// tick.
pub(crate) fn half_steps(labels: &[(usize, f64)], row_of: impl Fn(f64) -> usize) -> Vec<usize> {
    let mut sorted = labels.to_vec();
    sorted.sort_by_key(|&(row, _)| row);
    sorted
        .windows(2)
        .filter_map(|pair| {
            let row = row_of(f64::midpoint(pair[0].1, pair[1].1));
            (pair[0].0 < row && row < pair[1].0).then_some(row)
        })
        .collect()
}

/// The hours that the column `column` shows: each hour whose first column is `column`. If no hour
/// starts there, the column shows the hour that started before it.
const fn steps_at(column: usize, steps: usize, width: usize) -> Range<usize> {
    if steps == 0 || width == 0 {
        return 0..0;
    }
    let first = (column * steps).div_ceil(width);
    let end = ((column + 1) * steps).div_ceil(width);
    if first < end {
        return first..end;
    }
    let before = ((column + 1) * steps - 1) / width;
    before..before + 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hours_share_the_columns() {
        assert_eq!(column_of(0, 24, 48), 0);
        assert_eq!(column_of(1, 24, 48), 2);
        assert_eq!(column_of(23, 24, 48), 46);
        assert_eq!(column_of(12, 24, 10), 5);
        assert_eq!(column_of(3, 0, 10), 0);
        assert_eq!(steps_at(47, 24, 48), 23..24);
        assert_eq!(steps_at(5, 24, 10), 12..15);
        assert_eq!(steps_at(4, 24, 108), 1..2);
        assert_eq!(steps_at(4, 24, 20), 5..6);
        assert_eq!(steps_at(3, 24, 20), 4..5);
        assert_eq!(steps_at(5, 24, 0), 0..0);
        assert_eq!(steps_at(5, 0, 10), 0..0);
    }

    #[test]
    fn a_half_step_sits_between_two_labels_with_room() {
        let row_of = |value: f64| tuilibr::cells::trunc_to_usize(10.0 - value);
        assert_eq!(half_steps(&[(0, 10.0), (4, 6.0), (8, 2.0)], row_of), [2, 6]);
        assert_eq!(
            half_steps(&[(8, 2.0), (0, 10.0), (9, 1.0)], row_of),
            [4],
            "neighbour rows leave no room"
        );
        assert!(half_steps(&[(0, 10.0)], row_of).is_empty());
    }

    #[test]
    fn each_column_shows_the_hours_that_start_on_it() {
        for steps in 23..=25 {
            for width in 1..200 {
                for column in 0..width {
                    let hours = steps_at(column, steps, width);
                    assert!(!hours.is_empty(), "{column} of {width} for {steps}");
                    assert!(hours.end <= steps, "{column} of {width} for {steps}");
                    let start = column_of(hours.start, steps, width);
                    let next = column_of(hours.end, steps, width);
                    assert!(start <= column && column < next.max(start + 1));
                }
                for step in 0..steps {
                    let column = column_of(step, steps, width);
                    assert!(steps_at(column, steps, width).contains(&step));
                }
            }
        }
    }
}
