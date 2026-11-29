//! The right pane. On the search, it shows the results: a header with the two places and the
//! day, one row per itinerary, and a box with the legs of the result under the cursor. On a
//! saved transport, it shows its places, its adventure and a box with its legs.

use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph, Wrap},
};

use crate::{
    model::{Itinerary, Trip},
    tui::{
        frame::{self, display_width, spread, truncate_width},
        picker::{PICKER_ROWS, picker_scroll},
        transport::{
            app::{App, Pane, Results},
            format::{self, LegRow},
        },
    },
};

/// The rows of the header: the places, then the day or the adventure.
const HEADER_ROWS: u16 = 2;
/// The widest line name. A longer name loses its end.
const LINE_CELLS: usize = 14;

/// Draws the results, the selected transport or a note, and stores the result rows for the
/// mouse.
pub(super) fn draw_detail(frame: &mut Frame<'_>, app: &mut App, area: Rect) {
    app.layout.results.clear();
    if let Some(trip) = app.selected_trip().cloned() {
        draw_trip(frame, app, &trip, area);
    } else if let Some(results) = app.results.clone() {
        draw_results(frame, app, &results, area);
    } else {
        let note = if app.searching.is_some() || app.lookup.is_some() {
            "Transitous searches the trips…"
        } else {
            "s gives the search the keys. Type the destination and a time, as Bern tomorrow \
             around 11: the trip starts at home. → takes the name of a Weather place, and Enter \
             searches. The results show here, and a saves one."
        };
        let paragraph = Paragraph::new(note)
            .style(frame::note())
            .wrap(Wrap { trim: true });
        frame.render_widget(paragraph, area);
    }
}

/// The places in bold, then the second row.
fn draw_header(frame: &mut Frame<'_>, area: Rect, places: String, second: String) {
    let width = usize::from(area.width);
    let bold = Style::new().add_modifier(Modifier::BOLD);
    let lines = vec![
        spread(vec![Span::styled(places, bold)], Vec::new(), width),
        spread(vec![Span::styled(second, frame::note())], Vec::new(), width),
    ];
    frame.render_widget(Paragraph::new(lines), area);
}

/// A saved transport: its places, its adventure, and the box of its legs.
fn draw_trip(frame: &mut Frame<'_>, app: &App, trip: &Trip, area: Rect) {
    let [header, legs] =
        Layout::vertical([Constraint::Length(HEADER_ROWS), Constraint::Fill(1)]).areas(area);
    let link = match (trip.attachment, app.trip_adventure(trip)) {
        (Some(attachment), Some(adventure)) => format!(
            "the {} trip of \"{}\" · A drops the link · g r opens it",
            attachment.direction.key(),
            adventure.name
        ),
        _ => "no adventure · A links one".to_owned(),
    };
    draw_header(frame, header, format::places(trip), link);
    draw_legs(
        frame,
        app,
        &LegsView {
            title: "Legs",
            itinerary: &trip.itinerary,
            origin: &trip.origin,
            destination: &trip.destination,
        },
        legs,
    );
}

