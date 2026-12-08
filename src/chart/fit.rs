//! The fit of the box of the tracks into a box of cells, in pixels, pure. The braille map and
//! the tile map share it, so both draw a track at the same place: the same bounds, the same
//! centre and the same scale. The projection is Web Mercator, as on the tile servers.
//!
//! A cell holds 2 × 4 braille dots. The fit keeps one cell free on each side of the box. The
//! track spans from the middle of the first dot to the middle of the last dot of the rest.

use crate::model::Coordinate;

/// The latitude limit of Web Mercator, where the world is square.
pub(crate) const MAX_LATITUDE: f64 = 85.051_128_779_806_59;

/// The cells kept free on each side of the box.
const PADDING: u16 = 1;

/// The pixels per Mercator unit for a single point: a tile pixel of zoom 16 per pixel, so the
/// tile map shows the streets around it.
const POINT_SCALE: f64 = 256.0 * 65_536.0 / std::f64::consts::TAU;

/// The upper limit of the scale of the fit: a tile pixel of zoom 17 covers 2 pixels, so the fit
/// of a very short track stops near zoom 18, and `=` zooms on to `map::tiles::MAX_ZOOM`. The
/// track stays centred.
const MAX_SCALE: f64 = 4.0 * POINT_SCALE;

/// The Web Mercator coordinates of a point in radians: x grows to the east, y to the north.
pub(crate) fn mercator(coordinate: Coordinate) -> (f64, f64) {
    let latitude = coordinate
        .latitude
        .clamp(-MAX_LATITUDE, MAX_LATITUDE)
        .to_radians();
    let y = (std::f64::consts::FRAC_PI_4 + latitude / 2.0).tan().ln();
    (coordinate.longitude.to_radians(), y)
}

/// One scale on both axes, the rest of the box shared on both sides.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Fit {
    /// The Mercator coordinates of the west and the north edge of the tracks.
    west: f64,
    north: f64,
    /// The Mercator x of the centre of the tracks.
    middle: f64,
    /// The pixels per Mercator unit.
    pub(crate) scale: f64,
    /// The pixel of the west and the north edge in the box.
    left: f64,
    top: f64,
    /// The pixels across and down one cell.
    pub(crate) cell: (f64, f64),
    /// The cells across and down the box.
    pub(crate) cells: (u16, u16),
}

impl Fit {
    /// The fit of the box from `south_west` to `north_east` into `cells` of `cell` pixels.
    /// `None` for a box of no cells or a cell of no pixels.
    pub(crate) fn new(
        south_west: Coordinate,
        north_east: Coordinate,
        cells: (u16, u16),
        cell: (u16, u16),
    ) -> Option<Self> {
        if cells.0 == 0 || cells.1 == 0 || cell.0 == 0 || cell.1 == 0 {
            return None;
        }
        let cell = (f64::from(cell.0), f64::from(cell.1));
        // A dot is half a cell wide and a quarter of a cell high.
        let dot = (cell.0 / 2.0, cell.1 / 4.0);
        let room = |count: u16, size: f64, dot: f64| {
            let padding = if count > 2 * PADDING { PADDING } else { 0 };
            let start = f64::from(padding) * size + dot / 2.0;
            let span = f64::from(count - 2 * padding) * size - dot;
            (start, span)
        };
        let (start_x, span_x) = room(cells.0, cell.0, dot.0);
        let (start_y, span_y) = room(cells.1, cell.1, dot.1);
        let (west, south) = mercator(south_west);
        let (east, north) = mercator(north_east);
        let (across, down) = (east - west, north - south);
        let ratio = |span: f64, extent: f64| (extent > 0.0).then(|| span / extent);
        let scale = match (ratio(span_x, across), ratio(span_y, down)) {
            (Some(x), Some(y)) => x.min(y),
            (Some(scale), None) | (None, Some(scale)) => scale,
            (None, None) => POINT_SCALE,
        }
        .min(MAX_SCALE);
        Some(Self {
            west,
            north,
            middle: west + across.max(0.0) / 2.0,
            scale,
            left: start_x + (span_x - across.max(0.0) * scale) / 2.0,
            top: start_y + (span_y - down.max(0.0) * scale) / 2.0,
            cell,
            cells,
        })
    }

    /// The pixel of `coordinate` in the box. A point outside the tracks can give a pixel
    /// outside the box. The point counts in the copy of the world nearest to the centre of the
    /// tracks, so a track across the antimeridian stays in one piece.
    pub(crate) fn pixel(&self, coordinate: Coordinate) -> (f64, f64) {
        let (x, y) = mercator(coordinate);
        let turn = std::f64::consts::TAU;
        let x = x - turn * ((x - self.middle) / turn).round();
        (
            self.left + (x - self.west) * self.scale,
            self.top + (self.north - y) * self.scale,
        )
    }

