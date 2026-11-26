//! The picture of the map, pure: the tiles side by side, softened toward a pale grey, and the
//! tracks over them with anti-aliasing. The track of the view gets a white edge and the marks of
//! its start and its end. A dim track has no edge.

use image::{DynamicImage, ImageFormat, Rgb, RgbImage, Rgba, RgbaImage, imageops};
use tiny_skia::{
    Color, FillRule, IntSize, LineCap, LineJoin, Paint, Path, PathBuilder, Pixmap, Stroke,
    Transform,
};

use super::tiles::{MapFrame, Placed};
use crate::model::Coordinate;

/// The colour under a tile that is missing, does not decode or is transparent.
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

/// How much colour the tiles keep, so the tracks stand out from the map.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Look {
    /// The share of the colour that stays, from 0.0 (grey) to 1.0 (the colours of the server).
    pub(crate) saturation: f64,
    /// The blend toward white, from 0.0 (the tiles of the server) to 1.0 (white).
    pub(crate) fade: f64,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            saturation: 0.45,
            fade: 0.35,
        }
    }
}

/// The colour of one pixel of a tile with `look`: first toward its grey (Rec. 709 luma), then
/// toward white.
pub(crate) fn soften([red, green, blue]: [u8; 3], look: Look) -> [u8; 3] {
    let channels = [red, green, blue].map(f64::from);
    let grey = 0.2126 * channels[0] + 0.7152 * channels[1] + 0.0722 * channels[2];
    channels.map(|channel| {
        let colour = grey + look.saturation * (channel - grey);
        let faded = colour + look.fade * (255.0 - colour);
        u8::try_from(tuilibr::cells::round_to_u16(faded.clamp(0.0, 255.0))).unwrap_or(u8::MAX)
    })
}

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

/// The picture of `frame`: the tiles at their places, softened with `look`, then the tracks in
/// their order, so the last track is on top. The tracks keep their colours.
pub(crate) fn render(
    frame: &MapFrame,
    tiles: &[(Placed, Vec<u8>)],
    tracks: &[TrackLine],
    look: Look,
) -> RgbImage {
    let mut picture = place_tiles(frame, tiles);
    for pixel in picture.pixels_mut() {
        pixel.0 = soften(pixel.0, look);
    }
    draw_tracks(&mut picture, frame, tracks);
    picture
}

/// The tiles at their places over the background. A transparent pixel of a tile shows the
/// background: basemap.de sends transparent tiles outside Germany.
fn place_tiles(frame: &MapFrame, tiles: &[(Placed, Vec<u8>)]) -> RgbImage {
    let [red, green, blue] = BACKGROUND;
    let mut canvas =
        RgbaImage::from_pixel(frame.width, frame.height, Rgba([red, green, blue, 0xff]));
    for (placed, bytes) in tiles {
        match image::load_from_memory_with_format(bytes, ImageFormat::Png) {
            Ok(tile) => imageops::overlay(&mut canvas, &tile.to_rgba8(), placed.left, placed.top),
            Err(error) => tracing::warn!(%error, tile = ?placed.tile, "decode a map tile"),
        }
    }
    DynamicImage::ImageRgba8(canvas).to_rgb8()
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

    /// The look that keeps the tiles of the server.
    const PLAIN: Look = Look {
        saturation: 1.0,
        fade: 0.0,
    };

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

    /// A tile of one colour with the alpha `alpha`, as basemap.de sends it outside Germany.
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
        let picture = render(&frame(), &tiles, &[], PLAIN);
        assert_eq!(picture.dimensions(), (64, 32));
        assert_eq!(pixel(&picture, 3, 20), GREEN);
        assert_eq!(pixel(&picture, 10, 20), BACKGROUND);
        assert_eq!(pixel(&picture, 50, 20), BACKGROUND);
    }

    #[test]
    fn a_bright_track_draws_on_a_white_edge_and_a_dim_one_lets_the_map_show() {
        let tiles = [(placed(-100, -100), png(GREEN))];
        let bright = render(&frame(), &tiles, &[track(true, false)], PLAIN);
        assert!(near(pixel(&bright, 32, 16), BLUE));
        let edge = pixel(&bright, 32, 13);
        assert!(edge.iter().all(|&channel| channel > 200), "{edge:?}");
        assert_eq!(pixel(&bright, 32, 5), GREEN);
        let dim = render(&frame(), &tiles, &[track(false, false)], PLAIN);
        let middle = pixel(&dim, 32, 16);
        assert_ne!(middle, BLUE);
        assert_ne!(middle, GREEN);
        assert_eq!(pixel(&dim, 32, 13), GREEN);
    }

    #[test]
    fn the_track_of_the_view_marks_its_start_and_its_end() {
        let tiles = [(placed(-100, -100), png(GREEN))];
        let picture = render(&frame(), &tiles, &[track(true, true)], PLAIN);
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
        let picture = render(&frame(), &tiles, &[lonely], PLAIN);
        assert_eq!(pixel(&picture, 32, 16), GREEN);
        let empty = MapFrame {
            width: 0,
            ..frame()
        };
        assert_eq!(
            render(&empty, &tiles, &[track(true, true)], PLAIN).width(),
            0
        );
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
        let picture = render(&frame(), &tiles, &[track(true, false)], Look::default());
        assert_eq!(pixel(&picture, 32, 5), soften(GREEN, Look::default()));
        assert!(near(pixel(&picture, 32, 16), BLUE));
    }

    #[test]
    fn a_transparent_tile_shows_the_background_and_not_black() {
        let tiles = [(placed(-100, -100), rgba_png([0; 3], 0))];
        let picture = render(&frame(), &tiles, &[], Look::default());
        assert_eq!(pixel(&picture, 32, 16), soften(BACKGROUND, Look::default()));
        let half = [(placed(-100, -100), rgba_png([0; 3], 128))];
        let blended = pixel(&render(&frame(), &half, &[], PLAIN), 32, 16);
        assert!(
            blended
                .iter()
                .zip(BACKGROUND)
                .all(|(&channel, background)| channel > 90 && channel < background),
            "{blended:?}"
        );
    }
}
