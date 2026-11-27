//! The lines below the map: the elevation profile of the track of the view, the protected areas
//! along it, the POIs, the notes, the post-trip notes and the links.

use ratatui::{
    style::{Modifier, Style},
    text::{Line, Span},
};

use crate::{
    areas::bfn,
    chart::{braille, profile},
    map::Mark,
    model::{Adventure, AreaSource},
    tui::{
        frame::{self, display_width},
        routes::{
            app::App,
            draw::{
                map::{LOADING, failure, mark_color},
                pois, track_color as color,
            },
            format,
        },
    },
};

/// The rows of the elevation profile.
const PROFILE_ROWS: usize = 4;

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
