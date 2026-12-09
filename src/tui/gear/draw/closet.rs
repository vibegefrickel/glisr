//! The closet view: the items grouped by closet category. A heading shows the item count and
//! the subtotal. An item row shows the name, the description, the weight and the number of lists
//! that use the item.

use std::collections::HashMap;

use ratatui::{
    Frame,
    layout::Rect,
    text::{Line, Span},
};

use crate::{
    model::{ClosetCategoryId, Grams, Item, ItemId},
    tui::gear::{
        app::{App, ContentLine},
        colors,
        draw::body::{draw_body, fit, heading_block, right, widest},
        format,
        frame::{self, spread},
    },
};

/// The indent of an item row under its heading.
const INDENT: &str = "  ";

/// Draws the closet into `area`.
pub(super) fn draw_closet(frame: &mut Frame<'_>, app: &mut App, area: Rect) {
    let lines = closet_lines(app, usize::from(area.width));
    draw_body(frame, app, area, lines);
}

/// One line per heading and per item of the view.
fn closet_lines(app: &App, width: usize) -> Vec<Line<'static>> {
    let index = app.library.item_index();
    let content = app.content_lines();
    let uses = app.item_uses();
    let items: Vec<&Item> = content
        .iter()
        .filter_map(|line| match line {
            ContentLine::Item(id) => index.get(id).copied(),
            _ => None,
        })
        .collect();
    let columns = Columns::new(&items, &uses, width);
    content
        .iter()
        .filter_map(|line| match line {
            ContentLine::ClosetCategory(id) => Some(heading(app, *id, width)),
            ContentLine::Blank => Some(Line::default()),
            ContentLine::Item(id) => index
                .get(id)
                .map(|item| columns.item_line(item, uses.get(id).copied().unwrap_or(0))),
            _ => None,
        })
        .collect()
}

/// The name of a closet category with the item count and the subtotal at the right edge, as a
/// block in the neutral colour.
fn heading(app: &App, id: ClosetCategoryId, width: usize) -> Line<'static> {
    let library = &app.library;
    let name = library
        .closet_categories
        .iter()
        .find(|category| category.id == id)
        .map_or_else(String::new, |category| category.name.clone());
    let items: Vec<&Item> = library
        .items
        .iter()
        .filter(|item| item.closet_category == id)
        .collect();
    let subtotal: Grams = items.iter().map(|item| item.weight).sum();
    let summary = format!(
        "{}  {subtotal}",
        format::count(items.len(), "item", "items")
    );
    heading_block(name, summary, colors::neutral_heading(), width)
}

/// The widths of the columns of the item rows.
struct Columns {
    name: usize,
    weight: usize,
    uses: usize,
    width: usize,
}

impl Columns {
    /// The name column takes the longest name, but leaves the weight and the uses their room.
    fn new(items: &[&Item], uses: &HashMap<ItemId, usize>, width: usize) -> Self {
        let weights: Vec<String> = items.iter().map(|item| item.weight.to_string()).collect();
        let weight = widest(weights.iter().map(String::as_str), 0);
        let counts: Vec<String> = items
            .iter()
            .map(|item| uses_text(uses.get(&item.id).copied().unwrap_or(0)))
            .collect();
        let uses = widest(counts.iter().map(String::as_str), 0);
        let room = width.saturating_sub(INDENT.len() + weight + 2 + uses + 1);
        let name = widest(items.iter().map(|item| item.name.as_str()), 0).min(room);
        Self {
            name,
            weight,
            uses,
            width,
        }
    }

    /// The name and the description at the left, the weight and the uses at the right. The
    /// description gives way first.
    fn item_line(&self, item: &Item, uses: usize) -> Line<'static> {
        let mut left = vec![Span::raw(INDENT), Span::raw(fit(&item.name, self.name))];
        if !item.description.is_empty() {
            left.push(Span::raw("  "));
            left.push(Span::styled(item.description.clone(), frame::note()));
        }
        let right_side = vec![
            Span::raw(right(&item.weight.to_string(), self.weight)),
            Span::raw("  "),
            Span::styled(right(&uses_text(uses), self.uses), frame::dim()),
        ];
        spread(left, right_side, self.width)
    }
}

/// The number of lists that use an item: `1 list`, `3 lists`, or `unused`.
fn uses_text(uses: usize) -> String {
    if uses == 0 {
        "unused".to_owned()
    } else {
        format::count(uses, "list", "lists")
    }
}
