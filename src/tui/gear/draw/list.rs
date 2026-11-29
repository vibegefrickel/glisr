//! The view of one list below its header: the categories with their rows. The details view
//! shows the chart and the note.

use ratatui::{
    Frame,
    layout::Rect,
    style::Style,
    text::{Line, Span},
};

use crate::{
    model::{Category, CategoryId, Item, List, Row, RowId, Totals},
    tui::gear::{
        app::{App, ContentLine},
        colors,
        draw::body::{draw_body, fit, heading_block, right, widest},
        format::{self, FLAG_COLUMNS},
        frame::{self, spread},
    },
};

/// Draws the list into `area`, the room below the header. The view has no rule.
pub(super) fn draw_list(frame: &mut Frame<'_>, app: &mut App, area: Rect) {
    app.content_width = usize::from(area.width);
    let lines = app
        .selected_list()
        .map_or_default(|list| body_lines(app, list, usize::from(area.width)));
    draw_body(frame, app, area, lines);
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
    /// The flag column keeps its 16 cells. The name column takes the longest name, but leaves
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

    /// The `qty`, the name and the description at the left, the flags and the weight × `qty`
    /// at the right. The empty cell of the last flag slot separates the flags from the weight.
    /// The description gives way first, the flags stay. A row that counts 0 g is dim. A packed
    /// row has a dim name, so the rows still to pack stand out.
    fn row_line(&self, row: &Row, item: &Item) -> Line<'static> {
        let counts = row.qty > 0 && !row.flags.partner;
        let (text, note) = if counts {
            (Style::new(), frame::note())
        } else {
            (frame::dim(), frame::dim())
        };
        let mut left = vec![
            Span::styled(right(&row.qty.to_string(), self.qty), text),
            Span::raw("  "),
            Span::styled(
                fit(&item.name, self.name),
                if row.flags.packed { frame::dim() } else { text },
            ),
        ];
        if !item.description.is_empty() {
            left.push(Span::raw("  "));
            left.push(Span::styled(item.description.clone(), note));
        }
        let flags_and_weight = vec![
            Span::styled(format::flag_column(row.flags), text),
            Span::styled(right(&line_weight(row, item), self.weight), text),
        ];
        spread(left, flags_and_weight, self.width)
    }
}

/// The weight × `qty` of a row, as the row shows it.
fn line_weight(row: &Row, item: &Item) -> String {
    (item.weight * row.qty).to_string()
}
