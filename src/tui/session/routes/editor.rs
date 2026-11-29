//! Ctrl-G in a text field of the Routes tab: the session lends the terminal to the editor of the
//! user with the text of the field, and the app takes the result. The crate `tuilibr` holds the
//! editor, the lend and the glue between them (`text_field::editor::edit_field`).

use ratatui::{Terminal, backend::Backend};
use tuilibr::{terminal::LendError, text_field::editor::Edited};

use crate::tui::session::{editor, routes::Session};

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
        let field = self.app.editor_text();
        let app = &mut self.app;
        let error = editor::run_editor(terminal, lend, self.edit_text, field, |text| {
            app.take_editor_text(text);
        });
        if error.is_some() {
            self.app.status.error = error;
        }
    }
}
