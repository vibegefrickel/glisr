//! The map box with the tracks of the adventure.
//!
//! The box has no frame. It takes the full width of the pane, and a rule under it divides it from
//! the lines below. In a terminal with the Kitty graphics protocol, the box shows the picture of
//! the tiles with the tracks, and the last row of the details pane shows the attribution of the
//! layer.
//! Until the picture comes, and in a terminal without pictures, the box shows the tracks in
//! braille dots. Both share the fit of `chart::fit`, so a track sits at the same place in both.
//!
//! The map draws the track of the view on top. In the views "planned" and "tracked", the other
//! track is dim. The view "both" draws both tracks in their colours. Each track keeps its colour
//! along its whole length. After `ga`, the picture gets the overlay of the BfN with the
//! protected areas from zoom `OVERLAY_MIN_ZOOM` on. Below it, the attribution says so. The POIs
//! of the track of the view show as small dots. After Enter on a POI, the map shows the box of
//! `FOCUS_M` around it, with the POI in the centre. The zoom and the pan of `app::zoom` change
//! the picture, not the braille map.

mod braille;
mod legend;
mod tiles;

use std::time::Instant;

use ratatui::{
    Frame,
    buffer::Buffer,
    layout::{Margin, Rect},
    style::Color,
    widgets::Paragraph,
};

use crate::{
    areas::{
        bfn,
        corridor::{self, METRES_PER_DEGREE},
    },
    chart::{fit::Fit, track::Viewport},
    map::{
        self, MapSpec, Pin, Stroke,
        layer::OVERLAY_MIN_ZOOM,
        render::NO_NIGHT_COLOR,
        tiles::{MAX_ZOOM, MapFrame},
    },
    model::{Adventure, Coordinate, TrackKind},
    tracks::shape::Shapes,
    tui::{
        frame::{self, lines::rule},
        pictures::PictureCache,
        routes::{
            app::{App, Drawn, View},
            draw::map::{
                braille::{draw_braille, draw_braille_pins},
                legend::Legend,
                tiles::{Credit, Sources, draw_tiles},
            },
        },
    },
};

/// The metres from the POI to each side of the box of the map after Enter on a POI.
const FOCUS_M: f64 = 1500.0;

/// The rows of the map that show when the column scrolls into it.
#[derive(Debug, Clone, Copy)]
pub(super) struct Window {
    /// The rows of the whole map, with the attribution and the rule.
    pub(super) rows: u16,
    /// The rows of the map above the pane.
    pub(super) cut: u16,
    /// The cells of the rows that show.
    pub(super) area: Rect,
}

/// Draws the rows of the map that `window` shows. The map draws whole into a buffer of its own,
/// and the rows in view go to the screen, so the braille dots and the texts scroll row by row.
/// Returns the attribution row of the tile map.
pub(super) fn draw_map(
    frame: &mut Frame<'_>,
    app: &mut App,
    pictures: &mut PictureCache,
    adventure: &Adventure,
    window: Window,
    year: i16,
) -> Option<Credit> {
    let whole = Rect {
        y: 0,
        height: window.rows,
        ..window.area
    };
    let screen = std::mem::replace(frame.buffer_mut(), Buffer::empty(whole));
    let credit = draw_whole(frame, app, pictures, adventure, (whole, window), year);
    let drawn = std::mem::replace(frame.buffer_mut(), screen);
    let buffer = frame.buffer_mut();
    for (row, y) in (window.cut..).zip(window.area.top()..window.area.bottom()) {
        for x in window.area.left()..window.area.right() {
            if let (Some(from), Some(to)) = (drawn.cell((x, row)), buffer.cell_mut((x, y))) {
                *to = from.clone();
            }
        }
    }
    credit
}

