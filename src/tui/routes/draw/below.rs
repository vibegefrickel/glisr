//! The lines below the map: the elevation profile of the track of the view, the protected areas
//! along it, the POIs, the notes, the post-trip notes, the links and the credit of the BfN. A
//! wide pane shows the areas and the POIs side by side.

use std::ops::Range;

use ratatui::{
    style::{Modifier, Style},
    text::{Line, Span},
};

use crate::{
    areas::bfn,
    chart::profile,
    model::{Adventure, AreaSource, TrackKind},
    tui::{
        frame::{self, display_width},
        routes::{
            app::App,
            draw::{
                map::{LOADING, failure, no_night_color},
                pois, track_color as color,
            },
            format,
        },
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

/// The narrowest column of two sections side by side: the areas and the POIs, and the notes and
/// the post-trip notes. A narrower pane shows the second section under the first.
const SIDE_MIN_WIDTH: usize = 44;

/// The cells between the two columns.
const SIDE_GAP: &str = " │ ";

/// A stop of the cursor below the map: its line, and the spans of its column when two sections
/// share the line. `None` takes the whole line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Stop {
    pub(super) line: usize,
    pub(super) spans: Option<Range<usize>>,
}

impl Stop {
    /// The stop of a whole line.
    const fn line(line: usize) -> Self {
        Self { line, spans: None }
    }
}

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

/// The lines below the map in `width` columns, with a profile that fits the `below` rows that
/// show without a scroll, and each stop of the cursor, in the order of `App::stops`: the heading
/// of the areas, each POI, the heading of the notes, of the post-trip notes and of the links, then
/// each link. The credit of the BfN, with areas of the BfN, and the empty row of the attribution of
/// the map, with `map_credit`, end the lines.
pub(super) fn below_lines(
    app: &App,
    adventure: &Adventure,
    (width, below, map_credit): (usize, usize, bool),
) -> (Vec<Line<'static>>, Vec<Stop>) {
    let mut lines = profile_lines(app, adventure, width, below);
    let mut stops = Vec::new();
    if !lines.is_empty() {
        lines.push(Line::default());
    }
    let half = width.saturating_sub(display_width(SIDE_GAP)) / 2;
    let side = half >= SIDE_MIN_WIDTH;
    let column = if side { half } else { width };
    let mut areas = vec![Line::from(Span::styled(
        "Protected areas",
        frame::heading(),
    ))];
    areas.extend(area_lines(app, adventure, column));
    let mut pois = vec![Line::from(Span::styled(
        "Along the track",
        frame::heading(),
    ))];
    let (count, poi_rows) = pois::poi_lines(app, adventure, column, text_lines);
    pois.extend(poi_rows);
    if side {
        let start = lines.len();
        let rows = side_by_side(areas, pois, (half, width - half - display_width(SIDE_GAP)));
        if let Some((_, left)) = rows.first() {
            stops.push(Stop {
                line: start,
                spans: Some(0..*left),
            });
        }
        stops.extend(
            rows.iter()
                .enumerate()
                .skip(1)
                .take(count)
                .map(|(row, (line, left))| Stop {
                    line: start + row,
                    spans: Some(left + 1..line.spans.len()),
                }),
        );
        lines.extend(rows.into_iter().map(|(line, _)| line));
    } else {
        stops.push(Stop::line(lines.len()));
        lines.extend(areas);
        lines.push(Line::default());
        stops.extend((lines.len() + 1..lines.len() + 1 + count).map(Stop::line));
        lines.extend(pois);
    }
    let notes = [
        ("Notes", &adventure.notes),
        ("Post-trip notes", &adventure.post_notes),
    ]
    .map(|(title, text)| section(title, text_lines(text, column)));
    if side {
        lines.push(Line::default());
        let start = lines.len();
        let [left, right] = notes;
        let rows = side_by_side(left, right, (half, width - half - display_width(SIDE_GAP)));
        if let Some((line, left)) = rows.first() {
            stops.push(Stop {
                line: start,
                spans: Some(0..*left),
            });
            stops.push(Stop {
                line: start,
                spans: Some(left + 1..line.spans.len()),
            });
        }
        lines.extend(rows.into_iter().map(|(line, _)| line));
    } else {
        for note in notes {
            lines.push(Line::default());
            stops.push(Stop::line(lines.len()));
            lines.extend(note);
        }
    }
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
    lines.push(Line::default());
    stops.push(Stop::line(lines.len()));
    let link_stops = lines.len() + 1..lines.len() + 1 + links.len();
    stops.extend(link_stops.map(Stop::line));
    lines.extend(section("Links", links));
    // The GeoNutzV of the BfN data asks for the credit.
    let bfn_areas = app
        .shown_areas(adventure)
        .is_some_and(|(_, areas)| areas.iter().any(|area| area.source == AreaSource::Bfn));
    // The credits end the column after one free row, without a free row between them.
    if bfn_areas || map_credit {
        lines.push(Line::default());
    }
    if bfn_areas {
        lines.push(Line::from(Span::styled(bfn::attribution(), frame::note())));
    }
    if map_credit {
        // The map gives its attribution after its draw.
        lines.push(Line::default());
    }
    (lines, stops)
}

/// A section below the map: its heading, then `body`, or "none" for an empty body.
fn section(title: &'static str, body: Vec<Line<'static>>) -> Vec<Line<'static>> {
    let mut lines = vec![Line::from(Span::styled(title, frame::heading()))];
    if body.is_empty() {
        lines.push(Line::from(Span::styled("none", frame::note())));
    } else {
        lines.extend(body);
    }
    lines
}

/// The lines of `left` and `right` side by side in columns of `widths`, and the number of the
/// spans of the left column in each line, its padding included. A short column gets empty rows.
fn side_by_side(
    left: Vec<Line<'static>>,
    right: Vec<Line<'static>>,
    (left_width, right_width): (usize, usize),
) -> Vec<(Line<'static>, usize)> {
    let rows = left.len().max(right.len());
    let mut left = left.into_iter();
    let mut right = right.into_iter();
    (0..rows)
        .map(|_| {
            let mut spans = own_spans(left.next().unwrap_or_default(), left_width);
            let used: usize = spans.iter().map(|span| display_width(&span.content)).sum();
            spans.push(Span::raw(" ".repeat(left_width.saturating_sub(used))));
            let count = spans.len();
            spans.push(Span::styled(SIDE_GAP, frame::note()));
            spans.extend(own_spans(right.next().unwrap_or_default(), right_width));
            (Line::from(spans), count)
        })
        .collect()
}

/// The spans of `line`, cut to `width` cells. Each span takes the style of the line, because
/// the line of two columns has a style of its own.
fn own_spans(line: Line<'static>, width: usize) -> Vec<Span<'static>> {
    let style = line.style;
    let spans = line
        .spans
        .into_iter()
        .map(|span| {
            let patched = style.patch(span.style);
            span.style(patched)
        })
        .collect();
    frame::spread(spans, Vec::new(), width).spans
}

/// The sections of the protected areas along the track of the view: the km, the class, the
/// name and the "no night" mark. The state of the fetch follows: a running fetch, an error or
/// the note of a part that did not load.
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
fn profile_lines(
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
