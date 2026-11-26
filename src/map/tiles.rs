//! The tile math of the map, pure: the zoom that fits a box, the tiles of the picture and the
//! pixel of a coordinate. The projection is Web Mercator, as on the tile servers.

use crate::model::Coordinate;

/// The pixels across and down one tile.
pub(crate) const TILE_SIZE: u32 = 256;

/// The highest zoom level that the map uses. Both layers serve it.
pub(crate) const MAX_ZOOM: u8 = 17;

/// The latitude limit of Web Mercator, where the world is square.
const MAX_LATITUDE: f64 = 85.051_128_779_806_59;

/// One tile of a layer: the zoom level, the column and the row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct TileId {
    pub(crate) zoom: u8,
    pub(crate) x: u32,
    pub(crate) y: u32,
}

/// A tile and the pixel of its top left corner in the picture. A corner can be outside the
/// picture, because the picture shows only a part of its edge tiles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Placed {
    pub(crate) tile: TileId,
    pub(crate) left: i64,
    pub(crate) top: i64,
}

/// The part of the world that the picture shows: a zoom level and a box of pixels at that zoom.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct MapFrame {
    pub(crate) zoom: u8,
    /// The world pixel of the top left corner of the picture at `zoom`.
    pub(crate) left: i64,
    pub(crate) top: i64,
    /// The size of the picture in pixels.
    pub(crate) width: u32,
    pub(crate) height: u32,
}

/// The tiles across the world at `zoom`.
const fn tiles_across(zoom: u8) -> u32 {
    1 << zoom
}

/// The world pixel of `coordinate` at `zoom`: x grows to the east, y to the south.
fn world_pixel(coordinate: Coordinate, zoom: u8) -> (f64, f64) {
    let size = f64::from(TILE_SIZE) * f64::from(tiles_across(zoom));
    let x = (coordinate.longitude + 180.0) / 360.0 * size;
    let latitude = coordinate
        .latitude
        .clamp(-MAX_LATITUDE, MAX_LATITUDE)
        .to_radians();
    let y = (1.0 - latitude.tan().asinh() / std::f64::consts::PI) / 2.0 * size;
    (x, y)
}

impl MapFrame {
    /// The frame of `width` × `height` pixels around the box from `south_west` to `north_east`,
    /// at the highest zoom that keeps the box `margin` pixels inside each edge. The box sits in
    /// the middle. `None` for a picture of no pixels.
    pub(crate) fn fit(
        south_west: Coordinate,
        north_east: Coordinate,
        (width, height): (u32, u32),
        margin: u32,
    ) -> Option<Self> {
        if width == 0 || height == 0 {
            return None;
        }
        let room = |size: u32| f64::from(size.saturating_sub(margin * 2).max(1));
        let (west, south) = world_pixel(south_west, 0);
        let (east, north) = world_pixel(north_east, 0);
        let (across, down) = ((east - west).abs(), (south - north).abs());
        let zoom = (0..=MAX_ZOOM)
            .rev()
            .find(|&zoom| {
                let scale = f64::from(tiles_across(zoom));
                across * scale <= room(width) && down * scale <= room(height)
            })
            .unwrap_or(0);
        let scale = f64::from(tiles_across(zoom));
        let middle = |low: f64, high: f64, size: u32| {
            tuilibr::cells::trunc_to_i64(
                (f64::midpoint(low, high) * scale - f64::from(size) / 2.0).round(),
            )
        };
        Some(Self {
            zoom,
            left: middle(west, east, width),
            top: middle(north, south, height),
            width,
            height,
        })
    }

    /// The tiles that cover the picture, row by row. A column wraps around the world, and a row
    /// beyond a pole has no tile.
    pub(crate) fn tiles(&self) -> Vec<Placed> {
        let size = i64::from(TILE_SIZE);
        let across = i64::from(tiles_across(self.zoom));
        let span = |start: i64, length: u32| {
            start.div_euclid(size)..=(start + i64::from(length) - 1).div_euclid(size)
        };
        let mut tiles = Vec::new();
        for row in span(self.top, self.height) {
            let Ok(y) = u32::try_from(row) else {
                continue;
            };
            if i64::from(y) >= across {
                continue;
            }
            for column in span(self.left, self.width) {
                let Ok(x) = u32::try_from(column.rem_euclid(across)) else {
                    continue;
                };
                tiles.push(Placed {
                    tile: TileId {
                        zoom: self.zoom,
                        x,
                        y,
                    },
                    left: column * size - self.left,
                    top: row * size - self.top,
                });
            }
        }
        tiles
    }

    /// The pixel of `coordinate` in the picture. A point outside the frame gives a pixel outside
    /// the picture.
    pub(crate) fn pixel(&self, coordinate: Coordinate) -> (f64, f64) {
        let (x, y) = world_pixel(coordinate, self.zoom);
        (x - self.left as f64, y - self.top as f64)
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

    #[test]
    fn the_fit_takes_the_highest_zoom_that_keeps_the_margin() {
        let (south_west, north_east) = (at(50.60, 10.60), at(50.70, 10.80));
        let frame = MapFrame::fit(south_west, north_east, (800, 500), 20).unwrap();
        let (west, north) = frame.pixel(at(50.70, 10.60));
        let (east, south) = frame.pixel(at(50.60, 10.80));
        // The whole pixel of the corner can move the box by half a pixel.
        assert!(west >= 19.5 && east <= 780.5, "{west} {east}");
        assert!(north >= 19.5 && south <= 480.5, "{north} {south}");
        // The box sits in the middle.
        assert!((f64::midpoint(west, east) - 400.0).abs() <= 1.0);
        assert!((f64::midpoint(north, south) - 250.0).abs() <= 1.0);
        // One zoom more does not fit.
        let wider = 2.0 * (east - west);
        let taller = 2.0 * (south - north);
        assert!(wider > 760.0 || taller > 460.0, "{wider} {taller}");
    }

    #[test]
    fn a_point_takes_the_highest_zoom_and_a_huge_box_the_lowest() {
        let point = at(48.0, 9.0);
        let frame = MapFrame::fit(point, point, (300, 200), 10).unwrap();
        assert_eq!(frame.zoom, MAX_ZOOM);
        let frame = MapFrame::fit(at(-80.0, -170.0), at(80.0, 170.0), (100, 80), 10).unwrap();
        assert_eq!(frame.zoom, 0);
        assert_eq!(MapFrame::fit(point, point, (0, 10), 0), None);
    }

    #[test]
    fn the_tiles_cover_the_picture_without_a_gap() {
        let frame = MapFrame {
            zoom: 3,
            left: 300,
            top: 500,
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
            left: -100,
            top: -50,
            width: 200,
            height: 100,
        };
        let ids: Vec<(u32, u32)> = frame
            .tiles()
            .iter()
            .map(|placed| (placed.tile.x, placed.tile.y))
            .collect();
        assert_eq!(ids, vec![(1, 0), (0, 0)]);
        let below = MapFrame { top: 600, ..frame };
        assert!(below.tiles().is_empty());
    }
}
