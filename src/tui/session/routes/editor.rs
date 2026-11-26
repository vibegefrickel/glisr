//! Ctrl-G in a text field of the Routes tab: the session lends the terminal to the editor of the
//! user with the text of the field, and the app takes the result. The crate `tuilibr` holds the
//! editor, the lend and the glue between them (`text_field::editor::edit_field`).

use ratatui::{Terminal, backend::Backend};
use tuilibr::{
    terminal::LendError,
    text_field::{
        TextField,
        editor::{Edited, edit_field},
    },
};

use crate::tui::session::routes::Session;

impl Session {
    /// After Ctrl-G: `lend` gives the terminal to the editor with the text of the field with the
    /// focus. A failed editor keeps the text and shows the error. The editor draws over the
    /// screen, so the caller sends the pictures again.
    pub(crate) fn run_editor<B: Backend>(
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
        if result.changed {
            self.app.take_editor_text(field.text().to_owned());
        }
        if let Some(error) = result.error {
            tracing::warn!(%error, "the editor of Ctrl-G");
            self.app.status.error = Some(error);
        }
    }
}
