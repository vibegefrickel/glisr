//! The list pane: the heading of the planned group with its count, its entries, a rule, then the
//! heading of the done group and its entries. Each entry has two rows beside the icon of its
//! activity, as a list entry of the Gear tab.

use ratatui::{
    Frame,
    layout::Rect,
    style::{Modifier, Style},
    text::Span,
    widgets::Paragraph,
};

use crate::{
    model::{Adventure, Status},
    tui::{
        frame::{self, ENTRY_ROWS, EntryView, lines::rule, spread},
        pictures::PictureCache,
        routes::{
            app::{App, Line, Pane},
            draw::activity_icon,
            format,
        },
    },
};

/// Draws the visible lines and stores the rows of each entry for the mouse. Returns the row of
/// the rule between the groups, if it shows.
pub(super) fn draw_list(
    frame: &mut Frame<'_>,
    app: &mut App,
    pictures: &mut PictureCache,
    area: Rect,
) -> Option<u16> {
    app.rows = usize::from(area.height).max(1);
    // A taller pane can show lines above the old scroll, so the scroll moves back first.
    app.scroll = app.scroll.min(app.lines().len().saturating_sub(app.rows));
    app.keep_cursor_visible();
    let width = usize::from(area.width);
    let mut rule_row = None;
    let mut entries = Vec::new();
    let visible: Vec<Line> = app
        .lines()
        .into_iter()
        .skip(app.scroll)
        .take(app.rows)
        .collect();
    for (offset, &line) in visible.iter().enumerate() {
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
            // The first row drew the whole entry.
            Line::Entry { row: 1, .. } if offset > 0 => {}
            Line::Entry { index, row: part } => {
                let whole = part == 0 && offset + 1 < visible.len();
                if whole {
                    let rect = Rect {
                        height: ENTRY_ROWS,
                        ..row
                    }
                    .intersection(area);
                    draw_entry(frame, app, pictures, index, rect);
                } else {
                    draw_cut_row(frame, app, pictures, (index, part), row);
                }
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

/// The entry `index` as a Gear list entry: the icon of its activity, the name on the first row,
/// and the dates or the stats on the second.
fn draw_entry(
    frame: &mut Frame<'_>,
    app: &App,
    pictures: &mut PictureCache,
    index: usize,
    area: Rect,
) {
    let Some(adventure) = app.adventure_at(index) else {
        return;
    };
    let selected = index == app.cursor && !super::overlay_shows(app);
    let view = EntryView {
        name: name(app, adventure),
        faint: false,
        count: 0,
        second_row: (
            vec![Span::styled(
                format::second_row(adventure),
                frame::secondary(selected),
            )],
            Vec::new(),
        ),
        selected,
        focused: app.pane == Pane::Adventures,
    };
    let mut icon = activity_icon(pictures, adventure.activity);
    frame::draw_entry(frame, &mut icon, view, area);
}

/// The name, with a mark on the adventure that a merge takes away, so the user sees what goes.
fn name(app: &App, adventure: &Adventure) -> String {
    let mark = if app.merge_from() == Some(adventure.id) {
        "» "
    } else {
        ""
    };
    format!("{mark}{}", adventure.name)
}

/// One row of an entry that the edge of the pane cuts. Kitty cannot clip a picture, so the row
/// shows only its text, beside an empty box as wide as the icon box.
fn draw_cut_row(
    frame: &mut Frame<'_>,
    app: &App,
    pictures: &PictureCache,
    (index, part): (usize, u16),
    area: Rect,
) {
    let Some(adventure) = app.adventure_at(index) else {
        return;
    };
    let selected = index == app.cursor;
    let style = match (selected, app.pane == Pane::Adventures) {
        (false, _) => Style::new(),
        (true, true) => frame::selection(),
        (true, false) => frame::unfocused_selection(),
    };
    let columns = if pictures.shows_pictures() {
        frame::square_columns(pictures.cell_size(), ENTRY_ROWS)
    } else {
        frame::GLYPH_COLUMNS
    };
    // One blank column separates the text from the box, as in `frame::draw_entry`.
    let used = (columns + 1).min(area.width);
    let text = Rect {
        x: area.x + used,
        width: area.width - used,
        ..area
    };
    let span = if part == 0 {
        Span::raw(name(app, adventure))
    } else {
        Span::styled(format::second_row(adventure), frame::secondary(selected))
    };
    let line = spread(vec![span], Vec::new(), usize::from(text.width));
    frame.render_widget(Paragraph::new(line).style(style), text);
}
