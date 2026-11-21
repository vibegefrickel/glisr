//! The scrolling lines of the right pane, one row per line, and the helpers for the columns of
//! the three views.

use ratatui::{
    Frame,
    layout::Rect,
    style::Style,
    text::{Line, Span},
    widgets::Paragraph,
};
use tuilibr::cells;

use crate::tui::gear::{
    app::{App, Pane},
    frame::{self, display_width, spread, truncate_width},
};

/// Draws the visible part of `lines` in `area` and stores the row of each line for the mouse.
/// The line of the cursor takes the selection. The style of a line fills its whole row.
pub(super) fn draw_body(
    frame: &mut Frame<'_>,
    app: &mut App,
    area: Rect,
    lines: Vec<Line<'static>>,
) {
    app.content_drawn(usize::from(area.height), lines.len());
    if area.is_empty() {
        app.mouse.layout.lines = Vec::new();
        return;
    }
    let focused = app.pane == Pane::Content;
    let mut drawn = Vec::new();
    let visible = lines
        .into_iter()
        .enumerate()
        .skip(app.content_scroll)
        .take(app.content_rows);
    for (slot, (index, line)) in visible.enumerate() {
        let rect = Rect {
            y: area.y.saturating_add(cells::to_u16(slot)),
            height: 1,
            ..area
        };
        // The style of a line fills its whole row, so a heading is a block across the pane.
        let (line, style) = if index == app.content_cursor {
            (plain(line), selection(focused))
        } else {
            let style = line.style;
            (line, style)
        };
        frame.render_widget(Paragraph::new(line).style(style), rect);
        drawn.push((index, rect));
    }
    app.mouse.layout.lines = drawn;
}

/// The selection of the pane with the focus, or the selection without the focus.
const fn selection(focused: bool) -> Style {
    if focused {
        frame::selection()
    } else {
        frame::unfocused_selection()
    }
}

/// The line without its colours and the colours of its spans, so the selection colours the whole
/// line. The bold of a heading stays.
fn plain(line: Line<'static>) -> Line<'static> {
    let spans: Vec<Span<'static>> = line
        .spans
        .into_iter()
        .map(|mut span| {
            span.style.fg = None;
            span.style.bg = None;
            span
        })
        .collect();
    Line::from(spans)
}

/// A heading as a block across the pane: `name` at the left and `summary` at the right edge,
/// both in `style`, and `style` on the whole row.
pub(super) fn heading_block(
    name: String,
    summary: String,
    style: Style,
    width: usize,
) -> Line<'static> {
    spread(
        vec![Span::styled(name, style)],
        vec![Span::styled(summary, style)],
        width,
    )
    .style(style)
}

/// `text` in exactly `width` cells: cut with `…` or filled with spaces at the end.
pub(super) fn fit(text: &str, width: usize) -> String {
    let cut = truncate_width(text, width);
    let fill = width.saturating_sub(display_width(&cut));
    format!("{cut}{}", " ".repeat(fill))
}

/// `text` right-aligned in `width` cells, for a column of numbers.
pub(super) fn right(text: &str, width: usize) -> String {
    let fill = width.saturating_sub(display_width(text));
    format!("{}{text}", " ".repeat(fill))
}

/// The widest of `texts`, at least `minimum`, for the width of a column.
pub(super) fn widest<'a>(texts: impl IntoIterator<Item = &'a str>, minimum: usize) -> usize {
    texts
        .into_iter()
        .map(display_width)
        .max()
        .unwrap_or(0)
        .max(minimum)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fit_cuts_or_fills_to_the_width() {
        assert_eq!(fit("Tarp", 6), "Tarp  ");
        assert_eq!(fit("Sleeping bag", 6), "Sleep…");
        assert_eq!(fit("Tarp", 0), "");
    }

    #[test]
    fn right_aligns_and_keeps_a_long_text() {
        assert_eq!(right("217 g", 7), "  217 g");
        assert_eq!(right("10065 g", 3), "10065 g");
    }

    #[test]
    fn widest_takes_the_minimum_without_texts() {
        assert_eq!(widest(["a", "abc"], 2), 3);
        assert_eq!(widest([], 4), 4);
    }
}
