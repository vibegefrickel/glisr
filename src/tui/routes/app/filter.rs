//! The `/` filter of the list. The list shows only the adventures whose name or region contains
//! it.

use crossterm::event::{KeyCode, KeyEvent};
use tuilibr::text_field::{TextField, line_edit_for_key};

use crate::tui::routes::app::App;

impl App {
    /// A key while the user types the filter. Enter keeps the filter, and Esc clears it. The
    /// other keys edit the text.
    pub(crate) fn filter_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Enter => self.overlay = None,
            KeyCode::Esc => {
                self.overlay = None;
                self.set_filter("");
            }
            _ => {
                if line_edit_for_key(&key).is_some_and(|edit| self.filter.edit_text(edit)) {
                    self.filter_changed();
                }
            }
        }
        if !self.filtering() && !self.filter.is_empty() {
            self.status.text = format!("filter: {} · Esc clears", self.filter.text());
        }
    }

    /// A new filter puts the cursor on the first adventure that matches.
    pub(crate) fn set_filter(&mut self, filter: &str) {
        self.filter = TextField::from(filter);
        self.filter_changed();
    }

    /// The text of the filter changed, so the order, the cursor and the scroll start again.
    pub(super) fn filter_changed(&mut self) {
        self.refresh_order();
        self.cursor = 0;
        self.scroll = 0;
        self.detail_scroll = 0;
        self.detail_cursor = 0;
    }
}
