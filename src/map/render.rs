//! The picture of the map, pure: the tiles side by side, and the tracks over them with
//! anti-aliasing. The track of the view gets a white edge and the marks of its start and its
//! end. A dim track has no edge.

use image::{ImageFormat, Rgb, RgbImage, imageops};
use tiny_skia::{
    Color, FillRule, IntSize, LineCap, LineJoin, Paint, Path, PathBuilder, Pixmap, Stroke,
    Transform,
};

use super::tiles::{MapFrame, Placed};
use crate::model::Coordinate;

/// The colour under a tile that is missing or does not decode.
const BACKGROUND: [u8; 3] = [0xe8, 0xe6, 0xe1];

/// The white of the edges and the marks.
const WHITE: [u8; 3] = [0xff, 0xff, 0xff];

/// The widths of the lines in pixels of the picture.
const EDGE_WIDTH: f32 = 6.0;
const BRIGHT_WIDTH: f32 = 3.5;
const DIM_WIDTH: f32 = 2.5;

/// The alpha of a dim track, so the map shows through it.
const DIM_ALPHA: u8 = 140;

/// The radius of the marks of the start and the end.
const MARK_RADIUS: f32 = 5.5;

/// One track over the map.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TrackLine {
    /// The segments of the track. Two segments do not join.
    pub(crate) lines: Vec<Vec<Coordinate>>,
    pub(crate) color: [u8; 3],
    /// A bright track is the track of the view, or one of both tracks in the view "both".
    pub(crate) bright: bool,
    /// The track of the view gets the marks of the start and the end.
    pub(crate) marked: bool,
}

/// The picture of `frame`: the tiles at their places, then the tracks in their order, so the
/// last track is on top.
pub(crate) fn render(
    frame: &MapFrame,
    tiles: &[(Placed, Vec<u8>)],
    tracks: &[TrackLine],
) -> RgbImage {
    let mut picture = RgbImage::from_pixel(frame.width, frame.height, Rgb(BACKGROUND));
    for (placed, bytes) in tiles {
        match image::load_from_memory_with_format(bytes, ImageFormat::Png) {
            Ok(tile) => imageops::replace(&mut picture, &tile.to_rgb8(), placed.left, placed.top),
            Err(error) => tracing::warn!(%error, tile = ?placed.tile, "decode a map tile"),
        }
    }
    draw_tracks(&mut picture, frame, tracks);
    picture
}

/// Draws the tracks on a copy with alpha and writes the result back. The picture is opaque, so
/// the premultiplied colour is the colour.
fn draw_tracks(picture: &mut RgbImage, frame: &MapFrame, tracks: &[TrackLine]) {
    let Some(size) = IntSize::from_wh(picture.width(), picture.height()) else {
        return;
    };
    let rgba = picture
        .pixels()
        .flat_map(|pixel| [pixel[0], pixel[1], pixel[2], 0xff])
        .collect();
    let Some(mut pixmap) = Pixmap::from_vec(rgba, size) else {
        return;
    };
    for track in tracks {
        stroke_track(&mut pixmap, frame, track);
    }
    for track in tracks.iter().filter(|track| track.marked) {
        mark_ends(&mut pixmap, frame, track);
    }
    for (pixel, color) in picture.pixels_mut().zip(pixmap.pixels()) {
        *pixel = Rgb([color.red(), color.green(), color.blue()]);
    }
}

/// The pixel of `coordinate` in the picture, for tiny-skia.
#[expect(
    clippy::cast_possible_truncation,
    reason = "a pixel of a picture on a screen fits an f32"
)]
fn point(frame: &MapFrame, coordinate: Coordinate) -> (f32, f32) {
    let (x, y) = frame.pixel(coordinate);
    (x as f32, y as f32)
}

/// The paint of `color` with `alpha`, with anti-aliasing.
fn paint(color: [u8; 3], alpha: u8) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color(Color::from_rgba8(color[0], color[1], color[2], alpha));
    paint.anti_alias = true;
    paint
}

/// A round line of `width` pixels.
fn line_stroke(width: f32) -> Stroke {
    Stroke {
        width,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Stroke::default()
    }
}

/// The path of one segment. A segment of one point has no path.
fn segment_path(frame: &MapFrame, line: &[Coordinate]) -> Option<Path> {
    let mut builder = PathBuilder::new();
    let mut points = line.iter().map(|&coordinate| point(frame, coordinate));
    let (x, y) = points.next()?;
    builder.move_to(x, y);
    for (x, y) in points {
        builder.line_to(x, y);
    }
    builder.finish()
}

