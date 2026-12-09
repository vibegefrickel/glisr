//! The part of a track inside the box of the zoomed or panned map, for the profile.

use crate::{
    map::tiles::MapFrame,
    model::Coordinate,
    tracks::{shape::Shape, stats::distance},
    tui::routes::app::{MapView, zoom::shown_span},
};

/// A box of 120 × 80 pixels at zoom 12 somewhere in the middle of Europe.
fn frame() -> MapFrame {
    MapFrame::around((0.53, 0.34), 12, 1.0, (120, 80))
}

/// The points under the pixels `(x, 40)` of `frame`.
fn line(columns: &[f64]) -> Vec<Coordinate> {
    columns
        .iter()
        .map(|&x| frame().coordinate_at((x, 40.0)))
        .collect()
}

/// The distance from the first point of `line` to the point `index`.
fn along(line: &[Coordinate], index: usize) -> f64 {
    line.windows(2)
        .take(index)
        .map(|pair| distance(pair[0], pair[1]))
        .sum()
}

/// The shape of `lines` without elevations.
fn shaped(lines: &[Vec<Coordinate>]) -> Shape {
    Shape::new(lines.to_vec(), Vec::new())
}

fn close((actual_first, actual_last): (f64, f64), (first, last): (f64, f64)) {
    assert!(
        (actual_first - first).abs() < 1e-6,
        "{actual_first} != {first}"
    );
    assert!((actual_last - last).abs() < 1e-6, "{actual_last} != {last}");
}

/// Eleven points from 55 pixels left of the box to 25 pixels right of it, none on an edge.
fn across() -> Vec<Coordinate> {
    let columns: Vec<f64> = (0..=10)
        .map(|step| f64::from(step).mul_add(20.0, -55.0))
        .collect();
    line(&columns)
}

#[test]
fn a_box_in_the_middle_of_a_track_spans_its_points_inside() {
    let points = across();
    // The points 3 to 8 lie inside the pixels 0 to 120.
    let span = shown_span(&shaped(std::slice::from_ref(&points)), &frame()).unwrap();
    close(span, (along(&points, 3), along(&points, 8)));
}

#[test]
fn a_track_that_leaves_the_box_and_comes_back_spans_both_parts() {
    let points = line(&[-40.0, 10.0, 60.0, 200.0, 300.0, 200.0, 100.0, 50.0, -30.0]);
    let span = shown_span(&shaped(std::slice::from_ref(&points)), &frame()).unwrap();
    close(span, (along(&points, 1), along(&points, 7)));
}

#[test]
fn the_gap_between_two_segments_adds_no_distance() {
    let first = line(&[-60.0, -40.0]);
    let second = line(&[20.0, 40.0]);
    let span = shown_span(&shaped(&[first.clone(), second.clone()]), &frame()).unwrap();
    let before = along(&first, 1);
    close(span, (before, before + along(&second, 1)));
}

#[test]
fn a_box_without_a_track_point_has_no_span() {
    let points = line(&[200.0, 300.0, 400.0]);
    assert_eq!(shown_span(&shaped(&[points]), &frame()), None);
}

#[test]
fn the_fit_has_no_span_and_a_zoom_halves_the_box() {
    let points = across();
    let mut view = MapView {
        fit: Some(frame()),
        ..MapView::default()
    };
    let lines = &shaped(std::slice::from_ref(&points));
    assert_eq!(view.track_span(lines), None);
    // One level closer, the box holds the pixels 30 to 90 of the fit: the points 5 to 7.
    view.steps = 1;
    close(
        view.track_span(lines).unwrap(),
        (along(&points, 5), along(&points, 7)),
    );
    // A centre without a zoom is a pan: the box of the fit around the new centre.
    view.steps = 0;
    view.centre = Some(frame().share_at((110.0, 40.0)));
    close(
        view.track_span(lines).unwrap(),
        (along(&points, 6), along(&points, 10)),
    );
    // Before the first tile map, the profile shows the whole track.
    view.fit = None;
    assert_eq!(view.track_span(lines), None);
}

/// `zm` while the map is out of view: the fit of the last draw stays, so the zoom of the view
/// still drops to the highest level of the new layer.
#[test]
fn a_layer_with_fewer_levels_caps_the_zoom_also_out_of_view() {
    let mut view = MapView {
        fit: Some(frame()),
        steps: 8,
        ..MapView::default()
    };
    assert!(view.drawn.is_none());
    view.cap(18);
    assert_eq!(view.steps, 6);
}
