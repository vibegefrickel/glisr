//! `gr`: a list opens one of its adventures in the Routes tab. The loop hands the app the
//! adventures with a packing list, and the session hands the request to the loop.

use crate::{
    model::ListId,
    tui::{
        gear::app::{App, Command, ContentLine, Pane, Selection, picker::PickerKind},
        links::adventures_of,
    },
};

impl App {
    /// `gp` of the Routes tab: selects the list in the left pane. A list that is gone gives a
    /// message.
    pub(crate) fn open_list(&mut self, id: ListId) {
        if self.library.list(id).is_none() {
            self.status.error = Some("The packing list is gone.".to_owned());
            return;
        }
        self.select(Selection::List(id));
        self.focus(Pane::Lists);
    }

    /// `gr` on a list: the adventure under the cursor of its details, else the one adventure of
    /// the list. Several adventures open the picker. Without an adventure, a message shows.
    pub(super) fn open_adventure(&mut self) -> Option<Command> {
        if self.pane == Pane::Content
            && self.shows_details()
            && let Some(ContentLine::Adventure(id)) = self.content_line()
        {
            return Some(Command::OpenAdventure(id));
        }
        let Some(list) = self.cursor_list() else {
            "gr opens the adventure of a list. Select a list.".clone_into(&mut self.status.text);
            return None;
        };
        match adventures_of(&self.adventures, list).as_slice() {
            [] => {
                "No adventure uses this list. Enter in the Packing list box of the Routes tab links one."
                    .clone_into(&mut self.status.text);
                None
            }
            [adventure] => Some(Command::OpenAdventure(adventure.id)),
            _ => {
                self.open_picker(PickerKind::Adventure(list), None);
                None
            }
        }
    }

    /// `true` when `gr` has an adventure to open, for the hint of the message row.
    pub(crate) fn has_adventure(&self) -> bool {
        self.cursor_list()
            .is_some_and(|list| !adventures_of(&self.adventures, list).is_empty())
    }

    /// The list of `gr`: the row under the cursor of the lists table, as for Enter, else the
    /// list of the left pane.
    fn cursor_list(&self) -> Option<ListId> {
        if self.pane == Pane::Content
            && let Some(ContentLine::List(id)) = self.content_line()
        {
            return Some(id);
        }
        match self.selection() {
            Selection::List(id) => Some(id),
            Selection::Closet | Selection::Lists => None,
        }
    }
}
