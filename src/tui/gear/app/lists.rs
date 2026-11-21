//! What the left pane lists: the fixed entries, the starred lists and the other lists, and the
//! entry under the cursor.

use crate::{
    model::List,
    tui::gear::app::{App, Selection},
};

impl App {
    /// Sorts the entries again: `Closet` and `Lists` first, then the starred lists, then the
    /// others, each group in the order of the store. The filter ignores case and matches the
    /// list names. It never hides the fixed entries.
    pub(super) fn refresh_entries(&mut self) {
        let filter = self.entry_filter.text().to_lowercase();
        let matches =
            |list: &&List| filter.is_empty() || list.name.to_lowercase().contains(&filter);
        let (starred, others): (Vec<&List>, Vec<&List>) = self
            .library
            .lists
            .iter()
            .filter(matches)
            .partition(|list| list.starred);
        self.starred = starred.len();
        self.entries = [Selection::Closet, Selection::Lists]
            .into_iter()
            .chain(
                starred
                    .into_iter()
                    .chain(others)
                    .map(|list| Selection::List(list.id)),
            )
            .collect();
    }

    /// The entry under the cursor of the left pane. The right pane shows it.
    pub(crate) fn selection(&self) -> Selection {
        self.entries
            .get(self.entry_cursor)
            .copied()
            .unwrap_or(Selection::Closet)
    }

    /// The list of entry `index`, or `None` for a fixed entry.
    pub(crate) fn list_at(&self, index: usize) -> Option<&List> {
        match self.entries.get(index)? {
            Selection::List(id) => self.library.list(*id),
            Selection::Closet | Selection::Lists => None,
        }
    }

    /// The list that the right pane shows, or `None` for the closet and the lists table.
    pub(crate) fn selected_list(&self) -> Option<&List> {
        self.list_at(self.entry_cursor)
    }

    /// Moves the cursor of the left pane to `selection`, for `Enter` in the lists table. An
    /// entry that the filter hides clears the filter first.
    pub(crate) fn select(&mut self, selection: Selection) {
        if !self.entries.contains(&selection) {
            self.entry_filter = tuilibr::text_field::TextField::default();
            self.refresh_entries();
        }
        if let Some(index) = self.entries.iter().position(|entry| *entry == selection) {
            self.select_entry(index);
        }
    }
}
