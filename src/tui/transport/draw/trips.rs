//! The trips pane: a header with the name, the dates and home, then two boxes, the outbound trip
//! and the return trip. A box shows the departure, the arrival, the transfers and one row per
//! leg. The box under the cursor has the colour of the accent.

use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph},
};

use crate::{
    model::{Adventure, Direction, Trip},
    tui::{
        frame::{self, display_width, spread, truncate_width},
        transport::{
            app::{App, Pane},
            format::{self, LegRow, dates},
        },
    },
};

/// The rows of the header: the name and the dates with home.
const HEADER_ROWS: u16 = 2;
/// The widest line name. A longer name loses its end.
const LINE_CELLS: usize = 14;

/// Draws the header and the two boxes, and stores the boxes for the mouse.
pub(super) fn draw_trips(frame: &mut Frame<'_>, app: &mut App, area: Rect) {
    app.layout.boxes.clear();
    let Some(adventure) = app.selected() else {
        return;
    };
    let [header, outbound, back] = Layout::vertical([
        Constraint::Length(HEADER_ROWS),
        Constraint::Fill(1),
        Constraint::Fill(1),
    ])
    .areas(area);
    draw_header(frame, app, adventure, header);
    let mut boxes = Vec::new();
    for (direction, area) in [(Direction::Outbound, outbound), (Direction::Return, back)] {
        draw_box(frame, app, adventure, direction, area);
        boxes.push((direction, area));
    }
    app.layout.boxes = boxes;
}

/// The name in bold, then the dates and home.
fn draw_header(frame: &mut Frame<'_>, app: &App, adventure: &Adventure, area: Rect) {
    let width = usize::from(area.width);
    let bold = Style::new().add_modifier(Modifier::BOLD);
    let home = app.home().map_or_else(
        || "home: star a place in Weather".to_owned(),
        |place| format!("home: {}", place.short_name()),
    );
    let lines = vec![
        spread(
            vec![Span::styled(adventure.name.clone(), bold)],
            Vec::new(),
            width,
        ),
        spread(
            vec![Span::raw(dates(adventure.start_date, adventure.end_date))],
            vec![Span::styled(home, frame::note())],
            width,
        ),
    ];
    frame.render_widget(Paragraph::new(lines), area);
}

/// The box of one direction with its title: the direction, the date of the search and the two
/// places of the stored trip.
fn draw_box(
    frame: &mut Frame<'_>,
    app: &App,
    adventure: &Adventure,
    direction: Direction,
    area: Rect,
) {
    let active = app.direction == direction;
    let trip = app.trip(adventure.id, direction);
    let date = match direction {
        Direction::Outbound => adventure.start_date,
        Direction::Return => adventure.end_date,
    };
    let date = date.map_or_else(
        || "no date".to_owned(),
        |date| date.strftime("%a %-d %b").to_string(),
    );
    let places = trip.map_or_else(String::new, |trip| {
        format!(" · {} → {}", trip.origin, trip.destination)
    });
    let title = format!(" {} · {date}{places} ", direction.title());
    let color = if active && app.pane == Pane::Trips {
        frame::accent()
    } else {
        frame::box_color(active)
    };
    let block = Block::new()
        .borders(Borders::ALL)
        .border_style(Style::new().fg(color))
        .title(truncate_width(
            &title,
            usize::from(area.width.saturating_sub(2)),
        ));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let lines = trip.map_or_else(
        || vec![Line::styled("No trip. f searches it.", frame::note())],
        |trip| trip_lines(trip, app, usize::from(inner.width)),
    );
    frame.render_widget(Paragraph::new(lines), inner);
}

/// The summary, then one row per leg in columns: the time, the line, the stops, the platform.
fn trip_lines(trip: &Trip, app: &App, width: usize) -> Vec<Line<'static>> {
    let mut lines = vec![Line::raw(format::summary(&trip.itinerary, &app.zone))];
    if trip.itinerary.legs.is_empty() {
        lines.push(Line::styled(
            "The legs of this trip did not load.",
            frame::note(),
        ));
        return lines;
    }
    let rows: Vec<LegRow> = trip
        .itinerary
        .legs
        .iter()
        .map(|leg| format::leg_row(leg, &trip.origin, &trip.destination, &app.zone))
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
