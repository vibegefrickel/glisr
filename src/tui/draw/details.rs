//! The details of one list below its header: the pie of the categories with its legend, then
//! the full note and the links. The pie stays. The note and the links scroll together.

use ratatui::{
    Frame,
    layout::{Position, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
};
use tuilibr::cells;

use crate::{
    chart,
    model::{Link, List, Totals},
    tui::{
        app::{App, ContentLine},
        colors,
        draw::body::{draw_body, fit, heading_block, right, widest},
        format, frame,
    },
};

/// The fewest rows of the pie. A shorter room shows no pie.
const PIE_MIN_ROWS: u16 = 4;
/// The rows of the pie when the pane has room. 10 rows give a circle of 40 dots.
const PIE_ROWS: u16 = 10;
/// The most rows of the pie, for a list with many categories in its legend.
const PIE_MAX_ROWS: u16 = 14;
/// The note and the links keep this many rows below the pie, so a short pane drops the pie first.
const BODY_MIN_ROWS: u16 = 3;
/// The columns between the pie and the legend.
const GAP: u16 = 2;
/// The narrowest legend. A narrower room shows the legend without the pie.
const LEGEND_MIN_COLUMNS: u16 = 24;
/// The colour swatch at the start of a legend row and the space after it.
const SWATCH: &str = "██ ";

/// Draws the details into `area`, the room below the header. Returns the row of the rule under
/// the pie.
pub(super) fn draw_details(frame: &mut Frame<'_>, app: &mut App, area: Rect) -> Vec<u16> {
    app.content_width = usize::from(area.width);
    let (lines, body, rules) = {
        let Some(list) = app.selected_list() else {
            draw_body(frame, app, area, Vec::new());
            return Vec::new();
        };
        let mut rules = Vec::new();
        let mut top = area.y;
        let (rows, pie) = pie_block(list.categories.len(), area);
        if rows > 0 {
            let block = Rect {
                y: top,
                height: rows,
                ..area
            };
            draw_pie_block(frame, app, list, block, pie);
            rules.push(block.bottom());
            top = block.bottom() + 1;
        }
        let body = Rect {
            y: top.min(area.bottom()),
            height: area.bottom().saturating_sub(top),
            ..area
        };
        (body_lines(app, list, usize::from(area.width)), body, rules)
    };
    draw_body(frame, app, body, lines);
    rules
}

/// The rows of the pie in `room` rows below the header rule: `PIE_ROWS`, or one legend row per
/// category and one for the total up to `PIE_MAX_ROWS`. A list without categories or a short
/// pane has no pie.
fn pie_rows(categories: usize, room: u16) -> u16 {
    let free = room.saturating_sub(1 + BODY_MIN_ROWS);
    if categories == 0 || free < PIE_MIN_ROWS {
        return 0;
    }
    cells::to_u16(categories + 1)
        .clamp(PIE_ROWS, PIE_MAX_ROWS)
        .min(free)
}

/// The rows of the block of the pie and the legend in `area`, and the rows of the pie. A narrow
/// pane makes the pie smaller, and a narrower pane shows the legend only, in its own rows.
fn pie_block(categories: usize, area: Rect) -> (u16, u16) {
    let rows = pie_rows(categories, area.height);
    let legend = cells::to_u16(categories + 1).min(rows);
    let fit = area.width.saturating_sub(GAP + LEGEND_MIN_COLUMNS) / 2;
    match rows.min(fit) {
        pie if pie >= PIE_MIN_ROWS => (pie.max(legend), pie),
        _ => (legend, 0),
    }
}

/// The pie of the measure of `t` with `pie` rows at the left of `block`, and the legend beside
/// it. Without the pie, the legend takes the whole block. A list with more categories than rows
/// shows the first ones in the legend, and all of them in the pie.
fn draw_pie_block(frame: &mut Frame<'_>, app: &App, list: &List, block: Rect, pie: u16) {
    let values: Vec<u32> = list
        .categories
        .iter()
        .map(|category| {
            Totals::of_category(category, &app.library)
                .measure(app.measure)
                .value()
        })
        .collect();
    let legend_x = if pie > 0 {
        let pie_area = Rect {
            width: pie * 2,
            height: pie,
            ..block
        };
        draw_pie(frame, &values, pie_area);
        pie_area.right() + GAP
    } else {
        block.x
    };
    let legend = Rect {
        x: legend_x,
        width: block.right().saturating_sub(legend_x),
        ..block
    };
    let lines = legend_lines(app, list, &values, legend);
    // The legend sits in the middle of the height of the pie.
    let height = cells::to_u16(lines.len()).min(legend.height);
    let legend = Rect {
        y: legend.y + (legend.height - height) / 2,
        height,
        ..legend
    };
    frame.render_widget(Paragraph::new(lines), legend);
}

/// The Braille cells of the pie, each in the colour of its category.
fn draw_pie(frame: &mut Frame<'_>, values: &[u32], area: Rect) {
    let grid = chart::pie(values, area.width, area.height);
    let buffer = frame.buffer_mut();
    for (row, cells_of_row) in (area.y..).zip(grid) {
        for (column, pie_cell) in (area.x..).zip(cells_of_row) {
            let Some(pie_cell) = pie_cell else {
                continue;
            };
            if let Some(cell) = buffer.cell_mut(Position::new(column, row)) {
                cell.set_char(pie_cell.symbol)
                    .set_fg(colors::category_color(pie_cell.slice));
            }
        }
    }
}

/// One row per category with the swatch, the name, the weight and the share, then the total of
/// the measure in bold. A pie with more categories than rows shows the first ones.
fn legend_lines(app: &App, list: &List, values: &[u32], area: Rect) -> Vec<Line<'static>> {
    let shown = usize::from(area.height.saturating_sub(1));
    let total: u32 = values.iter().sum();
    let measure = format::measure_name(app.measure);
    let weights: Vec<String> = values.iter().map(|value| format!("{value} g")).collect();
    let total_text = format!("{total} g");
    let weight = widest(
        weights
            .iter()
            .take(shown)
            .map(String::as_str)
            .chain([total_text.as_str()]),
        0,
    );
    let share = "100 %".len();
    let width = usize::from(area.width);
    let names = list
        .categories
        .iter()
        .take(shown)
        .map(|category| category.name.as_str());
    let name = widest(names.chain([measure]), 0)
        .min(width.saturating_sub(SWATCH.chars().count() + 1 + weight + 1 + share));
    let mut lines: Vec<Line<'static>> = list
        .categories
        .iter()
        .zip(values)
        .zip(&weights)
        .take(shown)
        .enumerate()
        .map(|(position, ((category, value), weight_text))| {
            Line::from(vec![
                Span::styled(SWATCH, Style::new().fg(colors::category_color(position))),
                Span::raw(fit(&category.name, name)),
                Span::raw(" "),
                Span::raw(right(weight_text, weight)),
                Span::raw(" "),
                Span::styled(right(&percent(*value, total), share), frame::dim()),
            ])
        })
        .collect();
    let bold = Style::new().add_modifier(Modifier::BOLD);
    lines.push(Line::from(vec![
        Span::raw(" ".repeat(SWATCH.chars().count())),
        Span::styled(fit(measure, name), bold),
        Span::raw(" "),
        Span::styled(right(&total_text, weight), bold),
    ]));
    lines
}

