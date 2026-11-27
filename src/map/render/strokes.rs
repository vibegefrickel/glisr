//! The lines and the dots of the map with tiny-skia: the sections of the areas, the tracks with
//! their edges, the marks of the start and the end, and the POIs.

use tiny_skia::{
    Color, FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, Pixmap, Stroke, Transform,
};

use super::{BRIGHT_WIDTH, DIM_ALPHA, DIM_WIDTH, EDGE_WIDTH, MARK_RADIUS, TrackLine, WHITE};
use crate::{map::tiles::MapFrame, model::Coordinate};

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
pub(super) fn paint(color: [u8; 3], alpha: u8) -> Paint<'static> {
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
pub(super) fn paths(frame: &MapFrame, lines: &[Vec<Coordinate>]) -> Vec<Path> {
    lines
        .iter()
        .filter_map(|line| segment_path(frame, line))
        .collect()
}

/// Strokes each path with `paint` and `width`.
pub(super) fn stroke_paths(pixmap: &mut Pixmap, paths: &[Path], paint: &Paint<'_>, width: f32) {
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

/// Strokes each segment of `track`: a bright track on a white edge, a dim track thin and
/// half transparent.
pub(super) fn stroke_track(pixmap: &mut Pixmap, frame: &MapFrame, track: &TrackLine) {
    let paths = paths(frame, &track.lines);
    let layers = if track.bright {
        vec![
            (paint(WHITE, 0xd0), EDGE_WIDTH),
            (paint(track.color, 0xff), BRIGHT_WIDTH),
        ]
    } else {
        vec![(paint(track.color, DIM_ALPHA), DIM_WIDTH)]
    };
    for (paint, width) in &layers {
        stroke_paths(pixmap, &paths, paint, *width);
    }
}

/// The start: a white dot in a ring of the track colour. The end: a dot of the track colour in
/// a white ring.
pub(super) fn mark_ends(pixmap: &mut Pixmap, frame: &MapFrame, track: &TrackLine) {
    let start = track.lines.iter().find_map(|line| line.first());
    let end = track.lines.iter().rev().find_map(|line| line.last());
    let marks = [(start, WHITE, track.color), (end, track.color, WHITE)];
    for (coordinate, fill, ring) in marks {
        if let Some(&coordinate) = coordinate {
            dot(pixmap, point(frame, coordinate), MARK_RADIUS, (fill, ring));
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
