//! The map box with the tracks of the adventure.
//!
//! The box has no frame. It takes the full width of the pane, and a rule under it divides it from
//! the lines below. In a terminal with the Kitty graphics protocol, the box shows the picture of
//! the tiles with the tracks, and the row above the rule shows the attribution of the layer.
//! Until the picture comes, and in a terminal without pictures, the box shows the tracks in
//! braille dots. Both share the fit of `chart::fit`, so a track sits at the same place in both.
//!
//! The map draws the track of the view on top. In the views "planned" and "tracked", the other
//! track is dim. The view "both" draws both tracks in their colours. Each track keeps its colour
//! along its whole length. After `ga`, the picture gets the overlay of the BfN with the
//! protected areas from zoom `OVERLAY_MIN_ZOOM` on. Below it, the attribution says so. The POIs
//! of the track of the view show as small dots. After Enter on a POI, the map shows the box of
//! `FOCUS_M` around it, with the POI in the centre.

mod braille;
mod legend;
mod tiles;

use std::time::Instant;

use ratatui::{
    Frame,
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
        self, MapSpec, Pin, Stroke, layer::OVERLAY_MIN_ZOOM, render::NO_NIGHT_COLOR,
        tiles::MapFrame,
    },
    model::{Adventure, Coordinate, TrackKind},
    tracks::shape::Shapes,
    tui::{
        frame::{self, lines::rule},
        pictures::PictureCache,
        routes::{
            app::{App, View},
            draw::map::{
                braille::{draw_braille, draw_braille_pins},
                legend::Legend,
                tiles::{Sources, draw_tiles},
            },
        },
    },
};

/// The metres from the POI to each side of the box of the map after Enter on a POI.
const FOCUS_M: f64 = 1500.0;

/// Draws the box, the tracks in it and the rule under it. An area of fewer than 3 rows draws
/// nothing. With pictures, the row above the rule holds the attribution. `year` is the year of
/// the data of basemap.de in its attribution.
pub(super) fn draw_map(
    frame: &mut Frame<'_>,
    app: &mut App,
    pictures: &mut PictureCache,
    adventure: &Adventure,
    area: Rect,
    year: i16,
) {
    if area.height < 3 || area.width < 3 {
        return;
    }
    let with_tiles = pictures.shows_pictures() && area.height > 3;
    rule(
        frame.buffer_mut(),
        Rect {
            y: area.bottom() - 1,
            height: 1,
            ..area
        },
    );
    let inner = Rect {
        height: area.height - 1 - u16::from(with_tiles),
        ..area
    };
    let text = inner.inner(Margin::new(1, 0));
    let Some(shapes) = app.shapes.get(&adventure.id) else {
        frame.render_widget(Paragraph::new(LOADING).style(frame::note()), text);
        return;
    };
    let Some((south_west, north_east)) = app
        .focus_of(adventure.id)
        .map(|focus| around(focus.at))
        .or_else(|| bounds(adventure))
    else {
        let note = "No track yet. `glisr route import <file.gpx>` adds one.";
        frame.render_widget(Paragraph::new(note).style(frame::note()), text);
        return;
    };
    let strokes = strokes(app, adventure, shapes);
    let pins = pins(app, adventure);
    let cell = pictures.cell_size();
    let Some(fit) = Fit::new(
        south_west,
        north_east,
        (inner.width, inner.height),
        (cell.width, cell.height),
    ) else {
        return;
    };
    let wanted = app.area_overlay && bfn::touches_germany((south_west, north_east));
    let pois = !pins.is_empty();
    if with_tiles {
        let credit = Rect {
            y: area.bottom() - 2,
            height: 1,
            ..area
        };
        let size = map::picture_size((inner.width, inner.height), (cell.width, cell.height));
        let anchor = Coordinate {
            latitude: f64::midpoint(south_west.latitude, north_east.latitude),
            longitude: f64::midpoint(south_west.longitude, north_east.longitude),
        };
        let map_frame = MapFrame::fit(&fit, anchor, size);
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
        if let Some(spec) = spec
            && draw_tiles(
                frame,
                app,
                pictures,
                spec,
                (inner, credit, year, sources, &legend),
            )
        {
            return;
        }
    }
    let Some(shapes) = app.shapes.get(&adventure.id) else {
        return;
    };
    let Some(viewport) = Viewport::fit(
        south_west,
        north_east,
        (inner.width, inner.height),
        (cell.width, cell.height),
    ) else {
        return;
    };
    draw_braille(frame, shapes, &strokes, viewport, inner);
    draw_braille_pins(frame, &pins, viewport, inner);
    let last = Rect {
        y: inner.bottom() - 1,
        height: 1,
        ..inner
    };
    Legend::new(app.legend, pois, false).draw(frame, last);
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
