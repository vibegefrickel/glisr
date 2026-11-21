//! The edits. A key or a dialog builds an `Edit`, the session writes it through the store, and
//! the app then takes the new library and puts the cursor on the edited thing.

mod buffer;
mod closet;
mod links;
mod list;
mod lists;
mod moves;

use tuilibr::text_field::TextField;

pub(crate) use links::{LinkDraft, is_web_url};

use crate::{
    model::{
        CategoryId, ClosetCategory, ClosetCategoryId, Flags, Grams, ItemId, Library, LinkId, List,
        ListId, ListKind, RowId,
    },
    tui::{
        app::{App, Command, ContentLine, ListView, Pane, Selection},
        keys::Action,
    },
};

/// The name of the closet category that takes the items of a removed closet category. The
/// store creates it, and a new item without a closet category goes there too.
pub(crate) const FALLBACK_CATEGORY: &str = "Miscellaneous";

/// One write of the store. The app builds it, and the session runs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Edit {
    AddList(String),
    RenameList(ListId, String),
    DescribeList(ListId, String),
    StarList(ListId, bool),
    SetListKind(ListId, ListKind),
    RemoveList(ListId),
    AddCategory(ListId, String),
    RenameCategory(CategoryId, String),
    RemoveCategory(CategoryId),
    AddRow(RowPlace, ItemId),
    SetQty(CategoryId, RowId, u32),
    SetFlags(CategoryId, RowId, Flags),
    /// The row goes to the end of the category.
    MoveRow(RowId, CategoryId),
    RemoveRow(RowId),
    AddClosetCategory(String),
    RenameClosetCategory(ClosetCategoryId, String),
    RemoveClosetCategory(ClosetCategoryId),
    /// Every item of the first closet category moves to the second, then the first goes away.
    MergeClosetCategory(ClosetCategoryId, ClosetCategoryId),
    /// A new item, and a row of it when the item picker of a list opened the form.
    AddItem(ItemDraft, Option<RowPlace>),
    UpdateItem(ItemId, ItemDraft),
    MoveItem(ItemId, ClosetCategoryId),
    /// Every row of the first item moves to the second, then the first goes away.
    MergeItem(ItemId, ItemId),
    RemoveItem(ItemId),
    /// The list goes to the position among all lists, starred or not.
    ReorderList(ListId, u32),
    ReorderCategory(CategoryId, u32),
    /// The row goes to the position in the category, which can be another category.
    PlaceRow(RowId, CategoryId, u32),
    ReorderClosetCategory(ClosetCategoryId, u32),
    /// The item goes to the position inside its closet category.
    ReorderItem(ItemId, u32),
    /// A new row of the buffer at the position of the category.
    PutRow(RowPlace, u32, Buffer),
    /// A new link at the end of the links of the list.
    AddLink(ListId, LinkDraft),
    UpdateLink(LinkId, LinkDraft),
    /// The link goes to the position among the links of its list.
    ReorderLink(LinkId, u32),
    RemoveLink(LinkId),
}

/// The row of `dd` and `yy`: the item, the quantity and the flags. `p` and `P` add it as a new
/// row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Buffer {
    pub(crate) item: ItemId,
    pub(crate) qty: u32,
    pub(crate) flags: Flags,
}

/// The category that takes a new row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum RowPlace {
    Category(CategoryId),
    /// The list has no category with the name, so the store adds it at the end.
    NewCategory(ListId, String),
}

/// The closet category of the item form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ClosetPlace {
    Existing(ClosetCategoryId),
    /// The store adds the closet category before the item.
    New(String),
}

/// The fields of the item form after the check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ItemDraft {
    pub(crate) name: String,
    pub(crate) description: String,
    pub(crate) weight: Grams,
    pub(crate) closet_category: ClosetPlace,
}

/// Where the cursor goes after an edit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Target {
    /// The cursor keeps its index, so after a removal it stands on the neighbour.
    Stay,
    /// The list: its entry in the left pane, or its row when the right pane shows the lists
    /// table.
    List(ListId),
    /// A line of the right pane.
    Line(ContentLine),
}

impl App {
    /// The edit keys. The pane and the view give each key its meaning.
    pub(super) fn apply_edit(&mut self, action: Action) -> Option<Command> {
        if action.needs_order() && self.pane_filtered() {
            "J K p P need the whole order, esc clears the filter".clone_into(&mut self.status.text);
            return None;
        }
        let put = matches!(action, Action::PutAfter | Action::PutBefore);
        if action.needs_order() && self.order_blocks(put) {
            "J K p P need the stored order of the rows, o cycles it back"
                .clone_into(&mut self.status.text);
            return None;
        }
        match (self.pane, self.selection()) {
            (Pane::Lists, Selection::Closet) => None,
            (Pane::Lists, _) | (Pane::Content, Selection::Lists) => self.lists_edit(action),
            (Pane::Content, Selection::Closet) => self.closet_edit(action),
            (Pane::Content, Selection::List(list)) => match self.list_view {
                ListView::Rows => self.list_edit(list, action),
                ListView::Details => self.details_edit(list, action),
            },
        }
    }

