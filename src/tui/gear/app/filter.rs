//! The `/` filter. The left pane filters the list names, the right pane the item names and
//! descriptions. Each pane keeps its own filter.

use crossterm::event::{KeyCode, KeyEvent};
use tuilibr::text_field::{TextField, line_edit_for_key};

use crate::tui::gear::app::{App, FIXED_ENTRIES, Overlay, Pane};

/// Applies the edit of `key` to a one-line field. A key of a draft does nothing. The result is
/// `true` if the text changed.
fn edit_text(field: &mut TextField, key: &KeyEvent) -> bool {
    line_edit_for_key(key).is_some_and(|edit| field.edit_text(edit))
}

impl App {
    /// `/` filters the pane with the focus.
    pub(super) fn start_filter(&mut self) {
        if self.pane == Pane::Content && self.shows_details() {
            "the details have no filter, tab shows the rows".clone_into(&mut self.status.text);
            return;
        }
        self.overlay = Some(Overlay::Filter);
    }

    /// The filter of the pane with the focus.
    pub(crate) const fn filter(&self) -> &TextField {
        match self.pane {
            Pane::Lists => &self.entry_filter,
            Pane::Content => &self.content_filter,
        }
    }

    /// A new filter puts the cursor on the first entry or line that matches.
    pub(super) fn set_filter(&mut self, filter: &str) {
        let field = TextField::from(filter);
        match self.pane {
            Pane::Lists => self.entry_filter = field,
            Pane::Content => self.content_filter = field,
        }
        self.filter_changed();
    }

    /// The text of the filter changed, so the cursor and the scroll of the pane start again. A
    /// new entry filter also starts the right pane again, because its entry can change. The
    /// filter never hides the fixed entries, so the cursor goes to the first list that matches.
    pub(super) fn filter_changed(&mut self) {
        match self.pane {
            Pane::Lists => {
                self.refresh_entries();
                let matches = !self.entry_filter.is_empty() && self.entries.len() > FIXED_ENTRIES;
                self.entry_cursor = if matches { FIXED_ENTRIES } else { 0 };
                self.entry_scroll = 0;
                self.content_filter = TextField::default();
                self.content_from_top();
            }
            Pane::Content => self.content_from_top(),
        }
    }

    /// A key while the user types the filter. Enter keeps the filter, and Esc clears it. The
    /// other keys edit the text. The filter has one line, so the keys of a draft do nothing.
    pub(crate) fn filter_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Enter => self.overlay = None,
            KeyCode::Esc => {
                self.overlay = None;
                self.set_filter("");
            }
            _ => {
                let field = match self.pane {
                    Pane::Lists => &mut self.entry_filter,
                    Pane::Content => &mut self.content_filter,
                };
                if edit_text(field, &key) {
                    self.filter_changed();
                }
            }
        }
        if !self.filtering() && !self.filter().is_empty() {
            self.status.text = format!("filter: {} · Esc clears", self.filter().text());
        }
    }
}
