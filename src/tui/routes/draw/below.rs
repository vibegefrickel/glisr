//! The contents of the boxes below the map: the elevation profile of the track on top, the
//! protected areas along it, the transport, the forecast, the links, the packing list, the notes
//! and the post-trip notes.

use ratatui::{
    style::{Color, Modifier, Style},
    text::{Line, Span},
};

use crate::{
    chart::profile,
    model::{Adventure, TrackKind, Trip},
    tracks::shape::Shape,
    tui::{
        frame::{self, display_width},
        routes::{
            app::{App, top_track},
            draw::{
                AREA_COLOR,
                map::{LOADING, failure},
                track_style,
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

/// The stroke before the numbers of a track, in the style of its curve.
const LEGEND_STROKE: &str = "━━ ";
/// The cells between the numbers of two tracks on one legend line.
const LEGEND_GAP: &str = "   ";
/// The empty braille cell of a curve.
const BLANK: char = '\u{2800}';

/// The line of the marker through the curves, as the line of the current time in Weather.
const MARKER_LINE: char = '┃';

/// The style of the marker of the profile, in the profile and on the map: red and bold, as the
/// line of the current time in Weather.
pub(in crate::tui::routes::draw) const fn marker_style() -> Style {
    Style::new().fg(Color::Red).add_modifier(Modifier::BOLD)
}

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
/// `PROFILE_ROWS` rows of curve, and the fewest rows with `PROFILE_MIN_ROWS`. Without a track,
/// the profile is one line of text.
pub(super) fn profile_reserve(adventure: &Adventure, width: usize) -> (usize, usize) {
    let kinds: Vec<TrackKind> = TrackKind::ALL
        .into_iter()
        .filter(|&kind| adventure.track(kind).is_some())
        .collect();
    if kinds.is_empty() {
        return (1, 1);
    }
    let legend = legend(adventure, &kinds, width).len();
    (
        legend + PROFILE_ROWS + AXIS_ROWS,
        legend + PROFILE_MIN_ROWS + AXIS_ROWS,
    )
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

/// The indent of the stops under the departure of a way that does not fit one line.
const WAY_INDENT: &str = "   ";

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
    let mut lines = way_lines("⇒", &transport.there, app, width);
    match &transport.back {
        Some(trip) => lines.extend(way_lines("⇐", trip, app, width)),
        None => lines.push(Line::from(Span::styled("⇐  none", frame::note()))),
    }
    lines
}

/// One way of a transport: `⇒  Mon 18 May 06:12  Ashford → Fernhill · 1 transfer`, with `⇐`
/// for the way back. The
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

/// The sections of the protected areas along the track on top: the km, the class, the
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
    let mark = Style::new().fg(AREA_COLOR).add_modifier(Modifier::BOLD);
    let ranges: Vec<String> = areas
        .iter()
        .map(|area| format!("{}—{}km", short_km(area.from_m), short_km(area.to_m)))
        .collect();
    // The ranges align right at their `km`.
    let range_width = ranges
        .iter()
        .map(|range| display_width(range))
        .max()
        .unwrap_or(0);
    let mut lines: Vec<Line<'static>> = areas
        .iter()
        .zip(ranges)
        .map(|(area, range)| {
            let mut spans = vec![
                Span::raw(format!(
                    "{range:>range_width$}  {:<4}  ",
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

/// Metres as km with one decimal, without a `.0`: `4`, `16.2`, `18`.
fn short_km(metres: u32) -> String {
    let km = format!("{:.1}", f64::from(metres) / 1000.0);
    km.strip_suffix(".0")
        .map_or_else(|| km.clone(), str::to_owned)
}

/// The profile in `width` columns: the legend, then the curve of each track with the elevation
/// axis at the left and the distance axis under it. The tracked track draws over the dimmed
/// planned track. The profile fits the `below` rows, within the bounds of `profile_rows`. After a
/// zoom or a pan of the tile map, it shows the part inside the box (`zoomed_chart`).
pub(super) fn profile_lines(
    app: &App,
    adventure: &Adventure,
    width: usize,
    below: usize,
) -> Vec<Line<'static>> {
    let Some(top) = top_track(adventure) else {
        return vec![Line::from(Span::styled("No track yet.", frame::note()))];
    };
    let Some(shapes) = app.shapes.get(&adventure.id) else {
        return vec![Line::from(Span::styled(LOADING, frame::note()))];
    };
    if let Some(error) = shapes.error(top) {
        let text = failure(top, error);
        return vec![Line::from(Span::styled(text, frame::note()))];
    }
    let kinds: Vec<TrackKind> = TrackKind::ALL
        .into_iter()
        .filter(|&kind| adventure.track(kind).is_some() && shapes.get(kind).is_some())
        .collect();
    let shown: Vec<&Shape> = kinds.iter().filter_map(|&kind| shapes.get(kind)).collect();
    let mut lines = legend(adventure, &kinds, width);
    // The line of the marker counts in the rows of the profile, so the box keeps its height.
    let marker = app.marker().map(f64::from);
    if let Some(metres) = marker {
        let series = shapes
            .get(top)
            .map_or(&[][..], |shape| shape.series.as_slice());
        lines.push(marker_line(metres, profile::at(series, metres)));
    }
    let cut = zoomed_chart(app, &shown, &lines, (width, below));
    let chart = if let Some((legend, chart)) = cut {
        lines = legend;
        chart
    } else {
        let series: Vec<&[(f64, f64)]> =
            shown.iter().map(|shape| shape.series.as_slice()).collect();
        let rows = profile_rows(below, lines.len());
        let Some(chart) = profile::chart(&series, width, rows) else {
            let text = format!("The {} track has no elevations.", top.key());
            return vec![Line::from(Span::styled(text, frame::note()))];
        };
        chart
    };
    let styles: Vec<Style> = kinds
        .iter()
        .map(|&kind| track_style(kind, kind == top))
        .collect();
    let column = marker.and_then(|metres| chart.column(metres));
    let axis = frame::dim();
    lines.extend(chart.axis.into_iter().enumerate().map(|(row, label)| {
        let mut spans = vec![Span::styled(label, axis)];
        spans.extend(curve_spans(&chart.curves, row, &styles, column));
        Line::from(spans)
    }));
    lines.push(Line::from(Span::styled(chart.base, axis)));
    lines.push(Line::from(Span::styled(chart.distances, axis)));
    lines
}

/// The profile of the part of each track inside the box of the zoomed or panned map, with the
/// shown range at the end of `legend`: `km 12.0–18.4`. Each track keeps its own distances, so
/// the curves stay aligned as at the fit. `None` at the fit, without a track point inside the
/// box, and when the parts do not give a curve.
fn zoomed_chart(
    app: &App,
    shown: &[&Shape],
    legend: &[Line<'static>],
    (width, below): (usize, usize),
) -> Option<(Vec<Line<'static>>, profile::Chart)> {
    let spans: Vec<Option<(f64, f64)>> = shown
        .iter()
        .map(|shape| app.map_view.track_span(&shape.lines))
        .collect();
    if spans.iter().all(Option::is_none) {
        return None;
    }
    let series: Vec<&[(f64, f64)]> = shown
        .iter()
        .zip(spans)
        .map(|(shape, span)| span.map_or(&[][..], |span| profile::cut(&shape.series, span)))
        .collect();
    let (first, last) = profile::extent(&series)?;
    let range = format!("km {:.1}–{:.1}", first / 1000.0, last / 1000.0);
    let mut legend = legend.to_vec();
    match legend.last_mut() {
        Some(line) if line.width() + LEGEND_GAP.len() + display_width(&range) <= width => {
            line.push_span(Span::raw(LEGEND_GAP));
            line.push_span(Span::styled(range, frame::heading()));
        }
        _ => legend.push(Line::from(Span::styled(range, frame::heading()))),
    }
    let chart = profile::chart(&series, width, profile_rows(below, legend.len()))?;
    Some((legend, chart))
}

/// The line of the marker under the legend: its km and the elevation of the track there.
fn marker_line(metres: f64, elevation: Option<f64>) -> Line<'static> {
    let km = format!("{MARKER_LINE} km {:.1}", metres / 1000.0);
    let text = match elevation {
        Some(elevation) => format!("{km} · {elevation:.0} m"),
        None => km,
    };
    Line::from(Span::styled(text, marker_style()))
}

/// The row `row` of the `curves`, each cell from the last curve with a dot in it, in the style
/// of that curve. Braille has no alpha, so the later curve covers the earlier one. The column
/// `marker` gets the red line of the marker.
fn curve_spans(
    curves: &[Vec<String>],
    row: usize,
    styles: &[Style],
    marker: Option<usize>,
) -> Vec<Span<'static>> {
    let rows: Vec<Vec<char>> = curves
        .iter()
        .map(|curve| curve[row].chars().collect())
        .collect();
    let width = rows.first().map_or(0, Vec::len);
    let mut spans: Vec<(String, Style)> = Vec::new();
    for column in 0..width {
        let (cell, style) = rows
            .iter()
            .zip(styles)
            .rev()
            .map(|(cells, &style)| (cells[column], style))
            .find(|&(cell, _)| cell != BLANK)
            .unwrap_or((BLANK, Style::new()));
        let (cell, style) = if marker == Some(column) {
            (MARKER_LINE, marker_style())
        } else {
            (cell, style)
        };
        match spans.last_mut() {
            Some((text, last)) if *last == style => text.push(cell),
            _ => spans.push((cell.to_string(), style)),
        }
    }
    spans
        .into_iter()
        .map(|(text, style)| Span::styled(text, style))
        .collect()
}

/// The legend of the profile in `width` columns: for each track of `kinds` a stroke in its
/// style, the ascent and the descent, and the lowest and the highest point. The samples of the
/// curve can miss a peak, so the numbers come from the stats. When both tracks do not fit one
/// line, each track gets its own line.
fn legend(adventure: &Adventure, kinds: &[TrackKind], width: usize) -> Vec<Line<'static>> {
    let top = top_track(adventure);
    let parts: Vec<Vec<Span<'static>>> = kinds
        .iter()
        .filter_map(|&kind| {
            let stats = adventure.track(kind)?.stats;
            let climbs = format!("↑ {} m ↓ {} m", stats.ascent_m, stats.descent_m);
            let numbers = match (stats.lowest_m, stats.highest_m) {
                (Some(lowest), Some(highest)) => format!("{climbs} · {lowest}–{highest} m"),
                _ => climbs,
            };
            Some(vec![
                Span::styled(LEGEND_STROKE, track_style(kind, top == Some(kind))),
                Span::styled(numbers, frame::heading()),
            ])
        })
        .collect();
    let cells: usize = parts
        .iter()
        .flatten()
        .map(|span| display_width(&span.content))
        .sum::<usize>()
        + LEGEND_GAP.len() * parts.len().saturating_sub(1);
    if cells <= width {
        let mut spans = Vec::new();
        for (index, part) in parts.into_iter().enumerate() {
            if index > 0 {
                spans.push(Span::raw(LEGEND_GAP));
            }
            spans.extend(part);
        }
        return vec![Line::from(spans)];
    }
    parts.into_iter().map(Line::from).collect()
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

#[cfg(test)]
mod tests {
    use super::short_km;

    #[test]
    fn the_short_km_drop_a_zero_decimal() {
        assert_eq!(short_km(4_000), "4");
        assert_eq!(short_km(16_240), "16.2");
        assert_eq!(short_km(17_980), "18");
        assert_eq!(short_km(0), "0");
    }
}
