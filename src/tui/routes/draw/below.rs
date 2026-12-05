//! The contents of the boxes below the map: the elevation profile of the track of the view, the
//! protected areas along it, the transport, the forecast, the links, the packing list, the notes
//! and the post-trip notes, and the credit of the BfN.

use ratatui::{
    style::{Modifier, Style},
    text::{Line, Span},
};

use crate::{
    areas::bfn,
    chart::profile,
    model::{Adventure, AreaSource, TrackKind, Trip},
    tui::{
        frame::{self, display_width},
        routes::{
            app::App,
            draw::{
                map::{LOADING, failure, no_night_color},
                track_color as color,
            },
            format,
        },
        transport::format as transport_format,
    },
};

/// The rows of the elevation curve: 10 rows give 40 dot rows, so a climb of a few hundred
/// metres shows its steps, and the map above keeps most of the pane.
const PROFILE_ROWS: usize = 10;

/// The fewest rows of the elevation curve, so its three labels each get their own row.
const PROFILE_MIN_ROWS: usize = 4;

/// The rows of the distance axis: the base line and the distances.
const AXIS_ROWS: usize = 2;

/// The stroke before the name of the track, in the colour of its curve.
const LEGEND_STROKE: &str = "━━ ";

/// The narrowest column of the grid of boxes, with its borders. A narrower pane stands the
/// boxes of the grid in one column.
pub(super) const SIDE_MIN_WIDTH: usize = 44;

/// The rows of the elevation curve when `below` rows show below the map without a scroll and
/// the legend takes `legend` rows: `PROFILE_ROWS`, or fewer, so the profile fits, but
/// `PROFILE_MIN_ROWS` at least.
pub(super) fn profile_rows(below: usize, legend: usize) -> usize {
    below
        .saturating_sub(legend + AXIS_ROWS)
        .clamp(PROFILE_MIN_ROWS, PROFILE_ROWS)
}

/// The rows that the profile below the map wants in `width` columns: all rows with
/// `PROFILE_ROWS` rows of curve, and the fewest rows with `PROFILE_MIN_ROWS`. Without a track
/// of the view, the profile is one line of text.
pub(super) fn profile_reserve(app: &App, adventure: &Adventure, width: usize) -> (usize, usize) {
    let Some(kind) = app.top_track(adventure) else {
        return (1, 1);
    };
    let legend = legend(adventure, kind, Style::new(), width).len();
    (
        legend + PROFILE_ROWS + AXIS_ROWS,
        legend + PROFILE_MIN_ROWS + AXIS_ROWS,
    )
}

/// `true` when the column ends with the credit of the BfN: the GeoNutzV of the BfN data asks
/// for it while areas of the BfN show.
pub(super) fn bfn_credit(app: &App, adventure: &Adventure) -> bool {
    app.shown_areas(adventure)
        .is_some_and(|(_, areas)| areas.iter().any(|area| area.source == AreaSource::Bfn))
}

/// The line of the credit of the BfN.
pub(super) fn bfn_line() -> Line<'static> {
    Line::from(Span::styled(bfn::attribution(), frame::note()))
}

/// A text of the user in `width` columns, or "none" for an empty text.
pub(super) fn note_lines(text: &str, width: usize) -> Vec<Line<'static>> {
    or_none(text_lines(text, width), "none")
}

/// The URL of each link, without its label. The label stays in the store and in the prompt.
pub(super) fn link_lines(adventure: &Adventure) -> Vec<Line<'static>> {
    let urls = adventure
        .links
        .iter()
        .map(|link| Line::from(link.url.clone()))
        .collect();
    or_none(urls, "none")
}

/// The linked packing list with its base weight.
pub(super) fn packing_lines(app: &App, adventure: &Adventure) -> Vec<Line<'static>> {
    let Some(list) = app.packing_list(adventure) else {
        return vec![Line::from(Span::styled("No packing list", frame::note()))];
    };
    vec![Line::from(vec![
        Span::raw(list.name.clone()),
        Span::styled(format!(" · base {}", list.base), frame::note()),
    ])]
}

/// The forecast of the adventure. A stub until the forecast of the Routes tab comes.
pub(super) fn forecast_lines() -> Vec<Line<'static>> {
    vec![Line::from(Span::styled("No forecast yet", frame::note()))]
}

/// The indent of the stops under the departure of a way that does not fit one line.
const WAY_INDENT: &str = "       ";

/// One line for the way there and one for the way back in `width` cells: the departure, the
/// first stop, the last stop and the changes. A way that does not fit puts its stops on the
/// lines below its departure.
pub(super) fn transport_lines(
    app: &App,
    adventure: &Adventure,
    width: usize,
) -> Vec<Line<'static>> {
    let Some(transport) = app.transport(adventure.id) else {
        return vec![Line::from(Span::styled("No transport", frame::note()))];
    };
    let mut lines = way_lines("there", &transport.there, app, width);
    match &transport.back {
        Some(trip) => lines.extend(way_lines("back ", trip, app, width)),
        None => lines.push(Line::from(Span::styled("back   none", frame::note()))),
    }
    lines
}

