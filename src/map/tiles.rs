//! The tile math of the map, pure: the frame that shows the tracks at the place of the braille
//! map, the tiles of the picture and the pixel of a coordinate. The projection is Web Mercator,
//! as on the tile servers.
//!
//! The frame takes the zoom level below the fit of `chart::fit` and grows the tiles by the rest,
//! a factor from 1.0 to 2.0. The tiles get a little softer, and their labels grow.

use crate::{
    chart::fit::{Fit, MAX_LATITUDE},
    model::Coordinate,
};

/// The pixels across and down one tile.
pub(crate) const TILE_SIZE: u32 = 256;

/// The highest zoom level that the map uses. Both layers serve it.
pub(crate) const MAX_ZOOM: u8 = 17;

/// One tile of a layer: the zoom level, the column and the row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct TileId {
    pub(crate) zoom: u8,
    pub(crate) x: u32,
    pub(crate) y: u32,
}

/// A tile and the pixel of its top left corner in the canvas. A corner can be outside the
/// canvas, because the canvas shows only a part of its edge tiles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Placed {
    pub(crate) tile: TileId,
    pub(crate) left: i64,
    pub(crate) top: i64,
}

/// The tiles side by side at their own size, before they grow to the picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Canvas {
    /// The world pixel of the top left corner at the zoom of the frame.
    pub(crate) left: i64,
    pub(crate) top: i64,
    pub(crate) width: u32,
    pub(crate) height: u32,
}

/// The part of the world that the picture shows: a zoom level, the world pixel of the top left
/// corner, and the growth of the tiles.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct MapFrame {
    pub(crate) zoom: u8,
    /// The world pixel of the top left corner of the picture at `zoom`.
    pub(crate) left: f64,
    pub(crate) top: f64,
    /// The pixels of the picture per world pixel at `zoom`: 1.0 to 2.0 in a fit.
    pub(crate) scale: f64,
    /// The size of the picture in pixels.
    pub(crate) width: u32,
    pub(crate) height: u32,
}

/// The tiles across the world at `zoom`.
const fn tiles_across(zoom: u8) -> u32 {
    1 << zoom
}

/// The world pixels across the world at `zoom`.
fn world_size(zoom: u8) -> f64 {
    f64::from(TILE_SIZE) * f64::from(tiles_across(zoom))
}

/// The world pixel of `coordinate` at `zoom`: x grows to the east, y to the south.
fn world_pixel(coordinate: Coordinate, zoom: u8) -> (f64, f64) {
    let size = world_size(zoom);
    let x = (coordinate.longitude + 180.0) / 360.0 * size;
    let latitude = coordinate
        .latitude
        .clamp(-MAX_LATITUDE, MAX_LATITUDE)
        .to_radians();
    let y = (1.0 - latitude.tan().asinh() / std::f64::consts::PI) / 2.0 * size;
    (x, y)
}

impl MapFrame {
    /// The frame of a picture of `width` × `height` pixels over the box of `fit`, so a
    /// coordinate lands in the cell where the braille map draws it. The picture can have fewer
    /// pixels than the box: the terminal grows it. `anchor` is a coordinate of the tracks: it
    /// keeps its place also when the zoom reaches its limits. `None` for a picture of no
    /// pixels.
    pub(crate) fn fit(fit: &Fit, anchor: Coordinate, (width, height): (u32, u32)) -> Option<Self> {
        if width == 0 || height == 0 {
            return None;
        }
        let density = fit.size().0 / f64::from(width);
        // The picture pixels per Mercator unit, and the world pixels per Mercator unit at zoom 0.
        let wanted = fit.scale / density;
        let unit = world_size(0) / std::f64::consts::TAU;
        let level = (wanted / unit).log2().floor();
        let zoom = if level <= 0.0 {
            0
        } else {
            u8::try_from(tuilibr::cells::trunc_to_i64(level.min(f64::from(MAX_ZOOM))))
                .unwrap_or(MAX_ZOOM)
        };
        let scale = wanted / (unit * f64::from(tiles_across(zoom)));
        let (world_x, world_y) = world_pixel(anchor, zoom);
        let (pixel_x, pixel_y) = fit.pixel(anchor);
        Some(Self {
            zoom,
            left: world_x - pixel_x / density / scale,
            top: world_y - pixel_y / density / scale,
            scale,
            width,
            height,
        })
    }

    /// The part of the world at the own size of the tiles that covers the picture.
    pub(crate) fn canvas(&self) -> Canvas {
        let left = self.left.floor();
        let top = self.top.floor();
        let span = |start: f64, origin: f64, size: u32| {
            let end = (start + f64::from(size) / self.scale).ceil();
            u32::try_from(tuilibr::cells::trunc_to_i64(end - origin).max(1)).unwrap_or(1)
        };
        Canvas {
            left: tuilibr::cells::trunc_to_i64(left),
            top: tuilibr::cells::trunc_to_i64(top),
            width: span(self.left, left, self.width),
            height: span(self.top, top, self.height),
        }
    }

