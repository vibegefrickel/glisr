//! The details pane: the header of the selected adventure with its icon and a rule under it, then
//! a column with the rows of the tracks, a rule, the map box and the part below the map. The
//! column scrolls, so a tall map hides nothing. The header stays, because Kitty cannot clip its
//! picture.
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
    model::{Adventure, TrackKind},
    tui::{
        clock::Clock,
        frame::{self, HEADER_ROWS, lines::rule, spread},
        pictures::PictureCache,
        routes::{
            app::{App, Pane},
            draw::{PLANNED_COLOR, TRACKED_COLOR, activity_icon, below, map},
            format,
        },
    },
};

/// The rows that the column keeps below the header of 4 rows. A lower pane gets the short header.
const BELOW_MIN_ROWS: u16 = 3;
/// The lowest pane with the header of 4 rows: the header, its rule and the rows below.
const FULL_MIN_HEIGHT: u16 = HEADER_ROWS + 1 + BELOW_MIN_ROWS;
/// The narrowest pane with the header of 4 rows. `frame::draw_header` needs 12 columns for the
/// picture, 2 columns around it and 10 columns for the text.
const FULL_MIN_WIDTH: u16 = 24;

/// The map needs four rows of dots and the rule under it.
const MAP_MIN_ROWS: u16 = 5;

/// The rows that the map keeps before the profile below it shrinks.
const MAP_KEEP_ROWS: u16 = 12;

/// The rows of the column: the lines above the map with their rule, the map and the lines below
/// the map. Below the full header, the column has no lines above the map and no rule.
struct Column {
    header: Vec<Line<'static>>,
    map_rows: usize,
    below: Vec<Line<'static>>,
}

impl Column {
    /// The row of the rule above the map, if the column has lines above it.
    fn rule(&self) -> Option<usize> {
        (!self.header.is_empty()).then_some(self.header.len())
    }

    /// The rows of the map in the column.
    fn map(&self) -> Range<usize> {
        let start = self.rule().map_or(0, |rule| rule + 1);
        start..start + self.map_rows
    }

    /// The row of the first line below the map.
    fn below_start(&self) -> usize {
        self.map().end
    }

