//! The elevations of one DEM tile and their bilinear read. Pure: `decode.rs` fills it.

use crate::model::Coordinate;

/// The pixels of one tile. A value is the point at its pixel position, and the corner `west`,
/// `north` is the centre of pixel (0, 0). Row 0 is the north row.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Grid {
    /// The west edge and the north edge of the tile in degrees.
    pub(crate) west: f64,
    pub(crate) north: f64,
    /// The degrees of one pixel along a row and along a column.
    pub(crate) step_longitude: f64,
    pub(crate) step_latitude: f64,
    pub(crate) width: usize,
    pub(crate) height: usize,
    /// The metres, row by row from the north-west pixel.
    pub(crate) values: Vec<f32>,
}

impl Grid {
    /// The elevation at `at` from the four pixels around it, or `None` outside the tile
    /// or when one of the four has no value. Next to the edge of the tile the read repeats the
    /// last pixel, so the edge pixels weigh as much as the inner ones.
    pub(crate) fn elevation(&self, at: Coordinate) -> Option<f64> {
        let column = (at.longitude - self.west) / self.step_longitude;
        let row = (self.north - at.latitude) / self.step_latitude;
        let inside = |value: f64, size: usize| (0.0..=size as f64).contains(&value);
        if self.width < 2
            || self.height < 2
            || self.values.len() != self.width * self.height
            || !inside(column, self.width)
            || !inside(row, self.height)
        {
            return None;
        }
        let (left, across) = split(column, self.width);
        let (top, down) = split(row, self.height);
        let pixel = |row: usize, column: usize| {
            let value = f64::from(self.values[row * self.width + column]);
            value.is_finite().then_some(value)
        };
        let upper = lerp(pixel(top, left)?, pixel(top, left + 1)?, across);
        let lower = lerp(pixel(top + 1, left)?, pixel(top + 1, left + 1)?, across);
        Some(lerp(upper, lower, down))
    }
}

/// The lower index and the share towards the next index of a position between pixels. The
/// index stays so that `index + 1` is a valid pixel, and a position beyond the outer pixels
/// takes the share 0 or 1.
fn split(position: f64, size: usize) -> (usize, f64) {
    let last = size.saturating_sub(2);
    let clamped = position.clamp(0.0, (last + 1) as f64);
    let index = tuilibr::cells::trunc_to_usize(clamped).min(last);
    (index, clamped - index as f64)
}

/// The value at `share` of the way from `from` to `to`.
fn lerp(from: f64, to: f64, share: f64) -> f64 {
    share.mul_add(to - from, from)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 3 × 3 pixels of 1° from 10° E and 53° N: the value of a pixel is `10 * row + column`.
    fn ramp() -> Grid {
        Grid {
            west: 10.0,
            north: 53.0,
            step_longitude: 1.0,
            step_latitude: 1.0,
            width: 3,
            height: 3,
            values: (0..9)
                .map(|index| (10 * (index / 3) + index % 3) as f32)
                .collect(),
        }
    }

    fn at(latitude: f64, longitude: f64) -> Coordinate {
        Coordinate {
            latitude,
            longitude,
        }
    }

    #[test]
    fn a_pixel_position_gives_its_value() {
        assert_eq!(ramp().elevation(at(52.0, 11.0)), Some(11.0));
        assert_eq!(ramp().elevation(at(53.0, 10.0)), Some(0.0));
        assert_eq!(ramp().elevation(at(51.0, 12.0)), Some(22.0));
    }

    #[test]
    fn a_point_between_four_pixels_gives_their_bilinear_mix() {
        let value = ramp().elevation(at(52.5, 10.5)).unwrap();
        assert!((value - 5.5).abs() < 1e-9, "{value}");
        let value = ramp().elevation(at(52.25, 10.75)).unwrap();
        assert!((value - 8.25).abs() < 1e-9, "{value}");
    }

    #[test]
    fn the_edge_pixels_repeat_beyond_their_pixel() {
        assert_eq!(ramp().elevation(at(53.0, 10.0)), Some(0.0));
        assert_eq!(ramp().elevation(at(50.0, 13.0)), Some(22.0));
        assert_eq!(ramp().elevation(at(50.0, 10.0)), Some(20.0));
    }

    #[test]
    fn a_point_outside_the_tile_gives_none() {
        assert_eq!(ramp().elevation(at(53.1, 11.0)), None);
        assert_eq!(ramp().elevation(at(51.0, 9.9)), None);
        assert_eq!(ramp().elevation(at(49.9, 11.0)), None);
        assert_eq!(ramp().elevation(at(51.0, 13.1)), None);
    }

    #[test]
    fn a_missing_value_or_a_broken_grid_gives_none() {
        let mut grid = ramp();
        grid.values[8] = f32::NAN;
        assert_eq!(grid.elevation(at(50.5, 12.5)), None);
        assert!(grid.elevation(at(52.5, 10.5)).is_some());
        grid.values.pop();
        assert_eq!(grid.elevation(at(52.5, 10.5)), None);
    }

    #[test]
    fn a_tile_of_one_pixel_gives_none() {
        let grid = Grid {
            width: 1,
            height: 1,
            values: vec![7.0],
            ..ramp()
        };
        assert_eq!(grid.elevation(at(52.5, 10.5)), None);
    }
}
