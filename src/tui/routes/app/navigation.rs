//! The moves of the cursor in the list and the scroll of the part below the map.

use tuilibr::frame::scroll_to_show;

use crate::tui::routes::{
    app::{App, Pane},
    keys::Action,
};

impl App {
    /// The keys of the list: the cursor moves over the entries of both groups.
    pub(super) fn apply_adventures(&mut self, action: Action) {
        let last = self.order.len().saturating_sub(1);
        let half = (self.rows / 4).max(1);
        let target = match action {
            Action::Down => (self.cursor + 1).min(last),
            Action::Up => self.cursor.saturating_sub(1),
            Action::First => 0,
            Action::Last => last,
            Action::HalfPageDown => (self.cursor + half).min(last),
            Action::HalfPageUp => self.cursor.saturating_sub(half),
            Action::Merge => {
                self.start_merge();
                return;
            }
            Action::Right | Action::Enter if !self.order.is_empty() => {
                self.pane = Pane::Details;
                return;
            }
            // Esc clears a filter that Enter kept, as in the other tabs.
            Action::Back if !self.filter.is_empty() => {
                self.set_filter("");
                return;
            }
            _ => return,
        };
        self.select(target);
    }

    /// The keys of the details: the part below the map scrolls. The header and the map stay.
    pub(super) fn apply_details(&mut self, action: Action) {
        let last = self.detail_lines.saturating_sub(self.detail_rows);
        let half = (self.detail_rows / 2).max(1);
        self.detail_scroll = match action {
            Action::Down => (self.detail_scroll + 1).min(last),
            Action::Up => self.detail_scroll.saturating_sub(1),
            Action::First => 0,
            Action::Last => last,
            Action::HalfPageDown => (self.detail_scroll + half).min(last),
            Action::HalfPageUp => self.detail_scroll.saturating_sub(half),
            Action::Left | Action::Back => {
                self.focus_adventures();
                return;
            }
            _ => return,
        };
    }

    /// Selects the entry `index`. A new adventure shows its details from the top.
    pub(crate) fn select(&mut self, index: usize) {
        let index = index.min(self.order.len().saturating_sub(1));
        if index != self.cursor {
            self.cursor = index;
            self.detail_scroll = 0;
        }
        self.keep_cursor_visible();
    }

    /// Scrolls the list so both rows of the selected entry show. The first entry of a group
    /// also shows the heading of its group.
    pub(crate) const fn keep_cursor_visible(&mut self) {
        let line = self.entry_line(self.cursor);
        let first = if self.cursor == 0 || self.cursor == self.planned {
            line - 1
        } else {
            line
        };
        self.scroll = scroll_to_show(self.scroll, line + 1, self.rows);
        self.scroll = scroll_to_show(self.scroll, first, self.rows);
    }
}
