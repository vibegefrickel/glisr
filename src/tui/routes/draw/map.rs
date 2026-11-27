//! The map box with the tracks, and the lines below the map: the elevation profile of the track
//! of the view, the protected areas along it, the notes, the post-trip notes and the links.
//!
//! In a terminal with the Kitty graphics protocol, the box shows the picture of the tiles with
//! the tracks, and the row below the box shows the attribution of the layer. Until the picture
//! comes, and in a terminal without pictures, the box shows the tracks in braille dots. Both
//! share the fit of `chart::fit`, so a track sits at the same place in both.
//!
//! The map draws the track of the view on top. In the views "planned" and "tracked", the other
//! track is dim. The view "both" draws both tracks in their colours. After `ga`, the sections of
//! the protected areas along the track of the view show in the colour of their class, and the
//! picture gets the overlay of the BfN. The POIs of the track of the view show as small dots.
//! After Enter on a POI, the map shows the box of `FOCUS_M` around it, with the POI in the
//! centre.

use std::time::Instant;

use ratatui::{
    Frame,
    layout::{Position, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Paragraph},
};

use crate::{
    areas::{bfn, overpass, sections},
    chart::{
        braille::{self, braille},
        fit::Fit,
        profile,
        track::Viewport,
    },
    map::{
        self, MapSpec, Mark, Pin, Stroke, layer,
        render::{AREA_COLOR, NO_NIGHT_COLOR},
        tiles::MapFrame,
    },
    model::{Adventure, AreaSource, Coordinate, MapLayer, TrackKind},
    tracks::shape::Shapes,
    tui::{
        frame::{self, display_width},
        pictures::PictureCache,
        routes::{
            app::{App, View},
            draw::{pois, track_color as color},
            format,
        },
    },
};

/// The rows of the elevation profile.
const PROFILE_ROWS: usize = 4;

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
        let overlay = app.area_overlay
            && bfn::touches_germany((south_west, north_east))
            && !app.map.overlay_waits(Instant::now());
        let spec = MapFrame::fit(&fit, anchor, size).map(|map_frame| MapSpec {
            adventure: adventure.id,
            layer: adventure.map_layer,
            frame: map_frame,
            strokes: strokes.clone(),
            overlay,
            marks: marks.clone(),
            pins: pins.clone(),
        });
        let sources = Sources::of(app, adventure, overlay);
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

/// The POIs on the braille map: a `•` in the cell of each POI, a `◆` for the POI in the
/// centre.
fn draw_braille_pins(frame: &mut Frame<'_>, pins: &[Pin], viewport: Viewport, inner: Rect) {
    let buffer = frame.buffer_mut();
    for pin in pins {
        let (column, row) = viewport.cell(pin.at);
        let (Ok(column), Ok(row)) = (u16::try_from(column), u16::try_from(row)) else {
            continue;
        };
        if column >= inner.width || row >= inner.height {
            continue;
        }
        let position = Position::new(inner.x + column, inner.y + row);
        if let Some(cell) = buffer.cell_mut(position) {
            let symbol = if pin.focused { '◆' } else { '•' };
            cell.set_char(symbol).set_style(
                Style::new()
                    .fg(pois::POI_COLOR)
                    .add_modifier(Modifier::BOLD),
            );
        }
    }
}

/// The sources of the areas that the map shows, for the attribution.
#[derive(Debug, Clone, Copy, Default)]
struct Sources {
    bfn: bool,
    osm: bool,
}

impl Sources {
    /// The BfN with its overlay or its sections, OSM with its sections.
    fn of(app: &App, adventure: &Adventure, overlay: bool) -> Self {
        let shown = app
            .shown_areas(adventure)
            .map_or(&[][..], |(_, areas)| areas);
        let has = |source: AreaSource| shown.iter().any(|area| area.source == source);
        Self {
            bfn: overlay || has(AreaSource::Bfn),
            osm: has(AreaSource::Osm),
        }
    }
}