/// The results of the search: the header, one row per itinerary and the box of the legs of the
/// result under the cursor.
fn draw_results(frame: &mut Frame<'_>, app: &mut App, results: &Results, area: Rect) {
    let rows = results.found.len().min(PICKER_ROWS);
    let [header, list, legs] = Layout::vertical([
        Constraint::Length(HEADER_ROWS),
        Constraint::Length(tuilibr::cells::to_u16(rows)),
        Constraint::Fill(1),
    ])
    .areas(area);
    let search = &results.search;
    let day = format::day(search.query.time, &app.zone);
    let link = search.attachment.and_then(|attachment| {
        app.adventure(attachment.adventure).map(|adventure| {
            format!(
                " · the {} trip of \"{}\"",
                attachment.direction.key(),
                adventure.name
            )
        })
    });
    let count = format!(
        "{day} · {} results{} · a saves one",
        results.found.len(),
        link.unwrap_or_default()
    );
    draw_header(
        frame,
        header,
        format!("{} → {}", search.origin, search.destination),
        count,
    );
    let date = format::date(search.query.time, &app.zone);
    let focused = app.pane == Pane::Detail;
    let scroll = picker_scroll(results.cursor, rows);
    let width = usize::from(list.width);
    for (offset, (index, found)) in results
        .found
        .iter()
        .enumerate()
        .skip(scroll)
        .take(rows)
        .enumerate()
    {
        let row = Rect {
            y: list.y + tuilibr::cells::to_u16(offset),
            height: 1,
            ..list
        };
        let selected = index == results.cursor;
        let style = match (selected, focused) {
            (false, _) => Style::new(),
            (true, true) => frame::selection(),
            (true, false) => frame::unfocused_selection(),
        };
        let line = spread(
            vec![Span::raw(format::choice_label(
                &found.itinerary,
                date,
                &app.zone,
            ))],
            vec![Span::styled(
                format::choice_detail(&found.itinerary),
                frame::secondary(selected),
            )],
            width,
        );
        frame.render_widget(Paragraph::new(line).style(style), row);
        app.layout.results.push((index, row));
    }
    if let Some(found) = results.found.get(results.cursor) {
        draw_legs(
            frame,
            app,
            &LegsView {
                title: "Legs of the result",
                itinerary: &found.itinerary,
                origin: &search.origin,
                destination: &search.destination,
            },
            legs,
        );
    }
}

/// An itinerary with the names of its two places.
struct LegsView<'a> {
    title: &'a str,
    itinerary: &'a Itinerary,
    origin: &'a str,
    destination: &'a str,
}

/// The box of the legs: the summary, then one row per leg in columns: the time, the line, the
/// stops and the platform.
fn draw_legs(frame: &mut Frame<'_>, app: &App, view: &LegsView<'_>, area: Rect) {
    let color = if app.pane == Pane::Detail {
        frame::accent()
    } else {
        frame::box_color(true)
    };
    let block = Block::new()
        .borders(Borders::ALL)
        .border_style(Style::new().fg(color))
        .title(truncate_width(
            &format!(" {} ", view.title),
            usize::from(area.width.saturating_sub(2)),
        ));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let lines = leg_lines(view, app, usize::from(inner.width));
    frame.render_widget(Paragraph::new(lines), inner);
}

/// The summary and the rows of the legs.
fn leg_lines(view: &LegsView<'_>, app: &App, width: usize) -> Vec<Line<'static>> {
    let mut lines = vec![Line::raw(format::summary(view.itinerary, &app.zone))];
    if view.itinerary.legs.is_empty() {
        lines.push(Line::styled(
            "The legs of this trip did not load.",
            frame::note(),
        ));
        return lines;
    }
    let rows: Vec<LegRow> = view
        .itinerary
        .legs
        .iter()
        .map(|leg| format::leg_row(leg, view.origin, view.destination, &app.zone))
        .collect();
    let line_cells = rows
        .iter()
        .map(|row| display_width(&row.line))
        .max()
        .unwrap_or_default()
        .min(LINE_CELLS);
    for row in rows {
        let line = truncate_width(&row.line, line_cells);
        let pad = " ".repeat(line_cells.saturating_sub(display_width(&line)));
        let left = vec![
            Span::styled(row.time, frame::note()),
            Span::raw("  "),
            Span::styled(
                format!("{line}{pad}"),
                Style::new().add_modifier(Modifier::BOLD),
            ),
            Span::raw("  "),
            Span::raw(row.stops),
        ];
        let right = if row.platform.is_empty() {
            Vec::new()
        } else {
            vec![Span::styled(format!(" {}", row.platform), frame::note())]
        };
        lines.push(spread(left, right, width));
    }
    lines
}
