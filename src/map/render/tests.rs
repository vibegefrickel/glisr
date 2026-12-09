//! The picture of small frames, pixel by pixel: the tiles, the look, the overlays,
//! the tracks and the POIs.

use std::io::Cursor;

use super::*;
use crate::map::tiles::TileId;

const GREEN: [u8; 3] = [20, 160, 40];
const BLUE: [u8; 3] = [0, 0, 238];

/// The look that keeps the tiles of the server.
const PLAIN: Look = Look {
    saturation: 1.0,
    fade: 0.0,
};

/// A frame of 64 × 32 pixels at zoom 10.
fn frame() -> MapFrame {
    MapFrame {
        zoom: 10,
        left: 140_000.0,
        top: 88_000.0,
        scale: 1.0,
        width: 64,
        height: 32,
    }
}

/// The coordinate of a pixel of `frame()`.
fn at(x: f64, y: f64) -> Coordinate {
    let frame = frame();
    let size = 256.0 * 1024.0;
    let world_x = frame.left + x;
    let world_y = frame.top + y;
    let longitude = world_x / size * 360.0 - 180.0;
    let latitude = (std::f64::consts::PI * (1.0 - 2.0 * world_y / size))
        .sinh()
        .atan()
        .to_degrees();
    Coordinate {
        latitude,
        longitude,
    }
}

/// A tile of one colour with the alpha `alpha`.
fn rgba_png(color: [u8; 3], alpha: u8) -> Vec<u8> {
    let [red, green, blue] = color;
    let tile = RgbaImage::from_pixel(256, 256, Rgba([red, green, blue, alpha]));
    let mut bytes = Vec::new();
    tile.write_to(&mut Cursor::new(&mut bytes), ImageFormat::Png)
        .unwrap();
    bytes
}

fn png(color: [u8; 3]) -> Vec<u8> {
    let tile = RgbImage::from_pixel(256, 256, Rgb(color));
    let mut bytes = Vec::new();
    tile.write_to(&mut Cursor::new(&mut bytes), ImageFormat::Png)
        .unwrap();
    bytes
}

fn placed(left: i64, top: i64) -> Placed {
    Placed {
        tile: TileId {
            zoom: 10,
            x: 0,
            y: 0,
        },
        left,
        top,
    }
}

const RED: [u8; 3] = [238, 0, 0];

/// A track across the middle, opaque when bright and half transparent when dim.
fn track(bright: bool, marked: bool) -> TrackLine {
    TrackLine {
        lines: vec![vec![at(8.0, 16.0), at(56.0, 16.0)]],
        color: BLUE,
        alpha: if bright { 0xff } else { 140 },
        bright,
        marked,
    }
}

/// The picture with `tracks` and nothing else over the tiles.
fn draw(
    frame: &MapFrame,
    tiles: &[(Placed, Vec<u8>)],
    tracks: &[TrackLine],
    look: Look,
) -> RgbImage {
    let scene = Scene {
        tracks: tracks.to_vec(),
        ..Scene::default()
    };
    render(frame, tiles, &scene, look)
}

fn pixel(picture: &RgbImage, x: u32, y: u32) -> [u8; 3] {
    picture.get_pixel(x, y).0
}

/// The anti-aliasing can leave a step of rounding in a full pixel.
fn near(actual: [u8; 3], expected: [u8; 3]) -> bool {
    actual
        .iter()
        .zip(expected)
        .all(|(&actual, expected)| actual.abs_diff(expected) <= 3)
}

#[test]
fn the_tiles_sit_at_their_places_and_a_gap_keeps_the_background() {
    let tiles = [
        (placed(-250, -10), png(GREEN)),
        (placed(40, 0), b"no png".to_vec()),
    ];
    let picture = draw(&frame(), &tiles, &[], PLAIN);
    assert_eq!(picture.dimensions(), (64, 32));
    assert_eq!(pixel(&picture, 3, 20), GREEN);
    assert_eq!(pixel(&picture, 10, 20), BACKGROUND);
    assert_eq!(pixel(&picture, 50, 20), BACKGROUND);
}

#[test]
fn a_bright_track_draws_on_a_white_edge_and_a_dim_one_lets_the_map_show() {
    let tiles = [(placed(-100, -100), png(GREEN))];
    let bright = draw(&frame(), &tiles, &[track(true, false)], PLAIN);
    assert!(near(pixel(&bright, 32, 16), BLUE));
    // The white edge of 8 px shows 1.5 px beside the line of 5 px.
    let edge = pixel(&bright, 32, 12);
    assert!(edge.iter().all(|&channel| channel > 200), "{edge:?}");
    assert_eq!(pixel(&bright, 32, 5), GREEN);
    let dim = draw(&frame(), &tiles, &[track(false, false)], PLAIN);
    let middle = pixel(&dim, 32, 16);
    assert_ne!(middle, BLUE);
    assert_ne!(middle, GREEN);
    assert_eq!(pixel(&dim, 32, 13), GREEN);
}