    /// The rows of the whole column.
    fn len(&self) -> usize {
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

/// Draws the pane and returns the rows of the rules under the header and above the map, if they
/// show. The year of `clock` goes into the attribution of basemap.de.
pub(super) fn draw_details(
    frame: &mut Frame<'_>,
    app: &mut App,
    pictures: &mut PictureCache,
    clock: &Clock,
    area: Rect,
) -> Vec<u16> {
    app.detail_lines = 0;
    let Some(adventure) = app.selected().cloned() else {
        let text = if app.adventures.is_empty() {
            "No adventures yet. a adds one, and `glisr route import <file.gpx> --planned` adds one with a track."
        } else {
            "No adventure matches the filter. Esc clears it."
        };
        frame.render_widget(Paragraph::new(text).style(frame::note()), text_area(area));
        return Vec::new();
    };
    let Some((header_rule, below, full)) = draw_header(frame, app, pictures, &adventure, area)
    else {
        return Vec::new();
    };
    let column_rule = draw_column(frame, app, pictures, clock, &adventure, (below, full));
    std::iter::once(header_rule).chain(column_rule).collect()
}

/// The area of the text: one cell of margin on each side.
fn text_area(area: Rect) -> Rect {
    Rect {
        x: area.x.saturating_add(1).min(area.right()),
        width: area.width.saturating_sub(2),
        ..area
    }
}

/// Draws the header of the adventure as the header of a Gear list: the icon of the activity,
/// the name with the status, the dates, the facets and the trips. A low or narrow pane gets the
/// short header of one row. Returns the row of the rule under it, the area below the rule, and
/// `true` for the full header.
fn draw_header(
    frame: &mut Frame<'_>,
    app: &App,
    pictures: &mut PictureCache,
    adventure: &Adventure,
    area: Rect,
) -> Option<(u16, Rect, bool)> {
    if area.width >= FULL_MIN_WIDTH && area.height >= FULL_MIN_HEIGHT {
        let mut icon = activity_icon(pictures, adventure.activity);
        let dimmed = app.pane != Pane::Details;
        let areas = frame::draw_header(frame, Some(&mut icon), area, FULL_MIN_HEIGHT, dimmed);
        if let Some(areas) = areas
            && !areas.single_row
        {
            // The status keeps one cell to the border, as the legend in the column does.
            let text = Rect {
                width: areas.text.width.saturating_sub(1),
                ..areas.text
            };
            let lines = title_lines(app, adventure, usize::from(text.width));
            frame.render_widget(Paragraph::new(lines), text);
            return Some((areas.below.y.saturating_sub(1), areas.below, true));
        }
    }
    draw_short_header(frame, adventure, area).map(|(rule, below)| (rule, below, false))
}

/// The header of one row: the name and the facets, the status at the right edge, and the rule
/// under it. `None` when the pane has no room for the rule.
fn draw_short_header(
    frame: &mut Frame<'_>,
    adventure: &Adventure,
    area: Rect,
) -> Option<(u16, Rect)> {
    if area.height < 2 || area.width == 0 {
        return None;
    }
    let text = text_area(Rect { height: 1, ..area });
    let left = vec![
        Span::styled(adventure.name.clone(), bold()),
        Span::styled(format!(" · {}", format::facets(adventure)), frame::note()),
    ];
    let right = vec![Span::raw(adventure.status.key())];
    let line = spread(left, right, usize::from(text.width));
    frame.render_widget(Paragraph::new(line), text);
    let rule_y = area.y + 1;
    rule(
        frame.buffer_mut(),
        Rect {
            y: rule_y,
            height: 1,
            ..area
        },
    );
    Some((
        rule_y,
        Rect {
            y: area.y + 2,
            height: area.height - 2,
            ..area
        },
    ))
}

/// The rows of the full header: the name with the facets and the status, the dates line, and
/// one row per track. The 4 rows of the header hold them, so the map follows the header directly.
fn title_lines(app: &App, adventure: &Adventure, width: usize) -> Vec<Line<'static>> {
    let mut lines = vec![
        spread(
            vec![
                Span::styled(adventure.name.clone(), bold()),
                Span::styled(format!(" · {}", format::facets(adventure)), frame::note()),
            ],
            vec![Span::raw(adventure.status.key())],
            width,
        ),
        dates_line(app, adventure, width),
    ];
    lines.extend(track_lines(adventure, width));
    lines
}

/// The dates and the region, and the view of `Tab` at the right edge. The row is short, so the
/// rows of the tracks keep their whole width.
fn dates_line(app: &App, adventure: &Adventure, width: usize) -> Line<'static> {
    let region = adventure
        .region
        .as_ref()
        .map_or_else(String::new, |region| format!(" · {region}"));
    let dates = format::dates(adventure.start_date, adventure.end_date);
    spread(
        vec![Span::styled(format!("{dates}{region}"), frame::note())],
        vec![Span::styled(
            format!("Tab: {} ▸", app.view.name()),
            frame::note(),
        )],
        width,
    )
}

/// The style of the name.
const fn bold() -> Style {
    Style::new().add_modifier(Modifier::BOLD)
}

