//! The map box with the tracks of the adventure.
//!
//! In a terminal with the Kitty graphics protocol, the box shows the picture of the tiles with
//! the tracks, and the row below the box shows the attribution of the layer. Until the picture
//! comes, and in a terminal without pictures, the box shows the tracks in braille dots. Both
//! share the fit of `chart::fit`, so a track sits at the same place in both.
//!
//! The map draws the track of the view on top. In the views "planned" and "tracked", the other
//! track is dim. The view "both" draws both tracks in their colours. After `ga`, the sections of
//! the protected areas along the track of the view show in the colour of their class, and the
//! picture gets the overlay of the BfN from zoom `OVERLAY_MIN_ZOOM` on. Below it, the attribution
//! says so. The POIs of the track of the view show as small dots.
//! After Enter on a POI, the map shows the box of `FOCUS_M` around it, with the POI in the
//! centre.

mod braille;
mod tiles;

use std::time::Instant;

use ratatui::{
    Frame,
    layout::Rect,
    style::Color,
    widgets::{Block, Paragraph},
};

use crate::{
    areas::bfn,
    chart::{fit::Fit, track::Viewport},
    map::{
        self, MapSpec, Mark, Pin, Stroke,
        layer::OVERLAY_MIN_ZOOM,
        render::{AREA_COLOR, NO_NIGHT_COLOR},
        tiles::MapFrame,
    },
    model::{Adventure, Coordinate, TrackKind},
    tracks::shape::Shapes,
    tui::{
        frame,
        pictures::PictureCache,
        routes::{
            app::{App, View},
            draw::map::{
                braille::{draw_braille, draw_braille_pins},
                tiles::{Sources, draw_tiles},
            },
        },
    },
};

/// The metres from the POI to each side of the box of the map after Enter on a POI.
const FOCUS_M: f64 = 1500.0;

/// The metres per degree of latitude on the sphere of `geo::Haversine`.
const METRES_PER_DEGREE: f64 = 111_195.08;

/// Draws the box and the tracks in it. An area of fewer than 3 rows draws nothing. With
/// pictures, the last row of the area holds the attribution. `year` is the year of the data of
/// basemap.de in its attribution.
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
    let box_area = Rect {
        height: area.height - u16::from(with_tiles),
        ..area
    };
    let block = Block::bordered().border_style(frame::dim());
    let inner = block.inner(box_area);
    frame.render_widget(block, box_area);
    let Some(shapes) = app.shapes.get(&adventure.id) else {
        frame.render_widget(Paragraph::new(LOADING).style(frame::note()), inner);
        return;
    };
    let Some((south_west, north_east)) = app
        .focus_of(adventure.id)
        .map(|focus| around(focus.at))
        .or_else(|| bounds(adventure))
    else {
        let note = "No track yet. `glisr route import <file.gpx>` adds one.";
        frame.render_widget(Paragraph::new(note).style(frame::note()), inner);
        return;
    };
    let strokes = strokes(app, adventure, shapes);
    let marks = marks(app, adventure);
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
    if with_tiles {
        let credit = Rect {
            y: area.bottom() - 1,
            height: 1,
            ..area
        };
        let size = map::picture_size((inner.width, inner.height), (cell.width, cell.height));
        let anchor = Coordinate {
            latitude: f64::midpoint(south_west.latitude, north_east.latitude),
            longitude: f64::midpoint(south_west.longitude, north_east.longitude),
        };
        let map_frame = MapFrame::fit(&fit, anchor, size);
        let wanted = app.area_overlay && bfn::touches_germany((south_west, north_east));
        let low = map_frame.is_some_and(|map_frame| map_frame.zoom < OVERLAY_MIN_ZOOM);
        let overlay = wanted && !low && !app.map.overlay_waits(Instant::now());
        let spec = map_frame.map(|map_frame| MapSpec {
            adventure: adventure.id,
            layer: adventure.map_layer,
            frame: map_frame,
            strokes: strokes.clone(),
            overlay,
            marks: marks.clone(),
            pins: pins.clone(),
        });
        let sources = Sources::of(app, adventure, overlay, wanted && low);
        if let Some(spec) = spec
            && draw_tiles(frame, app, pictures, spec, (inner, credit, year, sources))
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
    draw_braille(frame, shapes, (&strokes, &marks), viewport, inner);
    draw_braille_pins(frame, &pins, viewport, inner);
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

/// The sections of the areas along the track of the view, after `ga`.
fn marks(app: &App, adventure: &Adventure) -> Vec<Mark> {
    if !app.area_overlay {
        return Vec::new();
    }
    let Some((kind, areas)) = app.shown_areas(adventure) else {
        return Vec::new();
    };
    areas
        .iter()
        .map(|area| Mark {
            kind,
            from_m: area.from_m,
            to_m: area.to_m,
            no_night: area.class.no_night(),
        })
        .collect()
}

/// The colour of a section of an area on the map.
pub(super) const fn mark_color(mark: &Mark) -> Color {
    let [red, green, blue] = if mark.no_night {
        NO_NIGHT_COLOR
    } else {
        AREA_COLOR
    };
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
fn bounds(adventure: &Adventure) -> Option<(Coordinate, Coordinate)> {
    adventure
        .tracks
        .iter()
        .map(|track| (track.stats.south_west, track.stats.north_east))
        .reduce(
            |(south_west, north_east), (other_south_west, other_north_east)| {
                (
                    Coordinate {
                        latitude: south_west.latitude.min(other_south_west.latitude),
                        longitude: south_west.longitude.min(other_south_west.longitude),
                    },
                    Coordinate {
                        latitude: north_east.latitude.max(other_north_east.latitude),
                        longitude: north_east.longitude.max(other_north_east.longitude),
                    },
                )
            },
        )
}
