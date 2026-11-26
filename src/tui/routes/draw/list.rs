//! The list pane: the heading of the planned group with its count, its entries, a rule, then the
//! heading of the done group and its entries. Each entry has two rows.

use ratatui::{
    Frame,
    layout::Rect,
    style::{Modifier, Style},
    text::Span,
    widgets::Paragraph,
};

use crate::{
    model::Status,
    tui::{
        frame::{self, lines::rule, spread},
        routes::{
            app::{App, Line, Pane},
            format,
        },
    },
};

/// Draws the visible lines and stores the rows of each entry for the mouse. Returns the row of
/// the rule between the groups, if it shows.
pub(super) fn draw_list(frame: &mut Frame<'_>, app: &mut App, area: Rect) -> Option<u16> {
    app.rows = usize::from(area.height).max(1);
    // A taller pane can show lines above the old scroll, so the scroll moves back first.
    app.scroll = app.scroll.min(app.lines().len().saturating_sub(app.rows));
    app.keep_cursor_visible();
    let width = usize::from(area.width);
    let mut rule_row = None;
    let mut entries = Vec::new();
    for (offset, line) in app
        .lines()
        .into_iter()
        .skip(app.scroll)
        .take(app.rows)
        .enumerate()
    {
        let row = Rect {
            y: area.y + tuilibr::cells::to_u16(offset),
            height: 1,
            ..area
        };
        if row.is_empty() {
            continue;
        }
        match line {
            Line::Heading(status) => {
                let text = heading(status, app.group_count(status), width);
                frame.render_widget(Paragraph::new(text), row);
            }
            Line::Rule => {
                rule(frame.buffer_mut(), row);
                rule_row = Some(row.y);
            }
            Line::Entry { index, row: part } => {
                draw_entry_row(frame, app, index, part, row);
                if part == 0 {
                    entries.push((index, Rect { height: 2, ..row }.intersection(area)));
                }
            }
        }
    }
    app.mouse.layout.entries = entries;
    rule_row
}

/// The name of the group in bold, and its count as a pill at the right edge.
fn heading(status: Status, count: usize, width: usize) -> ratatui::text::Line<'static> {
    let name = match status {
        Status::Planned => "Planned",
        Status::Done => "Done",
    };
    let pill = if count == 0 {
        Vec::new()
    } else {
        vec![Span::styled(format!(" {count} "), frame::pill())]
    };
    spread(
        vec![Span::styled(
            name,
            Style::new().add_modifier(Modifier::BOLD),
        )],
        pill,
        width,
    )
}

/// One row of an entry: the name on the first row, the dates or the stats on the second.
fn draw_entry_row(frame: &mut Frame<'_>, app: &App, index: usize, part: u16, area: Rect) {
    let Some(adventure) = app.adventure_at(index) else {
        return;
    };
    let selected = index == app.cursor;
    let focused = app.pane == Pane::Adventures;
    let style = match (selected, focused) {
        (false, _) => Style::new(),
        (true, true) => frame::selection(),
        (true, false) => frame::unfocused_selection(),
    };
    let text = if part == 0 {
        // The adventure that a merge takes away keeps a mark, so the user sees what goes.
        let mark = if app.merge_from() == Some(adventure.id) {
            "» "
        } else {
            ""
        };
        Span::raw(format!("{mark}{}", adventure.name))
    } else {
        Span::styled(
            format::second_row(adventure),
            frame::secondary(selected, focused),
        )
    };
    let line = spread(vec![text], Vec::new(), usize::from(area.width));
    frame.render_widget(Paragraph::new(line).style(style), area);
}
