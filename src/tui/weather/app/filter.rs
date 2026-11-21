//! The `/` filter of the place list.

use crossterm::event::{KeyCode, KeyEvent};
use tuilibr::text_field::{TextField, line_edit_for_key};

use crate::tui::weather::app::{App, Overlay};

/// Applies the edit of `key` to a one-line field. A key of a draft does nothing. The result is
/// `true` if the text changed.
pub(super) fn edit_text(field: &mut TextField, key: &KeyEvent) -> bool {
    line_edit_for_key(key).is_some_and(|edit| field.edit_text(edit))
}

impl App {
    /// `/` in the weather pane moves the focus to the places first.
    pub(super) const fn start_filter(&mut self) {
        self.focus_places();
        self.overlay = Some(Overlay::Filter);
    }

    /// A new filter puts the cursor on the first place that matches.
    pub(super) fn set_filter(&mut self, filter: &str) {
        self.filter = TextField::from(filter);
        self.filter_changed();
    }

    /// The text of the filter changed, so the order, the cursor and the scroll start again.
    fn filter_changed(&mut self) {
        self.refresh_order();
        self.place_cursor = 0;
        self.place_scroll = 0;
        self.first_day = 0;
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
                if edit_text(&mut self.filter, &key) {
                    self.filter_changed();
                }
            }
        }
        if !self.filtering() && !self.filter.is_empty() {
            self.status.text = format!("filter: {} · Esc clears", self.filter.text());
        }
    }
}
