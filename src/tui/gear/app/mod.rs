//! The state of the TUI. Nothing here touches the terminal or the disk, so the tests drive it
//! with plain values.

mod content;
mod dialog;
mod edit;
mod editor;
mod filter;
mod form;
mod lists;
mod navigation;
mod order;
mod picker;
mod routes;
mod status;
#[cfg(test)]
pub(crate) mod tests;

use tuilibr::text_field::TextField;

use crate::{
    model::{AdventureId, Library, ListId, Measure},
    tui::{
        gear::{
            frame::{Layout, Panes},
            keys::{Action, KeyMap},
            mouse::MouseState,
        },
        links::LinkedAdventure,
    },
};

pub(crate) use crate::tui::prompt::remove_question;
pub(crate) use content::ContentLine;
pub(crate) use edit::{Buffer, Edit, Target};
pub(crate) use form::{FormField, ItemForm};
pub(crate) use order::RowOrder;
pub(crate) use picker::Picker;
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
    /// Opens the web URL of a link in the browser.
    Open(String),
    /// `gr`: the loop changes to the Routes tab and selects the adventure.
    OpenAdventure(AdventureId),
}

/// What the right pane shows of a list. `Tab` in the right pane toggles it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum ListView {
    /// The categories with their rows.
    #[default]
    Rows,
    /// The bar chart with the total, the full note and the links.
    Details,
}

impl ListView {
    /// The other view, for `Tab`.
    const fn toggled(self) -> Self {
        match self {
            Self::Rows => Self::Details,
            Self::Details => Self::Rows,
        }
    }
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
    /// The key map with the first key of a pair, for the hint in the status bar.
    pub(crate) keys: KeyMap,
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
    /// What the right pane shows of a list. It stays when the left pane selects another list.
    pub(crate) list_view: ListView,
    /// What the chart of a list shows. `t` cycles it.
    pub(crate) measure: Measure,
    /// The order of the rows inside each category of a list. `zo` cycles it.
    pub(crate) order: RowOrder,
    pub(crate) status: Status,
    /// What takes the keys before the panes. `None` while the panes take them.
    pub(crate) overlay: Option<Overlay>,
    /// The `/` filter of the left pane. It matches the list names.
    pub(crate) entry_filter: TextField,
    /// The `/` filter of the right pane. It matches the item names and descriptions.
    pub(crate) content_filter: TextField,
    pub(crate) mouse: MouseState,
    /// The layout of this run and the left pane: the config value at the start, then `B` and
    /// `Ctrl-B`.
    pub(crate) panes: Panes,
    /// The row of `dd` and `yy`. It ends with the run.
    pub(crate) buffer: Option<Buffer>,
    /// The adventures with a packing list, from the Routes tab. The loop hands them in.
    pub(crate) adventures: Vec<LinkedAdventure>,
}

impl App {
    /// Starts on the closet in the left pane, because the closet exists also without a list.
    pub(crate) fn new(library: Library, layout: Layout) -> Self {
        let mut app = Self {
            keys: KeyMap::default(),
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
            list_view: ListView::default(),
            measure: Measure::default(),
            order: RowOrder::default(),
            status: Status::default(),
            overlay: None,
            entry_filter: TextField::default(),
            content_filter: TextField::default(),
            mouse: MouseState::default(),
            panes: Panes::new(layout, true),
            buffer: None,
            adventures: Vec::new(),
        };
        app.refresh_entries();
        app
    }

    /// `B` switches between the two layouts. The config file keeps its own value.
    const fn toggle_layout(&mut self) {
        self.panes.toggle_layout();
    }

    /// `Ctrl-B` hides the left pane and gives the focus to the right pane, or shows the left pane.
    const fn toggle_list(&mut self) {
        self.panes.toggle_list();
        if !self.panes.list_shown() {
            self.pane = Pane::Content;
        }
    }

    /// The focus goes to `pane`. A hidden left pane shows again when it takes the focus.
    pub(crate) const fn focus(&mut self, pane: Pane) {
        self.pane = pane;
        if matches!(pane, Pane::Lists) {
            self.panes.show_list();
        }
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
            Action::ToggleList => self.toggle_list(),
            Action::Filter => self.start_filter(),
            Action::NextMeasure => self.next_measure(),
            Action::NextOrder => self.next_order(),
            Action::OtherPane => self.tab(),
            Action::OpenAdventure => return self.open_adventure(),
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

    /// `Tab` on a list in the right pane toggles the rows and the details. Everywhere else, it
    /// moves the focus to the other pane. `h` and `l` always move the focus.
    fn tab(&mut self) {
        if self.pane == Pane::Content && matches!(self.selection(), Selection::List(_)) {
            self.list_view = self.list_view.toggled();
            self.content_filter = TextField::default();
            self.content_from_top();
        } else {
            self.focus(self.other_pane());
        }
    }

    /// `true` while the right pane shows the details of a list.
    pub(crate) fn shows_details(&self) -> bool {
        self.list_view == ListView::Details && matches!(self.selection(), Selection::List(_))
    }

    /// The pane without the focus, for `Tab`.
    const fn other_pane(&self) -> Pane {
        match self.pane {
            Pane::Lists => Pane::Content,
            Pane::Content => Pane::Lists,
        }
    }
}