/// Draws the box, the tracks in it and the rule under it into `area`, the whole map. An area of
/// fewer than 3 rows draws nothing. With pictures, it returns the attribution row. `year` is the
/// year of the data of basemap.de in its attribution.
fn draw_whole(
    frame: &mut Frame<'_>,
    app: &mut App,
    pictures: &mut PictureCache,
    adventure: &Adventure,
    (area, window): (Rect, Window),
    year: i16,
) -> Option<Credit> {
    if area.height < 3 || area.width < 3 {
        return None;
    }
    rule(
        frame.buffer_mut(),
        Rect {
            y: area.bottom() - 1,
            height: 1,
            ..area
        },
    );
    let inner = Rect {
        height: area.height - 1,
        ..area
    };
    let text = inner.inner(Margin::new(1, 0));
    let Some(shapes) = app.shapes.get(&adventure.id) else {
        frame.render_widget(Paragraph::new(LOADING).style(frame::note()), text);
        return None;
    };
    let Some((south_west, north_east)) = app
        .focus_of(adventure.id)
        .map(|focus| around(focus.at))
        .or_else(|| bounds(adventure))
    else {
        let note = "No track yet. `glisr route import <file.gpx>` adds one.";
        frame.render_widget(Paragraph::new(note).style(frame::note()), text);
        return None;
    };
    let strokes = strokes(app, adventure, shapes);
    let pins = pins(app, adventure);
    let cell = pictures.cell_size();
    let fit = Fit::new(
        south_west,
        north_east,
        (inner.width, inner.height),
        (cell.width, cell.height),
    )?;
    let wanted = app.area_overlay && bfn::touches_germany((south_west, north_east));
    let pois = !pins.is_empty();
    let mut credit = None;
    if pictures.shows_pictures() {
        let size = map::picture_size((inner.width, inner.height), (cell.width, cell.height));
        let anchor = Coordinate {
            latitude: f64::midpoint(south_west.latitude, north_east.latitude),
            longitude: f64::midpoint(south_west.longitude, north_east.longitude),
        };
        let map_frame = MapFrame::fit(&fit, anchor, size)
            .map(|fitted| view_frame(app, fitted, (inner, window), (cell.width, cell.height)));
        let low = map_frame.is_some_and(|map_frame| map_frame.zoom < OVERLAY_MIN_ZOOM);
        let overlay = wanted && !low && !app.map.overlay_waits(Instant::now());
        let spec = map_frame.map(|map_frame| MapSpec {
            adventure: adventure.id,
            layer: adventure.map_layer,
            frame: map_frame,
            strokes: strokes.clone(),
            overlay,
            pins: pins.clone(),
        });
        let sources = Sources::of(app, adventure, overlay, wanted && low);
        // The legend names only the overlay that the picture shows.
        let legend = Legend::new(app.legend, pois, overlay);
        if let Some(spec) = spec {
            let (shown, row) = draw_tiles(app, pictures, spec, (area.width, year, sources, legend));
            credit = Some(row);
            if shown {
                return credit;
            }
        }
    }
    let Some(shapes) = app.shapes.get(&adventure.id) else {
        return credit;
    };
    // While the tiles load, the braille map shows the box of the zoom and the pan.
    let (south_west, north_east) = zoomed_box(app).unwrap_or((south_west, north_east));
    let Some(viewport) = Viewport::fit(
        south_west,
        north_east,
        (inner.width, inner.height),
        (cell.width, cell.height),
    ) else {
        return credit;
    };
    draw_braille(frame, shapes, &strokes, viewport, inner);
    draw_braille_pins(frame, &pins, viewport, inner);
    let last = Rect {
        y: inner.bottom() - 1,
        height: 1,
        ..inner
    };
    Legend::new(app.legend, pois, false).draw(frame, last);
    credit
}

/// The frame of the picture: the fit of the tracks with the zoom and the centre of the view,
/// and the margin around the box. Keeps the place of the box in `app.map_view.drawn` for the
/// crop and the mouse. `inner` is the box in the whole map, and `window` the rows in view.
fn view_frame(
    app: &mut App,
    fitted: MapFrame,
    (inner, window): (Rect, Window),
    cell: (u16, u16),
) -> MapFrame {
    let view = &mut app.map_view;
    let steps = view.steps.min(MAX_ZOOM.saturating_sub(fitted.zoom));
    let centre = view.centre.unwrap_or_else(|| fitted.centre_share());
    let zoom = fitted.zoom + steps;
    let boxed = MapFrame::around(centre, zoom, fitted.scale, (fitted.width, fitted.height));
    let margin = map::capped_margin(&boxed, (inner.width, inner.height), cell);
    let grown = (inner.width + 2 * margin.0, inner.height + 2 * margin.1);
    // The rows of the box in view: the window without the rows above it and the rows below the box.
    let first = window.cut.max(inner.y);
    let last = (window.cut + window.area.height).min(inner.bottom());
    let top = i32::from(window.area.y) - i32::from(window.cut);
    view.drawn = Some(Drawn {
        frame: boxed,
        fit_zoom: fitted.zoom,
        origin: (i32::from(inner.x), top + i32::from(inner.y)),
        cells: (inner.width, inner.height),
        visible: Rect {
            y: window.area.y + first.saturating_sub(window.cut),
            height: last.saturating_sub(first),
            ..inner
        },
        margin,
    });
    MapFrame::around(centre, zoom, fitted.scale, map::picture_size(grown, cell))
}

/// The south-west and the north-east corner of the box of the tile map after a zoom or a pan.
/// `None` for the fit of the tracks and without a tile map.
fn zoomed_box(app: &App) -> Option<(Coordinate, Coordinate)> {
    let view = &app.map_view;
    if view.steps == 0 && view.centre.is_none() {
        return None;
    }
    let frame = &view.drawn.as_ref()?.frame;
    let (width, height) = (f64::from(frame.width), f64::from(frame.height));
    Some((
        frame.coordinate_at((0.0, height)),
        frame.coordinate_at((width, 0.0)),
    ))
}

