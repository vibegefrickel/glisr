//! The view of one list: three header rows, the chart, then the categories with their rows. The
//! header and the chart stay, and only the categories scroll.

use ratatui::{
    Frame,
    layout::Rect,
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
};

use crate::{
    model::{Category, CategoryId, Item, List, Row, RowId, Totals},
    tui::{
        app::{App, ContentLine},
        draw::{
            body::{draw_body, fit, right, widest},
            chart::{self, MAX_ROWS},
        },
        format::{self, FLAG_COLUMNS, STAR},
        frame::{self, spread},
    },
};

/// The rows of the header: the name, the description and the totals.
const HEADER_ROWS: u16 = 3;
/// The chart gives way to the categories in a short pane, so they keep this many rows.
const BODY_MIN_ROWS: u16 = 3;

/// Draws the list into `area`. Returns the rows of the rule under the header and of the rule
/// under the chart.
pub(super) fn draw_list(frame: &mut Frame<'_>, app: &mut App, area: Rect) -> Vec<u16> {
    let (lines, body, rules) = {
        let Some(list) = app.selected_list() else {
            draw_body(frame, app, area, Vec::new());
            return Vec::new();
        };
        let width = usize::from(area.width);
        let header = Rect {
            height: HEADER_ROWS.min(area.height),
            ..area
        };
        frame.render_widget(Paragraph::new(header_lines(app, list, width)), header);
        let mut rules = Vec::new();
        let mut top = header.bottom();
        if area.bottom() > top {
            rules.push(top);
            top += 1;
        }
        let chart_rows = chart_rows(list.categories.len(), area.bottom().saturating_sub(top));
        if chart_rows > 0 {
            let chart_area = Rect {
                y: top,
                height: chart_rows,
                ..area
            };
            chart::draw_chart(frame, app, &list.categories, chart_area);
            rules.push(chart_area.bottom());
            top = chart_area.bottom() + 1;
        }
        let body = Rect {
            y: top.min(area.bottom()),
            height: area.bottom().saturating_sub(top),
            ..area
        };
        (body_lines(app, list, width), body, rules)
    };
    draw_body(frame, app, body, lines);
    rules
}

/// The rows of the chart in `room` rows below the header rule: one per category, at most
/// `MAX_ROWS`. The categories keep at least `BODY_MIN_ROWS` rows, so a short pane has no chart.
fn chart_rows(categories: usize, room: u16) -> u16 {
    let free = room.saturating_sub(1 + BODY_MIN_ROWS);
    u16::try_from(categories.min(MAX_ROWS))
        .unwrap_or(u16::MAX)
        .min(free)
}

/// The name with the star and the total, the description, and the totals row.
fn header_lines(app: &App, list: &List, width: usize) -> Vec<Line<'static>> {
    let totals = Totals::of_list(list, &app.library);
    let bold = Style::new().add_modifier(Modifier::BOLD);
    let mut name = vec![Span::styled(list.name.clone(), bold)];
    if list.starred {
        name.push(Span::styled(format!(" {STAR}"), bold));
    }
    let total = vec![Span::styled(format!("total {}", totals.total), bold)];
    vec![
        spread(name, total, width),
        Line::from(Span::styled(list.description.clone(), frame::note())),
        Line::from(totals_text(&totals, width)),
    ]
}

/// The totals row. A narrow pane drops the unit `g`, so the four numbers fit more often.
fn totals_text(totals: &Totals, width: usize) -> String {
    let full = format!(
        "pack {} · base {} · worn {} · consumable {}",
        totals.pack, totals.base, totals.worn, totals.consumable
    );
    if frame::display_width(&full) <= width {
        return full;
    }
    format!(
        "pack {} · base {} · worn {} · consumable {}",
        totals.pack.value(),
        totals.base.value(),
        totals.worn.value(),
        totals.consumable.value()
    )
}

