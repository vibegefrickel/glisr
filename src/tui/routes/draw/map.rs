//! The map box with the tracks, and the lines below the map: the elevation profile of the track
//! of the view, the notes, the post-trip notes and the links.
//!
//! In a terminal with the Kitty graphics protocol, the box shows the picture of the tiles with
//! the tracks, and the row below the box shows the attribution of the layer. Until the picture
//! comes, and in a terminal without pictures, the box shows the tracks in braille dots.
//!
//! The map draws the track of the view on top. In the views "planned" and "tracked", the other
//! track is dim. The view "both" draws both tracks in their colours.

use ratatui::{
    Frame,
    layout::{Position, Rect},
    style::Style,
    text::{Line, Span},
    widgets::{Block, Paragraph},
};

use crate::{
    chart::{
        braille::{self, braille},
        profile,
        track::Viewport,
    },
    map::{self, MapSpec, Stroke, layer, tiles::MapFrame},
    model::{Adventure, Coordinate, TrackKind},
    tracks::shape::Shapes,
    tui::{
        frame::{self, display_width},
        pictures::PictureCache,
        routes::{
            app::{App, View},
            draw::track_color as color,
        },
    },
};

/// The rows of the elevation profile.
const PROFILE_ROWS: usize = 4;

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
    let Some((south_west, north_east)) = bounds(adventure) else {
        let note = "No track yet. `glisr route import <file.gpx>` adds one.";
        frame.render_widget(Paragraph::new(note).style(frame::note()), inner);
        return;
    };
    let strokes = strokes(app, adventure, shapes);
    if with_tiles {
        let credit = Rect {
            y: area.bottom() - 1,
            height: 1,
            ..area
        };
        let cell = pictures.cell_size();
        let size = map::picture_size((inner.width, inner.height), (cell.width, cell.height));
        let spec =
            MapFrame::fit(south_west, north_east, size, map::MARGIN).map(|map_frame| MapSpec {
                adventure: adventure.id,
                layer: adventure.map_layer,
                frame: map_frame,
                strokes: strokes.clone(),
            });
        if let Some(spec) = spec
            && draw_tiles(frame, app, pictures, spec, (inner, credit, year))
        {
            return;
        }
    }
    let Some(shapes) = app.shapes.get(&adventure.id) else {
        return;
    };
    draw_braille(frame, shapes, &strokes, (south_west, north_east), inner);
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

/// Places the picture of `spec` on the box, with the attribution in the row below. Without the
/// picture, the row says why. The app keeps `spec` as the wanted picture. `true` when the
/// picture shows.
fn draw_tiles(
    frame: &mut Frame<'_>,
    app: &mut App,
    pictures: &mut PictureCache,
    spec: MapSpec,
    (inner, credit, year): (Rect, Rect, i16),
) -> bool {
    let layer = spec.layer;
    let width = usize::from(credit.width.saturating_sub(1));
    let shown = app.map.shown.as_ref() == Some(&spec) && pictures.place_map(inner);
    let text = if shown {
        layer::attribution(layer, width, year)
    } else if let Some(error) = app.map.error_of(&spec) {
        format!("The {} tiles do not load: {error}", layer.name())
    } else {
        format!("Loading the {} tiles…", layer.name())
    };
    frame.render_widget(
        Paragraph::new(text).style(frame::note()),
        Rect {
            x: credit.x + 1,
            width: credit.width.saturating_sub(1),
            ..credit
        },
    );
    // The session decides if the picture needs a task: a picture with gaps loads again later.
    app.map.wanted = Some(spec);
    shown
}

/// The tracks in braille dots: the map without pictures, and until the picture comes. A track
/// that does not load shows its error in the box.
fn draw_braille(
    frame: &mut Frame<'_>,
    shapes: &Shapes,
    strokes: &[Stroke],
    (south_west, north_east): (Coordinate, Coordinate),
    inner: Rect,
) {
    let Some(viewport) = Viewport::fit(
        south_west,
        north_east,
        usize::from(inner.width),
        usize::from(inner.height),
    ) else {
        return;
    };
    let errors: Vec<Line<'static>> = [TrackKind::Planned, TrackKind::Tracked]
        .into_iter()
        .filter_map(|kind| shapes.error(kind).map(|error| (kind, error)))
        .map(|(kind, error)| Line::from(Span::styled(failure(kind, error), frame::note())))
        .collect();
    let buffer = frame.buffer_mut();
    for stroke in strokes {
        let Some(shape) = shapes.get(stroke.kind) else {
            continue;
        };
        let style = if stroke.bright {
            Style::new().fg(color(stroke.kind))
        } else {
            frame::dim()
        };
        for (row, bits) in viewport.cells(&shape.lines).iter().enumerate() {
            for (column, &dots) in bits.iter().enumerate() {
                if dots == 0 {
                    continue;
                }
                let position = Position::new(
                    inner.x + tuilibr::cells::to_u16(column),
                    inner.y + tuilibr::cells::to_u16(row),
                );
                if let Some(cell) = buffer.cell_mut(position) {
                    cell.set_char(braille(dots)).set_style(style);
                }
            }
        }
    }
    frame.render_widget(Paragraph::new(errors), inner);
}

