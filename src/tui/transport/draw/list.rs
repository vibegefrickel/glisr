//! The list pane: the search at the top and a line under it, which do not scroll, then the saved
//! transports, two rows each: the places, then the departure, the duration, the transfers and
//! the adventure of a linked transport.

use ratatui::{
    Frame,
    layout::Rect,
    style::Style,
    text::{Line, Span},
    widgets::{Paragraph, Wrap},
};

use crate::tui::{
    frame::{self, Rows, TextFieldView, lines::rule, spread},
    transport::{
        app::{App, Overlay, Pane},
        format,
    },
};

/// The rows of the search: the start, the line, the dim row, then the rule under them.
pub(super) const SEARCH_ROWS: u16 = 4;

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
    let rule_row = Rect {
        y: area.y + SEARCH_ROWS - 1,
        height: 1,
        ..area
    };
    rule(frame.buffer_mut(), rule_row);
    let entries = Rect {
        y: area.y + SEARCH_ROWS,
        height: area.height - SEARCH_ROWS,
        ..area
    };
    draw_entries(frame, app, entries);
    Some(rule_row.y)
}

/// The style of a row of the entry `cursor`: the selection, dimmed without the focus.
fn row_style(app: &App, cursor: usize) -> Style {
    match (cursor == app.cursor, app.pane == Pane::List) {
        (false, _) => Style::new(),
        (true, true) => frame::selection(),
        (true, false) => frame::unfocused_selection(),
    }
}

/// The three rows of the search: the start, the line, and the dim row with the read moment or
/// the error of the parser. While the search takes the keys, the line shows the cursor and the
/// completion. An empty line shows what it takes.
fn draw_search(frame: &mut Frame<'_>, app: &App, area: Rect) {
    let editing = app.overlay == Some(Overlay::Search);
    let style = if editing {
        Style::new()
    } else {
        row_style(app, 0)
    };
    // The dim tone is unreadable on both grounds of the selection.
    let faint = frame::secondary(!editing && app.cursor == 0);
    let row = |offset: u16| Rect::new(area.x, area.y + offset, area.width, 1).intersection(area);
    let start = match app.start() {
        Ok(start) => Span::raw(start.text),
        Err(error) => Span::styled(error, frame::alert()),
    };
    let start = Line::from(vec![Span::styled(START_LABEL, faint), start]);
    frame.render_widget(Paragraph::new(start).style(style), row(0));
    let label = if editing { frame::accent_bold() } else { faint };
    let suffix = if editing && let Some(rest) = app.completion() {
        Span::styled(rest, frame::dim())
    } else if app.form.line.text().is_empty() {
        Span::styled("a place, as Bern tomorrow around 11", faint)
    } else {
        Span::raw("")
    };
    let view = TextFieldView {
        field: &app.form.line,
        prefix: Span::styled(LINE_LABEL, label),
        suffix,
        style,
        cursor: editing,
        rows: Rows::One,
    };
    let line = row(1);
    if !line.is_empty() {
        // The field paints only its text, so the row gets the ground of the selection first.
        frame.buffer_mut().set_style(line, style);
        frame::draw_text_field(frame, line, &view);
    }
    let reading = match app.reading() {
        Ok(reading) => Span::styled(reading, faint),
        Err(error) => Span::styled(error, frame::alert()),
    };
    let reading = Line::from(vec![Span::raw(" ".repeat(LINE_LABEL.len())), reading]);
    frame.render_widget(Paragraph::new(reading).style(style), row(2));
}

/// The label of the start row.
const START_LABEL: &str = "from ";
/// The label of the line. The dim row starts under the text of the line.
const LINE_LABEL: &str = "to ";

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
        let (text, adventure) = if part == 0 {
            (Span::raw(format::places(trip)), Vec::new())
        } else {
            let adventure = app.trip_adventure(trip).map(|adventure| {
                Span::styled(format!(" {}", adventure.name), frame::secondary(selected))
            });
            let row = Span::styled(
                format::second_row(trip, &app.zone),
                frame::secondary(selected),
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
