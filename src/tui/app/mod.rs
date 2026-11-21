//! The state of the TUI. Nothing here touches the terminal or the disk, so the tests drive it
//! with plain values.

mod content;
mod dialog;
mod edit;
mod filter;
mod form;
mod lists;
mod navigation;
mod order;
mod picker;
mod status;
#[cfg(test)]
pub(crate) mod tests;

use tuilibr::text_field::TextField;

use crate::{
    model::{Library, ListId, Measure},
    tui::{frame::Layout, keys::Action, mouse::MouseState},
};

pub(crate) use content::ContentLine;
pub(crate) use dialog::remove_question;
pub(crate) use edit::{Buffer, ClosetPlace, Edit, ItemDraft, RowPlace, Target};
pub(crate) use form::{FormField, ItemForm};
pub(crate) use order::RowOrder;
pub(crate) use picker::{PICKER_ROWS, Picker, PickerChoice};
pub(crate) use status::{Mode, Overlay, Status};

/// The fixed entries `Closet` and `Lists` at the top of the left pane.
pub(crate) const FIXED_ENTRIES: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pane {
    /// The left pane: the closet, the lists table and each list.
    Lists,
    /// The right pane: the content of the entry under the cursor of the left pane.
    Content,
}

/// Work that the app state cannot do itself. The session runs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Command {
    Quit,
    /// A write of the store. The session loads the library again and calls `App::edited`.
    Edit(Edit),
}

/// An entry of the left pane. The right pane shows its content.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Selection {
    /// Every item, grouped by closet category.
    Closet,
    /// The table of all lists.
    Lists,
    /// One packing list.
    List(ListId),
}

/// How the left pane lists its entries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EntryList {
    /// The fixed entries and the starred lists stay on top with a rule under each group, and
    /// only the other lists scroll.
    Split,
    /// The pane is short, so the whole list scrolls.
    Compact,
}

#[derive(Debug)]
pub(crate) struct App {
    /// The closet and the lists, as the store loaded them.
    pub(crate) library: Library,
    pub(crate) pane: Pane,
    /// The entries of the left pane in display order: `Closet`, `Lists`, the starred lists,
    /// then the other lists. The filter narrows the lists.
    pub(crate) entries: Vec<Selection>,
    /// The starred lists after the fixed entries.
    pub(crate) starred: usize,
    /// The selected entry of `entries`.
    pub(crate) entry_cursor: usize,
    /// The first entry below the starred lists on the screen. In a compact list, it is the
    /// first entry of the whole list.
    pub(crate) entry_scroll: usize,
    pub(crate) entry_list: EntryList,
    /// The entries below the starred lists that the last draw had room for.
    pub(crate) entry_rows: usize,
    /// The line of the right pane under the cursor, an index into `content_lines()`.
    pub(crate) content_cursor: usize,
    /// The first line of the right pane on the screen.
    pub(crate) content_scroll: usize,
    /// The lines of the right pane that the last draw had room for.
    pub(crate) content_rows: usize,
    /// The cells of a line of the right pane in the last draw, for the wrap of the list note.
    pub(crate) content_width: usize,
    /// What the chart of a list shows. `t` cycles it.
    pub(crate) measure: Measure,
    /// The order of the rows inside each category of a list. `o` cycles it.
    pub(crate) order: RowOrder,
    pub(crate) status: Status,
    /// What takes the keys before the panes. `None` while the panes take them.
    pub(crate) overlay: Option<Overlay>,
    /// The `/` filter of the left pane. It matches the list names.
    pub(crate) entry_filter: TextField,
    /// The `/` filter of the right pane. It matches the item names and descriptions.
    pub(crate) content_filter: TextField,
    pub(crate) mouse: MouseState,
    /// The layout of this run: the config value at the start, then `B`.
    pub(crate) layout: Layout,
    /// The row of `dd` and `yy`. It ends with the run.
    pub(crate) buffer: Option<Buffer>,
}

impl App {
    /// Starts on the closet in the left pane, because the closet exists also without a list.
    pub(crate) fn new(library: Library, layout: Layout) -> Self {
        let mut app = Self {
            library,
            pane: Pane::Lists,
            entries: Vec::new(),
            starred: 0,
            entry_cursor: 0,
            entry_scroll: 0,
            entry_list: EntryList::Split,
            entry_rows: 1,
            content_cursor: 0,
            content_scroll: 0,
            content_rows: 1,
            content_width: 80,
            measure: Measure::default(),
            order: RowOrder::default(),
            status: Status::default(),
            overlay: None,
            entry_filter: TextField::default(),
            content_filter: TextField::default(),
            mouse: MouseState::default(),
            layout,
            buffer: None,
        };
        app.refresh_entries();
        app
    }

    /// `B` switches between the two layouts. The config file keeps its own value.
    const fn toggle_layout(&mut self) {
        self.layout = self.layout.toggled();
    }

    /// Gives the action its meaning in the current pane.
    pub(crate) fn apply(&mut self, action: Action) -> Option<Command> {
        // The help screen takes the next key, whatever it is.
        if self.waits_for_a_key() {
            self.overlay = None;
            return None;
        }
        match action {
            Action::Help => self.overlay = Some(Overlay::Help),
            Action::ToggleLayout => self.toggle_layout(),
            Action::Filter => self.start_filter(),
            Action::NextMeasure => self.next_measure(),
            Action::NextOrder => self.next_order(),
            Action::OtherPane => self.pane = self.other_pane(),
            Action::Quit => return Some(Command::Quit),
            action if action.edits() => return self.apply_edit(action),
            _ => {
                return match self.pane {
                    Pane::Lists => self.apply_entries(action),
                    Pane::Content => self.apply_content(action),
                };
            }
        }
        None
    }

    /// `t` changes the chart of a list. The closet and the lists table have no chart, so there
    /// the key does nothing.
    fn next_measure(&mut self) {
        if matches!(self.selection(), Selection::List(_)) {
            self.measure = self.measure.next();
        }
    }

    /// The pane without the focus, for `Tab`.
    const fn other_pane(&self) -> Pane {
        match self.pane {
            Pane::Lists => Pane::Content,
            Pane::Content => Pane::Lists,
        }
    }
}
