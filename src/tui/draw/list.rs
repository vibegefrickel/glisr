//! The view of one list: the description and the totals row, the chart, then the categories
//! with their rows. The header and the chart stay, and only the categories scroll.

use ratatui::{
    Frame,
    layout::Rect,
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
};
use tuilibr::cells;

use crate::{
    model::{Category, CategoryId, Item, List, Row, RowId, Totals},
    tui::{
        app::{App, ContentLine},
        colors,
        draw::{
            body::{draw_body, fit, heading_block, right, widest},
            chart::{self, MAX_ROWS},
        },
        format::{self, FLAG_COLUMNS},
        frame::{self, spread, truncate_width},
    },
};

/// The categories keep this many rows below the header, so a long description gives way first.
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
        let header_lines = header_lines(app, list, width, usize::from(area.height));
        let header = Rect {
            height: cells::to_u16(header_lines.len()).min(area.height),
            ..area
        };
        frame.render_widget(Paragraph::new(header_lines), header);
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

/// The whole description, wrapped, then the totals row. The list name is in the title of the
/// pane already.
fn header_lines(app: &App, list: &List, width: usize, height: usize) -> Vec<Line<'static>> {
    let totals = Totals::of_list(list, &app.library);
    let mut description = format::wrap(&list.description, width);
    let room = description_room(description.len(), height);
    if description.len() > room {
        description.truncate(room);
        if let Some(last) = description.last_mut() {
            *last = truncate_width(&format!("{last}…"), width);
        }
    }
    let mut lines: Vec<Line<'static>> = description
        .into_iter()
        .map(|text| Line::from(Span::styled(text, frame::note())))
        .collect();
    lines.push(totals_line(&totals, width));
    lines
}

/// The rows of a description of `rows` rows in a pane of `height` rows. The whole description
/// shows while the totals row, the rule and `BODY_MIN_ROWS` rows stay. Else the header takes at
/// most half of the pane, and the last row of the description ends with `…`.
fn description_room(rows: usize, height: usize) -> usize {
    if rows + 2 + usize::from(BODY_MIN_ROWS) <= height {
        return rows;
    }
    (height / 2).saturating_sub(1).min(rows)
}

/// The totals row: pack, base, worn, consumable and the total in bold at the end. A narrow pane
/// drops the unit `g`, so the five numbers fit more often.
fn totals_line(totals: &Totals, width: usize) -> Line<'static> {
    let bold = Style::new().add_modifier(Modifier::BOLD);
    let full = format!(
        "pack {} · base {} · worn {} · consumable {} · ",
        totals.pack, totals.base, totals.worn, totals.consumable
    );
    let total = format!("total {}", totals.total);
    if frame::display_width(&full) + frame::display_width(&total) <= width {
        return Line::from(vec![Span::raw(full), Span::styled(total, bold)]);
    }
    let short = format!(
        "pack {} · base {} · worn {} · consumable {} · ",
        totals.pack.value(),
        totals.base.value(),
        totals.worn.value(),
        totals.consumable.value()
    );
    Line::from(vec![
        Span::raw(short),
        Span::styled(format!("total {}", totals.total.value()), bold),
    ])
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
            ContentLine::Category(id) => list
                .categories
                .iter()
                .position(|category| category.id == *id)
                .map(|position| heading(app, list, position, width)),
            ContentLine::Row(category, row) => row_with_item(app, list, *category, *row)
                .map(|(row, item)| columns.row_line(row, item)),
            ContentLine::Blank => Some(Line::default()),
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

/// The category at `position` of `list` as a block in its colour: the name at the left, the
/// row count and the subtotal at the right edge.
fn heading(app: &App, list: &List, position: usize, width: usize) -> Line<'static> {
    let Some(category) = list.categories.get(position) else {
        return Line::default();
    };
    let totals = Totals::of_category(category, &app.library);
    let summary = format!(
        "{}  {}",
        format::count(totals.rows, "row", "rows"),
        totals.total
    );
    let style = colors::category_heading(colors::category_color(position));
    heading_block(category.name.clone(), summary, style, width)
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
