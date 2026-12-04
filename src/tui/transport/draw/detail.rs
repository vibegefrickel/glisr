//! The right pane. On the search, it shows the results: a header with the two places and the
//! day, one row per itinerary, and a box with the legs of the result under the cursor. On a
//! saved transport, it shows its places, its adventure and a box with its legs. The header is
//! the header of the other tabs: the icon box of the kind of transport that takes the most time,
//! the rows of text beside it, and the rule under it.

use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Padding, Paragraph, Wrap},
};

use crate::{
    model::{Itinerary, Trip},
    tui::{
        frame::{self, HEADER_ROWS, display_width, spread, truncate_width},
        picker::{PICKER_ROWS, picker_scroll},
        pictures::PictureCache,
        transport::{
            app::{App, Pane, Results},
            draw::mainly_icon,
            format::{self, LegRow, Mainly},
        },
    },
};

/// The lowest pane with the header of 4 rows: the header, its rule and 4 rows below. A lower
/// pane gets the header of one row.
const FULL_MIN_HEIGHT: u16 = HEADER_ROWS + 1 + 4;
/// The free row above the box of the legs.
const GAP_ROWS: u16 = 1;
/// The widest line name. A longer name loses its end.
const LINE_CELLS: usize = 14;

/// Draws the results, the selected transport or a note, and stores the result rows for the
/// mouse. Returns the row of the rule under the header.
pub(super) fn draw_detail(
    frame: &mut Frame<'_>,
    app: &mut App,
    pictures: &mut PictureCache,
    area: Rect,
) -> Option<u16> {
    app.layout.results.clear();
    if let Some(trip) = app.selected_trip().cloned() {
        draw_trip(frame, app, pictures, &trip, area)
    } else if let Some(results) = app.results.clone() {
        draw_results(frame, app, pictures, &results, area)
    } else {
        let area = padded(area);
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
        None
    }
}

/// `area` without its last column: one free cell keeps the text off the right border.
const fn padded(area: Rect) -> Rect {
    Rect {
        width: area.width.saturating_sub(1),
        ..area
    }
}

/// What the header shows: the icon, the title in bold and the rows of facts under it.
struct Head {
    mainly: Mainly,
    title: String,
    rows: Vec<String>,
}

/// Draws the header and its rule. A low pane gets one row with the title and the facts. Returns
/// the area below the rule, with the free cell at the right.
fn draw_head(
    frame: &mut Frame<'_>,
    app: &App,
    pictures: &mut PictureCache,
    head: Head,
    area: Rect,
) -> Option<Rect> {
    let mut icon = mainly_icon(pictures, head.mainly);
    let dimmed = app.pane != Pane::Detail;
    let areas = frame::draw_header(frame, Some(&mut icon), area, FULL_MIN_HEIGHT, dimmed)?;
    let width = usize::from(areas.text.width.saturating_sub(1));
    let title = Span::styled(head.title, Style::new().add_modifier(Modifier::BOLD));
    let lines = if areas.single_row {
        let facts: String = head.rows.iter().flat_map(|row| [" · ", row]).collect();
        vec![spread(
            vec![title, Span::styled(facts, frame::note())],
            Vec::new(),
            width,
        )]
    } else {
        let facts = head
            .rows
            .into_iter()
            .map(|row| spread(vec![Span::styled(row, frame::note())], Vec::new(), width));
        std::iter::once(spread(vec![title], Vec::new(), width))
            .chain(facts)
            .collect()
    };
    frame.render_widget(Paragraph::new(lines), areas.text);
    Some(padded(areas.below))
}

/// A saved transport: its places, its times, its adventure, and the box of its legs.
fn draw_trip(
    frame: &mut Frame<'_>,
    app: &App,
    pictures: &mut PictureCache,
    trip: &Trip,
    area: Rect,
) -> Option<u16> {
    let (link, keys) = match (trip.attachment, app.trip_adventure(trip)) {
        (Some(attachment), Some(adventure)) => (
            format!(
                "the {} trip of \"{}\"",
                attachment.direction.key(),
                adventure.name
            ),
            "A drops the link · g r opens it",
        ),
        _ => ("no adventure".to_owned(), "A links one"),
    };
    let head = Head {
        mainly: format::mainly(&trip.itinerary),
        title: format::places(trip),
        rows: vec![format::second_row(trip, &app.zone), link, keys.to_owned()],
    };
    let below = draw_head(frame, app, pictures, head, area)?;
    let [_, legs] =
        Layout::vertical([Constraint::Length(GAP_ROWS), Constraint::Fill(1)]).areas(below);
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
    below.y.checked_sub(1)
}

/// The results of the search: the header, one row per itinerary and the box of the legs of the
/// result under the cursor.
fn draw_results(
    frame: &mut Frame<'_>,
    app: &mut App,
    pictures: &mut PictureCache,
    results: &Results,
    area: Rect,
) -> Option<u16> {
    let search = &results.search;
    let day = format::day(search.query.time, &app.zone);
    let link = search.attachment.and_then(|attachment| {
        app.adventure(attachment.adventure).map(|adventure| {
            format!(
                "the {} trip of \"{}\"",
                attachment.direction.key(),
                adventure.name
            )
        })
    });
    let mainly = results
        .found
        .get(results.cursor)
        .map_or(Mainly::Mixed, |found| format::mainly(&found.itinerary));
    let head = Head {
        mainly,
        title: format!("{} → {}", search.origin, search.destination),
        rows: [
            Some(match results.found.len() {
                1 => format!("{day} · 1 result"),
                count => format!("{day} · {count} results"),
            }),
            link,
            Some("a saves the result under the cursor".to_owned()),
        ]
        .into_iter()
        .flatten()
        .collect(),
    };
    let below = draw_head(frame, app, pictures, head, area)?;
    let rows = results.found.len().min(PICKER_ROWS);
    let [list, _, legs] = Layout::vertical([
        Constraint::Length(tuilibr::cells::to_u16(rows)),
        Constraint::Length(GAP_ROWS),
        Constraint::Fill(1),
    ])
    .areas(below);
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
        // The ground of the selection also covers the free cell at the border.
        let ground = Rect {
            width: row.width + 1,
            ..row
        };
        frame.render_widget(Paragraph::new(line).style(style), ground);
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
    below.y.checked_sub(1)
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
        .padding(Padding::horizontal(1))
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