/// One line per heading and per row of the view.
fn body_lines(app: &App, list: &List, width: usize) -> Vec<Line<'static>> {
    let content = app.content_lines();
    let rows: Vec<(&Row, &Item)> = content
        .iter()
        .filter_map(|line| match line {
            ContentLine::Row(category, row) => row_with_item(app, list, *category, *row),
            _ => None,
        })
        .collect();
    let columns = Columns::new(&rows, width);
    content
        .iter()
        .filter_map(|line| match line {
            ContentLine::Category(id) => {
                category(list, *id).map(|category| heading(app, category, width))
            }
            ContentLine::Row(category, row) => row_with_item(app, list, *category, *row)
                .map(|(row, item)| columns.row_line(row, item)),
            _ => None,
        })
        .collect()
}

/// The category `id` of `list`.
fn category(list: &List, id: CategoryId) -> Option<&Category> {
    list.categories.iter().find(|category| category.id == id)
}

/// The row `id` in the category `category` of `list`, with its item.
fn row_with_item<'a>(
    app: &'a App,
    list: &'a List,
    category_id: CategoryId,
    id: RowId,
) -> Option<(&'a Row, &'a Item)> {
    let row = category(list, category_id)?
        .rows
        .iter()
        .find(|row| row.id == id)?;
    Some((row, app.library.item(row.item)?))
}

/// The name of a category with the row count and the subtotal at the right edge.
fn heading(app: &App, category: &Category, width: usize) -> Line<'static> {
    let totals = Totals::of_category(category, &app.library);
    let summary = format!(
        "{}  {}",
        format::count(totals.rows, "row", "rows"),
        totals.total
    );
    spread(
        vec![Span::styled(category.name.clone(), frame::heading())],
        vec![Span::styled(summary, frame::heading())],
        width,
    )
}

/// The widths of the columns of the rows.
struct Columns {
    qty: usize,
    name: usize,
    weight: usize,
    width: usize,
}

impl Columns {
    /// The flag column keeps its 12 cells. The name column takes the longest name, but leaves
    /// the flags, the `qty` and the weight their room.
    fn new(rows: &[(&Row, &Item)], width: usize) -> Self {
        let quantities: Vec<String> = rows.iter().map(|(row, _)| row.qty.to_string()).collect();
        let qty = widest(quantities.iter().map(String::as_str), 1);
        let weights: Vec<String> = rows
            .iter()
            .map(|(row, item)| line_weight(row, item))
            .collect();
        let weight = widest(weights.iter().map(String::as_str), 0);
        let room = width.saturating_sub(FLAG_COLUMNS + qty + 2 + weight + 1);
        let name = widest(rows.iter().map(|(_, item)| item.name.as_str()), 0).min(room);
        Self {
            qty,
            name,
            weight,
            width,
        }
    }

    /// The flags, the `qty`, the name and the description at the left, the weight × `qty` at
    /// the right. The description gives way first, the flags stay. A row that counts 0 g is
    /// dim.
    fn row_line(&self, row: &Row, item: &Item) -> Line<'static> {
        let counts = row.qty > 0 && !row.flags.partner;
        let (text, note) = if counts {
            (Style::new(), frame::note())
        } else {
            (frame::dim(), frame::dim())
        };
        let mut left = vec![
            Span::styled(format::flag_column(row.flags), text),
            Span::styled(right(&row.qty.to_string(), self.qty), text),
            Span::raw("  "),
            Span::styled(fit(&item.name, self.name), text),
        ];
        if !item.description.is_empty() {
            left.push(Span::raw("  "));
            left.push(Span::styled(item.description.clone(), note));
        }
        let weight = vec![Span::styled(
            right(&line_weight(row, item), self.weight),
            text,
        )];
        spread(left, weight, self.width)
    }
}

/// The weight × `qty` of a row, as the row shows it.
fn line_weight(row: &Row, item: &Item) -> String {
    (item.weight * row.qty).to_string()
}
