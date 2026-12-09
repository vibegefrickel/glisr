//! The world pixels, the zoom of the frame, the canvas and the tiles that cover it.

use super::*;
use crate::chart::fit::MAX_LATITUDE;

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
fn a_short_track_stops_at_the_scale_limit_of_the_fit() {
    let (south_west, north_east) = (at(50.0, 10.0), at(50.00005, 10.00005));
    let frame = MapFrame::fit(
        &fit(south_west, north_east, (100, 40)),
        south_west,
        (800, 640),
    )
    .unwrap();
    // The fit stops one level below `MAX_ZOOM`, and `=` zooms the last level.
    assert_eq!(frame.zoom, MAX_ZOOM - 1);
    assert!(frame.scale >= 1.0, "{}", frame.scale);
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

#[test]
fn a_track_across_the_antimeridian_stays_in_one_piece() {
    let box_fit = fit(at(-16.1, 179.9), at(-16.0, 180.1), (100, 30));
    let frame = MapFrame::fit(&box_fit, at(-16.05, 180.0), (800, 480)).unwrap();
    assert!(frame.zoom >= 8, "{}", frame.zoom);
    let (east, _) = frame.pixel(at(-16.05, 179.95));
    let (west, _) = frame.pixel(at(-16.05, -179.95));
    assert!((0.0..800.0).contains(&east), "{east}");
    assert!((0.0..800.0).contains(&west), "{west}");
    assert!(west > east, "{west} {east}");
}

#[test]
fn a_frame_around_its_own_centre_is_the_same_frame() {
    let (south_west, north_east) = (at(50.60, 10.60), at(50.70, 10.80));
    let frame = MapFrame::fit(
        &fit(south_west, north_east, (100, 30)),
        at(50.65, 10.7),
        (800, 480),
    )
    .unwrap();
    let again = MapFrame::around(frame.centre_share(), frame.zoom, frame.scale, (800, 480));
    close(again.left, frame.left);
    close(again.top, frame.top);
    // One zoom step doubles the world pixels and keeps the centre.
    let closer = MapFrame::around(
        frame.centre_share(),
        frame.zoom + 1,
        frame.scale,
        (800, 480),
    );
    close(closer.centre_share().0, frame.centre_share().0);
    let (x, y) = frame.pixel(at(50.65, 10.7));
    let (closer_x, closer_y) = closer.pixel(at(50.65, 10.7));
    close(closer_x - 400.0, 2.0 * (x - 400.0));
    close(closer_y - 240.0, 2.0 * (y - 240.0));
}

/// A picture of 1000 × 600 pixels at zoom 10 and its box with 100 pixels of margin.
fn picture_and_box() -> (MapFrame, MapFrame) {
    let centre = (0.53, 0.34);
    (
        MapFrame::around(centre, 10, 1.5, (1000, 600)),
        MapFrame::around(centre, 10, 1.5, (800, 400)),
    )
}

#[test]
fn the_crop_of_the_box_lies_in_the_margin_and_follows_a_pan() {
    let (picture, view) = picture_and_box();
    let crop = picture.crop(&view, [0.0, 0.0, 800.0, 400.0]).unwrap();
    assert_eq!(crop, [100, 100, 800, 400]);
    // A drag of 30 pixels to the right shows the pixels further left. The scroll cuts the top.
    let crop = picture.crop(&view, [-30.0, 64.0, 800.0, 336.0]).unwrap();
    assert_eq!(crop, [70, 164, 800, 336]);
    // A pan past the margin stops at the edge of the picture.
    let crop = picture.crop(&view, [500.0, -500.0, 800.0, 400.0]).unwrap();
    assert_eq!(crop, [200, 0, 800, 400]);
}

#[test]
fn a_closer_view_crops_a_smaller_part_and_a_farther_view_does_not_fit() {
    let (picture, view) = picture_and_box();
    let closer = MapFrame::around(view.centre_share(), 11, 1.5, (800, 400));
    let crop = picture.crop(&closer, [0.0, 0.0, 800.0, 400.0]).unwrap();
    assert_eq!(crop, [300, 200, 400, 200]);
    let farther = MapFrame::around(view.centre_share(), 9, 1.5, (800, 400));
    assert_eq!(picture.crop(&farther, [0.0, 0.0, 800.0, 400.0]), None);
}

#[test]
fn a_zoom_at_the_pointer_keeps_the_point_under_it() {
    let view = MapFrame::around((0.53, 0.34), 10, 1.5, (800, 400));
    let pointer = (120.0, 300.0);
    let under = view.share_at(pointer);
    for steps in [1, -1, 2] {
        let centre = zoom_at(view.centre_share(), under, steps);
        let zoom = u8::try_from(10 + steps).unwrap();
        let after = MapFrame::around(centre, zoom, 1.5, (800, 400));
        let moved = after.share_at(pointer);
        close(moved.0, under.0);
        close(moved.1, under.1);
    }
}

#[test]
fn the_rounding_of_a_crop_never_ends_past_the_picture() {
    let picture = MapFrame::around((0.53, 0.34), 10, 1.0, (100, 50));
    // At the right edge, the start 59.5 and the length 40.5 both round up to 60 and 41.
    let crop = picture.crop(&picture, [80.0, 0.0, 40.5, 10.5]).unwrap();
    assert_eq!(crop, [60, 0, 40, 11]);
    assert!(crop[0] + crop[2] <= 100);
    let crop = picture.crop(&picture, [0.0, 45.0, 10.0, 40.5]).unwrap();
    assert_eq!(crop, [0, 10, 10, 40]);
}

/// The box frame of `cells` cells of 8 × 16 pixels with its top left corner at the world
/// pixel `corner` of zoom 12.
fn box_at((columns, rows): (u16, u16), corner: (f64, f64)) -> MapFrame {
    let size = (u32::from(columns) * 8, u32::from(rows) * 16);
    let world = f64::from(TILE_SIZE) * 4096.0;
    let centre = (
        (corner.0 + f64::from(size.0) / 2.0) / world,
        (corner.1 + f64::from(size.1) / 2.0) / world,
    );
    MapFrame::around(centre, 12, 1.0, size)
}

/// The tiles of the picture of `boxed` with the margin of `capped_margin`.
fn grown_tiles(boxed: &MapFrame, cells: (u16, u16)) -> usize {
    let (x, y) = crate::map::capped_margin(boxed, cells, (8, 16));
    let size = crate::map::picture_size((cells.0 + 2 * x, cells.1 + 2 * y), (8, 16));
    MapFrame::around(boxed.centre_share(), boxed.zoom, boxed.scale, size)
        .tiles()
        .len()
}

#[test]
fn the_margin_at_most_doubles_the_tiles_of_each_picture() {
    for cells in [(100_u16, 22_u16), (60, 12), (140, 30), (20, 3)] {
        // Each place of the box on the tiles, in steps of 8 pixels.
        for step_x in 0..32_u32 {
            for step_y in 0..32_u32 {
                let corner = (
                    256.0 * 1000.0 + f64::from(step_x * 8),
                    256.0 * 1000.0 + f64::from(step_y * 8),
                );
                let boxed = box_at(cells, corner);
                let plain = boxed.tiles().len();
                let grown = grown_tiles(&boxed, cells);
                assert!(
                    grown <= 2 * plain,
                    "{cells:?} at {corner:?}: {grown} > 2 × {plain}"
                );
            }
        }
    }
}

#[test]
fn an_axis_whose_tiles_double_with_one_cell_gets_no_margin() {
    // 480 × 192 pixels inside 2 × 1 tiles, 2 pixels below a tile edge: one row of margin
    // crosses the edge and doubles the tiles. The full margin asks for 12 tiles.
    let cells = (60, 12);
    let boxed = box_at(cells, (256.0 * 1000.0 + 10.0, 256.0 * 1000.0 + 2.0));
    assert_eq!(boxed.tiles().len(), 2);
    let capped = crate::map::capped_margin(&boxed, cells, (8, 16));
    // The columns keep their full margin: 4 columns of 1 row are twice the tiles.
    assert_eq!(capped, (crate::map::margin_cells(cells, (8, 16)).0, 0));
    assert!(grown_tiles(&boxed, cells) <= 4);
}

#[test]
fn the_coordinate_of_a_pixel_is_the_inverse_of_the_pixel_of_a_coordinate() {
    let frame = MapFrame::around((0.5378, 0.3360), 13, 1.0, (800, 600));
    let point = at(51.20, 12.75);
    let back = frame.coordinate_at(frame.pixel(point));
    assert!((back.latitude - point.latitude).abs() < 1e-9, "{back:?}");
    assert!((back.longitude - point.longitude).abs() < 1e-9, "{back:?}");
}
