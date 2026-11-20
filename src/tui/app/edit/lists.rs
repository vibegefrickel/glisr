//! The edits of a whole list, in the left pane and in the lists table: `a` `R` `e` `s` `x`,
//! and `J` `K` in the left pane.

use crate::tui::{
    app::{App, Command, Pane, Selection, dialog::PromptKind, edit::Edit},
    keys::Action,
};

impl App {
    /// `a` adds a list where the lists table shows. The other keys work on the list under the
    /// cursor. `J` and `K` move a list in the left pane only.
    pub(super) fn lists_edit(&mut self, action: Action) -> Option<Command> {
        if matches!(action, Action::MoveDown | Action::MoveUp) {
            if self.pane != Pane::Lists {
                return None;
            }
            return self.move_list(action == Action::MoveDown);
        }
        if action == Action::Add {
            if self.selection() == Selection::Lists {
                self.prompt(PromptKind::NewList, "");
            }
            return None;
        }
        let list = self.edited_list()?;
        let (id, name, description, starred) = (
            list.id,
            list.name.clone(),
            list.description.clone(),
            list.starred,
        );
        match action {
            Action::Rename => self.prompt(PromptKind::RenameList(id), &name),
            Action::Edit => self.prompt(PromptKind::DescribeList(id), &description),
            Action::Star => return Some(Command::Edit(Edit::StarList(id, !starred))),
            Action::Remove => self.ask(format!("remove the list {name}"), Edit::RemoveList(id)),
            _ => {}
        }
        None
    }
}
