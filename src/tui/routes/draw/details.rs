//! The details pane: the header of the selected adventure with a rule under it, the map box,
//! and the part below the map, which scrolls. A short pane drops the map before the header.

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
        frame::{self, lines::rule, spread},
        pictures::PictureCache,
        routes::{
            app::{App, Pane},
            draw::{PLANNED_COLOR, TRACKED_COLOR, map},
            format,
        },
    },
};

/// The map needs its two border rows and three rows of dots.
const MAP_MIN_ROWS: u16 = 5;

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
    frame.render_widget(
        Paragraph::new(header),
        Rect {
            height: header_rows,
            ..text_area
        },
    );
    if area.height <= header_rows {
        return None;
    }
    let rule_y = area.y + header_rows;
    rule(
        frame.buffer_mut(),
        Rect {
            y: rule_y,
            height: 1,
            ..area
        },
    );
    let rest = Rect {
        y: rule_y + 1,
        height: area.height - header_rows - 1,
        ..text_area
    };
    let map_rows = (area.height / 2).min(rest.height);
    let map_rows = if map_rows < MAP_MIN_ROWS { 0 } else { map_rows };
    map::draw_map(
        frame,
        app,
        pictures,
        &adventure,
        Rect {
            height: map_rows,
            ..rest
        },
        clock.zone.to_datetime(clock.now).year(),
    );
    let below = Rect {
        y: rest.y + map_rows,
        height: rest.height - map_rows,
        ..rest
    };
    draw_below(frame, app, &adventure, below);
    Some(rule_y)
}

/// The header: the name and the status, the dates, the region and the packing list with its
/// base weight, one row per track, and the legend with the view of `Tab`.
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

/// The part below the map: the profile, the notes, the post-trip notes and the links. With the
/// focus, the line of the cursor shows the selection, and a move of the cursor scrolls to it.
fn draw_below(frame: &mut Frame<'_>, app: &mut App, adventure: &Adventure, area: Rect) {
    let (mut lines, stops) = map::below_lines(app, adventure, usize::from(area.width));
    app.detail_rows = usize::from(area.height).max(1);
    app.detail_lines = lines.len();
    app.detail_cursor = app.detail_cursor.min(stops.len().saturating_sub(1));
    let cursor_line = stops.get(app.detail_cursor).copied();
    if std::mem::take(&mut app.detail_follow)
        && let Some(line) = cursor_line
    {
        // The first stop also shows the profile above it, if the room allows.
        if app.detail_cursor == 0 {
            app.detail_scroll = 0;
        }
        app.detail_scroll = scroll_to_show(app.detail_scroll, line, app.detail_rows);
    }
    app.detail_scroll = app
        .detail_scroll
        .min(lines.len().saturating_sub(app.detail_rows));
    if app.pane == Pane::Details
        && let Some(line) = cursor_line.and_then(|line| lines.get_mut(line))
    {
        line.style = frame::selection();
    }
    let visible: Vec<Line<'static>> = lines
        .into_iter()
        .skip(app.detail_scroll)
        .take(app.detail_rows)
        .collect();
    frame.render_widget(Paragraph::new(visible), area);
}
