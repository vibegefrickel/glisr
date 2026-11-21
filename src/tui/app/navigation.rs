//! The cursor moves of both panes and the scroll that keeps the cursor in view.

use tuilibr::text_field::TextField;

use crate::tui::{
    app::{App, Command, ContentLine, EntryList, FIXED_ENTRIES, Pane, Selection},
    frame::scroll_to_show,
    keys::Action,
};

impl App {
    pub(super) fn apply_entries(&mut self, action: Action) -> Option<Command> {
        let last = self.entries.len().saturating_sub(1);
        let target = match action {
            Action::Down => (self.entry_cursor + 1).min(last),
            Action::Up => self.entry_cursor.saturating_sub(1),
            Action::First => 0,
            Action::Last => last,
            Action::Right | Action::Enter => {
                self.pane = Pane::Content;
                return None;
            }
            Action::Back if !self.entry_filter.is_empty() => {
                self.set_filter("");
                return None;
            }
            Action::Back => return Some(Command::Quit),
            _ => return None,
        };
        self.select_entry(target);
        None
    }

    /// A new entry shows its content from the top, without the filter of the last entry.
    pub(crate) fn select_entry(&mut self, target: usize) {
        if target != self.entry_cursor {
            self.entry_cursor = target;
            self.content_cursor = 0;
            self.content_scroll = 0;
            self.content_filter = TextField::default();
        }
        self.keep_entry_visible();
    }

    pub(super) fn apply_content(&mut self, action: Action) -> Option<Command> {
        let lines = self.content_lines();
        let last = lines.len().saturating_sub(1);
        let target = match action {
            Action::Down => step_down(&lines, self.content_cursor).min(last),
            Action::Up => step_up(&lines, self.content_cursor),
            Action::First => 0,
            Action::Last => last,
            Action::Enter => {
                self.open_line();
                return None;
            }
            Action::Back if !self.content_filter.is_empty() => {
                self.set_filter("");
                return None;
            }
            Action::Left | Action::Back => {
                self.pane = Pane::Lists;
                return None;
            }
            _ => return None,
        };
        self.select_line(target);
        None
    }

    /// `Enter` on a row of the lists table opens that list. On the other lines, it does nothing
    /// in this milestone.
    fn open_line(&mut self) {
        if let Some(ContentLine::List(id)) = self.content_line() {
            self.select(Selection::List(id));
        }
    }

    /// Moves the cursor of the right pane, for the keys and the click. The cursor never stands
    /// on an empty line, so it goes on to the heading after it.
    pub(crate) fn select_line(&mut self, target: usize) {
        let blank = self.content_lines().get(target) == Some(&ContentLine::Blank);
        self.content_cursor = if blank { target + 1 } else { target };
        self.keep_content_visible();
    }

    /// The draw tells the rows and the lines of the right pane. A cursor past the end then moves
    /// back to the last line, and a taller pane scrolls back so that it shows no empty rows.
    pub(crate) fn content_drawn(&mut self, rows: usize, lines: usize) {
        self.content_rows = rows.max(1);
        self.content_cursor = self.content_cursor.min(lines.saturating_sub(1));
        self.content_scroll = self
            .content_scroll
            .min(lines.saturating_sub(self.content_rows));
        self.keep_content_visible();
    }

    /// The fixed entries and the starred lists stay on top, so the scroll counts the lists below
    /// them only. A compact list scrolls every entry.
    pub(crate) const fn keep_entry_visible(&mut self) {
        let pinned = FIXED_ENTRIES + self.starred;
        let line = match self.entry_list {
            EntryList::Compact => self.entry_cursor,
            EntryList::Split if self.entry_cursor < pinned => return,
            EntryList::Split => self.entry_cursor - pinned,
        };
        self.entry_scroll = scroll_to_show(self.entry_scroll, line, self.entry_rows);
    }

    pub(crate) const fn keep_content_visible(&mut self) {
        self.content_scroll =
            scroll_to_show(self.content_scroll, self.content_cursor, self.content_rows);
    }
}

/// The line after `cursor`. It steps over an empty line, because a heading always follows it.
fn step_down(lines: &[ContentLine], cursor: usize) -> usize {
    let next = cursor + 1;
    if lines.get(next) == Some(&ContentLine::Blank) {
        next + 1
    } else {
        next
    }
}

/// The line before `cursor`. It steps over an empty line, because a line always comes before it.
fn step_up(lines: &[ContentLine], cursor: usize) -> usize {
    let previous = cursor.saturating_sub(1);
    if lines.get(previous) == Some(&ContentLine::Blank) {
        previous.saturating_sub(1)
    } else {
        previous
    }
}
