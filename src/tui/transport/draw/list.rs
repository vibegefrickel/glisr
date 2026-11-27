//! The list pane: the adventures with transport in the two groups of the Routes tab. Row 2 of an
//! entry shows the departure of the outbound trip, or `no trip`.

use ratatui::{
    Frame,
    layout::Rect,
    style::{Modifier, Style},
    text::Span,
    widgets::{Paragraph, Wrap},
};

use crate::{
    model::{Direction, Status},
    tui::{
        frame::{self, lines::rule, spread},
        transport::{
            app::{App, Pane},
            format,
        },
    },
};

/// One line of the list on the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Line {
    Heading(Status),
    Entry { index: usize, row: u16 },
    Rule,
}

/// The lines of the list: the heading of the planned group, its entries, the rule, the heading
/// of the done group and its entries.
fn lines(app: &App) -> Vec<Line> {
    let entry = |index: usize| [0, 1].map(|row| Line::Entry { index, row });
    let mut lines = vec![Line::Heading(Status::Planned)];
    lines.extend((0..app.planned).flat_map(entry));
    lines.push(Line::Rule);
    lines.push(Line::Heading(Status::Done));
    lines.extend((app.planned..app.order.len()).flat_map(entry));
    lines
}

/// Draws the visible lines and stores the rows of each entry for the mouse. Returns the row of
/// the rule between the groups, if it shows.
pub(super) fn draw_list(frame: &mut Frame<'_>, app: &mut App, area: Rect) -> Option<u16> {
    app.layout.entries.clear();
    if app.order.is_empty() {
        let note = if app.adventures.is_empty() {
            "No adventures yet. Add one in the Routes tab."
        } else {
            "No transport yet.\nPress a to pick an adventure, or g t in the Routes tab."
        };
        let paragraph = Paragraph::new(note)
            .style(frame::note())
            .wrap(Wrap { trim: true });
        frame.render_widget(paragraph, area);
        return None;
    }
    app.rows = usize::from(area.height).max(1);
    let all = lines(app);
    app.scroll = app.scroll.min(all.len().saturating_sub(app.rows));
    app.keep_cursor_visible();
    let width = usize::from(area.width);
    let mut rule_row = None;
    for (offset, line) in all.into_iter().skip(app.scroll).take(app.rows).enumerate() {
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
                    let entry = Rect { height: 2, ..row }.intersection(area);
                    app.layout.entries.push((index, entry));
                }
            }
        }
    }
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
    let bold = Style::new().add_modifier(Modifier::BOLD);
    spread(vec![Span::styled(name, bold)], pill, width)
}

/// One row of an entry: the name on the first row, the outbound departure on the second.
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
        Span::raw(adventure.name.clone())
    } else {
        let outbound = app.trip(adventure.id, Direction::Outbound);
        Span::styled(
            format::second_row(outbound, &app.zone),
            frame::secondary(selected, focused),
        )
    };
    let line = spread(vec![text], Vec::new(), usize::from(area.width));
    frame.render_widget(Paragraph::new(line).style(style), area);
}
