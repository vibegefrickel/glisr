//! Ctrl-G in a text field: the session lends the terminal to the editor of the user
//! (`$VISUAL`, `$EDITOR`, else `nvim`) with the text of the field, and the app takes the result.
//! The crate `tuilibr` holds the editor (`text_field::editor`) and the lend
//! (`terminal::Session::lend_keeping`). A failed editor keeps the text and shows the error.

use crossterm::event::KeyEvent;
use ratatui::{Terminal, backend::Backend};
use tuilibr::{
    terminal::LendError,
    text_field::{Edit, edit_for_key, editor::EditorError},
};

use crate::tui::session::Session;

/// The result of the editor.
pub(crate) type Edited = Result<String, EditorError>;

/// `true` for Ctrl-G, the key of the editor in every text field.
pub(super) fn opens_editor(key: &KeyEvent) -> bool {
    edit_for_key(key) == Some(Edit::OpenEditor)
}

impl Session {
    /// After Ctrl-G: `lend` gives the terminal to the editor with the text of the field with the
    /// focus. The editor drew over the screen, so the pictures go out again.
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
        let edit = self.edit_text;
        // A failed take-back of the terminal keeps the edited text in its error.
        let (edited, lent) = match lend(terminal, &mut || edit(&text, multi_line)) {
            Ok(edited) => (Some(edited), Ok(())),
            Err(LendError { error, value }) => (value, Err(error)),
        };
        self.pictures.focus_gained();
        match edited {
            Some(Ok(text)) => self.app.take_editor_text(text),
            Some(Err(error)) => self.app.status.error = Some(format!("editor failed: {error}")),
            // The terminal did not let go, so the editor did not start.
            None => {}
        }
        if let Err(error) = lent {
            tracing::warn!(%error, "take the terminal back from the editor");
            self.app.status.error = Some(format!("editor failed: {error}"));
        }
    }
}
