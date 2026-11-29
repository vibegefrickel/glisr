//! The world pixels, the zoom of the frame, the canvas and the tiles that cover it.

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
