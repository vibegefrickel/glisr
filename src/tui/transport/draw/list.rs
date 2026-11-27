//! The list pane: the search at the top and a line under it, which do not scroll, then the saved
//! transports, two rows each: the places, then the departure, the duration, the transfers and
//! the adventure of a linked transport.

use ratatui::{
    Frame,
    layout::Rect,
    style::Style,
    text::Span,
    widgets::{Paragraph, Wrap},
};

use crate::tui::{
    frame::{self, Rows, TextFieldView, lines::rule, spread},
    transport::{
        app::{App, Field, Overlay, Pane},
        format,
    },
};

/// The rows of the search: `from` and `to`, then `when`, then the line under them.
pub(super) const SEARCH_ROWS: u16 = 3;

/// Draws the search and the visible transports, and stores their rows for the mouse. Returns
/// the row of the line under the search.
pub(super) fn draw_list(frame: &mut Frame<'_>, app: &mut App, area: Rect) -> Option<u16> {
    app.layout.entries.clear();
    let search = Rect {
        height: area.height.min(SEARCH_ROWS - 1),
        ..area
    };
    app.layout.search = search;
    draw_search(frame, app, search);
    if area.height < SEARCH_ROWS {
        return None;
    }
    let line = Rect {
        y: area.y + SEARCH_ROWS - 1,
        height: 1,
        ..area
    };
    rule(frame.buffer_mut(), line);
    let entries = Rect {
        y: area.y + SEARCH_ROWS,
        height: area.height - SEARCH_ROWS,
        ..area
    };
    draw_entries(frame, app, entries);
    Some(line.y)
}

/// The style of a row of the entry `cursor`: the selection, dimmed without the focus.
fn row_style(app: &App, cursor: usize) -> Style {
    match (cursor == app.cursor, app.pane == Pane::List) {
        (false, _) => Style::new(),
        (true, true) => frame::selection(),
        (true, false) => frame::unfocused_selection(),
    }
}

/// The two rows of the search. While the search takes the keys, the field with the focus shows
/// the cursor and the completion. An empty field shows what it takes.
fn draw_search(frame: &mut Frame<'_>, app: &App, area: Rect) {
    let editing = app.overlay == Some(Overlay::Search);
    let style = if editing {
        Style::new()
    } else {
        row_style(app, 0)
    };
    let half = area.width / 2;
    let cells = [
        (
            Field::From,
            Rect::new(area.x, area.y, half.saturating_sub(1), 1),
        ),
        (
            Field::To,
            Rect::new(area.x + half, area.y, area.width - half, 1),
        ),
        (Field::When, Rect::new(area.x, area.y + 1, area.width, 1)),
    ];
    for (field, cell) in cells {
        let cell = cell.intersection(area);
        if cell.is_empty() {
            continue;
        }
        let focused = editing && app.form.field == field;
        let label = Span::styled(
            field.label(),
            if focused {
                frame::accent_bold()
            } else {
                frame::dim()
            },
        );
        let text = app
            .form
            .place(field)
            .map_or(&app.form.when, |place| &place.field);
        let suffix = if focused && let Some(rest) = app.completion(field) {
            Span::styled(rest, frame::dim())
        } else if text.text().is_empty() {
            Span::styled(placeholder(field), frame::dim())
        } else {
            Span::raw("")
        };
        let view = TextFieldView {
            field: text,
            prefix: label,
            suffix,
            style,
            cursor: focused,
            rows: Rows::One,
        };
        frame::draw_text_field(frame, cell, &view);
    }
}

/// What an empty field takes.
const fn placeholder(field: Field) -> &'static str {
    match field {
        Field::From | Field::To => "a place",
        Field::When => "now or d 7:00",
    }
}

/// The visible transports, or a note without one.
fn draw_entries(frame: &mut Frame<'_>, app: &mut App, area: Rect) {
    if app.order.is_empty() {
        let note = "No saved transport yet.\ns searches a trip, and a saves a result.";
        let paragraph = Paragraph::new(note)
            .style(frame::note())
            .wrap(Wrap { trim: true });
        frame.render_widget(paragraph, area);
        return;
    }
    // An even number of lines keeps the scroll on the first row of an entry.
    app.rows = (usize::from(area.height) / 2 * 2).max(2);
    let lines = app.order.len() * 2;
    app.scroll = app.scroll.min(lines.saturating_sub(app.rows));
    app.keep_cursor_visible();
    let width = usize::from(area.width);
    for offset in 0..usize::from(area.height) {
        let line = app.scroll + offset;
        let (index, part) = (line / 2, line % 2);
        let Some(trip) = app.trip_at(index) else {
            break;
        };
        let row = Rect {
            y: area.y + tuilibr::cells::to_u16(offset),
            height: 1,
            ..area
        };
        let cursor = index + 1;
        let selected = cursor == app.cursor;
        let focused = app.pane == Pane::List;
        let (text, adventure) = if part == 0 {
            (Span::raw(format::places(trip)), Vec::new())
        } else {
            let adventure = app.trip_adventure(trip).map(|adventure| {
                Span::styled(
                    format!(" {}", adventure.name),
                    frame::secondary(selected, focused),
                )
            });
            let row = Span::styled(
                format::second_row(trip, &app.zone),
                frame::secondary(selected, focused),
            );
            (row, adventure.into_iter().collect())
        };
        let line = spread(vec![text], adventure, width);
        frame.render_widget(Paragraph::new(line).style(row_style(app, cursor)), row);
        if part == 0 {
            let entry = Rect { height: 2, ..row }.intersection(area);
            app.layout.entries.push((cursor, entry));
        }
    }
}