/// The attribution of the layer and of the areas that fits `width` columns: the full forms,
/// else the short forms. The OSM areas need no own text on a layer of OSM.
fn credit(layer: MapLayer, sources: Sources, width: usize, year: i16) -> String {
    let osm = sources.osm && layer == MapLayer::BasemapDe;
    let forms = [
        (bfn::attribution(), overpass::ATTRIBUTION.to_owned()),
        (bfn::short_attribution(), "© OSM contributors".to_owned()),
    ];
    let mut text = String::new();
    for (bfn_text, osm_text) in forms {
        let tail: String = [(sources.bfn, bfn_text), (osm, osm_text)]
            .into_iter()
            .filter(|(shown, _)| *shown)
            .flat_map(|(_, text)| [" · ".to_owned(), text])
            .collect();
        let room = width.saturating_sub(display_width(&tail));
        text = format!("{}{tail}", layer::attribution(layer, room, year));
        if display_width(&text) <= width {
            break;
        }
    }
    text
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
const fn mark_color(mark: &Mark) -> Color {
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

/// Places the picture of `spec` on the box, with the attribution in the row below. Without the
/// picture, the row says why. The app keeps `spec` as the wanted picture. `true` when the
/// picture shows.
fn draw_tiles(
    frame: &mut Frame<'_>,
    app: &mut App,
    pictures: &mut PictureCache,
    spec: MapSpec,
    (inner, credit, year, sources): (Rect, Rect, i16, Sources),
) -> bool {
    let layer = spec.layer;
    let width = usize::from(credit.width.saturating_sub(1));
    let shown = app.map.shown.as_ref() == Some(&spec) && pictures.place_map(inner);
    let text = if shown {
        self::credit(layer, sources, width, year)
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

/// The tracks in braille dots: the map without pictures, and until the picture comes. The
/// sections of the areas cover the track of the view in their colours. A track that does not
/// load shows its error in the box.
fn draw_braille(
    frame: &mut Frame<'_>,
    shapes: &Shapes,
    (strokes, marks): (&[Stroke], &[Mark]),
    viewport: Viewport,
    inner: Rect,
) {
    let errors: Vec<Line<'static>> = [TrackKind::Planned, TrackKind::Tracked]
        .into_iter()
        .filter_map(|kind| shapes.error(kind).map(|error| (kind, error)))
        .map(|(kind, error)| Line::from(Span::styled(failure(kind, error), frame::note())))
        .collect();
    let mut layers: Vec<(Vec<Vec<Coordinate>>, Style)> = Vec::new();
    for stroke in strokes {
        let Some(shape) = shapes.get(stroke.kind) else {
            continue;
        };
        let style = if stroke.bright {
            Style::new().fg(color(stroke.kind))
        } else {
            frame::dim()
        };
        layers.push((shape.lines.clone(), style));
    }
    for mark in marks {
        if let Some(shape) = shapes.get(mark.kind) {
            let pieces = sections::pieces(&shape.lines, &shape.metres, mark.from_m, mark.to_m);
            layers.push((pieces, Style::new().fg(mark_color(mark))));
        }
    }
    let buffer = frame.buffer_mut();
    for (lines, style) in layers {
        for (row, bits) in viewport.cells(&lines).iter().enumerate() {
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
/// order of `App::stops`: the heading of the areas, each POI, the heading of the notes, of the
/// post-trip notes and of the links, then each link.
pub(super) fn below_lines(
    app: &App,
    adventure: &Adventure,
    width: usize,
) -> (Vec<Line<'static>>, Vec<usize>) {
    let mut lines = profile_lines(app, adventure, width);
    let mut stops = Vec::new();
    if !lines.is_empty() {
        lines.push(Line::default());
    }
    stops.push(lines.len());
    lines.push(Line::from(Span::styled(
        "Protected areas",
        frame::heading(),
    )));
    lines.extend(area_lines(app, adventure, width));
    lines.push(Line::default());
    lines.push(Line::from(Span::styled(
        "Along the track",
        frame::heading(),
    )));
    let (count, pois) = pois::poi_lines(app, adventure, width, text_lines);
    stops.extend(lines.len()..lines.len() + count);
    lines.extend(pois);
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

/// The sections of the protected areas along the track of the view: the km, the class, the
/// name and the "no night" mark. The state of the fetch follows: a running fetch, an error or
/// the note of a part that did not load. With BfN data, the note of the BfN follows one time.
fn area_lines(app: &App, adventure: &Adventure, width: usize) -> Vec<Line<'static>> {
    let Some((kind, areas)) = app.shown_areas(adventure) else {
        let text = "No track, so no areas.";
        return vec![Line::from(Span::styled(text, frame::note()))];
    };
    let key = (adventure.id, kind);
    let mut state = Vec::new();
    if app.areas.loading == Some(key) {
        state.push("Fetching the protected areas…".to_owned());
    }
    if let Some(error) = app.areas.error_of(key) {
        state.push(format!(
            "The areas do not load: {error}. r fetches them again."
        ));
    }
    if let Some(text) = app.areas.note_of(key) {
        state.push(format!("{text} r fetches the areas again."));
    }
    if areas.is_empty() && state.is_empty() {
        state.push(if app.areas.asked.contains(&key) {
            "None along the track.".to_owned()
        } else {
            "Not fetched yet. r fetches them.".to_owned()
        });
    }
    let state: Vec<Line<'static>> = state
        .iter()
        .flat_map(|text| text_lines(text, width))
        .map(|line| line.style(frame::note()))
        .collect();
    if areas.is_empty() {
        return state;
    }
    let mark = Style::new()
        .fg(mark_color(&Mark {
            kind,
            from_m: 0,
            to_m: 0,
            no_night: true,
        }))
        .add_modifier(Modifier::BOLD);
    let mut lines: Vec<Line<'static>> = areas
        .iter()
        .map(|area| {
            let mut spans = vec![
                Span::raw(format!(
                    "km {:>5.1}–{:>5.1}  {:<4}  ",
                    f64::from(area.from_m) / 1000.0,
                    f64::from(area.to_m) / 1000.0,
                    area.class.short()
                )),
                Span::raw(area.name.clone()),
            ];
            if area.class.no_night() {
                spans.push(Span::styled("  no night", mark));
            }
            Line::from(spans)
        })
        .collect();
    lines.extend(state);
    if let Some(stats) = format::area_stats(areas) {
        lines.push(Line::from(Span::styled(
            format!("{stats} inside"),
            frame::note(),
        )));
    }
    if areas.iter().any(|area| area.source == AreaSource::Bfn) {
        let text = format!(
            "{}: not suitable for planning, the legal borders are in the portals of the states. The mark is no legal advice.",
            bfn::attribution()
        );
        lines.extend(
            text_lines(&text, width)
                .into_iter()
                .map(|line| line.style(frame::note())),
        );
    }
    lines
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
