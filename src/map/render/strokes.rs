//! The lines and the dots of the map with tiny-skia: the protected areas, the tracks with their
//! edges, the marks of the start and the end, and the POIs.

use tiny_skia::{
    Color, FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, Pixmap, Stroke, Transform,
};

use super::{BRIGHT_WIDTH, DIM_WIDTH, EDGE_WIDTH, MARK_RADIUS, TrackLine, WHITE};
use crate::{map::tiles::MapFrame, model::Coordinate};

/// The opacity of the fill of a protected area, and of its outline.
const AREA_FILL_ALPHA: u8 = 40;
const AREA_EDGE_ALPHA: u8 = 170;
/// The shortest step between two drawn points of an area outline, in pixels.
const MIN_STEP_PX: f32 = 1.0;
/// The width of the outline of a protected area in pixels.
const AREA_EDGE_WIDTH: f32 = 1.5;

/// Fills the protected area `shape` in `color` and draws its outline. A hole stays clear.
pub(super) fn fill_area(
    pixmap: &mut Pixmap,
    frame: &MapFrame,
    shape: &geo::MultiPolygon<f64>,
    color: [u8; 3],
) {
    let mut builder = PathBuilder::new();
    let rings = shape
        .iter()
        .flat_map(|polygon| std::iter::once(polygon.exterior()).chain(polygon.interiors()));
    for ring in rings {
        let mut points = ring.points().map(|at| {
            let coordinate = Coordinate {
                latitude: at.y(),
                longitude: at.x(),
            };
            point(frame, coordinate)
        });
        let Some((x, y)) = points.next() else {
            continue;
        };
        builder.move_to(x, y);
        // A point within one pixel of the last drawn point changes no pixel, and the outline
        // of a reserve has thousands of them at a low zoom.
        let mut last = (x, y);
        for (x, y) in points {
            if (x - last.0).hypot(y - last.1) >= MIN_STEP_PX {
                builder.line_to(x, y);
                last = (x, y);
            }
        }
        builder.close();
    }
    let Some(path) = builder.finish() else {
        return;
    };
    let identity = Transform::identity();
    pixmap.fill_path(
        &path,
        &paint(color, AREA_FILL_ALPHA),
        FillRule::EvenOdd,
        identity,
        None,
    );
    pixmap.stroke_path(
        &path,
        &paint(color, AREA_EDGE_ALPHA),
        &line_stroke(AREA_EDGE_WIDTH),
        identity,
        None,
    );
}

/// The pixel of `coordinate` in the picture, for tiny-skia.
#[expect(
    clippy::cast_possible_truncation,
    reason = "a pixel of a picture on a screen fits an f32"
)]
pub(super) fn point(frame: &MapFrame, coordinate: Coordinate) -> (f32, f32) {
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

/// The paths of the segments. A segment of one point has no path.
fn paths(frame: &MapFrame, lines: &[Vec<Coordinate>]) -> Vec<Path> {
    lines
        .iter()
        .filter_map(|line| segment_path(frame, line))
        .collect()
}

/// Strokes each path with `paint` and `width`.
fn stroke_paths(pixmap: &mut Pixmap, paths: &[Path], paint: &Paint<'_>, width: f32) {
    for path in paths {
        pixmap.stroke_path(
            path,
            paint,
            &line_stroke(width),
            Transform::identity(),
            None,
        );
    }
}

/// Strokes the white edge under each segment of a bright `track`, `factor` times as wide.
pub(super) fn stroke_edge(pixmap: &mut Pixmap, frame: &MapFrame, track: &TrackLine, factor: f32) {
    stroke_paths(
        pixmap,
        &paths(frame, &track.lines),
        &paint(WHITE, 0xd0),
        EDGE_WIDTH * factor,
    );
}

/// Strokes each segment of `track` with its alpha: a bright track wide, a dim track thin, each
/// `factor` times as wide.
pub(super) fn stroke_line(pixmap: &mut Pixmap, frame: &MapFrame, track: &TrackLine, factor: f32) {
    let width = if track.bright {
        BRIGHT_WIDTH
    } else {
        DIM_WIDTH
    };
    let paths = paths(frame, &track.lines);
    stroke_paths(
        pixmap,
        &paths,
        &paint(track.color, track.alpha),
        width * factor,
    );
}

/// The start: a white dot in a ring of the track colour. The end: a dot of the track colour in
/// a white ring. The marks are `factor` times as large.
pub(super) fn mark_ends(pixmap: &mut Pixmap, frame: &MapFrame, track: &TrackLine, factor: f32) {
    let start = track.lines.iter().find_map(|line| line.first());
    let end = track.lines.iter().rev().find_map(|line| line.last());
    let marks = [(start, WHITE, track.color), (end, track.color, WHITE)];
    for (coordinate, fill, ring) in marks {
        if let Some(&coordinate) = coordinate {
            dot(
                pixmap,
                point(frame, coordinate),
                MARK_RADIUS * factor,
                (fill, ring),
            );
        }
    }
}

/// A dot of the colour `fill` in a ring of the colour `ring` at `(x, y)`.
pub(super) fn dot(
    pixmap: &mut Pixmap,
    (x, y): (f32, f32),
    radius: f32,
    (fill, ring): ([u8; 3], [u8; 3]),
) {
    let Some(circle) = PathBuilder::from_circle(x, y, radius) else {
        return;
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
