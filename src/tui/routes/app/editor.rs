//! Ctrl-G in a text field of the Routes tab opens the editor of the user, as in the Gear tab.
//! The app gives the text of the field with the focus: the `/` filter, a prompt, the draft of
//! the notes or the filter of the picker. The session lends the terminal to the editor and gives
//! the result back here.

use crate::tui::routes::app::{App, Overlay};

impl App {
    /// The text of the field with the focus, and `true` for the draft of the notes, the one
    /// field with line breaks. `None` when no text field has the focus.
    pub(crate) fn editor_text(&self) -> Option<(String, bool)> {
        let (field, multi_line) = match self.overlay.as_ref()? {
            Overlay::Filter => (&self.filter, false),
            Overlay::Prompt(prompt) => (&prompt.field, prompt.kind.multi_line()),
            Overlay::ListPicker(picker) => (&picker.filter, false),
            Overlay::PlacePicker(picker) => (&picker.filter, false),
            Overlay::Help
            | Overlay::Sources
            | Overlay::Merge(_)
            | Overlay::MergeAsk(_)
            | Overlay::Question(_)
            | Overlay::Command(_)
            | Overlay::Commands => return None,
        };
        Some((field.text().to_owned(), multi_line))
    }

    /// Puts the text of the editor into the field with the focus, as if the user typed it: a new
    /// filter moves the cursor to the first match.
    pub(crate) fn take_editor_text(&mut self, text: String) {
        match self.overlay.as_mut() {
            Some(Overlay::Filter) => {
                if self.filter.set_text(text) {
                    self.filter_changed();
                }
            }
            Some(Overlay::Prompt(prompt)) => {
                prompt.field.set_text(text);
            }
            Some(Overlay::ListPicker(picker)) => {
                picker.filter.set_text(text);
                picker.cursor = 0;
            }
            Some(Overlay::PlacePicker(picker)) => {
                picker.filter.set_text(text);
                picker.cursor = 0;
            }
            Some(
                Overlay::Help
                | Overlay::Sources
                | Overlay::Merge(_)
                | Overlay::MergeAsk(_)
                | Overlay::Question(_)
                | Overlay::Command(_)
                | Overlay::Commands,
            )
            | None => {}
        }
    }
}