#[test]
fn the_track_on_top_marks_its_start_and_its_end() {
    let tiles = [(placed(-100, -100), png(GREEN))];
    let picture = draw(&frame(), &tiles, &[track(true, true)], PLAIN);
    assert!(near(pixel(&picture, 8, 16), WHITE));
    assert!(near(pixel(&picture, 56, 16), BLUE));
    let ring = pixel(&picture, 56, 21);
    assert!(ring.iter().all(|&channel| channel > 200), "{ring:?}");
}

#[test]
fn a_poi_is_a_dot_of_its_group_and_the_focused_poi_a_larger_one() {
    let tiles = [(placed(-100, -100), png(GREEN))];
    let pin = |x: f64, focused: bool, group: PoiGroup| Pin {
        at: at(x, 16.0),
        focused,
        group,
    };
    // The fills in the order of `PoiGroup::ALL`: water, food, sights, stay and go.
    let fills = [
        [0x08, 0x91, 0xb2],
        [0xf5, 0x9e, 0x0b],
        [0x16, 0xa3, 0x4a],
        [0x6b, 0x72, 0x80],
    ];
    let scene = Scene {
        pins: vec![
            pin(8.0, false, PoiGroup::Water),
            pin(24.0, false, PoiGroup::Sights),
            pin(40.0, false, PoiGroup::StayAndGo),
            pin(56.0, true, PoiGroup::Food),
        ],
        poi_colors: fills,
        pin_ring: [0x10, 0x10, 0x10],
        ..Scene::default()
    };
    let picture = render(&frame(), &tiles, &scene, PLAIN);
    assert!(near(pixel(&picture, 8, 16), fills[0]));
    assert!(near(pixel(&picture, 24, 16), fills[2]));
    assert!(near(pixel(&picture, 40, 16), fills[3]));
    assert!(near(pixel(&picture, 56, 16), fills[1]));
    // The dark ring lies around the fill.
    let ring = pixel(&picture, 8, 20);
    assert!(ring.iter().all(|&channel| channel < 80), "{ring:?}");
    assert!(
        near(pixel(&picture, 8, 23), GREEN),
        "a small dot ends early"
    );
    assert!(
        near(pixel(&picture, 56, 19), fills[1]),
        "a focused dot is larger"
    );
}

#[test]
fn a_track_on_top_with_alpha_lets_the_line_below_show_through() {
    let tiles = [(placed(-100, -100), png(GREEN))];
    let below = track(false, false);
    let top = TrackLine {
        color: RED,
        alpha: 0xc0,
        ..track(true, true)
    };
    let picture = draw(&frame(), &tiles, &[below.clone(), top.clone()], PLAIN);
    let [red, green, blue] = pixel(&picture, 32, 16);
    // The red covers three quarters, so a quarter of the blue below stays.
    assert!(red > 150 && blue > 20 && green < 40, "{red} {green} {blue}");
    let opaque = TrackLine { alpha: 0xff, ..top };
    let covered = draw(&frame(), &tiles, &[below, opaque], PLAIN);
    assert!(near(pixel(&covered, 32, 16), RED));
}

#[test]
fn a_segment_of_one_point_has_no_line() {
    let tiles = [(placed(-100, -100), png(GREEN))];
    let lonely = TrackLine {
        lines: vec![vec![at(32.0, 16.0)], Vec::new()],
        ..track(true, false)
    };
    let picture = draw(&frame(), &tiles, &[lonely], PLAIN);
    assert_eq!(pixel(&picture, 32, 16), GREEN);
    let empty = MapFrame {
        width: 0,
        ..frame()
    };
    assert_eq!(draw(&empty, &tiles, &[track(true, true)], PLAIN).width(), 0);
}

#[test]
fn a_grey_pixel_stays_grey() {
    for value in [0, 90, 200, 255] {
        let [red, green, blue] = soften([value; 3], Look::default());
        assert_eq!(red, green);
        assert_eq!(green, blue);
    }
    let colourless = Look {
        saturation: 0.0,
        fade: 0.0,
    };
    let [red, green, blue] = soften(GREEN, colourless);
    assert_eq!((red, green), (green, blue));
}

#[test]
fn a_full_fade_gives_white_and_the_plain_look_keeps_the_colour() {
    let white = Look {
        saturation: 1.0,
        fade: 1.0,
    };
    for colour in [GREEN, BLUE, [0; 3], BACKGROUND] {
        assert_eq!(soften(colour, white), WHITE);
        assert_eq!(soften(colour, PLAIN), colour);
    }
}

