//! The pie of a list as Braille cells, pure and without ratatui. Each cell has 2 × 4 dots, and a
//! terminal cell is about twice as tall as wide, so a dot is about square and the pie is round.

use std::f64::consts::TAU;

/// The bits of the Braille dots of one cell, by row and then by column.
const DOTS: [[u8; 2]; 4] = [[0x01, 0x08], [0x02, 0x10], [0x04, 0x20], [0x40, 0x80]];
/// The empty Braille cell. A bit set on it gives the dot.
const BRAILLE: u32 = 0x2800;

/// One cell of the pie: its Braille character and the slice that owns its dots.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PieCell {
    pub(crate) symbol: char,
    pub(crate) slice: usize,
}

/// The pie of `values` in `columns` × `rows` cells, one row of cells per entry. The slices start
/// at the top and go clockwise. A cell shows the dots of the slice with the most dots in it
/// only, so a thin gap parts two slices. A cell outside the circle, or a pie of only zeros, has
/// `None`.
pub(crate) fn pie(values: &[u32], columns: u16, rows: u16) -> Vec<Vec<Option<PieCell>>> {
    let total: u64 = values.iter().copied().map(u64::from).sum();
    (0..rows)
        .map(|row| {
            (0..columns)
                .map(|column| {
                    (total > 0)
                        .then(|| cell(values, total, (column, row), (columns, rows)))
                        .flatten()
                })
                .collect()
        })
        .collect()
}

/// The cell at `(column, row)` of a pie of `size` cells.
fn cell(
    values: &[u32],
    total: u64,
    (column, row): (u16, u16),
    size: (u16, u16),
) -> Option<PieCell> {
    let mut counts = vec![0_u8; values.len()];
    let mut bits = vec![0_u8; values.len()];
    for (dot_row, row_bits) in DOTS.iter().enumerate() {
        for (dot_column, bit) in row_bits.iter().enumerate() {
            let x = f64::from(column) * 2.0 + f64::from(u8::try_from(dot_column).ok()?) + 0.5;
            let y = f64::from(row) * 4.0 + f64::from(u8::try_from(dot_row).ok()?) + 0.5;
            if let Some(slice) = slice_at(values, total, x, y, size) {
                counts[slice] += 1;
                bits[slice] |= bit;
            }
        }
    }
    let (slice, _) = counts
        .iter()
        .enumerate()
        .filter(|(_, count)| **count > 0)
        .max_by(|(left_index, left), (right_index, right)| {
            left.cmp(right).then(right_index.cmp(left_index))
        })?;
    let symbol = char::from_u32(BRAILLE + u32::from(bits[slice]))?;
    Some(PieCell { symbol, slice })
}

/// The slice under the dot at `(x, y)` in dots, or `None` outside the circle. The circle is as
/// large as the box of `size` cells allows, in its middle.
fn slice_at(
    values: &[u32],
    total: u64,
    x: f64,
    y: f64,
    (columns, rows): (u16, u16),
) -> Option<usize> {
    let (width, height) = (f64::from(columns) * 2.0, f64::from(rows) * 4.0);
    let radius = width.min(height) / 2.0;
    let (dx, dy) = (x - width / 2.0, y - height / 2.0);
    if dx.mul_add(dx, dy * dy) > radius * radius {
        return None;
    }
    // The angle from the top, clockwise, as a part of the full turn.
    let turn = dx.atan2(-dy).rem_euclid(TAU) / TAU;
    let point = turn * total as f64;
    let mut sum = 0_u64;
    values.iter().position(|&value| {
        sum += u64::from(value);
        point < sum as f64
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The slice of each cell, `.` for an empty cell, row by row.
    fn slices(grid: &[Vec<Option<PieCell>>]) -> Vec<String> {
        grid.iter()
            .map(|row| {
                row.iter()
                    .map(|cell| {
                        cell.map_or('.', |cell| {
                            char::from(b'0' + u8::try_from(cell.slice).unwrap())
                        })
                    })
                    .collect()
            })
            .collect()
    }

    #[test]
    fn one_value_fills_the_whole_circle_and_leaves_the_corners_empty() {
        let grid = pie(&[5], 16, 8);
        assert_eq!(grid.len(), 8);
        assert!(grid.iter().all(|row| row.len() == 16));
        let rows = slices(&grid);
        for corner in [&rows[0], &rows[7]] {
            assert!(corner.starts_with('.') && corner.ends_with('.'), "{rows:?}");
        }
        assert!(
            rows[3].chars().skip(1).take(14).all(|slice| slice == '0'),
            "{rows:?}"
        );
        assert_eq!(
            grid[3][7].unwrap().symbol,
            '⣿',
            "a cell inside the circle has all dots"
        );
    }

    #[test]
    fn two_equal_values_split_the_pie_into_the_right_and_the_left_half() {
        let rows = slices(&pie(&[1, 1], 8, 4));
        let part =
            |row: &str, start, count| row.chars().skip(start).take(count).collect::<String>();
        for row in &rows[1..3] {
            assert_eq!(part(row, 1, 3), "111", "{rows:?}");
            assert_eq!(part(row, 4, 3), "000", "{rows:?}");
        }
    }

    #[test]
    fn a_quarter_takes_the_top_right() {
        let rows = slices(&pie(&[1, 3], 8, 4));
        assert_eq!(rows[0].chars().nth(5), Some('0'), "{rows:?}");
        assert_eq!(rows[0].chars().nth(2), Some('1'), "{rows:?}");
        assert_eq!(rows[3].chars().nth(5), Some('1'), "{rows:?}");
    }

    #[test]
    fn a_zero_value_takes_no_cell_and_only_zeros_give_an_empty_pie() {
        let rows = slices(&pie(&[0, 4, 0], 8, 4));
        assert!(
            rows.iter()
                .all(|row| !row.contains('0') && !row.contains('2')),
            "{rows:?}"
        );
        assert!(pie(&[0, 0], 8, 4).iter().flatten().all(Option::is_none));
        assert!(pie(&[], 8, 4).iter().flatten().all(Option::is_none));
        assert!(pie(&[3], 0, 0).is_empty());
    }

    #[test]
    fn a_border_cell_shows_only_the_dots_of_its_largest_slice() {
        let grid = pie(&[1, 1], 8, 4);
        let border = grid[1][4].unwrap();
        assert_eq!(border.slice, 0);
        assert_eq!(
            border.symbol, '⣿',
            "the cell right of the middle is all slice 0"
        );
        let mixed = grid
            .iter()
            .flatten()
            .flatten()
            .any(|cell| cell.symbol != '⣿');
        assert!(mixed, "the edge of the circle has cells with some dots");
    }
}
