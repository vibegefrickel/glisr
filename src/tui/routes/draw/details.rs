//! The details pane: the header of the selected adventure with a rule under it, the map box,
//! and the part below the map. The three scroll as one column, so a tall map hides nothing.
//! The map scrolls row by row as the text does: the picture shows its rows in view with a crop.

use std::ops::Range;

use ratatui::{
    Frame,
    layout::Rect,
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
};

use tuilibr::frame::scroll_to_show;

use crate::{
    model::{Adventure, Direction, TrackKind},
    tui::{
        clock::Clock,
        frame::{self, lines::rule, spread},
        pictures::PictureCache,
        routes::{
            app::{App, Pane},
            draw::{PLANNED_COLOR, TRACKED_COLOR, below, map},
            format,
        },
    },
};

/// The map needs three rows of dots, the row of the attribution and the rule under it.
const MAP_MIN_ROWS: u16 = 5;

/// The rows that the map keeps before the profile below it shrinks.
const MAP_KEEP_ROWS: u16 = 12;

/// The rows of the column: the header, the rule, the map and the lines below the map.
struct Column {
    header: Vec<Line<'static>>,
    map_rows: usize,
    below: Vec<Line<'static>>,
}

impl Column {
    /// The rows of the map in the column.
    const fn map(&self) -> Range<usize> {
        let start = self.header.len() + 1;
        start..start + self.map_rows
    }

    /// The row of the first line below the map.
    const fn below_start(&self) -> usize {
        self.map().end
    }

    /// The rows of the whole column.
    const fn len(&self) -> usize {
        self.below_start() + self.below.len()
    }
}

/// The rows of the map in a pane of `height` rows with `rest` rows below the header. The
/// profile below the map takes `full` rows first, and the map takes the rest, two thirds of the
/// pane at most. Only a map below `MAP_KEEP_ROWS` rows takes rows from the profile, until the
/// profile has its `least` rows. A short pane drops the map.
pub(super) fn map_rows(height: u16, rest: u16, (full, least): (u16, u16)) -> u16 {
    let first = rest.saturating_sub(full);
    let kept = MAP_KEEP_ROWS.min(rest.saturating_sub(least));
    let rows = first.max(kept).min(height * 2 / 3);
    if rows < MAP_MIN_ROWS { 0 } else { rows }
}

/// Draws the pane and returns the row of the rule under the header, if it shows. The year of
/// `clock` goes into the attribution of basemap.de.
pub(super) fn draw_details(
    frame: &mut Frame<'_>,
    app: &mut App,
    pictures: &mut PictureCache,
    clock: &Clock,
    area: Rect,
) -> Option<u16> {
    let text_area = Rect {
        x: area.x.saturating_add(1).min(area.right()),
        width: area.width.saturating_sub(2),
        ..area
    };
    let Some(adventure) = app.selected().cloned() else {
        app.detail_lines = 0;
        let text = if app.adventures.is_empty() {
            "No adventures yet. a adds one, and `glisr route import <file.gpx> --planned` adds one with a track."
        } else {
            "No adventure matches the filter. Esc clears it."
        };
        frame.render_widget(Paragraph::new(text).style(frame::note()), text_area);
        return None;
    };
    let header = header_lines(app, &adventure, usize::from(text_area.width));
    let header_rows = tuilibr::cells::to_u16(header.len()).min(area.height);
    let rest = area.height.saturating_sub(header_rows + 1);
    let width = usize::from(text_area.width);
    let (full, least) = below::profile_reserve(app, &adventure, width);
    let map_rows = map_rows(
        area.height,
        rest,
        (tuilibr::cells::to_u16(full), tuilibr::cells::to_u16(least)),
    );
    let (below, stops) = below::below_lines(
        app,
        &adventure,
        (width, usize::from(rest.saturating_sub(map_rows))),
    );
    let column = Column {
        header,
        map_rows: usize::from(map_rows),
        below,
    };
    let scroll = scroll_column(app, &column, &stops, usize::from(area.height));
    let row_of = |line: usize| {
        line.checked_sub(scroll)
            .filter(|&row| row < usize::from(area.height))
            .map(|row| area.y + tuilibr::cells::to_u16(row))
    };
    draw_lines(frame, &column.header, scroll, text_area);
    let rule_y = row_of(column.header.len());
    if let Some(y) = rule_y {
        rule(
            frame.buffer_mut(),
            Rect {
                y,
                height: 1,
                ..area
            },
        );
    }
    let map = column.map();
    app.map_view.drawn = None;
    let shown = map.start.max(scroll)..map.end.min(scroll + usize::from(area.height));
    if !shown.is_empty() {
        let window = map::Window {
            rows: tuilibr::cells::to_u16(column.map_rows),
            cut: tuilibr::cells::to_u16(shown.start - map.start),
            area: Rect {
                y: area.y + tuilibr::cells::to_u16(shown.start - scroll),
                height: tuilibr::cells::to_u16(shown.len()),
                ..area
            },
        };
        map::draw_map(
            frame,
            app,
            pictures,
            &adventure,
            window,
            clock.zone.to_datetime(clock.now).year(),
        );
    }
    let mut below = column.below;
    if app.pane == Pane::Details
        && let Some(line) = stops
            .get(app.detail_cursor)
            .and_then(|&line| below.get_mut(line))
    {
        line.style = frame::selection();
    }
    draw_lines(
        frame,
        &below,
        scroll.saturating_sub(map.end),
        Rect {
            y: area.y + tuilibr::cells::to_u16(map.end.saturating_sub(scroll)),
            height: area
                .height
                .saturating_sub(tuilibr::cells::to_u16(map.end.saturating_sub(scroll))),
            ..text_area
        },
    );
    rule_y
}

