//! The edits in a list: the rows and the categories.

use crate::{
    model::{Category, CategoryId, Flag, List, ListId, Row},
    tui::gear::{
        app::{
            App, Command, ContentLine,
            dialog::PromptKind,
            edit::Edit,
            picker::{Pick, PickerKind},
        },
        format,
        keys::Action,
    },
};

impl App {
    /// The keys of the right pane while it shows a list.
    pub(super) fn list_edit(&mut self, list: ListId, action: Action) -> Option<Command> {
        match action {
            Action::Add => {
                let category = self.selected_category();
                self.open_picker(PickerKind::AddRow { list, category }, None);
            }
            Action::AddCategory => self.prompt(PromptKind::NewCategory(list), ""),
            Action::Kind => self.pick_kind(list),
            Action::Edit => self.open_item_form(self.cursor_row()?.1.item),
            Action::Rename => {
                let category = self.cursor_category()?;
                let name = category.name.clone();
                self.prompt(PromptKind::RenameCategory(category.id), &name);
            }
            Action::ChangeCategory => {
                let (category, row) = self.cursor_row()?;
                let kind = PickerKind::MoveRow {
                    list,
                    category,
                    row: row.id,
                };
                self.open_picker(kind, Some(&Pick::Category(category)));
            }
            Action::More | Action::Less | Action::Toggle(_) => return self.row_edit(action),
            Action::Remove => return self.remove_in_list(),
            Action::Pack => return self.pack_row(),
            Action::Unpack => self.ask_unpack(list),
            Action::MoveDown | Action::MoveUp => {
                return self.move_in_list(action == Action::MoveDown);
            }
            Action::Cut => return self.cut_row(),
            Action::Copy => self.copy_entry()?,
            Action::PutAfter | Action::PutBefore => return self.put(action == Action::PutAfter),
            _ => {}
        }
        None
    }

    /// `+` `-` and the flag keys on a row. `-` stops at 0.
    fn row_edit(&self, action: Action) -> Option<Command> {
        let (category, row) = self.cursor_row()?;
        let edit = match action {
            Action::More => Edit::SetQty(category, row.id, row.qty.saturating_add(1)),
            Action::Less if row.qty == 0 => return None,
            Action::Less => Edit::SetQty(category, row.id, row.qty - 1),
            Action::Toggle(flag) => Edit::SetFlags(category, row.id, row.flags.toggled(flag)),
            _ => return None,
        };
        Some(Command::Edit(edit))
    }

    /// Space packs or unpacks the row and moves to the next row, so a run of Space checks off a
    /// category and goes on in the next one.
    fn pack_row(&self) -> Option<Command> {
        let (category, row) = self.cursor_row()?;
        let next = self
            .content_lines()
            .into_iter()
            .skip(self.content_cursor + 1)
            .find(|line| matches!(line, ContentLine::Row(..)))
            .unwrap_or(ContentLine::Row(category, row.id));
        let flags = row.flags.toggled(Flag::Packed);
        Some(Command::Edit(Edit::PackRow(row.id, flags, next)))
    }

    /// `U` asks before it takes the mark `packed` from every row of the list.
    fn ask_unpack(&mut self, list: ListId) {
        let Some(list) = self.library.list(list) else {
            return;
        };
        let packed = list
            .categories
            .iter()
            .flat_map(|category| &category.rows)
            .filter(|row| row.flags.packed)
            .count();
        if packed == 0 {
            "no row of this list is packed".clone_into(&mut self.status.text);
            return;
        }
        let text = format!(
            "unpack {} of {}",
            format::count(packed, "row", "rows"),
            list.name
        );
        self.ask(text, Edit::UnpackList(list.id));
    }

    /// `x` removes a row at once. A category with rows asks first, an empty one goes at once.
    fn remove_in_list(&mut self) -> Option<Command> {
        if let Some((_, row)) = self.cursor_row() {
            return Some(Command::Edit(Edit::RemoveRow(row.id)));
        }
        let category = self.cursor_category()?;
        let edit = Edit::RemoveCategory(category.id);
        if category.rows.is_empty() {
            return Some(Command::Edit(edit));
        }
        let text = format!(
            "remove the category {} with {}",
            category.name,
            format::count(category.rows.len(), "row", "rows")
        );
        self.ask(text, edit);
        None
    }

    /// The row under the cursor with its category.
    pub(super) fn cursor_row(&self) -> Option<(CategoryId, &Row)> {
        let ContentLine::Row(category, id) = self.content_line()? else {
            return None;
        };
        let row = self
            .list_category(category)?
            .rows
            .iter()
            .find(|row| row.id == id)?;
        Some((category, row))
    }

    /// The category of the heading or the row under the cursor.
    fn cursor_category(&self) -> Option<&Category> {
        self.list_category(self.selected_category()?)
    }

    /// A category of the selected list.
    pub(super) fn list_category(&self, id: CategoryId) -> Option<&Category> {
        self.selected_list()?
            .categories
            .iter()
            .find(|category| category.id == id)
    }

    /// The error of a list category name that another category of the same list has, case
    /// ignored. The export writes both names, and an import of that export merges them.
    pub(crate) fn list_category_taken(&self, edit: &Edit) -> Option<String> {
        let (list, name, renamed) = match edit {
            Edit::AddCategory(list, name) => (self.library.list(*list)?, name, None),
            Edit::RenameCategory(id, name) => {
                let has = |list: &&List| list.categories.iter().any(|category| category.id == *id);
                (self.library.lists.iter().find(has)?, name, Some(*id))
            }
            _ => return None,
        };
        let key = name.trim().to_lowercase();
        list.categories
            .iter()
            .any(|category| {
                Some(category.id) != renamed && category.name.trim().to_lowercase() == key
            })
            .then(|| format!("the category {} exists in this list", name.trim()))
    }
}
