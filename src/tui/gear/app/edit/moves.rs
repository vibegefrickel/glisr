//! The moves of `J` and `K`: a list in its group, a row, a category, an item and a closet
//! category, each one step. The store keeps the positions dense.

use crate::{
    model::{CategoryId, ItemId, List, RowId},
    tui::gear::app::{App, Command, ContentLine, FIXED_ENTRIES, edit::Edit},
};

/// The position past the end of a category. The store puts the row at the end.
pub(super) const END: u32 = u32::MAX;

impl App {
    /// `J` and `K` in the left pane: the list goes one step inside its group, the starred lists
    /// or the others. A move never crosses the line between the groups.
    pub(super) fn move_list(&self, down: bool) -> Option<Command> {
        let from = self.entry_cursor;
        let to = step(from, down)?;
        let first_other = FIXED_ENTRIES + self.starred;
        if to < FIXED_ENTRIES || (from < first_other) != (to < first_other) {
            return None;
        }
        let list = self.list_at(from)?;
        let neighbour = self.list_at(to)?;
        Some(Command::Edit(Edit::ReorderList(
            list.id,
            neighbour.position,
        )))
    }

    /// `J` and `K` in a list: a row goes one step, also over the border of its category. A
    /// heading moves its whole category.
    pub(super) fn move_in_list(&self, down: bool) -> Option<Command> {
        let list = self.selected_list()?;
        let edit = match self.content_line()? {
            ContentLine::Category(id) => {
                let index = list.categories.iter().position(|other| other.id == id)?;
                let to = neighbour(index, list.categories.len(), down)?;
                Edit::ReorderCategory(id, position(to)?)
            }
            ContentLine::Row(category, row) => row_move(list, category, row, down)?,
            ContentLine::ClosetCategory(_)
            | ContentLine::Item(_)
            | ContentLine::List(_)
            | ContentLine::Blank
            | ContentLine::Note(_)
            | ContentLine::Links
            | ContentLine::Link(_)
            | ContentLine::Routes
            | ContentLine::Adventure(_) => {
                return None;
            }
        };
        Some(Command::Edit(edit))
    }

    /// `J` and `K` in the closet: an item goes one step inside its closet category, and a
    /// heading moves its closet category.
    pub(super) fn move_in_closet(&self, down: bool) -> Option<Command> {
        let edit = match self.content_line()? {
            ContentLine::ClosetCategory(id) => {
                let categories = &self.library.closet_categories;
                let index = categories.iter().position(|other| other.id == id)?;
                let to = neighbour(index, categories.len(), down)?;
                Edit::ReorderClosetCategory(id, position(to)?)
            }
            ContentLine::Item(id) => {
                let closet_category = self.library.item(id)?.closet_category;
                let siblings: Vec<ItemId> = self
                    .library
                    .items
                    .iter()
                    .filter(|item| item.closet_category == closet_category)
                    .map(|item| item.id)
                    .collect();
                let index = siblings.iter().position(|other| *other == id)?;
                let to = neighbour(index, siblings.len(), down)?;
                Edit::ReorderItem(id, position(to)?)
            }
            ContentLine::List(_)
            | ContentLine::Category(_)
            | ContentLine::Row(..)
            | ContentLine::Blank
            | ContentLine::Note(_)
            | ContentLine::Links
            | ContentLine::Link(_)
            | ContentLine::Routes
            | ContentLine::Adventure(_) => return None,
        };
        Some(Command::Edit(edit))
    }
}

/// The place of a row one step down or up. At the last row, `J` puts the row at the start of
/// the next category. At the first row, `K` puts it at the end of the previous category.
fn row_move(list: &List, category: CategoryId, row: RowId, down: bool) -> Option<Edit> {
    let index = list
        .categories
        .iter()
        .position(|other| other.id == category)?;
    let rows = &list.categories.get(index)?.rows;
    let from = rows.iter().position(|other| other.id == row)?;
    if let Some(to) = neighbour(from, rows.len(), down) {
        return Some(Edit::PlaceRow(row, category, position(to)?));
    }
    let next = list.categories.get(step(index, down)?)?;
    Some(Edit::PlaceRow(row, next.id, if down { 0 } else { END }))
}

/// The index one step down or up, or `None` above the first index.
const fn step(index: usize, down: bool) -> Option<usize> {
    if down {
        index.checked_add(1)
    } else {
        index.checked_sub(1)
    }
}

/// The index one step down or up inside `0..count`.
fn neighbour(index: usize, count: usize, down: bool) -> Option<usize> {
    step(index, down).filter(|to| *to < count)
}

/// An index as a position of the store.
pub(super) fn position(index: usize) -> Option<u32> {
    u32::try_from(index).ok()
}