#[test]
fn the_default_look_takes_the_colour_out_and_fades_it() {
    assert_eq!(soften([255, 0, 0], Look::default()), [183, 109, 109]);
    assert_eq!(soften([0; 3], Look::default()), [89; 3]);
    assert_eq!(soften(WHITE, Look::default()), WHITE);
}

#[test]
fn the_tiles_soften_and_the_tracks_keep_their_colours() {
    let tiles = [(placed(-100, -100), png(GREEN))];
    let picture = draw(&frame(), &tiles, &[track(true, false)], Look::default());
    assert_eq!(pixel(&picture, 32, 5), soften(GREEN, Look::default()));
    assert!(near(pixel(&picture, 32, 16), BLUE));
}

#[test]
fn a_transparent_tile_shows_the_background_and_not_black() {
    let tiles = [(placed(-100, -100), rgba_png([0; 3], 0))];
    let picture = draw(&frame(), &tiles, &[], Look::default());
    assert_eq!(pixel(&picture, 32, 16), soften(BACKGROUND, Look::default()));
    let half = [(placed(-100, -100), rgba_png([0; 3], 128))];
    let blended = pixel(&draw(&frame(), &half, &[], PLAIN), 32, 16);
    assert!(
        blended
            .iter()
            .zip(BACKGROUND)
            .all(|(&channel, background)| channel > 90 && channel < background),
        "{blended:?}"
    );
}

#[test]
fn an_overlay_tints_its_shapes_and_leaves_its_gaps() {
    let tiles = [(placed(-100, -100), png(WHITE))];
    let mut shape = RgbaImage::new(256, 256);
    for y in 0..256 {
        for x in 0..128 {
            shape.put_pixel(x, y, Rgba([0, 0, 0, 255]));
        }
    }
    let mut bytes = Vec::new();
    shape
        .write_to(&mut Cursor::new(&mut bytes), ImageFormat::Png)
        .unwrap();
    let scene = Scene {
        overlays: vec![Overlay {
            tiles: vec![
                (placed(-100, -100), bytes),
                (placed(-100, 156), b"no png".to_vec()),
            ],
            color: Some([0x7b, 0x3f, 0xbf]),
            strength: 0.5,
        }],
        ..Scene::default()
    };
    let picture = render(&frame(), &tiles, &scene, PLAIN);
    let tinted = pixel(&picture, 10, 10);
    assert!(near(tinted, [189, 159, 223]), "{tinted:?}");
    assert_eq!(pixel(&picture, 40, 10), WHITE);
}

#[test]
fn an_overlay_without_a_colour_keeps_the_colours_of_its_tiles() {
    let tiles = [(placed(-100, -100), png(WHITE))];
    let scene = Scene {
        overlays: vec![Overlay {
            tiles: vec![(placed(-100, -100), rgba_png(BLUE, 255))],
            color: None,
            strength: 0.5,
        }],
        ..Scene::default()
    };
    let picture = render(&frame(), &tiles, &scene, PLAIN);
    let blended = pixel(&picture, 10, 10);
    assert!(near(blended, [128, 128, 247]), "{blended:?}");
}

#[test]
fn a_track_has_no_band_beside_it() {
    let tiles = [(placed(-100, -100), png(WHITE))];
    let scene = Scene {
        tracks: vec![track(true, false)],
        ..Scene::default()
    };
    let picture = render(&frame(), &tiles, &scene, PLAIN);
    assert!(near(pixel(&picture, 32, 16), BLUE));
    for y in [4, 10, 11, 21, 22, 28] {
        assert_eq!(pixel(&picture, 32, y), WHITE, "{y}");
    }
}

#[test]
fn a_frame_with_a_scale_grows_the_tiles_and_keeps_the_tracks_sharp() {
    let grown = MapFrame {
        scale: 2.0,
        width: 128,
        height: 64,
        ..frame()
    };
    let tiles = [
        (placed(-100, -100), png(GREEN)),
        (placed(32, -100), png(BLUE)),
    ];
    let picture = draw(&grown, &tiles, &[], PLAIN);
    assert_eq!(picture.dimensions(), (128, 64));
    // The border of the two tiles sits at the canvas pixel 32, so at the picture pixel 64.
    assert!(near(pixel(&picture, 40, 30), GREEN));
    assert!(near(pixel(&picture, 90, 30), BLUE));
    let line = TrackLine {
        lines: vec![vec![at(4.0, 16.0), at(28.0, 16.0)]],
        ..track(true, false)
    };
    let picture = draw(&grown, &tiles, &[line], PLAIN);
    assert!(near(pixel(&picture, 30, 32), BLUE));
}