/// The POIs of the track of the view on the map.
fn pins(app: &App, adventure: &Adventure) -> Vec<Pin> {
    let focused = app
        .focus_of(adventure.id)
        .map(|focus| focus.osm_id.as_str());
    app.shown_pois(adventure)
        .map_or(&[][..], |(_, pois)| pois)
        .iter()
        .map(|poi| Pin {
            at: poi.at,
            focused: focused == Some(poi.osm_id.as_str()),
        })
        .collect()
}

/// The box of `FOCUS_M` around a POI, so the POI sits in the centre of the map.
fn around(at: Coordinate) -> (Coordinate, Coordinate) {
    let latitude = FOCUS_M / METRES_PER_DEGREE;
    let longitude = latitude / at.latitude.to_radians().cos().max(0.01);
    (
        Coordinate {
            latitude: at.latitude - latitude,
            longitude: at.longitude - longitude,
        },
        Coordinate {
            latitude: at.latitude + latitude,
            longitude: at.longitude + longitude,
        },
    )
}

/// The colour of the "no night" mark in the list of the areas, the colour of its overlay.
pub(super) const fn no_night_color() -> Color {
    let [red, green, blue] = NO_NIGHT_COLOR;
    Color::Rgb(red, green, blue)
}

/// The tracks in the order of the draw: the other track first, so the track of the view covers
/// it. A track without a shape has no stroke.
fn strokes(app: &App, adventure: &Adventure, shapes: &Shapes) -> Vec<Stroke> {
    let top = app.top_track(adventure);
    let mut kinds = [TrackKind::Planned, TrackKind::Tracked];
    if top == Some(TrackKind::Planned) {
        kinds.reverse();
    }
    kinds
        .into_iter()
        .filter(|&kind| shapes.get(kind).is_some())
        .map(|kind| Stroke {
            kind,
            bright: app.view == View::Both || top == Some(kind),
            marked: top == Some(kind),
        })
        .collect()
}

/// The text of the map box and the profile while a background task loads the shapes.
pub(super) const LOADING: &str = "Loading the tracks…";

/// The text for a track whose file does not load.
pub(super) fn failure(kind: TrackKind, error: &str) -> String {
    format!("The {} track does not load: {error}", kind.key())
}

/// The box around both tracks, so the two tracks share one scale.
pub(in crate::tui::routes) fn bounds(adventure: &Adventure) -> Option<(Coordinate, Coordinate)> {
    joined(
        adventure
            .tracks
            .iter()
            .map(|track| (track.stats.south_west, track.stats.north_east)),
    )
}

/// The box around `boxes`. Each further box moves by whole turns to the copy of the world
/// nearest to the first box, so two tracks across the antimeridian keep a narrow box.
fn joined(
    boxes: impl Iterator<Item = (Coordinate, Coordinate)>,
) -> Option<(Coordinate, Coordinate)> {
    boxes.reduce(
        |(south_west, north_east), (other_south_west, other_north_east)| {
            let shift = corridor::near(other_south_west.longitude, south_west.longitude)
                - other_south_west.longitude;
            (
                Coordinate {
                    latitude: south_west.latitude.min(other_south_west.latitude),
                    longitude: south_west.longitude.min(other_south_west.longitude + shift),
                },
                Coordinate {
                    latitude: north_east.latitude.max(other_north_east.latitude),
                    longitude: north_east.longitude.max(other_north_east.longitude + shift),
                },
            )
        },
    )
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

    #[test]
    fn the_box_of_two_tracks_holds_both() {
        let boxes = [
            (at(50.0, 10.0), at(50.5, 11.0)),
            (at(49.5, 10.5), at(50.2, 12.0)),
        ];
        assert_eq!(
            joined(boxes.into_iter()),
            Some((at(49.5, 10.0), at(50.5, 12.0)))
        );
        assert_eq!(joined(std::iter::empty()), None);
    }

    #[test]
    fn two_tracks_across_the_antimeridian_keep_a_narrow_box() {
        // The plan goes to the east across the antimeridian, the recording to the west.
        let boxes = [
            (at(-16.1, 179.9), at(-16.0, 180.1)),
            (at(-16.2, -180.1), at(-16.0, -179.9)),
        ];
        let (south_west, north_east) = joined(boxes.into_iter()).unwrap();
        assert!(
            (south_west.longitude - 179.9).abs() < 1e-9,
            "{south_west:?}"
        );
        assert!(
            (north_east.longitude - 180.1).abs() < 1e-9,
            "{north_east:?}"
        );
        assert!((south_west.latitude + 16.2).abs() < 1e-9);
    }
}
