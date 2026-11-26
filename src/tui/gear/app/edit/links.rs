//! The edits in the details of a list: the links. `a` adds a link, `e` edits it, `x` removes it
//! and `J` `K` move it.

use crate::{
    model::{Link, ListId},
    tui::{
        gear::{
            app::{App, Command, ContentLine, dialog::PromptKind, edit::Edit},
            keys::Action,
        },
        web::prompt_text,
    },
};

impl App {
    /// The keys of the right pane while it shows the details of a list.
    pub(super) fn details_edit(&mut self, list: ListId, action: Action) -> Option<Command> {
        match action {
            Action::Add => self.prompt(PromptKind::NewLink(list), ""),
            Action::Kind => self.pick_kind(list),
            Action::Edit => {
                let link = self.cursor_link()?;
                let (id, text) = (link.id, prompt_text(link));
                self.prompt(PromptKind::EditLink(id), &text);
            }
            Action::Remove => {
                let link = self.cursor_link()?;
                let (id, label) = (link.id, link.shown_label().to_owned());
                self.ask(format!("remove the link {label}"), Edit::RemoveLink(id));
            }
            Action::MoveDown | Action::MoveUp => return self.move_link(action == Action::MoveDown),
            _ => {}
        }
        None
    }

    /// The link under the cursor of the details.
    pub(crate) fn cursor_link(&self) -> Option<&Link> {
        let Some(ContentLine::Link(id)) = self.content_line() else {
            return None;
        };
        self.selected_list()?
            .links
            .iter()
            .find(|link| link.id == id)
    }

    /// `J` and `K` move the link one step. At the end, the link stays.
    fn move_link(&self, down: bool) -> Option<Command> {
        let link = self.cursor_link()?;
        let count = self.selected_list()?.links.len();
        let position = if down {
            Some(link.position + 1)
                .filter(|&next| usize::try_from(next).is_ok_and(|next| next < count))?
        } else {
            link.position.checked_sub(1)?
        };
        Some(Command::Edit(Edit::ReorderLink(link.id, position)))
    }
}
