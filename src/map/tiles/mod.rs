//! The tile math of the map, pure: the frame that shows the tracks at the place of the braille
//! map, the tiles of the picture and the pixel of a coordinate. The projection is Web Mercator,
//! as on the tile servers.
//!
//! The frame takes the zoom level below the fit of `chart::fit` and grows the tiles by the rest,
//! a factor from 1.0 to 2.0. The tiles get a little softer, and their labels grow.

#[cfg(test)]
mod tests;

use tuilibr::cells::round_to_u32;

use crate::{
    chart::fit::{Fit, MAX_LATITUDE},
    model::Coordinate,
};

/// The pixels across and down one tile.
pub(crate) const TILE_SIZE: u32 = 256;

/// The highest zoom level that the map uses. OSM Standard and basemap.de serve up to 19, and
/// CyclOSM up to 20.
pub(crate) const MAX_ZOOM: u8 = 19;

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
/// The place of `coordinate` in shares of the world, as `MapFrame::centre_share` gives it.
pub(crate) fn share_of(coordinate: Coordinate) -> (f64, f64) {
    let (x, y) = world_pixel(coordinate, 0);
    let size = world_size(0);
    (x / size, y / size)
}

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

    /// The frame of a picture of `width` × `height` pixels at `zoom` around `centre`, a point in
    /// shares of the world (`centre_share`). A zoom step keeps the growth `scale` of the fit.
    pub(crate) fn around(
        centre: (f64, f64),
        zoom: u8,
        scale: f64,
        (width, height): (u32, u32),
    ) -> Self {
        let size = world_size(zoom);
        Self {
            zoom,
            left: centre.0 * size - f64::from(width) / scale / 2.0,
            top: centre.1 * size - f64::from(height) / scale / 2.0,
            scale,
            width,
            height,
        }
    }

    /// The centre of the picture in shares of the world: x from the west edge, y from the north
    /// edge. A share keeps its place at each zoom.
    pub(crate) fn centre_share(&self) -> (f64, f64) {
        self.share_at((f64::from(self.width) / 2.0, f64::from(self.height) / 2.0))
    }

    /// The point under the pixel `(x, y)` of the picture, in shares of the world.
    pub(crate) fn share_at(&self, (x, y): (f64, f64)) -> (f64, f64) {
        let size = world_size(self.zoom);
        (
            (self.left + x / self.scale) / size,
            (self.top + y / self.scale) / size,
        )
    }

    /// The rectangle `[x, y, width, height]` in whole pixels of this picture that shows the
    /// rectangle `part` of the picture of `view`. The view can have another zoom. A rectangle
    /// that reaches past this picture moves inside it, and the rounding never ends past its
    /// edge. `None` when this picture is too small for the rectangle.
    pub(crate) fn crop(&self, view: &Self, part: [f64; 4]) -> Option<[u32; 4]> {
        let factor = world_size(self.zoom) / world_size(view.zoom) * self.scale / view.scale;
        let place = |start: f64, length: f64, view_start: f64, own_start: f64, own: u32| {
            let length = length * factor;
            let room = f64::from(own) - length;
            // Half a pixel of rounding is no reason to drop the picture.
            (room > -0.5).then(|| {
                let start = (view_start * view.scale + start) * factor - own_start * self.scale;
                let start = round_to_u32(start.clamp(0.0, room.max(0.0))).min(own - 1);
                (start, round_to_u32(length).clamp(1, own - start))
            })
        };
        let (x, width) = place(part[0], part[2], view.left, self.left, self.width)?;
        let (y, height) = place(part[1], part[3], view.top, self.top, self.height)?;
        Some([x, y, width, height])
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
    /// the picture. The point counts in the copy of the world nearest to the centre of the
    /// picture, so a track across the antimeridian stays in one piece.
    pub(crate) fn pixel(&self, coordinate: Coordinate) -> (f64, f64) {
        let (x, y) = world_pixel(coordinate, self.zoom);
        let size = world_size(self.zoom);
        let centre = self.left + f64::from(self.width) / self.scale / 2.0;
        let x = x - size * ((x - centre) / size).round();
        ((x - self.left) * self.scale, (y - self.top) * self.scale)
    }

    /// The point under the pixel `(x, y)` of the picture: the inverse of `pixel`. The braille
    /// map takes the corners of the zoomed box from it.
    pub(crate) fn coordinate_at(&self, pixel: (f64, f64)) -> Coordinate {
        let (x, y) = self.share_at(pixel);
        let north = std::f64::consts::PI * (1.0 - 2.0 * y);
        Coordinate {
            latitude: north.sinh().atan().to_degrees(),
            longitude: x * 360.0 - 180.0,
        }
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

/// The centre after a zoom of `steps` levels that keeps the point `pointer` at its place on
/// the screen. Both points are in shares of the world. A positive step zooms in.
pub(crate) fn zoom_at(centre: (f64, f64), pointer: (f64, f64), steps: i32) -> (f64, f64) {
    let factor = 0.5_f64.powi(steps);
    (
        pointer.0 + (centre.0 - pointer.0) * factor,
        pointer.1 + (centre.1 - pointer.1) * factor,
    )
}
