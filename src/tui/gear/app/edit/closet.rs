//! The edits in the closet: the items and the closet categories.

use crate::{
    model::{ClosetCategoryId, ClosetPlace, ItemId},
    tui::gear::{
        app::{
            App, Command, ContentLine,
            dialog::PromptKind,
            edit::{Edit, FALLBACK_CATEGORY},
            picker::{Pick, PickerKind},
        },
        format,
        keys::Action,
    },
};

impl App {
    /// The keys of the right pane while it shows the closet.
    pub(super) fn closet_edit(&mut self, action: Action) -> Option<Command> {
        match action {
            Action::Add => {
                let place = self.cursor_closet_category().map(ClosetPlace::Existing);
                self.open_new_item_form(place);
            }
            Action::AddCategory => self.prompt(PromptKind::NewClosetCategory, ""),
            Action::Edit => self.open_item_form(self.cursor_item()?),
            Action::Rename => {
                let category = self.closet_category(self.cursor_closet_category()?)?;
                let (id, name) = (category.id, category.name.clone());
                self.prompt(PromptKind::RenameClosetCategory(id), &name);
            }
            Action::ChangeCategory => self.change_closet_category()?,
            Action::Merge => {
                let item = self.cursor_item()?;
                self.open_picker(PickerKind::MergeItem(item), None);
            }
            Action::Remove => return self.remove_in_closet(),
            Action::MoveDown | Action::MoveUp => {
                return self.move_in_closet(action == Action::MoveDown);
            }
            Action::Copy => self.copy_entry()?,
            _ => {}
        }
        None
    }

    /// `c` on an item moves it to a picked closet category. On a heading, every item of the
    /// category moves to the picked one, and the category goes away.
    fn change_closet_category(&mut self) -> Option<()> {
        match self.content_line()? {
            ContentLine::Item(id) => {
                let current = Pick::ClosetCategory(self.library.item(id)?.closet_category);
                self.open_picker(PickerKind::MoveItem(id), Some(&current));
            }
            ContentLine::ClosetCategory(id) => {
                self.open_picker(PickerKind::MergeClosetCategory(id), None);
            }
            ContentLine::List(_)
            | ContentLine::Category(_)
            | ContentLine::Row(..)
            | ContentLine::Blank
            | ContentLine::Note(_)
            | ContentLine::Links
            | ContentLine::Link(_)
            | ContentLine::Routes
            | ContentLine::Adventure(_) => {}
        }
        Some(())
    }

    /// `x` asks before an item goes, and names its rows. A closet category without items goes
    /// at once. One with items asks, because its items move to `Miscellaneous`.
    fn remove_in_closet(&mut self) -> Option<Command> {
        if let Some(id) = self.cursor_item() {
            let item = self.library.item(id)?;
            let text = format!(
                "remove the item {} with {}",
                item.name,
                format::count(self.rows_of(id), "row", "rows")
            );
            self.ask(text, Edit::RemoveItem(id));
            return None;
        }
        let category = self.closet_category(self.cursor_closet_category()?)?;
        let (id, name) = (category.id, category.name.clone());
        let items = self
            .library
            .items
            .iter()
            .filter(|item| item.closet_category == id)
            .count();
        if items == 0 {
            return Some(Command::Edit(Edit::RemoveClosetCategory(id)));
        }
        // The store keeps the items of the fallback category, so the question cannot come true.
        if name.trim().eq_ignore_ascii_case(FALLBACK_CATEGORY) {
            self.status.error = Some(format!(
                "{FALLBACK_CATEGORY} keeps its items, move them to another closet category first"
            ));
            return None;
        }
        let text = format!(
            "remove the closet category {name} and move {} to {FALLBACK_CATEGORY}",
            format::count(items, "item", "items")
        );
        self.ask(text, Edit::RemoveClosetCategory(id));
        None
    }

    /// The error of a closet category name that another closet category has already. The
    /// names are unique without regard to case, so the store refuses it too, with a SQLite text.
    pub(crate) fn closet_name_taken(&self, edit: &Edit) -> Option<String> {
        let (name, renamed) = match edit {
            Edit::AddClosetCategory(name) => (name, None),
            Edit::RenameClosetCategory(id, name) => (name, Some(*id)),
            _ => return None,
        };
        match self.closet_place(name) {
            ClosetPlace::Existing(id) if Some(id) != renamed => {
                Some(format!("the closet category {name} exists"))
            }
            ClosetPlace::Existing(_) | ClosetPlace::New(_) => None,
        }
    }

    /// The number of rows of an item in every list.
    fn rows_of(&self, item: ItemId) -> usize {
        self.library
            .lists
            .iter()
            .flat_map(|list| &list.categories)
            .flat_map(|category| &category.rows)
            .filter(|row| row.item == item)
            .count()
    }

    /// The item under the cursor of the closet.
    fn cursor_item(&self) -> Option<ItemId> {
        match self.content_line()? {
            ContentLine::Item(id) => Some(id),
            _ => None,
        }
    }

    /// The closet category of the heading or the item under the cursor.
    fn cursor_closet_category(&self) -> Option<ClosetCategoryId> {
        match self.content_line()? {
            ContentLine::ClosetCategory(id) => Some(id),
            ContentLine::Item(id) => Some(self.library.item(id)?.closet_category),
            _ => None,
        }
    }
}
