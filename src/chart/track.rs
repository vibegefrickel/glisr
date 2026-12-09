//! The map of the tracks in braille dots, pure. The fit of `chart::fit` places the tracks, so
//! the braille map and the tile map draw a track at the same place. A dot is half a cell wide
//! and a quarter of a cell high.

use tuilibr::cells;

use super::{braille::DOTS, fit::Fit};
use crate::model::Coordinate;

/// The dots of one track: one bit mask per cell, the rows top first.
pub(crate) type Cells = Vec<Vec<u8>>;

/// The fit of a part of the earth into a box of cells, in dots.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Viewport {
    fit: Fit,
    width: usize,
    height: usize,
}

impl Viewport {
    /// The viewport that shows the box from `south_west` to `north_east` in `width` × `height`
    /// cells of `cell` pixels. `None` for a box of no cells.
    pub(crate) fn fit(
        south_west: Coordinate,
        north_east: Coordinate,
        (width, height): (u16, u16),
        cell: (u16, u16),
    ) -> Option<Self> {
        let fit = Fit::new(south_west, north_east, (width, height), cell)?;
        Some(Self {
            fit,
            width: usize::from(width),
            height: usize::from(height),
        })
    }

    /// The dot of `coordinate`: the dot column and the dot row. A point outside the box can
    /// give a dot outside the grid.
    fn dot(&self, coordinate: Coordinate) -> (i64, i64) {
        let (x, y) = self.fit.pixel(coordinate);
        let (cell_width, cell_height) = self.fit.cell;
        (
            cells::trunc_to_i64((x / (cell_width / 2.0) - 0.5).round()),
            cells::trunc_to_i64((y / (cell_height / 4.0) - 0.5).round()),
        )
    }

    /// The cell of `coordinate`: the POI marks of the braille map, and the tests that compare
    /// the braille map with the tiles.
    pub(crate) fn cell(&self, coordinate: Coordinate) -> (i64, i64) {
        let (column, row) = self.dot(coordinate);
        (column.div_euclid(2), row.div_euclid(4))
    }

    /// The dots of the lines in the cells of the viewport. Neighbour points join with a line of
    /// dots, so a track with few points has no gaps. Two lines do not join.
    pub(crate) fn cells(&self, lines: &[Vec<Coordinate>]) -> Cells {
        let mut cells = vec![vec![0_u8; self.width]; self.height];
        for line in lines {
            let dots: Vec<(i64, i64)> = line.iter().map(|&point| self.dot(point)).collect();
            if let Some(&only) = dots.first() {
                self.set(&mut cells, only);
            }
            for (&from, &to) in dots.iter().zip(dots.iter().skip(1)) {
                self.join(&mut cells, from, to);
            }
        }
        cells
    }

    /// The dots from `from` to `to`, both ends included. A step with both ends on one outer
    /// side of the grid sets no dot, so a long track zoomed to a small box costs no dot per
    /// metre outside.
    fn join(&self, cells: &mut Cells, from: (i64, i64), to: (i64, i64)) {
        let (columns, rows) = (self.dot_columns(), self.dot_rows());
        let outside = (from.0 < 0 && to.0 < 0)
            || (from.1 < 0 && to.1 < 0)
            || (from.0 >= columns && to.0 >= columns)
            || (from.1 >= rows && to.1 >= rows);
        if outside {
            return;
        }
        let steps = (to.0 - from.0).abs().max((to.1 - from.1).abs());
        for step in 0..=steps {
            let part = if steps == 0 {
                0.0
            } else {
                step as f64 / steps as f64
            };
            let along = |start: i64, end: i64| {
                cells::trunc_to_i64((start as f64 + (end - start) as f64 * part).round())
            };
            self.set(cells, (along(from.0, to.0), along(from.1, to.1)));
        }
    }

    /// The dots across and down the grid.
    fn dot_columns(&self) -> i64 {
        i64::try_from(self.width * 2).unwrap_or(i64::MAX)
    }

    fn dot_rows(&self) -> i64 {
        i64::try_from(self.height * 4).unwrap_or(i64::MAX)
    }