/// The share of `value` in `total` in whole percent, rounded. A total of 0 gives `0 %`.
fn percent(value: u32, total: u32) -> String {
    let share = (u64::from(value) * 100 + u64::from(total) / 2)
        .checked_div(u64::from(total))
        .unwrap_or(0);
    format!("{share} %")
}

/// One line per note line, the heading of the links and one line per link.
fn body_lines(app: &App, list: &List, width: usize) -> Vec<Line<'static>> {
    let note = format::wrap(&list.description, width);
    let label = widest(list.links.iter().map(Link::shown_label), 0).min(width / 3);
    app.content_lines()
        .iter()
        .filter_map(|line| match line {
            ContentLine::Note(index) => Some(Line::from(Span::styled(
                note.get(*index).cloned().unwrap_or_default(),
                frame::note(),
            ))),
            ContentLine::Blank => Some(Line::default()),
            ContentLine::Links => Some(links_heading(list, width)),
            ContentLine::Link(id) => list.links.iter().find(|link| link.id == *id).map(|link| {
                let url = width.saturating_sub(label + 2);
                Line::from(vec![
                    Span::raw(fit(link.shown_label(), label)),
                    Span::raw("  "),
                    Span::styled(fit(&link.url, url), frame::dim()),
                ])
            }),
            _ => None,
        })
        .collect()
}

/// The heading of the links as a block in the neutral colour, with the link count or the hint
/// of `a`.
fn links_heading(list: &List, width: usize) -> Line<'static> {
    let summary = if list.links.is_empty() {
        "a adds a link".to_owned()
    } else {
        format::count(list.links.len(), "link", "links")
    };
    heading_block(
        "Links".to_owned(),
        summary,
        colors::neutral_heading(),
        width,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pie_takes_a_row_per_category_and_the_total_within_its_bounds() {
        assert_eq!(pie_rows(0, 40), 0, "no categories, no pie");
        assert_eq!(pie_rows(2, 40), PIE_ROWS);
        assert_eq!(pie_rows(12, 40), 13);
        assert_eq!(pie_rows(30, 40), PIE_MAX_ROWS);
        assert_eq!(pie_rows(6, 10), 6, "the body keeps its rows");
        assert_eq!(pie_rows(6, 7), 0, "a short pane drops the pie");
    }

    #[test]
    fn a_narrow_pane_makes_the_pie_smaller_then_shows_the_legend_only() {
        let area = |width| Rect::new(0, 0, width, 40);
        assert_eq!(pie_block(3, area(80)), (PIE_ROWS, PIE_ROWS));
        assert_eq!(pie_block(3, area(42)), (8, 8));
        assert_eq!(
            pie_block(12, area(42)),
            (13, 8),
            "the legend is taller than the pie"
        );
        assert_eq!(
            pie_block(3, area(30)),
            (4, 0),
            "the legend only, in its own rows"
        );
        assert_eq!(pie_block(0, area(80)), (0, 0));
    }

    #[test]
    fn the_share_rounds_to_whole_percent() {
        assert_eq!(percent(1, 3), "33 %");
        assert_eq!(percent(2, 3), "67 %");
        assert_eq!(percent(5, 5), "100 %");
        assert_eq!(percent(0, 0), "0 %");
    }
}
