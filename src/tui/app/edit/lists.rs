//! The edits of a whole list, in the left pane and in the lists table: `a` `R` `e` `s` `x`.

use crate::tui::{
    app::{App, Command, Selection, dialog::PromptKind, edit::Edit},
    keys::Action,
};

impl App {
    /// `a` adds a list where the lists table shows. The other keys work on the list under the
    /// cursor.
    pub(super) fn lists_edit(&mut self, action: Action) -> Option<Command> {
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