#[test]
fn a_marked_track_without_points_draws_no_end_dots() {
    let tiles = [(placed(-100, -100), png(GREEN))];
    let bare = TrackLine {
        lines: vec![Vec::new()],
        ..track(true, true)
    };
    let picture = draw(&frame(), &tiles, &[bare], PLAIN);
    assert_eq!(pixel(&picture, 32, 16), GREEN);
}

#[test]
fn a_point_beyond_the_antimeridian_lands_in_the_picture() {
    // 64 pixels around the antimeridian at zoom 10.
    let edge = MapFrame {
        left: 256.0 * 1024.0 - 32.0,
        ..frame()
    };
    let latitude = at(0.0, 16.0).latitude;
    let (east, _) = point(
        &edge,
        Coordinate {
            latitude,
            longitude: 179.99,
        },
    );
    let (west, _) = point(
        &edge,
        Coordinate {
            latitude,
            longitude: -179.99,
        },
    );
    assert!((20.0..32.0).contains(&east), "{east}");
    assert!((32.0..44.0).contains(&west), "{west}");
}

#[test]
fn the_marker_is_a_dot_of_its_colour_in_the_ring_of_the_pois() {
    let tiles = [(placed(-100, -100), png(GREEN))];
    let scene = Scene {
        marker: Some(at(32.0, 16.0)),
        marker_color: [0xe0, 0x20, 0x20],
        pin_ring: [0x10, 0x10, 0x10],
        ..Scene::default()
    };
    let picture = render(&frame(), &tiles, &scene, PLAIN);
    assert!(near(pixel(&picture, 32, 16), [0xe0, 0x20, 0x20]));
    let ring = pixel(&picture, 32, 19);
    assert!(ring.iter().all(|&channel| channel < 80), "{ring:?}");
    assert!(near(pixel(&picture, 32, 24), GREEN));
}

#[test]
fn an_area_tints_its_inside_and_keeps_its_hole_clear() {
    let tiles = [(placed(-100, -100), png(GREEN))];
    let ring = |[west, north, east, south]: [f64; 4]| {
        let corner = |x, y| {
            let at = frame().coordinate_at((x, y));
            (at.longitude, at.latitude)
        };
        geo::LineString::from(vec![
            corner(west, north),
            corner(east, north),
            corner(east, south),
            corner(west, south),
            corner(west, north),
        ])
    };
    let area = geo::MultiPolygon(vec![geo::Polygon::new(
        ring([4.0, 4.0, 44.0, 28.0]),
        vec![ring([20.0, 12.0, 30.0, 20.0])],
    )]);
    let scene = Scene {
        areas: vec![area],
        area_color: RED,
        ..Scene::default()
    };
    let picture = render(&frame(), &tiles, &scene, PLAIN);
    let inside = pixel(&picture, 10, 16);
    assert!(
        inside[0] > GREEN[0] + 20 && !near(inside, GREEN),
        "{inside:?}"
    );
    assert!(near(pixel(&picture, 25, 16), GREEN), "the hole stays clear");
    assert!(near(pixel(&picture, 56, 16), GREEN), "outside stays clear");
}

#[test]
fn a_dense_outline_fills_as_its_corners_do() {
    let tiles = [(placed(-100, -100), png(GREEN))];
    let coordinate = |(x, y): (f64, f64)| {
        let at = frame().coordinate_at((x, y));
        (at.longitude, at.latitude)
    };
    let corners = [
        (4.0, 4.0),
        (44.0, 4.0),
        (44.0, 28.0),
        (4.0, 28.0),
        (4.0, 4.0),
    ];
    // The same square with a point every tenth of a pixel along its edges.
    let dense: Vec<(f64, f64)> = corners
        .windows(2)
        .flat_map(|edge| {
            (0..400).map(move |step| {
                let share = f64::from(step) / 400.0;
                (
                    edge[0].0 + (edge[1].0 - edge[0].0) * share,
                    edge[0].1 + (edge[1].1 - edge[0].1) * share,
                )
            })
        })
        .chain([corners[0]])
        .collect();
    let picture = |ring: Vec<(f64, f64)>| {
        let ring = geo::LineString::from(ring.into_iter().map(coordinate).collect::<Vec<_>>());
        let scene = Scene {
            areas: vec![geo::MultiPolygon(vec![geo::Polygon::new(ring, Vec::new())])],
            area_color: RED,
            ..Scene::default()
        };
        render(&frame(), &tiles, &scene, PLAIN)
    };
    let (simple, thinned) = (picture(corners.to_vec()), picture(dense));
    for (x, y) in [(10, 16), (4, 16), (44, 16), (24, 4), (56, 16)] {
        assert!(near(pixel(&simple, x, y), pixel(&thinned, x, y)), "{x} {y}");
    }
}