    /// The tiles that cover the canvas, row by row, at their places in the canvas. A column
    /// wraps around the world, and a row beyond a pole has no tile.
    pub(crate) fn tiles(&self) -> Vec<Placed> {
        let canvas = self.canvas();
        let size = i64::from(TILE_SIZE);
        let across = i64::from(tiles_across(self.zoom));
        let span = |start: i64, length: u32| {
            start.div_euclid(size)..=(start + i64::from(length) - 1).div_euclid(size)
        };
        let mut tiles = Vec::new();
        for row in span(canvas.top, canvas.height) {
            let Ok(y) = u32::try_from(row) else {
                continue;
            };
            if i64::from(y) >= across {
                continue;
            }
            for column in span(canvas.left, canvas.width) {
                let Ok(x) = u32::try_from(column.rem_euclid(across)) else {
                    continue;
                };
                tiles.push(Placed {
                    tile: TileId {
                        zoom: self.zoom,
                        x,
                        y,
                    },
                    left: column * size - canvas.left,
                    top: row * size - canvas.top,
                });
            }
        }
        tiles
    }

    /// The pixel of `coordinate` in the picture. A point outside the frame gives a pixel outside
    /// the picture.
    pub(crate) fn pixel(&self, coordinate: Coordinate) -> (f64, f64) {
        let (x, y) = world_pixel(coordinate, self.zoom);
        ((x - self.left) * self.scale, (y - self.top) * self.scale)
    }

    /// The box of a tile in Web Mercator metres, `(west, south, east, north)`, for a WMS.
    pub(crate) fn tile_metres(tile: TileId) -> (f64, f64, f64, f64) {
        let half = std::f64::consts::PI * 6_378_137.0;
        let step = 2.0 * half / f64::from(tiles_across(tile.zoom));
        let west = -half + f64::from(tile.x) * step;
        let north = half - f64::from(tile.y) * step;
        (west, north - step, west + step, north)
    }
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

    fn close(actual: f64, expected: f64) {
        assert!((actual - expected).abs() < 1e-6, "{actual} != {expected}");
    }

    #[test]
    fn the_world_pixel_follows_the_tile_scheme() {
        let (x, y) = world_pixel(at(0.0, 0.0), 1);
        close(x, 256.0);
        close(y, 256.0);
        let (x, y) = world_pixel(at(MAX_LATITUDE, -180.0), 0);
        close(x, 0.0);
        close(y, 0.0);
        // A pole clamps to the edge of the square world.
        let (_, y) = world_pixel(at(-90.0, 180.0), 0);
        close(y, 256.0);
    }

    /// A box of `cells` cells of 8 × 16 pixels over the tracks.
    fn fit(south_west: Coordinate, north_east: Coordinate, cells: (u16, u16)) -> Fit {
        Fit::new(south_west, north_east, cells, (8, 16)).unwrap()
    }

    #[test]
    fn the_frame_takes_the_zoom_below_the_fit_and_grows_the_tiles() {
        let (south_west, north_east) = (at(50.60, 10.60), at(50.70, 10.80));
        let box_fit = fit(south_west, north_east, (100, 30));
        let middle = at(50.65, 10.70);
        let frame = MapFrame::fit(&box_fit, middle, (800, 480)).unwrap();
        assert!((1.0..2.0).contains(&frame.scale), "{}", frame.scale);
        for corner in [south_west, north_east, middle, at(50.62, 10.75)] {
            let (x, y) = frame.pixel(corner);
            let (expected_x, expected_y) = box_fit.pixel(corner);
            close(x, expected_x);
            close(y, expected_y);
        }
        // A dense screen: the picture has half the pixels, and the tiles take one zoom less.
        let dense = MapFrame::fit(&box_fit, middle, (400, 240)).unwrap();
        assert_eq!(dense.zoom + 1, frame.zoom);
        close(dense.pixel(north_east).0 * 2.0, box_fit.pixel(north_east).0);
    }