/// The text of the map box and the profile while a background task loads the shapes.
const LOADING: &str = "Loading the tracks…";

/// The text for a track whose file does not load.
fn failure(kind: TrackKind, error: &str) -> String {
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

/// The lines below the map in `width` columns, and the line of each stop of the cursor, in the
/// order of `stops`: the heading of the notes, of the post-trip notes and of the links, then
/// each link.
pub(super) fn below_lines(
    app: &App,
    adventure: &Adventure,
    width: usize,
) -> (Vec<Line<'static>>, Vec<usize>) {
    let mut lines = profile_lines(app, adventure, width);
    let mut stops = Vec::new();
    let links: Vec<Line<'static>> = adventure
        .links
        .iter()
        .map(|link| {
            Line::from(vec![
                Span::raw(format!("{}  ", link.shown_label())),
                Span::styled(link.url.clone(), frame::note()),
            ])
        })
        .collect();
    let sections = [
        ("Notes", text_lines(&adventure.notes, width), false),
        (
            "Post-trip notes",
            text_lines(&adventure.post_notes, width),
            false,
        ),
        ("Links", links, true),
    ];
    for (title, body, each_line_stops) in sections {
        if !lines.is_empty() {
            lines.push(Line::default());
        }
        stops.push(lines.len());
        lines.push(Line::from(Span::styled(title, frame::heading())));
        if body.is_empty() {
            lines.push(Line::from(Span::styled("none", frame::note())));
            continue;
        }
        if each_line_stops {
            stops.extend(lines.len()..lines.len() + body.len());
        }
        lines.extend(body);
    }
    (lines, stops)
}

/// The heading of the profile with the heights, and the braille curve of the track of the view.
fn profile_lines(app: &App, adventure: &Adventure, width: usize) -> Vec<Line<'static>> {
    let Some(kind) = app.top_track(adventure) else {
        let text = if adventure.tracks.is_empty() {
            "No track yet.".to_owned()
        } else {
            format!("No {} track. Tab shows the other track.", app.view.name())
        };
        return vec![Line::from(Span::styled(text, frame::note()))];
    };
    let Some(shapes) = app.shapes.get(&adventure.id) else {
        return vec![Line::from(Span::styled(LOADING, frame::note()))];
    };
    if let Some(error) = shapes.error(kind) {
        let text = failure(kind, error);
        return vec![Line::from(Span::styled(text, frame::note()))];
    }
    let series = shapes
        .get(kind)
        .map_or(&[][..], |shape| shape.series.as_slice());
    let curve = profile::sample(series, width * 2).and_then(|values| {
        let range = profile::range(&values)?;
        Some(braille::curve(&values, range, width, PROFILE_ROWS))
    });
    let Some(rows) = curve else {
        let text = format!("The {} track has no elevations.", kind.key());
        return vec![Line::from(Span::styled(text, frame::note()))];
    };
    // The samples of the curve can miss a peak, so the heights come from the stats.
    let stats = adventure.track(kind).map(|track| track.stats);
    let heights = stats
        .and_then(|stats| Some((stats.lowest_m?, stats.highest_m?)))
        .map_or_else(String::new, |(lowest, highest)| {
            format!(" · {lowest}–{highest} m")
        });
    let heading = format!("Elevation of the {} track{heights}", kind.key());
    let style = Style::new().fg(color(kind));
    std::iter::once(Line::from(Span::styled(heading, frame::heading())))
        .chain(
            rows.into_iter()
                .map(|row| Line::from(Span::styled(row, style))),
        )
        .collect()
}

/// A text of the user, wrapped at the spaces to `width` columns. A word longer than the width
/// keeps its own line. An empty text has no lines.
fn text_lines(text: &str, width: usize) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    for paragraph in text.lines() {
        let mut line = String::new();
        for word in paragraph.split_whitespace() {
            if !line.is_empty() && display_width(&line) + 1 + display_width(word) > width {
                lines.push(Line::from(std::mem::take(&mut line)));
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
        lines.push(Line::from(line));
    }
    while lines.last().is_some_and(|line| line.width() == 0) {
        lines.pop();
    }
    lines
}
