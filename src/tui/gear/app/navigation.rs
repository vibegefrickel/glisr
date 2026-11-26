//! The cursor moves of both panes and the scroll that keeps the cursor in view.

use tuilibr::text_field::TextField;

use crate::tui::gear::{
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
            self.content_filter = TextField::default();
            self.content_from_top();
        }
        self.keep_entry_visible();
    }

    pub(super) fn apply_content(&mut self, action: Action) -> Option<Command> {
        let lines = self.content_lines();
        if self.scroll_note(&lines, action) {
            return None;
        }
        let last = lines.len().saturating_sub(1);
        let target = match action {
            Action::Down => step_down(&lines, self.content_cursor).min(last),
            Action::Up => self.step_up_to(&lines),
            Action::First => {
                self.content_from_top();
                return None;
            }
            Action::Last => last,
            Action::Enter => return self.open_line(),
            Action::Back if !self.content_filter.is_empty() => {
                self.set_filter("");
                return None;
            }
            Action::Left | Action::Back => {
                self.focus(Pane::Lists);
                return None;
            }
            _ => return None,
        };
        self.select_line(target);
        None
    }

    /// `Enter` on a row of the lists table opens that list, on a link it opens the URL, and on
    /// an adventure it opens the adventure in the Routes tab. On the other lines, it does
    /// nothing.
    fn open_line(&mut self) -> Option<Command> {
        match self.content_line()? {
            ContentLine::List(id) => self.select(Selection::List(id)),
            ContentLine::Link(_) => {
                let url = self.cursor_link()?.url.clone();
                return Some(Command::Open(url));
            }
            ContentLine::Adventure(id) => return Some(Command::OpenAdventure(id)),
            _ => {}
        }
        None
    }

    /// Moves the cursor of the right pane, for the keys and the click. The cursor never stands
    /// on an empty line or a note line, so it goes on to the next line that takes it.
    pub(crate) fn select_line(&mut self, target: usize) {
        let lines = self.content_lines();
        self.content_cursor = settled(&lines, target);
        self.show_cursor(&lines);
    }

    /// Puts the cursor on the first line of the right pane and shows the view from the top, for
    /// a new entry or a new filter.
    pub(crate) fn content_from_top(&mut self) {
        self.content_scroll = 0;
        self.select_line(0);
    }

    /// The draw tells the rows and the lines of the right pane. A cursor past the end then moves
    /// back to the last line, a cursor on a note line moves to the first heading, and a taller
    /// pane scrolls back so that it shows no empty rows.
    pub(crate) fn content_drawn(&mut self, rows: usize, lines: usize) {
        self.content_rows = rows.max(1);
        self.content_scroll = self
            .content_scroll
            .min(lines.saturating_sub(self.content_rows));
        self.select_line(self.content_cursor.min(lines.saturating_sub(1)));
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

    /// At the first line that takes the cursor, `k` and `j` scroll the note above it one line at
    /// a time, until the view shows the top of the note or the line of the cursor. A note taller
    /// than the pane can so show every line. Returns `true` when the key scrolled.
    fn scroll_note(&mut self, lines: &[ContentLine], action: Action) -> bool {
        if first_line(lines) != Some(self.content_cursor) {
            return false;
        }
        match action {
            Action::Up if self.content_scroll > 0 => self.content_scroll -= 1,
            Action::Down if self.content_cursor >= self.content_scroll + self.content_rows => {
                self.content_scroll += 1;
            }
            _ => return false,
        }
        true
    }

    /// The target of `k`. When `k` comes up to the first line that takes the cursor, the view
    /// starts at the top of the note, or as near to it as the line of the cursor permits.
    fn step_up_to(&mut self, lines: &[ContentLine]) -> usize {
        let target = step_up(lines, self.content_cursor);
        if target != self.content_cursor && first_line(lines) == Some(target) {
            self.content_scroll = scroll_to_show(0, target, self.content_rows);
        }
        target
    }

    /// Keeps the cursor of the right pane in view. At the first line that takes the cursor, the
    /// scroll of the note stays, so the view can show the top of a note taller than the pane. A
    /// view without such a line shows its top.
    fn show_cursor(&mut self, lines: &[ContentLine]) {
        self.content_scroll = match first_line(lines) {
            None => 0,
            Some(first) if self.content_cursor == first => self.content_scroll.min(first),
            Some(_) => scroll_to_show(self.content_scroll, self.content_cursor, self.content_rows),
        };
    }
}

/// The first line that takes the cursor. The note and an empty line come before it.
fn first_line(lines: &[ContentLine]) -> Option<usize> {
    lines.iter().position(|line| line.takes_cursor())
}

/// The line at `target`, or the next line after it that takes the cursor, or else the last such
/// line before it. A view without such a line puts the cursor after its last line, so no line
/// is under the cursor.
fn settled(lines: &[ContentLine], target: usize) -> usize {
    let takes_cursor = |index: &usize| lines[*index].takes_cursor();
    (target.min(lines.len())..lines.len())
        .find(takes_cursor)
        .or_else(|| (0..target.min(lines.len())).rev().find(takes_cursor))
        .unwrap_or(lines.len())
}

/// The next line after `cursor` that takes the cursor. It steps over the empty lines. At the
/// last such line, the cursor stays.
fn step_down(lines: &[ContentLine], cursor: usize) -> usize {
    lines
        .iter()
        .enumerate()
        .skip(cursor + 1)
        .find(|(_, line)| line.takes_cursor())
        .map_or(cursor, |(index, _)| index)
}

/// The last line before `cursor` that takes the cursor. It steps over the empty lines and the
/// note. At the first such line, the cursor stays.
fn step_up(lines: &[ContentLine], cursor: usize) -> usize {
    lines
        .iter()
        .take(cursor)
        .rposition(|line| line.takes_cursor())
        .unwrap_or(cursor)
}