    /// Sets one dot. A dot outside the grid stays out.
    fn set(&self, cells: &mut Cells, (column, row): (i64, i64)) {
        let (Ok(column), Ok(row)) = (usize::try_from(column), usize::try_from(row)) else {
            return;
        };
        if column >= self.width * 2 || row >= self.height * 4 {
            return;
        }
        if let Some(cell) = cells
            .get_mut(row / 4)
            .and_then(|line| line.get_mut(column / 2))
        {
            *cell |= DOTS[row % 4][column % 2];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chart::braille::braille;

    /// A cell of 1:2, where a dot is square.
    const CELL: (u16, u16) = (8, 16);

    fn at(latitude: f64, longitude: f64) -> Coordinate {
        Coordinate {
            latitude,
            longitude,
        }
    }

    /// The cells as text, one string per row.
    fn text(cells: &Cells) -> Vec<String> {
        cells
            .iter()
            .map(|row| row.iter().map(|&bits| braille(bits)).collect())
            .collect()
    }

    #[test]
    fn a_box_of_no_cells_has_no_viewport() {
        assert_eq!(
            Viewport::fit(at(50.0, 10.0), at(51.0, 11.0), (0, 4), CELL),
            None
        );
        assert_eq!(
            Viewport::fit(at(50.0, 10.0), at(51.0, 11.0), (4, 0), CELL),
            None
        );
    }

    #[test]
    fn a_line_to_the_east_fills_the_middle_row_of_dots() {
        let line = vec![at(50.0, 10.0), at(50.0, 11.0)];
        let viewport = Viewport::fit(line[0], line[1], (4, 2), CELL).unwrap();
        // 8 dot columns and 8 dot rows. The line keeps one cell free on the left and on the
        // right, and it sits in the middle, on dot row 4.
        assert_eq!(text(&viewport.cells(&[line])), ["⠀⠀⠀⠀", "⠀⠉⠉⠀"]);
    }

    #[test]
    fn a_line_to_the_north_runs_down_the_middle() {
        let line = vec![at(50.0, 10.0), at(50.1, 10.0)];
        let viewport = Viewport::fit(line[0], line[1], (2, 1), CELL).unwrap();
        assert_eq!(text(&viewport.cells(&[line])), ["⠀⡇"]);
    }

    #[test]
    fn a_diagonal_has_no_gaps() {
        let line = vec![at(50.0, 10.0), at(50.1, 10.157)];
        let viewport = Viewport::fit(line[0], line[1], (2, 2), CELL).unwrap();
        // The line is about square, so it takes 4 × 4 dots in the middle of the 4 × 8 dots. It
        // runs from the dot (0, 5) up to the dot (3, 2) with one dot in each column.
        assert_eq!(text(&viewport.cells(&[line])), ["⠀⡠", "⠊⠀"]);
    }

    #[test]
    fn two_lines_do_not_join_and_a_single_point_shows() {
        let lines = vec![vec![at(50.0, 10.0)], vec![at(50.0, 11.0)]];
        let viewport = Viewport::fit(at(50.0, 10.0), at(50.0, 11.0), (4, 1), CELL).unwrap();
        let cells = viewport.cells(&lines);
        let dots: u32 = cells.iter().flatten().map(|bits| bits.count_ones()).sum();
        assert_eq!(dots, 2, "{:?}", text(&cells));
    }

    #[test]
    fn a_point_outside_the_box_stays_out() {
        let viewport = Viewport::fit(at(50.0, 10.0), at(50.0, 11.0), (4, 1), CELL).unwrap();
        let cells = viewport.cells(&[vec![at(50.0, 20.0)], vec![at(80.0, 10.5)]]);
        assert!(cells.iter().flatten().all(|&bits| bits == 0));
    }

    /// A step far outside on one side sets no dot, and a step that crosses the grid still draws
    /// its dots inside.
    #[test]
    fn a_step_outside_draws_nothing_and_a_step_across_draws_its_part() {
        let viewport = Viewport::fit(at(50.0, 10.0), at(50.0, 11.0), (4, 2), CELL).unwrap();
        let far = vec![at(50.0, 20.0), at(50.0, 30.0)];
        assert!(
            viewport
                .cells(&[far])
                .iter()
                .flatten()
                .all(|&bits| bits == 0)
        );
        let across = vec![at(50.0, 0.0), at(50.0, 20.0)];
        assert_eq!(text(&viewport.cells(&[across])), ["⠀⠀⠀⠀", "⠉⠉⠉⠉"]);
    }

    #[test]
    fn one_point_alone_sits_in_the_middle() {
        let viewport = Viewport::fit(at(50.0, 10.0), at(50.0, 10.0), (2, 1), CELL).unwrap();
        let cells = viewport.cells(&[vec![at(50.0, 10.0)]]);
        assert_eq!(
            cells
                .iter()
                .flatten()
                .map(|bits| bits.count_ones())
                .sum::<u32>(),
            1
        );
    }

    #[test]
    fn an_empty_line_and_a_dot_outside_the_box_leave_the_cells_empty() {
        let viewport = Viewport::fit(at(50.0, 10.0), at(51.0, 11.0), (4, 2), CELL).unwrap();
        let empty = ["⠀⠀⠀⠀", "⠀⠀⠀⠀"];
        assert_eq!(text(&viewport.cells(&[Vec::new()])), empty);
        assert_eq!(text(&viewport.cells(&[vec![at(60.0, 30.0)]])), empty);
    }
}