    #[test]
    fn the_tiles_and_the_braille_map_put_a_coordinate_into_the_same_cell() {
        use crate::chart::{fit::cell_of, track::Viewport};
        let boxes = [
            (at(50.60, 10.60), at(50.70, 10.80), (100, 30), (8, 16)),
            (at(47.40, 11.00), at(47.90, 11.20), (60, 40), (9, 20)),
            (at(51.00, 12.00), at(51.01, 12.30), (120, 24), (16, 32)),
            (at(-33.95, 18.40), at(-33.90, 18.45), (40, 20), (7, 15)),
        ];
        for (south_west, north_east, cells, cell) in boxes {
            let box_fit = Fit::new(south_west, north_east, cells, cell).unwrap();
            let viewport = Viewport::fit(south_west, north_east, cells, cell).unwrap();
            let size = crate::map::picture_size(cells, cell);
            let density = box_fit.size().0 / f64::from(size.0);
            let frame = MapFrame::fit(&box_fit, south_west, size).unwrap();
            for step in 0..=10 {
                // The parts keep off the borders of the cells, where a rounding can tip.
                let part = (f64::from(step) + 0.31) / 11.0;
                let coordinate = at(
                    south_west.latitude + (north_east.latitude - south_west.latitude) * part,
                    north_east.longitude - (north_east.longitude - south_west.longitude) * part,
                );
                let (x, y) = frame.pixel(coordinate);
                assert_eq!(
                    cell_of((x * density, y * density), cell),
                    viewport.cell(coordinate),
                    "{coordinate:?} in {cells:?} cells of {cell:?}"
                );
            }
        }
    }

    #[test]
    fn a_point_takes_a_high_zoom_and_a_huge_box_the_lowest() {
        let point = at(48.0, 9.0);
        let frame = MapFrame::fit(&fit(point, point, (30, 10)), point, (240, 160)).unwrap();
        assert!(frame.zoom >= 15, "{}", frame.zoom);
        close(frame.pixel(point).0, 120.0);
        let huge = fit(at(-80.0, -170.0), at(80.0, 170.0), (12, 5));
        let frame = MapFrame::fit(&huge, at(0.0, 0.0), (96, 80)).unwrap();
        assert_eq!(frame.zoom, 0);
        assert!(frame.scale < 1.0);
        assert_eq!(MapFrame::fit(&huge, point, (0, 10)), None);
    }

    #[test]
    fn a_short_track_stops_at_the_highest_zoom() {
        let (south_west, north_east) = (at(50.0, 10.0), at(50.00005, 10.00005));
        let frame = MapFrame::fit(
            &fit(south_west, north_east, (100, 40)),
            south_west,
            (800, 640),
        )
        .unwrap();
        assert_eq!(frame.zoom, MAX_ZOOM);
        assert!(frame.scale > 1.0, "{}", frame.scale);
        // The fit limits the scale, so a track of a few metres does not blur the tiles.
        assert!(frame.scale <= 2.0 + 1e-6, "{}", frame.scale);
    }

    #[test]
    fn the_canvas_covers_the_grown_picture() {
        let frame = MapFrame {
            zoom: 3,
            left: 300.5,
            top: 500.25,
            scale: 1.5,
            width: 300,
            height: 150,
        };
        assert_eq!(
            frame.canvas(),
            Canvas {
                left: 300,
                top: 500,
                width: 201,
                height: 101
            }
        );
    }

    #[test]
    fn a_tile_has_its_box_in_metres() {
        let (west, south, east, north) = MapFrame::tile_metres(TileId {
            zoom: 1,
            x: 1,
            y: 0,
        });
        close(west, 0.0);
        close(south, 0.0);
        close(east, 20_037_508.342_789_244);
        close(north, 20_037_508.342_789_244);
    }

    #[test]
    fn the_tiles_cover_the_picture_without_a_gap() {
        let frame = MapFrame {
            zoom: 3,
            left: 300.0,
            top: 500.0,
            scale: 1.0,
            width: 400,
            height: 100,
        };
        let tiles = frame.tiles();
        let ids: Vec<(u32, u32)> = tiles
            .iter()
            .map(|placed| (placed.tile.x, placed.tile.y))
            .collect();
        assert_eq!(ids, vec![(1, 1), (2, 1), (1, 2), (2, 2)]);
        assert_eq!((tiles[0].left, tiles[0].top), (-44, -244));
        assert_eq!((tiles[1].left, tiles[3].top), (212, 12));
    }

    #[test]
    fn a_column_wraps_around_the_world_and_a_row_beyond_a_pole_has_no_tile() {
        let frame = MapFrame {
            zoom: 1,
            left: -100.0,
            top: -50.0,
            scale: 1.0,
            width: 200,
            height: 100,
        };
        let ids: Vec<(u32, u32)> = frame
            .tiles()
            .iter()
            .map(|placed| (placed.tile.x, placed.tile.y))
            .collect();
        assert_eq!(ids, vec![(1, 0), (0, 0)]);
        let below = MapFrame {
            top: 600.0,
            ..frame
        };
        assert!(below.tiles().is_empty());
    }
}
