//! Ctrl-G in a text field: the session lends the terminal to the editor of the user
//! (`$VISUAL`, `$EDITOR`, else `nvim`) with the text of the field, and the app takes the result.
//! The crate `tuilibr` holds the editor, the lend and the glue between them
//! (`text_field::editor::edit_field`). A failed editor keeps the text and shows the error.

use crossterm::event::KeyEvent;
use ratatui::{Terminal, backend::Backend};
use tuilibr::{
    terminal::LendError,
    text_field::{
        Edit, TextField, edit_for_key,
        editor::{Edited, edit_field},
    },
};

use crate::tui::session::Session;

/// `true` for Ctrl-G, the key of the editor in every text field.
pub(super) fn opens_editor(key: &KeyEvent) -> bool {
    edit_for_key(key) == Some(Edit::OpenEditor)
}

impl Session {
    /// After Ctrl-G: `lend` gives the terminal to the editor with the text of the field with the
    /// focus. The app takes the result with its own rules. The editor drew over the screen, so
    /// the pictures go out again.
    pub(super) fn run_editor<B: Backend>(
        &mut self,
        terminal: &mut Terminal<B>,
        lend: &mut impl FnMut(
            &mut Terminal<B>,
            &mut dyn FnMut() -> Edited,
        ) -> Result<Edited, LendError<Edited>>,
    ) {
        let Some((text, multi_line)) = self.app.editor_text() else {
            return;
        };
        let mut field = TextField::from(text);
        let result = edit_field(terminal, lend, self.edit_text, &mut field, multi_line);
        self.pictures.cleared();
        if result.changed {
            self.app.take_editor_text(field.text().to_owned());
        }
        if let Some(error) = result.error {
            tracing::warn!(%error, "the editor of Ctrl-G");
            self.app.status.error = Some(error);
        }
    }
}