    /// `true` while the `/` filter of the pane with the focus hides a part of its order.
    const fn pane_filtered(&self) -> bool {
        match self.pane {
            Pane::Lists => !self.entry_filter.is_empty(),
            Pane::Content => !self.content_filter.is_empty(),
        }
    }

    /// The session wrote an edit and loaded the library again, or the store failed. An error
    /// keeps the library as it was and shows in the message row.
    pub(crate) fn edited(&mut self, result: anyhow::Result<(Library, Target)>) {
        let (library, target) = match result {
            Ok(done) => done,
            Err(error) => {
                tracing::warn!("edit failed: {error:#}");
                self.status.error = Some(format!("{error:#}"));
                return;
            }
        };
        let before = self.selection();
        let cursor_line = self.content_line();
        self.library = library;
        // A removed or merged item empties the buffer, so `p` cannot put a missing item.
        if self
            .buffer
            .is_some_and(|buffer| self.library.item(buffer.item).is_none())
        {
            self.buffer = None;
        }
        self.refresh_entries();
        self.entry_cursor = self.entry_cursor.min(self.entries.len().saturating_sub(1));
        self.keep_entry_visible();
        match target {
            Target::List(id) if self.selection() != Selection::Lists => {
                self.select(Selection::List(id));
            }
            Target::List(id) => self.select_line_of(ContentLine::List(id)),
            // A list has no item lines, so an edit of the item of a row keeps the cursor on that
            // row. A sorted list can move the row to another index.
            Target::Line(line) if !self.content_lines().contains(&line) => {
                self.select_line_of(cursor_line.unwrap_or(line));
            }
            Target::Line(line) => self.select_line_of(line),
            Target::Stay if self.selection() != before => {
                self.content_filter = TextField::default();
                self.content_from_top();
            }
            Target::Stay => self.clamp_content_cursor(),
        }
    }

    /// Puts the cursor of the right pane on `line`. A line that the filter hides keeps the
    /// cursor where it is.
    pub(crate) fn select_line_of(&mut self, line: ContentLine) {
        match self.content_lines().iter().position(|other| *other == line) {
            Some(index) => self.select_line(index),
            None => self.clamp_content_cursor(),
        }
    }

    /// A cursor past the last line goes back to the last line.
    fn clamp_content_cursor(&mut self) {
        let last = self.content_lines().len().saturating_sub(1);
        self.select_line(self.content_cursor.min(last));
    }

    /// The list under the cursor: the entry of the left pane, or the row of the lists table.
    fn edited_list(&self) -> Option<&List> {
        match (self.pane, self.content_line()) {
            (Pane::Lists, _) => self.selected_list(),
            (Pane::Content, Some(ContentLine::List(id))) => self.library.list(id),
            (Pane::Content, _) => None,
        }
    }

    /// Opens the question of `x`. `y` then writes `edit`.
    fn ask(&mut self, text: String, edit: Edit) {
        self.overlay = Some(super::Overlay::Question(super::dialog::Question {
            text,
            edit,
        }));
    }

    /// The closet category with the name of `name`, without regard to case, or a new one.
    pub(crate) fn closet_place(&self, name: &str) -> ClosetPlace {
        let key = name.trim().to_lowercase();
        self.library
            .closet_categories
            .iter()
            .find(|category| category.name.trim().to_lowercase() == key)
            .map_or_else(
                || ClosetPlace::New(name.trim().to_owned()),
                |category| ClosetPlace::Existing(category.id),
            )
    }

    /// A closet category by id.
    pub(crate) fn closet_category(&self, id: ClosetCategoryId) -> Option<&ClosetCategory> {
        self.library
            .closet_categories
            .iter()
            .find(|category| category.id == id)
    }

    /// The name of a closet place, as the form and the row rule need it.
    pub(crate) fn closet_place_name(&self, place: &ClosetPlace) -> String {
        match place {
            ClosetPlace::Existing(id) => self
                .closet_category(*id)
                .map_or_else(String::new, |category| category.name.clone()),
            ClosetPlace::New(name) => name.clone(),
        }
    }
}

/// The category of a new row: the category of the cursor, else the category with the name of
/// the closet category of the item, without regard to case, else a new category at the end.
pub(crate) fn row_place(list: &List, cursor: Option<CategoryId>, closet_name: &str) -> RowPlace {
    if let Some(category) = cursor {
        return RowPlace::Category(category);
    }
    let key = closet_name.trim().to_lowercase();
    list.categories
        .iter()
        .find(|category| category.name.trim().to_lowercase() == key)
        .map_or_else(
            || RowPlace::NewCategory(list.id, closet_name.trim().to_owned()),
            |category| RowPlace::Category(category.id),
        )
}
