//! The edits in a list: the rows and the categories.

use crate::{
    model::{Category, CategoryId, ListId, Row},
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
}