/// One way of a transport: `there  Mon 18 May 06:12  Ashford → Fernhill · 1 transfer`. The
/// stops are those of the first and the last ride, or the places of the search without a ride.
/// In fewer than `width` cells, the stops wrap under the departure and the changes.
fn way_lines(word: &str, trip: &Trip, app: &App, width: usize) -> Vec<Line<'static>> {
    let itinerary = &trip.itinerary;
    let first = itinerary
        .rides()
        .next()
        .map_or(trip.origin.as_str(), |leg| leg.from.name.as_str());
    let last = itinerary
        .rides()
        .last()
        .map_or(trip.destination.as_str(), |leg| leg.to.name.as_str());
    let departure = format!(
        "{word}  {}",
        transport_format::departure(itinerary.departure, &app.zone)
    );
    let stops = format!("{first} → {last}");
    let changes = Span::styled(
        format!(" · {}", transport_format::transfers(itinerary.transfers)),
        frame::note(),
    );
    let whole =
        display_width(&departure) + 2 + display_width(&stops) + display_width(&changes.content);
    if whole <= width {
        return vec![Line::from(vec![
            Span::raw(format!("{departure}  ")),
            Span::raw(stops),
            changes,
        ])];
    }
    let mut lines = vec![Line::from(vec![Span::raw(departure), changes])];
    lines.extend(
        text_lines(&stops, width.saturating_sub(WAY_INDENT.len()))
            .into_iter()
            .map(|line| Line::from(format!("{WAY_INDENT}{line}"))),
    );
    lines
}

/// `lines`, or one line with `none` in the style of a note.
fn or_none(lines: Vec<Line<'static>>, none: &'static str) -> Vec<Line<'static>> {
    if lines.is_empty() {
        vec![Line::from(Span::styled(none, frame::note()))]
    } else {
        lines
    }
}

/// The sections of the protected areas along the track of the view: the km, the class, the
/// name and the "no night" mark. The state of the fetch follows: a running fetch, an error or
/// the note of a part that did not load.
pub(super) fn area_lines(app: &App, adventure: &Adventure, width: usize) -> Vec<Line<'static>> {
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
        .fg(no_night_color())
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
    lines
}

/// The profile of the track of the view in `width` columns: the legend, then the curve with the
/// elevation axis at the left and the distance axis under it. The profile fits the `below`
/// rows, within the bounds of `profile_rows`.
pub(super) fn profile_lines(
    app: &App,
    adventure: &Adventure,
    width: usize,
    below: usize,
) -> Vec<Line<'static>> {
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
    let style = Style::new().fg(color(kind));
    let mut lines = legend(adventure, kind, style, width);
    let rows = profile_rows(below, lines.len());
    let Some(chart) = profile::chart(series, width, rows) else {
        let text = format!("The {} track has no elevations.", kind.key());
        return vec![Line::from(Span::styled(text, frame::note()))];
    };
    let axis = frame::dim();
    lines.extend(
        chart
            .axis
            .into_iter()
            .zip(chart.curve)
            .map(|(label, curve)| {
                Line::from(vec![Span::styled(label, axis), Span::styled(curve, style)])
            }),
    );
    lines.push(Line::from(Span::styled(chart.base, axis)));
    lines.push(Line::from(Span::styled(chart.distances, axis)));
    lines
}

/// The legend of the profile in `width` columns: a stroke in the colour of the track, the name
/// of the track, the ascent and the descent, and the lowest and the highest point. The samples
/// of the curve can miss a peak, so the numbers come from the stats. If the legend does not fit
/// one line, the numbers go to a second line.
fn legend(
    adventure: &Adventure,
    kind: TrackKind,
    style: Style,
    width: usize,
) -> Vec<Line<'static>> {
    let stats = adventure.track(kind).map(|track| track.stats);
    let climbs = stats.map(|stats| format!("↑ {} m ↓ {} m", stats.ascent_m, stats.descent_m));
    let heights = stats
        .and_then(|stats| Some((stats.lowest_m?, stats.highest_m?)))
        .map(|(lowest, highest)| format!("{lowest}–{highest} m"));
    let numbers: Vec<String> = climbs.into_iter().chain(heights).collect();
    let numbers = numbers.join(" · ");
    let name = format!("Elevation of the {} track", kind.key());
    let stroke = Span::styled(LEGEND_STROKE, style);
    if numbers.is_empty() {
        return vec![Line::from(vec![
            stroke,
            Span::styled(name, frame::heading()),
        ])];
    }
    let one_line = format!("{name} · {numbers}");
    if display_width(LEGEND_STROKE) + display_width(&one_line) <= width {
        return vec![Line::from(vec![
            stroke,
            Span::styled(one_line, frame::heading()),
        ])];
    }
    let indent = " ".repeat(display_width(LEGEND_STROKE));
    vec![
        Line::from(vec![stroke, Span::styled(name, frame::heading())]),
        Line::from(Span::styled(format!("{indent}{numbers}"), frame::heading())),
    ]
}

/// A text of the user, wrapped at the spaces to `width` columns. A word longer than the width
/// keeps its own line. An empty text has no lines.
pub(super) fn text_lines(text: &str, width: usize) -> Vec<Line<'static>> {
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