/// Draws the column below the header: the rows of the tracks and the legend, a rule, the map and
/// the lines below the map. Below the short header, the column starts with the dates line and
/// has the trips row too. With pictures, the attribution of the map ends the column after a free
/// row, and it scrolls with the column. Returns the row of the rule above the map, if it shows.
fn draw_column(
    frame: &mut Frame<'_>,
    app: &mut App,
    pictures: &mut PictureCache,
    clock: &Clock,
    adventure: &Adventure,
    (area, full_header): (Rect, bool),
) -> Option<u16> {
    let text_area = text_area(area);
    let header = header_lines(app, adventure, usize::from(text_area.width), full_header);
    let header_rows = tuilibr::cells::to_u16(header.len()).min(area.height);
    let rest = area
        .height
        .saturating_sub(header_rows + u16::from(header_rows > 0));
    let width = usize::from(text_area.width);
    let (full, least) = below::profile_reserve(app, adventure, width);
    let map_rows = map_rows(
        area.height,
        rest,
        (tuilibr::cells::to_u16(full), tuilibr::cells::to_u16(least)),
    );
    let map_credit = pictures.shows_pictures();
    let (below, stops) = below::below_lines(
        app,
        adventure,
        (
            width,
            usize::from(rest.saturating_sub(map_rows)),
            map_credit,
        ),
    );
    // The last line is the row of the attribution, which the map gives after its draw.
    let credit_line = map_credit.then(|| below.len() - 1);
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
    let rule_y = column.rule().and_then(row_of);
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
    let mut credit = None;
    // A map out of view still gives the attribution at the end of the column, without a row.
    if !shown.is_empty() || credit_line.is_some() {
        let window = map::Window {
            rows: tuilibr::cells::to_u16(column.map_rows),
            cut: tuilibr::cells::to_u16(shown.start.min(map.end) - map.start),
            area: Rect {
                y: area.y + tuilibr::cells::to_u16(shown.start - scroll).min(area.height),
                height: tuilibr::cells::to_u16(shown.len()),
                ..area
            },
        };
        credit = map::draw_map(
            frame,
            app,
            pictures,
            adventure,
            window,
            clock.zone.to_datetime(clock.now).year(),
        );
        if shown.is_empty() {
            // `=` and `-` act only on a map in view.
            app.map_view.drawn = None;
        }
    }
    let mut below = column.below;
    if app.pane == Pane::Details
        && let Some(stop) = stops.get(app.detail_cursor)
        && let Some(line) = below.get_mut(stop.line)
    {
        match stop.spans.clone() {
            None => line.style = frame::selection(),
            Some(spans) => {
                for span in line.spans.get_mut(spans).into_iter().flatten() {
                    span.style = span.style.patch(frame::selection());
                }
            }
        }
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
    if let (Some(credit), Some(y)) = (credit, credit_line.and_then(|line| row_of(map.end + line))) {
        credit.draw(
            frame,
            Rect {
                y,
                height: 1,
                ..area
            },
        );
    }
    rule_y
}

/// Keeps the scroll of the column in its range and follows the cursor after a move. The result
/// is the scroll of this draw.
fn scroll_column(app: &mut App, column: &Column, stops: &[below::Stop], rows: usize) -> usize {
    let rows = rows.max(1);
    let last = column.len().saturating_sub(rows);
    app.detail_rows = rows;
    app.detail_lines = last + rows;
    app.detail_cursor = app.detail_cursor.min(stops.len().saturating_sub(1));
    let cursor_line = stops
        .get(app.detail_cursor)
        .map(|stop| column.below_start() + stop.line);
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

/// The top of the column. The full header holds these rows, so the column starts with the map.
/// Below the short header, the dates line and the rows of the tracks come first.
fn header_lines(
    app: &App,
    adventure: &Adventure,
    width: usize,
    full_header: bool,
) -> Vec<Line<'static>> {
    if full_header {
        return Vec::new();
    }
    std::iter::once(dates_line(app, adventure, width))
        .chain(track_lines(adventure, width))
        .collect()
}

/// One row per track, with the mark of its colour on the map.
fn track_lines(adventure: &Adventure, width: usize) -> Vec<Line<'static>> {
    [
        (TrackKind::Planned, PLANNED_COLOR),
        (TrackKind::Tracked, TRACKED_COLOR),
    ]
    .into_iter()
    .filter_map(|(kind, color)| {
        let row = format::track_row(kind, adventure)?;
        let mark = Span::styled("━ ", Style::new().fg(color));
        Some(spread(vec![mark, Span::raw(row)], Vec::new(), width))
    })
    .collect()
}