/// Strokes each segment of `track`: a bright track on a white edge, a dim track thin and
/// half transparent.
fn stroke_track(pixmap: &mut Pixmap, frame: &MapFrame, track: &TrackLine) {
    let paths: Vec<Path> = track
        .lines
        .iter()
        .filter_map(|line| segment_path(frame, line))
        .collect();
    let layers = if track.bright {
        vec![
            (paint(WHITE, 0xd0), EDGE_WIDTH),
            (paint(track.color, 0xff), BRIGHT_WIDTH),
        ]
    } else {
        vec![(paint(track.color, DIM_ALPHA), DIM_WIDTH)]
    };
    for (paint, width) in &layers {
        for path in &paths {
            pixmap.stroke_path(
                path,
                paint,
                &line_stroke(*width),
                Transform::identity(),
                None,
            );
        }
    }
}

/// The start: a white dot in a ring of the track colour. The end: a dot of the track colour in
/// a white ring.
fn mark_ends(pixmap: &mut Pixmap, frame: &MapFrame, track: &TrackLine) {
    let start = track.lines.iter().find_map(|line| line.first());
    let end = track.lines.iter().rev().find_map(|line| line.last());
    let marks = [(start, WHITE, track.color), (end, track.color, WHITE)];
    for (coordinate, fill, ring) in marks {
        let Some(&coordinate) = coordinate else {
            continue;
        };
        let (x, y) = point(frame, coordinate);
        let Some(circle) = PathBuilder::from_circle(x, y, MARK_RADIUS) else {
            continue;
        };
        let identity = Transform::identity();
        pixmap.fill_path(
            &circle,
            &paint(fill, 0xff),
            FillRule::Winding,
            identity,
            None,
        );
        pixmap.stroke_path(
            &circle,
            &paint(ring, 0xff),
            &line_stroke(2.0),
            identity,
            None,
        );
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;
    use crate::map::tiles::TileId;

    const GREEN: [u8; 3] = [20, 160, 40];
    const BLUE: [u8; 3] = [0, 0, 238];

    /// A frame of 64 × 32 pixels at zoom 10.
    fn frame() -> MapFrame {
        MapFrame {
            zoom: 10,
            left: 140_000,
            top: 88_000,
            width: 64,
            height: 32,
        }
    }

    /// The coordinate of a pixel of `frame()`.
    fn at(x: f64, y: f64) -> Coordinate {
        let frame = frame();
        let size = 256.0 * 1024.0;
        let world_x = frame.left as f64 + x;
        let world_y = frame.top as f64 + y;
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

    fn track(bright: bool, marked: bool) -> TrackLine {
        TrackLine {
            lines: vec![vec![at(8.0, 16.0), at(56.0, 16.0)]],
            color: BLUE,
            bright,
            marked,
        }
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
        let picture = render(&frame(), &tiles, &[]);
        assert_eq!(picture.dimensions(), (64, 32));
        assert_eq!(pixel(&picture, 3, 20), GREEN);
        assert_eq!(pixel(&picture, 10, 20), BACKGROUND);
        assert_eq!(pixel(&picture, 50, 20), BACKGROUND);
    }

    #[test]
    fn a_bright_track_draws_on_a_white_edge_and_a_dim_one_lets_the_map_show() {
        let tiles = [(placed(-100, -100), png(GREEN))];
        let bright = render(&frame(), &tiles, &[track(true, false)]);
        assert!(near(pixel(&bright, 32, 16), BLUE));
        let edge = pixel(&bright, 32, 13);
        assert!(edge.iter().all(|&channel| channel > 200), "{edge:?}");
        assert_eq!(pixel(&bright, 32, 5), GREEN);
        let dim = render(&frame(), &tiles, &[track(false, false)]);
        let middle = pixel(&dim, 32, 16);
        assert_ne!(middle, BLUE);
        assert_ne!(middle, GREEN);
        assert_eq!(pixel(&dim, 32, 13), GREEN);
    }

    #[test]
    fn the_track_of_the_view_marks_its_start_and_its_end() {
        let tiles = [(placed(-100, -100), png(GREEN))];
        let picture = render(&frame(), &tiles, &[track(true, true)]);
        assert!(near(pixel(&picture, 8, 16), WHITE));
        assert!(near(pixel(&picture, 56, 16), BLUE));
        let ring = pixel(&picture, 56, 21);
        assert!(ring.iter().all(|&channel| channel > 200), "{ring:?}");
    }

    #[test]
    fn a_segment_of_one_point_has_no_line() {
        let tiles = [(placed(-100, -100), png(GREEN))];
        let lonely = TrackLine {
            lines: vec![vec![at(32.0, 16.0)], Vec::new()],
            ..track(true, false)
        };
        let picture = render(&frame(), &tiles, &[lonely]);
        assert_eq!(pixel(&picture, 32, 16), GREEN);
        let empty = MapFrame {
            width: 0,
            ..frame()
        };
        assert_eq!(render(&empty, &tiles, &[track(true, true)]).width(), 0);
    }
}
