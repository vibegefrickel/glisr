//! The map of the tracks in braille dots, pure. The projection is Web Mercator, so a track has
//! the shape of a web map. A cell holds 2 × 4 dots, and in a cell of 1:2 a dot is about square,
//! so both axes take one scale.

use tuilibr::cells;

use super::braille::DOTS;
use crate::model::Coordinate;

/// The dots of one track: one bit mask per cell, the rows top first.
pub(crate) type Cells = Vec<Vec<u8>>;

/// The fit of a part of the earth into a box of dots, with one scale on both axes and the rest
/// of the box shared on both sides.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Viewport {
    /// The Mercator coordinates of the west and the north edge.
    west: f64,
    north: f64,
    /// The dots per Mercator unit.
    scale: f64,
    /// The free dots before the first dot of the track, across and down.
    left: f64,
    top: f64,
    width: usize,
    height: usize,
}

impl Viewport {
    /// The viewport that shows the box from `south_west` to `north_east` in `width` × `height`
    /// cells. `None` for a box of no cells.
    pub(crate) fn fit(
        south_west: Coordinate,
        north_east: Coordinate,
        width: usize,
        height: usize,
    ) -> Option<Self> {
        let (columns, rows) = (width * 2, height * 4);
        if columns == 0 || rows == 0 {
            return None;
        }
        let (west, south) = mercator(south_west);
        let (east, north) = mercator(north_east);
        let (across, down) = (east - west, north - south);
        let room = |dots: usize, span: f64| (span > 0.0).then(|| (dots - 1) as f64 / span);
        let scale = match (room(columns, across), room(rows, down)) {
            (Some(x), Some(y)) => x.min(y),
            (Some(scale), None) | (None, Some(scale)) => scale,
            (None, None) => 1.0,
        };
        Some(Self {
            west,
            north,
            scale,
            left: ((columns - 1) as f64 - across * scale) / 2.0,
            top: ((rows - 1) as f64 - down * scale) / 2.0,
            width,
            height,
        })
    }

    /// The dot of `coordinate`: the dot column and the dot row. A point outside the box can
    /// give a dot outside the grid.
    fn dot(&self, coordinate: Coordinate) -> (i64, i64) {
        let (x, y) = mercator(coordinate);
        let column = self.left + (x - self.west) * self.scale;
        let row = self.top + (self.north - y) * self.scale;
        (
            cells::trunc_to_i64(column.round()),
            cells::trunc_to_i64(row.round()),
        )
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

    /// The dots from `from` to `to`, both ends included.
    fn join(&self, cells: &mut Cells, from: (i64, i64), to: (i64, i64)) {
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

/// The Web Mercator coordinates of a point: x grows to the east, y to the north.
fn mercator(coordinate: Coordinate) -> (f64, f64) {
    let latitude = coordinate.latitude.clamp(-85.0, 85.0).to_radians();
    let y = (std::f64::consts::FRAC_PI_4 + latitude / 2.0).tan().ln();
    (coordinate.longitude.to_radians(), y)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chart::braille::braille;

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
        assert_eq!(Viewport::fit(at(50.0, 10.0), at(51.0, 11.0), 0, 4), None);
        assert_eq!(Viewport::fit(at(50.0, 10.0), at(51.0, 11.0), 4, 0), None);
    }

    #[test]
    fn a_line_to_the_east_fills_the_middle_row_of_dots() {
        let line = vec![at(50.0, 10.0), at(50.0, 11.0)];
        let viewport = Viewport::fit(line[0], line[1], 4, 2).unwrap();
        // 8 dot columns and 8 dot rows. The line sits in the middle, on dot row 4.
        assert_eq!(text(&viewport.cells(&[line])), ["⠀⠀⠀⠀", "⠉⠉⠉⠉"]);
    }

    #[test]
    fn a_line_to_the_north_runs_down_the_middle() {
        let line = vec![at(50.0, 10.0), at(50.1, 10.0)];
        let viewport = Viewport::fit(line[0], line[1], 2, 1).unwrap();
        assert_eq!(text(&viewport.cells(&[line])), ["⠀⡇"]);
    }

    #[test]
    fn a_diagonal_has_no_gaps() {
        let line = vec![at(50.0, 10.0), at(50.1, 10.157)];
        let viewport = Viewport::fit(line[0], line[1], 2, 2).unwrap();
        // The line is about square, so it takes 4 × 4 dots in the middle of the 4 × 8 dots. It
        // runs from the dot (0, 5) up to the dot (3, 2) with one dot in each column.
        assert_eq!(text(&viewport.cells(&[line])), ["⠀⡠", "⠊⠀"]);
    }

    #[test]
    fn two_lines_do_not_join_and_a_single_point_shows() {
        let lines = vec![vec![at(50.0, 10.0)], vec![at(50.0, 11.0)]];
        let viewport = Viewport::fit(at(50.0, 10.0), at(50.0, 11.0), 4, 1).unwrap();
        let cells = viewport.cells(&lines);
        let dots: u32 = cells.iter().flatten().map(|bits| bits.count_ones()).sum();
        assert_eq!(dots, 2, "{:?}", text(&cells));
    }

    #[test]
    fn a_point_outside_the_box_stays_out() {
        let viewport = Viewport::fit(at(50.0, 10.0), at(50.0, 11.0), 4, 1).unwrap();
        let cells = viewport.cells(&[vec![at(50.0, 20.0)], vec![at(80.0, 10.5)]]);
        assert!(cells.iter().flatten().all(|&bits| bits == 0));
    }

    #[test]
    fn one_point_alone_sits_in_the_middle() {
        let viewport = Viewport::fit(at(50.0, 10.0), at(50.0, 10.0), 2, 1).unwrap();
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
}