    /// The pixels across and down the box.
    pub(crate) fn size(&self) -> (f64, f64) {
        (
            f64::from(self.cells.0) * self.cell.0,
            f64::from(self.cells.1) * self.cell.1,
        )
    }
}

/// The cell of a pixel of a box with cells of `cell` pixels, for the tests of both maps.
#[cfg(test)]
pub(crate) fn cell_of((x, y): (f64, f64), cell: (u16, u16)) -> (i64, i64) {
    (
        tuilibr::cells::trunc_to_i64((x / f64::from(cell.0)).floor()),
        tuilibr::cells::trunc_to_i64((y / f64::from(cell.1)).floor()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(latitude: f64, longitude: f64) -> Coordinate {
        Coordinate {
            latitude,
            longitude,
        }
    }

    #[test]
    fn a_box_of_no_cells_has_no_fit() {
        assert_eq!(
            Fit::new(at(50.0, 10.0), at(51.0, 11.0), (0, 5), (8, 16)),
            None
        );
        assert_eq!(
            Fit::new(at(50.0, 10.0), at(51.0, 11.0), (5, 5), (8, 0)),
            None
        );
    }

    #[test]
    fn the_tracks_keep_one_cell_free_on_each_side() {
        let cell = (8, 16);
        let fit = Fit::new(at(50.0, 10.0), at(50.5, 12.0), (40, 10), cell).unwrap();
        let (west, _) = fit.pixel(at(50.25, 10.0));
        let (east, _) = fit.pixel(at(50.25, 12.0));
        // The track is wide, so it spans from the first dot of cell 1 to the last of cell 38.
        assert!((west - 10.0).abs() < 1e-9, "{west}");
        assert!((east - 310.0).abs() < 1e-9, "{east}");
        let (_, north) = fit.pixel(at(50.5, 11.0));
        let (_, south) = fit.pixel(at(50.0, 11.0));
        assert_eq!(cell_of((west, north), cell).0, 1);
        assert!(north > 16.0 && south < 144.0, "{north} {south}");
        assert!(
            (north + south - 160.0).abs() < 1e-9,
            "the track sits in the middle"
        );
    }

    #[test]
    fn one_point_sits_in_the_middle_and_a_tiny_box_has_no_padding() {
        let point = at(50.0, 10.0);
        let fit = Fit::new(point, point, (10, 4), (8, 16)).unwrap();
        let (x, y) = fit.pixel(point);
        assert!(
            (x - 40.0).abs() < 1e-9 && (y - 32.0).abs() < 1e-9,
            "{x} {y}"
        );
        let tiny = Fit::new(point, at(50.0, 10.1), (2, 2), (8, 16)).unwrap();
        assert!((tiny.pixel(point).0 - 2.0).abs() < 1e-9);
        assert_eq!(tiny.size(), (16.0, 32.0));
    }

    #[test]
    fn a_point_beyond_the_antimeridian_stays_in_the_box() {
        let fit = Fit::new(at(-16.1, 179.9), at(-16.0, 180.1), (40, 10), (8, 16)).unwrap();
        let (east, _) = fit.pixel(at(-16.05, 179.95));
        let (west, _) = fit.pixel(at(-16.05, -179.95));
        let (width, _) = fit.size();
        assert!((0.0..width).contains(&east), "{east}");
        assert!((0.0..width).contains(&west), "{west}");
        assert!(west > east, "{west} {east}");
    }

    #[test]
    fn a_line_to_the_north_takes_the_height() {
        let fit = Fit::new(at(50.0, 10.0), at(51.0, 10.0), (20, 6), (8, 16)).unwrap();
        let (x, north) = fit.pixel(at(51.0, 10.0));
        let (_, south) = fit.pixel(at(50.0, 10.0));
        assert!((x - 80.0).abs() < 1e-9);
        assert!((north - 18.0).abs() < 1e-9 && (south - 78.0).abs() < 1e-9);
    }

    #[test]
    fn a_very_short_track_stops_at_the_largest_scale_and_stays_centred() {
        let cell = (8, 16);
        let south_west = at(50.0, 10.0);
        let north_east = at(50.000_001, 10.000_001);
        let fit = Fit::new(south_west, north_east, (40, 10), cell).unwrap();
        assert!((fit.scale - MAX_SCALE).abs() < 1e-6, "{}", fit.scale);
        let (west, north) = fit.pixel(at(50.000_001, 10.0));
        let (east, south) = fit.pixel(at(50.0, 10.000_001));
        let size = fit.size();
        assert!((f64::midpoint(west, east) - size.0 / 2.0).abs() < 1e-6);
        assert!((f64::midpoint(north, south) - size.1 / 2.0).abs() < 1e-6);
        assert!(east - west < 1.0);
    }

    #[test]
    fn a_track_of_normal_size_keeps_its_fitted_scale() {
        let fit = Fit::new(at(50.0, 10.0), at(50.5, 12.0), (40, 10), (8, 16)).unwrap();
        assert!(fit.scale < MAX_SCALE);
    }
}
