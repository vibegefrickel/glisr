//! The list pane: the search at the top and a line under it, which do not scroll, then the saved
//! transports as Gear list entries: the icon of the kind of transport that takes the most time
//! of both ways, the places of the ways, then the departure of the way there, the day of the way
//! back and the adventure of a linked transport.

use ratatui::{
    Frame,
    layout::Rect,
    style::Style,
    text::{Line, Span},
    widgets::{Paragraph, Wrap},
};

use crate::{
    model::Transport,
    tui::{
        frame::{self, ENTRY_ROWS, EntryView, Rows, TextFieldView, lines::rule},
        pictures::PictureCache,
        transport::{
            app::{App, Field, Overlay, Pane},
            draw::mainly_icon,
            format,
        },
    },
};

/// The rows of the search: the start, the line, the dim row, then the rule under them.
pub(super) const SEARCH_ROWS: u16 = 4;

/// Draws the search and the visible transports, and stores their rows for the mouse. Returns
/// the row of the line under the search.
pub(super) fn draw_list(
    frame: &mut Frame<'_>,
    app: &mut App,
    pictures: &mut PictureCache,
    area: Rect,
) -> Option<u16> {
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
    draw_entries(frame, app, pictures, entries);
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
/// the error of the parser. While the search takes the keys, the field with the keys shows the
/// cursor and the completion. An empty start shows home, and an empty line shows what it takes.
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
    let focus = editing.then_some(app.form.focus);
    let completion = |field| {
        (focus == Some(field))
            .then(|| app.completion())
            .flatten()
            .map(|rest| Span::styled(rest, frame::dim()))
    };
    let home = if app.form.from.text().trim().is_empty() {
        match app.start() {
            Ok(Some(home)) => Span::styled(format!("home, {}", home.text), faint),
            Ok(None) => Span::raw(""),
            Err(error) => Span::styled(error, frame::alert()),
        }
    } else {
        Span::raw("")
    };
    let hint = if app.form.line.text().is_empty() {
        Span::styled("a place, as Bern tomorrow around 11", faint)
    } else {
        Span::raw("")
    };
    let fields = [
        (Field::From, &app.form.from, START_LABEL, home),
        (Field::To, &app.form.line, LINE_LABEL, hint),
    ];
    for (offset, (field, text, label, empty)) in (0..).zip(fields) {
        let label_style = if focus == Some(field) {
            frame::accent_bold()
        } else {
            faint
        };
        let view = TextFieldView {
            field: text,
            prefix: Span::styled(label, label_style),
            suffix: completion(field).unwrap_or(empty),
            style,
            cursor: focus == Some(field),
            rows: Rows::One,
        };
        let line = row(offset);
        if !line.is_empty() {
            // The field paints only its text, so the row gets the ground of the selection first.
            frame.buffer_mut().set_style(line, style);
            frame::draw_text_field(frame, line, &view);
        }
    }
    let reading = match app.reading() {
        Ok(reading) => Span::styled(reading, faint),
        Err(error) => Span::styled(error, frame::alert()),
    };
    let reading = Line::from(vec![Span::raw(" ".repeat(LINE_LABEL.len())), reading]);
    frame.render_widget(Paragraph::new(reading).style(style), row(2));
}

/// The label of the start row. Both labels are equally wide, so the two names start in one
/// column, and the dim row starts under them.
const START_LABEL: &str = "from ";
/// The label of the line.
const LINE_LABEL: &str = "to   ";

/// The visible transports, or a note without one.
fn draw_entries(frame: &mut Frame<'_>, app: &mut App, pictures: &mut PictureCache, area: Rect) {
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
    // Kitty cannot cut a picture, so only whole entries draw. The scroll is even, so only the
    // last row of an odd pane stays empty.
    let first = app.scroll / 2;
    for (offset, index) in (first..app.order.len()).enumerate() {
        let y = tuilibr::cells::to_u16(offset * 2);
        if y + ENTRY_ROWS > area.height {
            break;
        }
        let Some(transport) = app.transport_at(index).cloned() else {
            break;
        };
        let entry = Rect {
            y: area.y + y,
            height: ENTRY_ROWS,
            ..area
        };
        let cursor = index + 1;
        draw_entry(frame, app, pictures, &transport, cursor, entry);
        app.layout.entries.push((cursor, entry));
    }
}

/// One transport as a Gear list entry, with the adventure of a linked transport at the right of
/// the second row.
fn draw_entry(
    frame: &mut Frame<'_>,
    app: &App,
    pictures: &mut PictureCache,
    transport: &Transport,
    cursor: usize,
    area: Rect,
) {
    let selected = cursor == app.cursor;
    let adventure = app
        .transport_adventure(transport)
        .map(|adventure| Span::styled(format!(" {}", adventure.name), frame::secondary(selected)));
    let view = EntryView {
        name: format::places(transport),
        faint: false,
        count: 0,
        second_row: (
            vec![Span::styled(
                format::second_row(transport, &app.zone),
                frame::secondary(selected),
            )],
            adventure.into_iter().collect(),
        ),
        selected,
        focused: app.pane == Pane::List,
    };
    let mut icon = mainly_icon(pictures, format::transport_mainly(transport));
    frame::draw_entry(frame, &mut icon, view, area);
}