/// Keeps the scroll of the column in its range and follows the cursor after a move. The result
/// is the scroll of this draw.
fn scroll_column(app: &mut App, column: &Column, stops: &[usize], rows: usize) -> usize {
    let rows = rows.max(1);
    let last = column.len().saturating_sub(rows);
    app.detail_rows = rows;
    app.detail_lines = last + rows;
    app.detail_cursor = app.detail_cursor.min(stops.len().saturating_sub(1));
    let cursor_line = stops
        .get(app.detail_cursor)
        .map(|&line| column.below_start() + line);
    let mut scroll = app.detail_scroll;
    if std::mem::take(&mut app.detail_follow)
        && let Some(line) = cursor_line
    {
        // The first stop also shows the header and the map above it, if the room allows.
        let from = if app.detail_cursor == 0 { 0 } else { scroll };
        scroll = scroll_to_show(from, line, rows);
    }
    scroll = scroll.min(last);
    app.detail_scroll = scroll;
    scroll
}

/// Draws `lines` from the line `skip` into `area`, one line per row.
fn draw_lines(frame: &mut Frame<'_>, lines: &[Line<'static>], skip: usize, area: Rect) {
    if area.height == 0 {
        return;
    }
    let visible: Vec<Line<'static>> = lines
        .iter()
        .skip(skip)
        .take(usize::from(area.height))
        .cloned()
        .collect();
    frame.render_widget(Paragraph::new(visible), area);
}

/// The header. It shows the name and the status, the dates, the region and the packing list
/// with its base weight. It shows one row per track, the departures of the trips and the legend
/// with the view of `Tab`.
fn header_lines(app: &App, adventure: &Adventure, width: usize) -> Vec<Line<'static>> {
    let bold = Style::new().add_modifier(Modifier::BOLD);
    let mut lines = vec![spread(
        vec![Span::styled(adventure.name.clone(), bold)],
        vec![Span::raw(adventure.status.key())],
        width,
    )];
    let region = adventure
        .region
        .as_ref()
        .map_or_else(String::new, |region| format!(" · {region}"));
    let dates = format::dates(adventure.start_date, adventure.end_date);
    let gear = app
        .packing_list(adventure)
        .map_or_else(String::new, |list| {
            format!(" · gear: {} {}", list.name, list.base)
        });
    lines.push(Line::from(Span::styled(
        format!("{dates}{region}{gear}"),
        frame::note(),
    )));
    lines.extend(
        [TrackKind::Planned, TrackKind::Tracked]
            .into_iter()
            .filter_map(|kind| format::track_row(kind, adventure))
            .map(Line::from),
    );
    let trips = format::trips_row(
        app.trip(adventure.id, Direction::Outbound),
        app.trip(adventure.id, Direction::Return),
        &app.zone,
    );
    lines.extend(trips.map(Line::from));
    lines.push(legend(app, adventure, width));
    lines
}

/// `━ planned  ━ tracked` for the tracks that exist, and the view of `Tab` at the right edge.
fn legend(app: &App, adventure: &Adventure, width: usize) -> Line<'static> {
    let mut left = Vec::new();
    for (kind, color) in [
        (TrackKind::Planned, PLANNED_COLOR),
        (TrackKind::Tracked, TRACKED_COLOR),
    ] {
        if adventure.track(kind).is_some() {
            left.push(Span::styled("━ ", Style::new().fg(color)));
            left.push(Span::raw(format!("{}  ", kind.key())));
        }
    }
    let right = vec![Span::styled(
        format!("Tab: {} ▸", app.view.name()),
        frame::note(),
    )];
    spread(left, right, width)
}
