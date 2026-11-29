//! The glue that the Gear tab and the Routes tab share: Ctrl-G in a text field and the open of a
//! web URL. The crate `tuilibr` holds the editor, the lend and the glue between them
//! (`text_field::editor::edit_field`).

use ratatui::{Terminal, backend::Backend};
use tuilibr::{
    terminal::LendError,
    text_field::{
        TextField,
        editor::{Edited, edit_field},
    },
};

use crate::tui::web::{self, OpenUrl};

/// After Ctrl-G: `lend` gives the terminal to the editor with the text of the field with the
/// focus. A failed editor keeps the text and shows the error. The editor draws over the screen,
/// so the caller sends the pictures again. `take` gets the new text. The result is the error.
pub(super) fn run_editor<B: Backend>(
    terminal: &mut Terminal<B>,
    lend: &mut impl FnMut(
        &mut Terminal<B>,
        &mut dyn FnMut() -> Edited,
    ) -> Result<Edited, LendError<Edited>>,
    edit_text: fn(&str, bool) -> Edited,
    field: Option<(String, bool)>,
    take: impl FnOnce(String),
) -> Option<String> {
    let (text, multi_line) = field?;
    let mut field = TextField::from(text);
    let result = edit_field(terminal, lend, edit_text, &mut field, multi_line);
    if result.changed {
        take(field.text().to_owned());
    }
    if let Some(message) = &result.error {
        tracing::warn!(error = %message, "the editor of Ctrl-G");
    }
    result.error
}

/// Opens a web URL. A failure goes to the message row.
pub(super) fn open_url(open: OpenUrl, url: &str, text: &mut String, error: &mut Option<String>) {
    match web::open(open, url) {
        Ok(opened) => *text = opened,
        Err(failed) => *error = Some(failed),
    }
}
